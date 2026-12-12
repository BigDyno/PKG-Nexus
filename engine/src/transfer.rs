use crate::{Fault, Package, Receiver, Result, rpi::Progress, server::Server};
use serde::Serialize;
use std::time::Duration;
use tokio::{
    sync::oneshot,
    time::{self, Instant},
};

#[derive(Debug, Copy, Clone, Serialize, PartialEq, Eq)]
pub enum Stage {
    Checking,
    Submitting,
    Waiting,
    Initializing,
    Tracking,
    Reconnecting,
    Draining,
    ReportedComplete,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Debug, Copy, Clone, Serialize)]
pub struct Report {
    pub stage: Stage,
    pub served: u64,
    pub advance: bool,
    pub elapsed_ms: u64,
    pub rate: u64,
    pub progress: Option<Progress>,
    pub fault: Option<Fault>,
    pub task_id: Option<u64>,
    /// None before bind, Some(0) if no connection from the configured peer.
    pub connections: Option<u64>,
    pub requests: u64,
    pub requests_with_query: u64,
    pub not_found: u64,
}

impl Report {
    fn sample_requests(&mut self, server: &Server) {
        self.connections = Some(server.connections());
        self.requests = server.requests();
        self.requests_with_query = server.requests_with_query();
        self.not_found = server.not_found();
    }
}

impl Default for Report {
    fn default() -> Self {
        Self {
            stage: Stage::Checking,
            served: 0,
            advance: false,
            elapsed_ms: 0,
            rate: 0,
            progress: None,
            fault: None,
            task_id: None,
            connections: None,
            requests: 0,
            requests_with_query: 0,
            not_found: 0,
        }
    }
}

/// Run one installation. Dropping this future also revokes the package server.
/// Never repeat a POST to install after an ambiguous transport failure.
pub async fn run(
    receiver: Receiver,
    package: Package,
    mut cancel: oneshot::Receiver<()>,
    mut publish: impl FnMut(Report),
) {
    let mut report = Report::default();
    publish(report);
    let result = drive(&receiver, package, &mut cancel, &mut report, &mut publish).await;
    report.rate = 0;
    report.fault = result.err();
    report.stage = match report.fault {
        None => Stage::ReportedComplete,
        Some(Fault::Cancelled | Fault::CancelUnconfirmed | Fault::CancelRejected(_)) => {
            Stage::Stopped
        }
        _ => Stage::Failed,
    };
    receiver.trace.emit(|| {
        let id=report.task_id.map_or_else(||"none".into(),|n|n.to_string());
        let connections=report.connections.map_or_else(||"unbound".into(),|n|n.to_string());
        format!(
            "session outcome={:?} fault={:?} task_id={id} connections={connections} requests={} with_query={} http_404={} bytes_served={}",
            report.stage,report.fault,report.requests,report.requests_with_query,report.not_found,report.served
        )
    });
    publish(report);
}

async fn drive(
    receiver: &Receiver,
    package: Package,
    cancel: &mut oneshot::Receiver<()>,
    report: &mut Report,
    publish: &mut impl FnMut(Report),
) -> Result<()> {
    tokio::select! {
        _ = &mut *cancel => return Err(Fault::Cancelled),
        result = receiver.probe() => { result?; }
    }
    let expected = package.metadata().size;
    let mut server = Server::listen(
        receiver.local,
        *receiver.remote.ip(),
        package,
        receiver.trace.clone(),
    )
    .await?;
    report.connections = Some(0);
    let mut task_id = None;
    let start = Instant::now();
    let mut measured = start;
    let mut history = std::collections::VecDeque::from([(start, 0u64)]);
    let mut active = start;
    let mut sample = time::interval(Duration::from_millis(500));
    sample.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut failures = 0;
    report.stage = Stage::Submitting;
    receiver.trace.emit(|| "install submitting".into());
    publish(*report);

    // Retain the pending request across samples. A slow install must never be replayed.
    let result = 'session: loop {
        let reply = {
            let waiting = report.stage == Stage::Waiting;
            let request = async {
                match task_id {
                    None => receiver.submit(&server.url).await.map(Reply::Accepted),
                    Some(id) => {
                        if !waiting {
                            time::sleep(Duration::from_secs(1 << failures.min(4))).await;
                        }
                        receiver.progress(id, waiting).await.map(Reply::Progress)
                    }
                }
            };
            tokio::pin!(request);
            loop {
                tokio::select! {
                    biased;
                    _ = &mut *cancel => break 'session Err(Fault::Cancelled),
                    response = &mut request => break response,
                    _ = sample.tick() => {
                        if let Some(fault) = server.failure() {
                            break 'session Err(fault);
                        }
                        if active.elapsed() >= Duration::from_secs(900)
                            || start.elapsed() >= Duration::from_secs(86400) {
                            break 'session Err(Fault::Expired);
                        }
                        let elapsed = measured.elapsed().as_secs_f64();
                        if elapsed < 0.4 { continue; }
                        let bytes = server.bytes();
                        if bytes > report.served { active = Instant::now(); }
                        let now = Instant::now();
                        while history.len() > 1 && now.duration_since(history[1].0) >= Duration::from_secs(5) {
                            history.pop_front();
                        }
                        let (since, previous) = history[0];
                        report.rate = ((bytes - previous) as f64 / now.duration_since(since).as_secs_f64()) as u64;
                        history.push_back((now, bytes));
                        report.elapsed_ms=start.elapsed().as_millis() as u64;
                        report.served = bytes;
                        report.sample_requests(&server);
                        measured = Instant::now();
                        publish(*report);
                    }
                }
            }
        };
        match reply {
            Ok(Reply::Accepted(id)) => {
                task_id = Some(id);
                report.task_id = Some(id);
                receiver
                    .trace
                    .emit(|| format!("install accepted task_id={id}"));
                report.stage = Stage::Waiting;
            }
            Ok(Reply::Progress(None)) => {
                // Keep the original first retry delay and inactivity deadline.
                failures += 1;
                report.stage = Stage::Initializing;
            }
            Ok(Reply::Progress(Some(progress))) => {
                if report
                    .progress
                    .is_none_or(|prev| progress.percent > prev.percent)
                {
                    active = Instant::now();
                }
                report.elapsed_ms = (start.elapsed().as_millis() as u64).max(1);
                report.progress = Some(progress);
                if progress.percent == 100.0 {
                    report.stage = Stage::Draining;
                    report.rate = 0;
                    report.fault = None;
                    publish(*report);
                    if receiver.automatic {
                        // Keep serving late ranges while checking for a delayed task error.
                        let verify = async {
                            time::sleep(Duration::from_secs(4)).await;
                            receiver
                                .progress(task_id.unwrap(), false)
                                .await?
                                .ok_or(Fault::Protocol)
                        };
                        let second = tokio::select! {
                            biased;
                            _ = &mut *cancel => break Err(Fault::Cancelled),
                            reply = verify => reply,
                        };
                        let exact = |p: &crate::rpi::Progress| {
                            p.received == Some(expected) && p.total == Some(expected)
                        };
                        match second {
                            Ok(next) if next.percent < 100.0 => {
                                report.progress = Some(next);
                                report.stage = Stage::Tracking;
                                publish(*report);
                                continue;
                            }
                            Ok(next) => report.advance = exact(&progress) && exact(&next),
                            Err(e @ Fault::ConsoleError(_)) => break Err(e),
                            Err(_) => break Err(Fault::ProgressUnavailable),
                        }
                    }
                    break tokio::select! {
                        biased;
                        _ = &mut *cancel => Err(Fault::Cancelled),
                        outcome = server.drain() => outcome
                    };
                }
                report.stage = Stage::Tracking;
                report.fault = None;
                failures = 0;
            }
            Err(e) if task_id.is_none() => {
                receiver.trace.emit(|| format!("install result={e:?}"));
                break Err(e);
            }
            Err(e @ Fault::ConsoleError(_)) => break Err(e),
            Err(e) => {
                failures += 1;
                report.stage = Stage::Reconnecting;
                report.fault = Some(if matches!(e, Fault::Rejected) {
                    Fault::ProgressUnavailable
                } else {
                    e
                });
            }
        }
        publish(*report);
    };
    report.served = server.bytes();
    report.sample_requests(&server);
    report.advance &= result.is_ok() && report.served >= expected && report.not_found == 0;
    drop(server);
    if result != Err(Fault::Cancelled) {
        return result;
    }
    let Some(id) = task_id else {
        return Err(Fault::CancelUnconfirmed);
    };
    report.stage = Stage::Stopping;
    report.rate = 0;
    report.fault = None;
    publish(*report);
    receiver.stop(id).await.map_err(|e| match e {
        Fault::RejectedCode(code) => Fault::CancelRejected(code),
        _ => Fault::CancelUnconfirmed,
    })?;
    Err(Fault::Cancelled)
}

enum Reply {
    Accepted(u64),
    Progress(Option<Progress>),
}
