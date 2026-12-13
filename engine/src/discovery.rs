//! Explicit LAN discovery. No network, target list or port is accepted from the UI.
use crate::{Adapter, Detection, Fault, Profile, Receiver, Result, Support, interfaces};
use futures_util::{StreamExt, stream};
use serde::Serialize;
use std::{
    net::{Ipv4Addr, SocketAddrV4},
    time::Duration,
};
use tokio::{
    sync::oneshot,
    time::{Instant, timeout_at},
};

mod ddp;
#[cfg(test)]
mod tests;

const PARALLEL: usize = 16;
const CLASSIC_PORT: u16 = 12800;
const CONNECT: Duration = Duration::from_millis(550);
const ENDPOINT: Duration = Duration::from_millis(1250);

#[derive(Debug, Serialize)]
pub struct Candidate {
    pub ip: Ipv4Addr,
    pub port: u16,
    pub detection: Detection,
}

#[derive(Default, Debug)]
pub struct Stats {
    sent: usize,
    received: usize,
    valid: usize,
    unique: usize,
    disputed: usize,
    target_failed: usize,
    fallback: bool,
    native_ms: u128,
    verify_ms: u128,
    tcp_ms: u128,
    excluded: usize,
    endpoints: usize,
    tcp_ok: usize,
    tcp_failed: usize,
    lookup_ok: usize,
    lookup_failed: usize,
    skipped: usize,
    unavailable: usize,
    conflict: usize,
    connect_timeout: usize,
    lookup_timeout: usize,
    status_timeout: usize,
    accepted: usize,
    rawblue: usize,
}

impl Stats {
    /// One aggregate line per explicit search. No address, response or caller text.
    pub fn summary(&self, outcome: Option<Fault>) -> String {
        let result = match outcome {
            None => "complete",
            Some(Fault::Cancelled) => "cancelled",
            Some(Fault::Interface) => "interface_excluded",
            Some(Fault::SubnetTooLarge) => "subnet_excluded",
            Some(_) => "failed",
        };
        format!(
            "discovery result={result} excluded_addresses={} endpoints={} tcp_ok={} tcp_failed={} lookup_ok={} lookup_failed={} status_skipped={} status_unavailable={} status_conflict={} connect_timeout={} lookup_timeout={} status_timeout={} accepted={} rawblue={} classic_compatible={} ddp_sent={} received={} valid={} invalid={} disputed={} consoles={} target_failed={} fallback={} ddp_ms={} verify_ms={} tcp_ms={}",
            self.excluded,
            self.endpoints,
            self.tcp_ok,
            self.tcp_failed,
            self.lookup_ok,
            self.lookup_failed,
            self.skipped,
            self.unavailable,
            self.conflict,
            self.connect_timeout,
            self.lookup_timeout,
            self.status_timeout,
            self.accepted,
            self.rawblue,
            self.accepted - self.rawblue,
            self.sent,
            self.received,
            self.valid,
            self.received - self.valid,
            self.disputed,
            self.unique,
            self.target_failed,
            self.fallback,
            self.native_ms,
            self.verify_ms,
            self.tcp_ms
        )
    }
}

fn targets(local: Ipv4Addr, adapters: &[Adapter], stats: &mut Stats) -> Result<Vec<SocketAddrV4>> {
    let nic = adapters
        .iter()
        .find(|a| a.ip == local && local.is_private())
        .ok_or(Fault::Interface)?;
    let mask = u32::from(nic.mask);
    if mask.leading_ones() != mask.count_ones() || mask == 0 {
        return Err(Fault::Interface);
    }
    let host_mask = !mask;
    if host_mask > 255 {
        return Err(Fault::SubnetTooLarge);
    }
    let base = u32::from(local) & mask;
    let mut out = Vec::new();
    stats.excluded = if host_mask == 0 { 1 } else { 2 }; // network and broadcast
    for host in 1..host_mask {
        let ip = Ipv4Addr::from(base | host);
        if nic.allows(ip) && !adapters.iter().any(|a| a.ip == ip) {
            for port in [CLASSIC_PORT, 12801] {
                out.push(SocketAddrV4::new(ip, port))
            }
        } else {
            stats.excluded += 1;
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub enum Stage {
    Native,
    Verify,
    Network,
}

#[derive(Debug, Serialize)]
pub struct Hit {
    pub ip: Ipv4Addr,
    pub console: Option<ddp::Console>,
    pub receivers: Vec<Candidate>,
}

struct Plan {
    local: Ipv4Addr,
    broadcast: Option<SocketAddrV4>,
    endpoints: Vec<SocketAddrV4>,
}

impl Plan {
    fn new(
        local: Ipv4Addr,
        adapters: &[Adapter],
        network_only: bool,
        stats: &mut Stats,
    ) -> Result<Self> {
        let endpoints = targets(local, adapters, stats)?;
        let mask = adapters
            .iter()
            .find(|a| a.ip == local)
            .ok_or(Fault::Interface)?
            .mask;
        let broadcast = (!network_only && !endpoints.is_empty())
            .then(|| SocketAddrV4::new((u32::from(local) | !u32::from(mask)).into(), 987));
        Ok(Self {
            local,
            broadcast,
            endpoints,
        })
    }

    async fn run(
        self,
        mut cancel: oneshot::Receiver<()>,
        mut progress: impl FnMut(Stage, usize, usize),
        stats: &mut Stats,
    ) -> Result<Vec<Hit>> {
        let Self {
            local,
            broadcast,
            endpoints,
        } = self;
        if let Some(addr) = broadcast {
            progress(Stage::Native, 0, 0);
            let start = Instant::now();
            let mut replies = ddp::Replies::default();
            // UDP may be blocked. Retain replies on timeout and fall back on silence.
            let cancelled = tokio::select! {
                biased;
                _=&mut cancel=>true,
                _=tokio::time::timeout(ddp::WINDOW,ddp::collect(local,addr,&endpoints,stats,&mut replies))=>false
            };
            stats.native_ms = start.elapsed().as_millis();
            if cancelled {
                return Err(Fault::Cancelled);
            }
            let consoles = replies.consoles();
            if !consoles.is_empty() {
                let start = Instant::now();
                let result = tokio::select! {
                    biased;
                    _=&mut cancel=>Err(Fault::Cancelled),
                    hits=verify(local,consoles,&endpoints,&mut progress,stats)=>hits
                };
                stats.verify_ms = start.elapsed().as_millis();
                return result;
            }
        }
        stats.fallback = true;
        let start = Instant::now();
        let result = search(
            local,
            endpoints,
            cancel,
            |n, t| progress(Stage::Network, n, t),
            stats,
        )
        .await;
        stats.tcp_ms = start.elapsed().as_millis();
        Ok(result?
            .into_iter()
            .map(|r| Hit {
                ip: r.ip,
                console: None,
                receivers: vec![r],
            })
            .collect())
    }
}

pub async fn discover(
    local: Ipv4Addr,
    network_only: bool,
    cancel: oneshot::Receiver<()>,
    progress: impl FnMut(Stage, usize, usize),
    stats: &mut Stats,
) -> Result<Vec<Hit>> {
    *stats = Stats::default();
    Plan::new(local, &interfaces()?, network_only, stats)?
        .run(cancel, progress, stats)
        .await
}

const TARGET: Duration = Duration::from_secs(3);

async fn verify(
    local: Ipv4Addr,
    consoles: Vec<ddp::Console>,
    endpoints: &[SocketAddrV4],
    mut progress: impl FnMut(Stage, usize, usize),
    stats: &mut Stats,
) -> Result<Vec<Hit>> {
    let total = consoles.len();
    progress(Stage::Verify, 0, total);
    let mut pending = stream::iter(consoles)
        .map(|console| async move {
            let mut peers: Vec<_> = endpoints
                .iter()
                .copied()
                .filter(|p| *p.ip() == console.ip)
                .collect();
            // Plan keeps each pair in Classic-first order.
            if console.raw_hint() {
                peers.reverse()
            }
            let mut attempts = Vec::new();
            for peer in peers {
                let receiver = Receiver::with_timeouts(
                    local,
                    peer,
                    Profile::Classic,
                    Duration::from_millis(1200),
                    TARGET,
                )?;
                let result = probe_with_budget(
                    &receiver,
                    console.raw_hint() || try_status(peer.port()),
                    TARGET,
                )
                .await;
                let stop = console.known() && matches!(result, Probe::Accepted(..));
                attempts.push((peer.port(), result));
                if stop {
                    break;
                }
            }
            Ok::<_, Fault>((console, attempts))
        })
        .buffer_unordered(PARALLEL);
    let mut hits = Vec::new();
    while let Some(item) = pending.next().await {
        let (console, attempts) = item?;
        let ip = console.ip;
        let mut receivers = Vec::new();
        for (port, outcome) in attempts {
            stats.endpoints += 1;
            if let Some(detection) = stats.record(outcome) {
                receivers.push(Candidate {
                    ip,
                    port,
                    detection,
                });
            } else {
                stats.target_failed += 1
            }
        }
        hits.push(Hit {
            ip,
            console: Some(console),
            receivers,
        });
        progress(Stage::Verify, hits.len(), total);
    }
    hits.sort_by_key(|h| h.ip);
    Ok(hits)
}

enum Probe {
    Failed { connected: bool, timeout: bool },
    Conflict,
    Accepted(Detection, Identification),
}
enum Identification {
    Skipped,
    Unavailable,
    TimedOut,
    Confirmed,
}

// Port chooses whether to try optional identification. It never authorizes
// the endpoint or confirms a version. A single POST suffices for Classic.
fn try_status(port: u16) -> bool {
    port != CLASSIC_PORT
}

async fn probe(receiver: &Receiver, try_status: bool) -> Probe {
    probe_with_budget(receiver, try_status, ENDPOINT).await
}

async fn probe_with_budget(receiver: &Receiver, try_status: bool, budget: Duration) -> Probe {
    let deadline = Instant::now() + budget;
    let (connected, result) = receiver.check_lookup().await;
    if let Err(fault) = result {
        return Probe::Failed {
            connected,
            timeout: fault == Fault::Timeout,
        };
    }
    let legacy = |id| Probe::Accepted(Receiver::legacy(Support::Unverified), id);
    if !try_status {
        return legacy(Identification::Skipped);
    }
    if Instant::now() >= deadline {
        return legacy(Identification::TimedOut);
    }
    match timeout_at(deadline, receiver.identify()).await {
        Err(_) | Ok(Err(Fault::Timeout)) => legacy(Identification::TimedOut),
        Ok(Err(Fault::Network)) | Ok(Ok(None)) => legacy(Identification::Unavailable),
        Ok(Err(_)) => Probe::Conflict,
        Ok(Ok(Some(d))) => {
            let id = if d.profile == Profile::Rawblue {
                Identification::Confirmed
            } else {
                Identification::Unavailable
            };
            Probe::Accepted(d, id)
        }
    }
}

impl Stats {
    fn record(&mut self, result: Probe) -> Option<Detection> {
        if let Probe::Failed { connected, timeout } = result {
            if connected {
                self.tcp_ok += 1;
                self.lookup_failed += 1;
                self.lookup_timeout += usize::from(timeout);
            } else {
                self.tcp_failed += 1;
                self.connect_timeout += usize::from(timeout);
            }
            return None;
        }
        self.tcp_ok += 1;
        self.lookup_ok += 1;
        let Probe::Accepted(detection, identification) = result else {
            self.conflict += 1;
            return None;
        };
        match identification {
            Identification::Skipped => self.skipped += 1,
            Identification::Unavailable => self.unavailable += 1,
            Identification::TimedOut => {
                self.unavailable += 1;
                self.status_timeout += 1;
            }
            Identification::Confirmed => self.rawblue += 1,
        }
        self.accepted += 1;
        Some(detection)
    }
}

async fn search(
    local: Ipv4Addr,
    endpoints: Vec<SocketAddrV4>,
    mut cancel: oneshot::Receiver<()>,
    mut progress: impl FnMut(usize, usize),
    stats: &mut Stats,
) -> Result<Vec<Candidate>> {
    let total = endpoints.len();
    stats.endpoints = total;
    progress(0, total);
    let mut pending = stream::iter(endpoints)
        .map(|remote| async move {
            // The same TCP handshake gates the HTTP request. Closed ports receive no
            // HTTP data, and open ports don't need a separate pre-connect socket.
            let receiver =
                Receiver::with_timeouts(local, remote, Profile::Classic, CONNECT, ENDPOINT)?;
            let outcome = probe(&receiver, try_status(remote.port())).await;
            Ok::<_, Fault>((remote, outcome))
        })
        .buffer_unordered(PARALLEL);
    // All futures are owned here. Dropping the stream discards pending work.
    let mut found = Vec::new();
    for done in 1..=total {
        tokio::select! {
            biased;
            _ = &mut cancel => return Err(Fault::Cancelled),
            item = pending.next() => {
                let (remote,outcome)=item.ok_or(Fault::Internal)??;
                if let Some(detection)=stats.record(outcome) {
                    found.push(Candidate{ip:*remote.ip(),port:remote.port(),detection});
                }
                progress(done, total);
            }
        }
    }
    found.sort_by_key(|c| (c.ip, c.port));
    Ok(found)
}
