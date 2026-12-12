use crate::{Fault, Package, Result};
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

#[derive(Clone)]
struct Share {
    package: Package,
    path: Arc<str>,
    bytes: Arc<AtomicU64>,
    activity: Arc<AtomicU64>,
    read_failed: Arc<AtomicBool>,
}

pub(crate) struct Server {
    pub url: String,
    bytes: Arc<AtomicU64>,
    task: JoinHandle<()>,
    read_failed: Arc<AtomicBool>,
}
impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}
impl Server {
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
    pub async fn start(local: Ipv4Addr, peer: Ipv4Addr, package: Package) -> Result<Self> {
        let mut random = [0; 24];
        getrandom::fill(&mut random).map_err(|_| Fault::Internal)?;
        let token: String = random.iter().map(|v| format!("{v:02x}")).collect();
        let listener = TcpListener::bind((local, 0))
            .await
            .map_err(|_| Fault::Bind)?;
        let address = listener.local_addr().map_err(|_| Fault::Bind)?;
        let path: Arc<str> = format!("/{token}.pkg").into();
        let url = format!("http://{address}{path}");
        let bytes = Arc::new(AtomicU64::new(0));
        let counter = bytes.clone();
        let read_failed = Arc::new(AtomicBool::new(false));
        let failed = read_failed.clone();
        let task = tokio::spawn(async move {
            let mut clients = JoinSet::new();
            loop {
                let accepted = tokio::select! {
                    _ = clients.join_next(), if !clients.is_empty() => continue,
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
                if addr.ip() != peer || clients.len() >= CONNECTIONS {
                    continue;
                }
                let activity = Arc::new(AtomicU64::new(0));
                let state = Share {
                    package: package.clone(),
                    path: path.clone(),
                    bytes: counter.clone(),
                    activity: activity.clone(),
                    read_failed: failed.clone(),
                };
                let app = Router::new().fallback(serve).with_state(state);
                clients.spawn(async move {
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
                            _ = &mut conn => break,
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

async fn serve(State(share): State<Share>, req: Request) -> Response {
    if req.uri().scheme().is_some()
        || req.uri().path_and_query().map(|p| p.as_str()) != Some(&share.path)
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
    let chunks = stream::try_unfold((share, start), move |(s, at)| async move {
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
