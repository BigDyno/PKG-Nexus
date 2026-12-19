use super::*;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum Support {
    Confirmed,
    Unsupported,
    Unverified,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Capabilities {
    pub title_lookup: Support,
    pub status: Support,
    pub receiver_log: Support,
    pub pause_resume: Support,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Lookup {
    Present { bytes: Option<u64> },
    NotPresent,
    Unknown(Fault),
}

/// No Debug, Display or Serialize. Never pass through Trace.
pub struct ReceiverLog(String);
impl ReceiverLog {
    pub fn as_untrusted_text(&self) -> &str {
        &self.0
    }
}

pub(super) async fn bounded(mut res: reqwest::Response, limit: usize) -> Result<Vec<u8>> {
    if res.content_length().is_some_and(|n| n > limit as u64) {
        return Err(Fault::Protocol);
    }
    let mut data = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(network)? {
        if chunk.len() > limit - data.len() {
            return Err(Fault::Protocol);
        }
        data.extend_from_slice(&chunk);
    }
    Ok(data)
}

fn size(value: &Value, hex_field: bool) -> Result<Option<u64>> {
    let n = match value {
        Value::Number(n) if n.as_i64() == Some(-1) => return Ok(None),
        Value::Number(n) => n.as_u64().ok_or(Fault::Protocol)?,
        Value::String(s) if s == "-1" => return Ok(None),
        Value::String(s) => {
            let prefix = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"));
            let digits = prefix.unwrap_or(s);
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Fault::Protocol);
            }
            u64::from_str_radix(
                digits,
                if hex_field || prefix.is_some() {
                    16
                } else {
                    10
                },
            )
            .map_err(|_| Fault::Protocol)?
        }
        _ => return Err(Fault::Protocol),
    };
    Ok((n != u64::MAX).then_some(n))
}

fn parse_lookup(v: &Value) -> Result<Lookup> {
    let present = match &v["exists"] {
        Value::Bool(b) => *b,
        Value::String(s) if s == "true" => true,
        Value::String(s) if s == "false" => false,
        _ => return Err(Fault::Protocol),
    };
    // Presence is mandatory. Optional size diagnostics cannot veto a valid probe.
    Ok(if present {
        Lookup::Present {
            bytes: installed_size(v),
        }
    } else {
        Lookup::NotPresent
    })
}

fn installed_size(v: &Value) -> Option<u64> {
    let mut bytes = None;
    for key in ["size", "size_hex"] {
        if let Some(value) = v.get(key).filter(|v| !v.is_null()) {
            let n = size(value, key == "size_hex").ok()??;
            if bytes.is_some_and(|old| old != n) {
                return None;
            }
            bytes = Some(n);
        }
    }
    bytes
}

fn version(s: &str) -> Result<String> {
    if s.len() <= 16
        && s.contains('.')
        && s.split('.')
            .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    {
        Ok(s.to_owned())
    } else {
        Err(Fault::Protocol)
    }
}

fn status_version(v: &Value, port: u16) -> Result<String> {
    let author = v["author"].as_str().ok_or(Fault::Protocol)?;
    if v["status"] != "success"
        || v["service"] != "PS4 Remote Package Installer"
        || author.trim().is_empty()
        || author.len() > 64
        || author.chars().any(char::is_control)
        || v["port"].as_u64() != Some(port.into())
        || error_code(v)?.is_some()
    {
        return Err(Fault::Protocol);
    }
    version(v["version"].as_str().ok_or(Fault::Protocol)?)
}

impl Receiver {
    pub async fn lookup(&self, id: &str) -> Lookup {
        let bytes = id.as_bytes();
        if bytes.len() != 9
            || !bytes[..4].iter().all(u8::is_ascii_uppercase)
            || !bytes[4..].iter().all(u8::is_ascii_digit)
        {
            return Lookup::Unknown(Fault::InvalidTitle);
        }
        self.lookup_result(id)
            .await
            .1
            .unwrap_or_else(Lookup::Unknown)
    }

    async fn lookup_result(&self, id: &str) -> (bool, Result<Lookup>) {
        let reply = self
            .http
            .post(self.url("is_exists"))
            .json(&json!({"title_id":id}))
            .send()
            .await;
        // A refused connection is distinct from a peer which accepts then closes
        // or stalls. The connect limit is shorter than the discovery request limit.
        let connected = match &reply {
            Ok(_) => true,
            Err(e) => !e.is_connect() && !e.is_builder(),
        };
        let result = read_response(reply, "is_exists", &self.trace)
            .await
            .and_then(|v| parse_lookup(&v));
        (connected, result)
    }

    pub(crate) async fn check_lookup(&self) -> (bool, Result<()>) {
        let (connected, result) = self.lookup_result("CUSA00001").await;
        (connected, result.map(|_| ()))
    }

    pub(crate) fn legacy(status: Support) -> Detection {
        Self::detection(Profile::Classic, None, status)
    }

    fn detection(profile: Profile, version: Option<String>, status: Support) -> Detection {
        Detection {
            profile,
            capabilities: Capabilities {
                title_lookup: Support::Confirmed,
                status,
                // Documented for this reported version. No log is fetched here.
                receiver_log: if status == Support::Confirmed && version.as_deref() == Some("3.58")
                {
                    Support::Confirmed
                } else {
                    Support::Unverified
                },
                // Expected on RawBlue 3.58 and Classic 3.53; physical validation pending.
                pause_resume: Support::Unverified,
            },
            version,
        }
    }

    pub async fn probe(&self) -> Result<Detection> {
        self.check_lookup().await.1?;
        // Keep optional version-only replies for manual and transfer checks.
        if self.profile == Profile::Rawblue
            && let Ok(info) =
                response(self.http.get(self.url("status")), "status", &self.trace).await
        {
            if let Ok(v) = status_version(&info, self.remote.port()) {
                return Ok(Self::detection(self.profile, Some(v), Support::Confirmed));
            }
            if ["service", "author", "port", "status"]
                .iter()
                .all(|k| info.get(k).is_none())
                && error_code(&info) == Ok(None)
            {
                for k in ["version", "rpi_version"] {
                    let s = match &info[k] {
                        Value::Number(n) => n.to_string(),
                        Value::String(s) => s.trim_start_matches(['v', 'V']).to_owned(),
                        _ => continue,
                    };
                    if let Ok(v) = version(&s) {
                        return Ok(Self::detection(self.profile, Some(v), Support::Unverified));
                    }
                }
            }
        }
        Ok(Self::detection(self.profile, None, Support::Unverified))
    }

    // Optional enrichment only after a verified lookup. Conflicting identity
    // claims are different from an absent or unimplemented status operation.
    pub(crate) async fn identify(&self) -> Result<Option<Detection>> {
        let res = self
            .http
            .get(self.url("status"))
            .send()
            .await
            .map_err(network)?;
        match res.status().as_u16() {
            404 | 405 => Ok(Some(Self::legacy(Support::Unsupported))),
            200 => {
                let bytes = bounded(res, 32768).await?;
                let Ok(v) = decode(&bytes) else {
                    return Ok(None);
                };
                if !["service", "author", "port", "version", "rpi_version"]
                    .iter()
                    .any(|k| v.get(k).is_some())
                {
                    return Ok(None);
                }
                let version = status_version(&v, self.remote.port())?;
                Ok(Some(Self::detection(
                    Profile::Rawblue,
                    Some(version),
                    Support::Confirmed,
                )))
            }
            _ => Ok(None),
        }
    }

    /// Explicit, ephemeral retrieval only. Never called by discovery or preflight.
    pub async fn receiver_log(&self) -> Result<ReceiverLog> {
        let res = self
            .http
            .get(self.url("log"))
            .send()
            .await
            .map_err(network)?;
        if res.status() != reqwest::StatusCode::OK
            || res
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .is_some_and(|h| {
                    !h.to_str()
                        .unwrap_or_default()
                        .split(';')
                        .next()
                        .unwrap_or_default()
                        .trim()
                        .eq_ignore_ascii_case("text/plain")
                })
        {
            return Err(Fault::Protocol);
        }
        let s = String::from_utf8(bounded(res, 64 * 1024).await?).map_err(|_| Fault::Protocol)?;
        if s.chars().any(|c| {
            c.is_control() && !matches!(c, '\r' | '\n' | '\t')
                || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        }) {
            return Err(Fault::Protocol);
        }
        Ok(ReceiverLog(s))
    }
}
