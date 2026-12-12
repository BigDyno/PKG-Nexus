use crate::{Fault, Result, interfaces};
use reqwest::{Client, RequestBuilder};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    time::Duration,
};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
pub enum Profile {
    Rawblue,
    Classic,
}

#[derive(Clone, Serialize, Debug)]
pub struct Detection {
    pub profile: Profile,
    pub version: Option<String>,
}

pub struct Receiver {
    pub(crate) local: Ipv4Addr,
    pub(crate) remote: SocketAddrV4,
    profile: Profile,
    http: Client,
}

fn network(e: reqwest::Error) -> Fault {
    if e.is_timeout() {
        Fault::Timeout
    } else {
        Fault::Network
    }
}

async fn response(req: RequestBuilder) -> Result<Value> {
    let mut res = req.send().await.map_err(network)?;
    let status = res.status();
    let mut data = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(network)? {
        if data.len() + chunk.len() > 32768 {
            return Err(Fault::Protocol);
        }
        data.extend_from_slice(&chunk);
    }
    let v = decode(&data)?;
    if v["status"] == "fail" {
        return Err(Fault::Rejected);
    }
    if !status.is_success() || !v.is_object() {
        return Err(Fault::Protocol);
    }
    Ok(v)
}

// Older flatZ builds print bare 0x numbers. Convert only tokens outside JSON strings.
pub(crate) fn decode(input: &[u8]) -> Result<Value> {
    if let Ok(v) = serde_json::from_slice(input) {
        return Ok(v);
    }
    let mut out = Vec::with_capacity(input.len());
    let (mut quoted, mut escaped, mut i) = (false, false, 0);
    while i < input.len() {
        let c = input[i];
        if !quoted && input[i..].starts_with(b"0x") {
            let digits = input[i + 2..]
                .iter()
                .take_while(|v| v.is_ascii_hexdigit())
                .count();
            let hex =
                std::str::from_utf8(&input[i + 2..i + 2 + digits]).map_err(|_| Fault::Protocol)?;
            let n = u64::from_str_radix(hex, 16).map_err(|_| Fault::Protocol)?;
            out.extend_from_slice(n.to_string().as_bytes());
            i += 2 + digits;
            continue;
        }
        if escaped {
            escaped = false
        } else if quoted && c == b'\\' {
            escaped = true
        } else if c == b'"' {
            quoted = !quoted
        }
        out.push(c);
        i += 1;
    }
    serde_json::from_slice(&out).map_err(|_| Fault::Protocol)
}

fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| {
        let s = v.as_str()?;
        if let Some(hex) = s.strip_prefix("0x") {
            u64::from_str_radix(hex, 16).ok()
        } else {
            s.parse().ok()
        }
    })
}

#[derive(Debug, Copy, Clone, Serialize)]
pub struct Progress {
    pub percent: f64,
    pub eta: Option<u64>,
    pub received: Option<u64>,
}

impl Progress {
    pub(crate) fn parse(v: &Value) -> Result<Self> {
        if let Some(error) = v.get("error")
            && !error.is_null()
            && number(error) != Some(0)
        {
            return Err(Fault::ConsoleError);
        }
        let field = |names: &[&str]| names.iter().find_map(|k| number(&v[*k]));
        let received = field(&["transferred_total", "transferred_bytes", "transferred"]);
        let total = field(&["length_total", "total", "total_size", "length"]).filter(|&n| n > 0);
        let percent = received
            .zip(total)
            .map(|(r, t)| 100.0 * r as f64 / t as f64)
            .or_else(|| v["progress_percent"].as_f64())
            .or_else(|| number(&v["progress_percent"]).map(|n| n as f64))
            .filter(|p| (0.0..=100.0).contains(p))
            .ok_or(Fault::Protocol)?;
        let eta = field(&["rest_sec_total", "rest_sec"])
            .filter(|n| *n < 604800 && (*n > 0 || percent == 100.0));
        Ok(Self {
            percent,
            eta,
            received,
        })
    }
}

impl Receiver {
    pub fn new(local: Ipv4Addr, ip: Ipv4Addr, port: u16, profile: Profile) -> Result<Self> {
        let adapters = interfaces()?;
        let nic = adapters
            .iter()
            .find(|a| a.ip == local)
            .ok_or(Fault::Interface)?;
        if port == 0 || !nic.allows(ip) || adapters.iter().any(|a| a.ip == ip) {
            return Err(Fault::Address);
        }
        Self::build(
            local,
            SocketAddrV4::new(ip, port),
            profile,
            Duration::from_secs(5),
        )
    }
    pub(super) fn build(
        local: Ipv4Addr,
        remote: SocketAddrV4,
        profile: Profile,
        timeout: Duration,
    ) -> Result<Self> {
        let http = Client::builder()
            .no_proxy()
            .local_address(std::net::IpAddr::V4(local))
            .http1_only()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(3))
            .timeout(timeout)
            .pool_max_idle_per_host(0)
            .build()
            .map_err(network)?;
        Ok(Self {
            local,
            remote,
            profile,
            http,
        })
    }

    fn url(&self, op: &str) -> String {
        format!("http://{}/api/{op}", self.remote)
    }

    async fn post(&self, op: &str, payload: Value) -> Result<Value> {
        let mut req = self.http.post(self.url(op)).json(&payload);
        if op == "install" {
            req = req.timeout(Duration::from_secs(45))
        }
        let v = response(req).await?;
        if v["status"] != "success" {
            return Err(Fault::Protocol);
        }
        Ok(v)
    }

    pub async fn probe(&self) -> Result<Detection> {
        // A harmless lookup works even on builds without a status endpoint.
        let v = self
            .post("is_exists", json!({"title_id":"CUSA00001"}))
            .await?;
        if !v["exists"].is_boolean() && !matches!(v["exists"].as_str(), Some("true" | "false")) {
            return Err(Fault::Protocol);
        }
        let mut version = None;
        if self.profile == Profile::Rawblue
            && let Ok(info) = response(self.http.get(self.url("status"))).await
        {
            version = ["version", "rpi_version"].iter().find_map(|k| {
                let x = &info[*k];
                let s = if x.is_number() {
                    x.to_string()
                } else {
                    x.as_str()?.trim_start_matches(['v', 'V']).to_owned()
                };
                (s.len() <= 16
                    && s.contains('.')
                    && s.split('.')
                        .all(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit())))
                .then_some(s)
            });
        }
        Ok(Detection {
            profile: self.profile,
            version,
        })
    }

    pub(crate) async fn submit(&self, url: &str) -> Result<u64> {
        let v = self
            .post("install", json!({"type":"direct","packages":[url]}))
            .await
            .map_err(|e| {
                if e == Fault::Rejected {
                    e
                } else {
                    Fault::UnknownSubmission
                }
            })?;
        number(&v["task_id"])
            .filter(|id| *id <= i32::MAX as u64)
            .ok_or(Fault::UnknownSubmission)
    }
    pub(crate) async fn progress(&self, id: u64) -> Result<Progress> {
        Progress::parse(
            &self
                .post("get_task_progress", json!({"task_id":id}))
                .await?,
        )
    }
    pub(crate) async fn stop(&self, id: u64) -> Result<()> {
        self.post("stop_task", json!({"task_id":id}))
            .await
            .map(|_| ())
    }
}
