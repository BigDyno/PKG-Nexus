use crate::{Fault, Result, diagnostics::Trace, interfaces};
mod read_only;
pub use read_only::{Capabilities, Lookup, ReceiverLog, Support};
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
    pub capabilities: Capabilities,
}

pub struct Receiver {
    pub(crate) evidence: crate::Evidence,
    pub(crate) automatic: bool,
    pub(crate) local: Ipv4Addr,
    pub(crate) remote: SocketAddrV4,
    profile: Profile,
    http: Client,
    pub(crate) trace: Trace,
}

fn network(e: reqwest::Error) -> Fault {
    if e.is_timeout() {
        Fault::Timeout
    } else {
        Fault::Network
    }
}

/// The wire value is a 32-bit status word. Preserve its bits even when RPI
/// prints it as a negative C int. Serde sends the exact unsigned value to IPC.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RpiCode(pub u32);

impl std::fmt::Debug for RpiCode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "0x{:08X} signed={} unsigned={}",
            self.0, self.0 as i32, self.0
        )
    }
}

fn parse_code(value: &Value, hex_field: bool) -> Option<u32> {
    let raw = match value {
        Value::Number(n) => match n.as_i64() {
            Some(i) => i,
            None => {
                let f = n.as_f64()?;
                if f.fract() != 0.0 {
                    return None;
                }
                f as i64
            }
        },
        Value::String(s) => {
            let s = s.trim();
            let (negative, digits) = if let Some(d) = s.strip_prefix('-') {
                (true, d)
            } else {
                (false, s.strip_prefix('+').unwrap_or(s))
            };
            let prefixed = digits
                .strip_prefix("0x")
                .or_else(|| digits.strip_prefix("0X"));
            let body = prefixed.unwrap_or(digits);
            if body.is_empty() || !body.bytes().all(|c| c.is_ascii_hexdigit()) {
                return None;
            }
            let radix = if hex_field || prefixed.is_some() {
                16
            } else {
                10
            };
            let magnitude = i64::from_str_radix(body, radix).ok()?;
            if negative { -magnitude } else { magnitude }
        }
        _ => return None,
    };
    (i32::MIN as i64..=u32::MAX as i64)
        .contains(&raw)
        .then_some(raw as u32)
}

const ERROR_FIELDS: [&str; 4] = ["error", "error_code", "error_code_hex", "error_hex"];

// Some forks include a BGFT word in a sentence. Accept only a complete,
// unambiguous BGFT token. Never log or return the surrounding text.
fn field_code(name: &str, value: &Value) -> Option<u32> {
    if let Some(n) = parse_code(value, name.ends_with("_hex")) {
        return Some(n);
    }
    if name != "error" {
        return None;
    }
    let mut codes = value
        .as_str()?
        .split(|c: char| c.is_ascii_whitespace() || "[]():,;".contains(c))
        .filter(|s| s.len() == 10 && s.as_bytes()[..6].eq_ignore_ascii_case(b"0x8099"))
        .filter_map(|s| u32::from_str_radix(&s[2..], 16).ok());
    let first = codes.next()?;
    codes.all(|next| next == first).then_some(first)
}

// A valid nonzero status takes priority over an empty or zero companion.
// Do not turn malformed fields into task failures or expose receiver text.
fn error_code(v: &Value) -> Result<Option<RpiCode>> {
    let mut code = None;
    let mut malformed = false;
    for name in ERROR_FIELDS {
        let Some(value) = v.get(name) else { continue };
        if value.is_null()
            || (name == "error" && value.as_str().is_some_and(|s| s.trim().is_empty()))
        {
            continue;
        }
        match field_code(name, value) {
            Some(0) => {}
            Some(n) => {
                if code.is_some_and(|old| old != RpiCode(n)) {
                    return Err(Fault::Protocol);
                }
                code = Some(RpiCode(n));
            }
            None if name == "error" && v["status"] == "fail" && value.is_string() => {}
            None => malformed = true,
        }
    }
    if malformed && code.is_none() {
        return Err(Fault::Protocol);
    }
    Ok(code)
}

// Project numeric fields individually, including when the progress parser fails.
// This keeps conflicting codes available without storing arbitrary JSON.
fn response_fields(v: &Value) -> String {
    use std::fmt::Write;
    let mut fields = String::new();
    for name in ERROR_FIELDS {
        if let Some(value) = v.get(name) {
            match field_code(name, value) {
                Some(0) => {
                    let _ = write!(fields, " {name}=0");
                }
                Some(n) => {
                    let _ = write!(fields, " {name}={:?}", RpiCode(n));
                }
                None => {
                    let kind = match value {
                        Value::Null => "null",
                        Value::String(s) if s.trim().is_empty() => "empty",
                        Value::String(_) => "text",
                        _ => "invalid",
                    };
                    let _ = write!(fields, " {name}={kind}");
                }
            }
        }
    }
    for name in [
        "bits",
        "length_total",
        "transferred_total",
        "total",
        "transferred_bytes",
        "length",
        "transferred",
        "progress_percent",
        "rest_sec_total",
        "rest_sec",
    ] {
        if let Some(n) = number(&v[name]) {
            let _ = write!(fields, " {name}={n}");
        }
    }
    fields
}

async fn response(req: RequestBuilder, op: &'static str, trace: &Trace) -> Result<Value> {
    read_response(req.send().await, op, trace).await
}

// Discovery observes the connection outcome before using the same envelope checks.
async fn read_response(
    reply: reqwest::Result<reqwest::Response>,
    op: &'static str,
    trace: &Trace,
) -> Result<Value> {
    observed_response(reply, op, trace, None).await
}

async fn observed_response(
    reply: reqwest::Result<reqwest::Response>,
    op: &'static str,
    trace: &Trace,
    evidence: Option<&crate::Evidence>,
) -> Result<Value> {
    let mut http = None;
    let mut fields = String::new();
    let result = async {
        let res = reply.map_err(network)?;
        let status = res.status();
        http = Some(status.as_u16());
        if matches!(op, "pause_task" | "resume_task") && matches!(status.as_u16(), 404 | 405) {
            return Err(Fault::Unsupported);
        }
        let data = read_only::bounded(res, 32768).await?;
        let v = decode(&data)?;
        if !v.is_object() {
            return Err(Fault::Protocol);
        }
        if let Some(e) = evidence {
            e.poll(&v)
        }
        if trace.enabled() {
            fields = response_fields(&v);
        }
        if v["status"] == "fail" {
            return Err(error_code(&v)?.map_or(Fault::Rejected, Fault::RejectedCode));
        }
        if !status.is_success() || (op != "status" && v["status"] != "success") {
            return Err(Fault::Protocol);
        }
        if op != "get_task_progress"
            && op != "status"
            && let Some(code) = error_code(&v)?
        {
            return Err(Fault::RejectedCode(code));
        }
        Ok(v)
    }
    .await;
    trace.emit(|| {
        let status = http.map_or_else(|| "none".into(), |n| n.to_string());
        let outcome = match &result {
            Ok(_) => "ok".to_owned(),
            Err(fault) => format!("{fault:?}"),
        };
        format!("rpi op={op} http={status} result={outcome}{fields}")
    });
    result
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
        if !quoted && (input[i..].starts_with(b"0x") || input[i..].starts_with(b"0X")) {
            if i > 0
                && !matches!(
                    input[i - 1],
                    b':' | b'[' | b',' | b'-' | b' ' | b'\n' | b'\t' | b'\r'
                )
            {
                return Err(Fault::Protocol);
            }
            let digits = input[i + 2..]
                .iter()
                .take_while(|v| v.is_ascii_hexdigit())
                .count();
            if let Some(next) = input.get(i + 2 + digits)
                && !matches!(next, b',' | b']' | b'}' | b' ' | b'\n' | b'\r' | b'\t')
            {
                return Err(Fault::Protocol);
            }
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

pub(crate) fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| {
        let s = v.as_str()?.trim();
        if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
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
    pub total: Option<u64>,
}

impl Progress {
    // Either profile can repeat this placeholder until progress becomes available.
    pub(crate) fn initializing(v: &Value) -> bool {
        number(&v["error"]) == Some(0)
            && matches!(error_code(v), Ok(None))
            && ["length_total", "transferred_total", "length", "transferred"]
                .iter()
                .all(|k| number(&v[*k]) == Some(0))
            && ["rest_sec_total", "rest_sec"]
                .iter()
                .all(|k| number(&v[*k]) == Some(u64::from(u32::MAX)))
            && [
                "progress_percent",
                "total",
                "total_size",
                "transferred_bytes",
            ]
            .iter()
            .all(|k| v.get(*k).is_none())
    }

    pub(crate) fn byte_percent(received: u64, total: u64) -> f64 {
        // Floating point rounding must never turn a short integer count into completion.
        if received == total {
            100.0
        } else {
            (100.0 * received as f64 / total as f64).min(100.0_f64.next_down())
        }
    }

    pub(crate) fn counters(v: &Value) -> (Option<u64>, Option<u64>) {
        let field = |names: &[&str]| names.iter().find_map(|k| number(&v[*k]));
        let received = field(&["transferred_total", "transferred_bytes", "transferred"]);
        let length = field(&["length_total", "total", "total_size", "length"]);
        (received, length)
    }

    pub(crate) fn parse(v: &Value) -> Result<Self> {
        if let Some(code) = error_code(v)? {
            return Err(Fault::ConsoleError(code));
        }
        let (received, length) = Self::counters(v);
        let total = length.filter(|&n| n > 0);
        if received.zip(total).is_some_and(|(n, t)| n > t) {
            return Err(Fault::Protocol);
        }
        let percent = received
            .zip(total)
            .map(|(r, t)| Self::byte_percent(r, t))
            .or_else(|| v["progress_percent"].as_f64())
            .or_else(|| number(&v["progress_percent"]).map(|n| n as f64))
            .filter(|p| (0.0..=100.0).contains(p))
            .ok_or(Fault::Protocol)?;
        // A percentage-only reply is supported, but cannot override an explicit zero size.
        if length == Some(0) && percent == 100.0 {
            return Err(Fault::Protocol);
        }
        let eta = number(&v["rest_sec_total"])
            .or_else(|| number(&v["rest_sec"]))
            .filter(|n| *n < 604800 && (*n > 0 || percent == 100.0));
        Ok(Self {
            percent,
            eta,
            received,
            total,
        })
    }
}

impl Receiver {
    pub fn with_automatic(mut self, enabled: bool) -> Self {
        self.automatic = enabled;
        self
    }
    pub fn new(local: Ipv4Addr, ip: Ipv4Addr, port: u16, profile: Profile) -> Result<Self> {
        #[cfg(test)]
        assert!(
            !crate::tests::FORBID_QUEUE_IO.get(),
            "receiver probe during decode"
        );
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
        Self::with_timeouts(
            local,
            remote,
            profile,
            timeout.min(Duration::from_secs(3)),
            timeout,
        )
    }

    pub(crate) fn with_timeouts(
        local: Ipv4Addr,
        remote: SocketAddrV4,
        profile: Profile,
        connect: Duration,
        timeout: Duration,
    ) -> Result<Self> {
        #[cfg(test)]
        assert!(
            !crate::tests::FORBID_QUEUE_IO.get(),
            "receiver client during decode"
        );
        let http = Client::builder()
            .no_proxy()
            .local_address(std::net::IpAddr::V4(local))
            .http1_only()
            .redirect(reqwest::redirect::Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(connect)
            .timeout(timeout)
            .pool_max_idle_per_host(0)
            .build()
            .map_err(network)?;
        Ok(Self {
            local,
            remote,
            profile,
            http,
            automatic: false,
            evidence: crate::Evidence::default(),
            trace: Trace::default(),
        })
    }
    pub fn with_evidence(mut self, evidence: crate::Evidence) -> Self {
        self.evidence = evidence;
        self
    }
    /// Called only with sanitized protocol summaries. The sink must not block.
    pub fn with_diagnostics(mut self, sink: impl Fn(String) + Send + Sync + 'static) -> Self {
        self.trace = Trace::new(sink);
        self
    }

    fn url(&self, op: &str) -> String {
        format!("http://{}/api/{op}", self.remote)
    }

    pub(crate) async fn post(&self, op: &'static str, payload: Value) -> Result<Value> {
        let mut req = self.http.post(self.url(op)).json(&payload);
        if op == "install" {
            req = req.timeout(Duration::from_secs(45))
        }
        observed_response(
            req.send().await,
            op,
            &self.trace,
            (op == "get_task_progress").then_some(&self.evidence),
        )
        .await
    }

    pub(crate) async fn submit(&self, url: &str) -> Result<u64> {
        let v = self
            .post("install", json!({"type":"direct","packages":[url]}))
            .await
            .map_err(|e| {
                if matches!(e, Fault::Rejected | Fault::RejectedCode(_)) {
                    e
                } else {
                    Fault::UnknownSubmission
                }
            })?;
        number(&v["task_id"])
            .filter(|id| *id <= i32::MAX as u64 && crate::evidence::task_matches(&v, *id))
            .ok_or(Fault::UnknownSubmission)
    }
    pub(crate) async fn progress(
        &self,
        id: u64,
        awaiting_progress: bool,
    ) -> Result<Option<Progress>> {
        let result = self.post("get_task_progress", json!({"task_id":id})).await;
        if awaiting_progress && result.as_ref().is_ok_and(Progress::initializing) {
            self.trace
                .emit(|| format!("progress task_id={id} result=Initializing"));
            return Ok(None);
        }
        let result = result
            .and_then(|v| Progress::parse(&v))
            .map(|p| self.evidence.logical_progress(p));
        self.trace
            .emit(|| format!("progress task_id={id} result={result:?}"));
        result.map(Some)
    }
    pub(crate) async fn stop(&self, id: u64) -> Result<()> {
        self.post("stop_task", json!({"task_id":id}))
            .await
            .map(|_| ())
    }
    pub(crate) async fn control(&self, cmd: crate::Control, id: u64) -> Result<()> {
        let op = match cmd {
            crate::Control::Pause => "pause_task",
            crate::Control::Resume => "resume_task",
        };
        let v = self.post(op, json!({"task_id":id})).await?;
        if !crate::evidence::task_matches(&v, id) {
            return Err(Fault::Protocol);
        }
        Ok(())
    }
}
