use crate::{Fault, Package, Result, diagnostics::Trace};
use axum::{
    Router,
    body::Body,
    extract::{Request, State},
    http::{Method, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::stream;
use hyper::server::conn::http1;
use hyper_util::{
    rt::{TokioIo, TokioTimer},
    service::TowerToHyperService,
};
use std::{
    io,
    net::Ipv4Addr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use tokio::{
    net::TcpListener,
    sync::Semaphore,
    task::{JoinHandle, JoinSet},
    time,
};

const CONNECTIONS: usize = 12;
const BLOCK: u64 = 256 * 1024;
static READ_SLOTS: Semaphore = Semaphore::const_new(CONNECTIONS);

#[derive(Default)]
struct RequestCounts {
    total: AtomicU64,
    with_query: AtomicU64,
    not_found: AtomicU64,
}

type Observation = (
    crate::Evidence,
    Arc<std::sync::OnceLock<crate::evidence::Dispatch>>,
);

#[derive(Clone)]
struct Share {
    observation: Option<Observation>,
    package: Package,
    path: Arc<str>,
    bytes: Arc<AtomicU64>,
    activity: Arc<AtomicU64>,
    read_failed: Arc<AtomicBool>,
    trace: Trace,
    connection: u64,
    requests: Arc<RequestCounts>,
}

/// Count body bytes produced for this one-request HTTP connection, including
/// partial transfers. Drop runs on disconnect, watchdog timeout and revocation.
struct ConnectionLog {
    trace: Trace,
    connection: u64,
    bytes: Arc<AtomicU64>,
}
impl Drop for ConnectionLog {
    fn drop(&mut self) {
        self.trace.emit(|| {
            format!(
                "package connection={} closed bytes_served={}",
                self.connection,
                self.bytes.load(Ordering::Relaxed)
            )
        });
    }
}

pub(crate) struct Server {
    pub url: String,
    bytes: Arc<AtomicU64>,
    task: JoinHandle<()>,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    read_failed: Arc<AtomicBool>,
    connections: Arc<AtomicU64>,
    requests: Arc<RequestCounts>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Server {
    // Allow a short final callback window, then stop accepting and finish
    // existing responses. A stalled connection can never hold the queue open.
    pub async fn drain(&mut self) -> Result<()> {
        time::sleep(Duration::from_secs(1)).await;
        self.shutdown
            .take()
            .unwrap()
            .send(())
            .map_err(|_| Fault::Bind)?;
        match time::timeout(Duration::from_secs(4), &mut self.task).await {
            Err(_) => Err(Fault::DrainTimeout),
            Ok(Err(_)) => Err(Fault::Bind),
            Ok(Ok(())) if self.read_failed.load(Ordering::Relaxed) => Err(Fault::FileAccess),
            Ok(Ok(())) => Ok(()),
        }
    }
    pub fn connections(&self) -> u64 {
        self.connections.load(Ordering::Relaxed)
    }
    pub fn requests(&self) -> u64 {
        self.requests.total.load(Ordering::Relaxed)
    }
    pub fn requests_with_query(&self) -> u64 {
        self.requests.with_query.load(Ordering::Relaxed)
    }
    pub fn not_found(&self) -> u64 {
        self.requests.not_found.load(Ordering::Relaxed)
    }
    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }
    pub fn failure(&self) -> Option<Fault> {
        if self.read_failed.load(Ordering::Relaxed) {
            Some(Fault::FileAccess)
        } else {
            self.task.is_finished().then_some(Fault::Bind)
        }
    }
    #[cfg(test)]
    pub async fn start(local: Ipv4Addr, peer: Ipv4Addr, package: Package) -> Result<Self> {
        Self::listen(
            local,
            peer,
            package,
            Trace::default(),
            crate::Evidence::default(),
        )
        .await
    }
    pub async fn listen(
        local: Ipv4Addr,
        peer: Ipv4Addr,
        package: Package,
        trace: Trace,
        evidence: crate::Evidence,
    ) -> Result<Self> {
        let mut random = [0; 24];
        getrandom::fill(&mut random).map_err(|_| Fault::Internal)?;
        let token: String = random.iter().map(|v| format!("{v:02x}")).collect();
        let listener = TcpListener::bind((local, 0))
            .await
            .map_err(|_| Fault::Bind)?;
        Self::serve_bound(listener, peer, package, trace, evidence, token)
    }

    pub(crate) fn serve_bound(
        listener: TcpListener,
        peer: Ipv4Addr,
        package: Package,
        trace: Trace,
        evidence: crate::Evidence,
        token: String,
    ) -> Result<Self> {
        let address = listener.local_addr().map_err(|_| Fault::Bind)?;
        let path: Arc<str> = format!("/{token}.pkg").into();
        let url = format!("http://{address}{path}");
        let bytes = Arc::new(AtomicU64::new(0));
        let counter = bytes.clone();
        evidence.bind(bytes.clone());
        let read_failed = Arc::new(AtomicBool::new(false));
        let failed = read_failed.clone();
        let connections = Arc::new(AtomicU64::new(0));
        let accepted_count = connections.clone();
        let requests = Arc::new(RequestCounts::default());
        let request_count = requests.clone();
        trace.emit(|| "package listening".into());
        let (shutdown, mut closing) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move {
            let mut clients = JoinSet::new();
            loop {
                let accepted = tokio::select! {
                    biased;
                    _ = &mut closing => {
                        drop(listener);
                        while let Some(result)=clients.join_next().await {
                            if result.is_err(){evidence.lost()}
                        }
                        return
                    },
                    result = clients.join_next(), if !clients.is_empty() => {
                        if matches!(result,Some(Err(_))) { evidence.lost() }
                        continue
                    },
                    accepted = listener.accept() => accepted,
                };
                let (socket, addr) = match accepted {
                    Ok(client) => client,
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::ConnectionAborted | io::ErrorKind::ConnectionReset
                        ) =>
                    {
                        continue;
                    }
                    Err(_) => return,
                };
                if addr.ip() != peer {
                    continue;
                }
                let connection = accepted_count.fetch_add(1, Ordering::Relaxed) + 1;
                if clients.len() >= CONNECTIONS {
                    evidence.lost();
                    trace.emit(|| format!("package connection={connection} at_limit"));
                    continue;
                }
                trace.emit(|| format!("package connection={connection} accepted"));
                let activity = Arc::new(AtomicU64::new(0));
                let log = ConnectionLog {
                    trace: trace.clone(),
                    connection,
                    bytes: activity.clone(),
                };
                let observation = evidence
                    .enabled()
                    .then(|| crate::evidence::Connection::new(evidence.clone(), activity.clone()));
                let state = Share {
                    observation: observation
                        .as_ref()
                        .map(|c| (c.evidence.clone(), c.span.clone())),
                    trace: trace.clone(),
                    connection,
                    requests: request_count.clone(),
                    package: package.clone(),
                    path: path.clone(),
                    bytes: counter.clone(),
                    activity: activity.clone(),
                    read_failed: failed.clone(),
                };
                let app = Router::new().fallback(serve).with_state(state);
                clients.spawn(async move {
                    let mut observation = observation;
                    let _log = log;
                    let mut builder = http1::Builder::new();
                    builder
                        .keep_alive(false)
                        .max_buf_size(16384)
                        .max_headers(48)
                        .timer(TokioTimer::new())
                        .header_read_timeout(Duration::from_secs(8));
                    let conn = builder
                        .serve_connection(TokioIo::new(socket), TowerToHyperService::new(app));
                    tokio::pin!(conn);
                    let mut last = 0;
                    loop {
                        tokio::select! {
                            result = &mut conn => {
                                if let Some(c)=&mut observation {c.success=result.is_ok()}
                                break
                            },
                            _ = time::sleep(Duration::from_secs(20)) => {
                                let now = activity.load(Ordering::Relaxed);
                                if now == last { break; }
                                last = now;
                            }
                        }
                    }
                });
            }
        });
        Ok(Self {
            shutdown: Some(shutdown),
            connections,
            requests,
            url,
            bytes,
            task,
            read_failed,
        })
    }
}

// Inclusive single byte interval. Multi-part and repeated Range fields are refused.
fn interval(s: &str, len: u64) -> Option<(u64, u64)> {
    let (unit, pair) = s.split_once('=')?;
    if !unit.eq_ignore_ascii_case("bytes") {
        return None;
    }
    let (a, b) = pair.trim().split_once('-')?;
    let decimal = |v: &str| {
        v.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| v.parse::<u64>().ok())
            .flatten()
    };
    if a.is_empty() {
        let suffix = decimal(b)?;
        return (suffix > 0).then_some((len.saturating_sub(suffix), len - 1));
    }
    let start = decimal(a)?;
    let end = if b.is_empty() {
        len - 1
    } else {
        decimal(b)?.min(len - 1)
    };
    (start <= end).then_some((start, end))
}

fn safe_range(req: &Request) -> String {
    let mut fields = req.headers().get_all(header::RANGE).iter();
    let Some(field) = fields.next() else {
        return "none".into();
    };
    if fields.next().is_some() {
        return "multiple".into();
    }
    if let Ok(s) = field.to_str()
        && s.len() <= 48
        && let Some((unit, pair)) = s.split_once('=')
        && unit.eq_ignore_ascii_case("bytes")
        && let Some((a, b)) = pair.trim().split_once('-')
        && a.bytes().chain(b.bytes()).all(|n| n.is_ascii_digit())
    {
        return format!("bytes={a}-{b}");
    }
    "invalid".into()
}

async fn serve(State(share): State<Share>, req: Request) -> Response {
    share.requests.total.fetch_add(1, Ordering::Relaxed);
    if req.uri().query().is_some() {
        share.requests.with_query.fetch_add(1, Ordering::Relaxed);
    }
    let response = package_response(&share, &req);
    if let Some((e, span)) = &share.observation {
        e.response(
            response.status().as_u16(),
            *req.method() == Method::HEAD,
            span.get().map(|d| d.span),
        );
    }
    if response.status() == StatusCode::NOT_FOUND {
        share.requests.not_found.fetch_add(1, Ordering::Relaxed);
    }
    share.trace.emit(|| {
        let method = match *req.method() {
            Method::HEAD => "HEAD",
            Method::GET => "GET",
            Method::POST => "POST",
            Method::PUT => "PUT",
            Method::DELETE => "DELETE",
            Method::OPTIONS => "OPTIONS",
            Method::PATCH => "PATCH",
            Method::TRACE => "TRACE",
            Method::CONNECT => "CONNECT",
            _ => "OTHER",
        };
        format!(
            "package connection={} method={method} range={} path_match={} query_present={} http={}",
            share.connection,
            safe_range(&req),
            req.uri().path() == share.path.as_ref(),
            req.uri().query().is_some(),
            response.status().as_u16()
        )
    });
    response
}

fn package_response(share: &Share, req: &Request) -> Response {
    // The console can append a query after submission. Only the exact, raw
    // origin-form path authorizes this handle. Never decode or route by query.
    if req.uri().scheme().is_some()
        || req.uri().authority().is_some()
        || req.uri().path() != share.path.as_ref()
    {
        return StatusCode::NOT_FOUND.into_response();
    }
    let head = req.method() == Method::HEAD;
    if !head && req.method() != Method::GET {
        return (
            StatusCode::METHOD_NOT_ALLOWED,
            [(header::ALLOW, "GET, HEAD")],
        )
            .into_response();
    }
    let size = share.package.meta.size;
    let mut response = Response::builder()
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "no-store")
        .header(header::CONTENT_TYPE, "application/octet-stream");
    let mut ranges = req.headers().get_all(header::RANGE).iter();
    let (start, end) = if !head
        && !req.headers().contains_key(header::IF_RANGE)
        && let Some(range) = ranges.next()
    {
        let Some((start, end)) = range
            .to_str()
            .ok()
            .and_then(|r| interval(r, size))
            .filter(|_| ranges.next().is_none())
        else {
            return response
                .status(416)
                .header(header::CONTENT_RANGE, format!("bytes */{size}"))
                .header(header::CONTENT_LENGTH, 0)
                .body(Body::empty())
                .unwrap();
        };
        response = response
            .status(206)
            .header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}"));
        (start, end)
    } else {
        (0, size - 1)
    };
    response = response.header(header::CONTENT_LENGTH, end - start + 1);
    if head {
        return response.body(Body::empty()).unwrap();
    }
    if let Some((e, span)) = &share.observation
        && end
            .checked_add(1)
            .is_none_or(|limit| span.set(e.dispatch((start, limit))).is_err())
    {
        e.lost();
    }
    let chunks = stream::try_unfold((share.clone(), start), move |(s, at)| async move {
        if at > end {
            return Ok::<_, io::Error>(None);
        }
        let file = s.package.clone();
        let permit = READ_SLOTS.acquire().await.unwrap();
        let data = tokio::task::spawn_blocking(move || {
            let _guard = permit;
            file.read(at, (end - at + 1).min(BLOCK) as usize)
        })
        .await?
        .inspect_err(|_| s.read_failed.store(true, Ordering::Relaxed))?;
        let n = data.len() as u64;
        s.bytes.fetch_add(n, Ordering::Relaxed);
        s.activity.fetch_add(n, Ordering::Relaxed);
        Ok(Some((data, (s, at + n))))
    });
    response.body(Body::from_stream(chunks)).unwrap()
}
