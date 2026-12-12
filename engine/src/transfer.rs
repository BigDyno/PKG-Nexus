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
    Tracking,
    Reconnecting,
    ReportedComplete,
    Stopping,
    Stopped,
    Failed,
}

#[derive(Debug, Copy, Clone, Serialize)]
pub struct Report {
    pub stage: Stage,
    pub served: u64,
    pub rate: u64,
    pub progress: Option<Progress>,
    pub fault: Option<Fault>,
}

impl Default for Report {
    fn default() -> Self {
        Self {
            stage: Stage::Checking,
            served: 0,
            rate: 0,
            progress: None,
            fault: None,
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
        Some(Fault::Cancelled | Fault::CancelUnconfirmed) => Stage::Stopped,
        _ => Stage::Failed,
    };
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
    let server = Server::start(receiver.local, *receiver.remote.ip(), package).await?;
    let mut task_id = None;
    let start = Instant::now();
    let mut measured = start;
    let mut active = start;
    let mut sample = time::interval(Duration::from_millis(500));
    sample.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut failures = 0;
    report.stage = Stage::Submitting;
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
                        receiver.progress(id).await.map(Reply::Progress)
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
                        report.rate = ((bytes - report.served) as f64 / elapsed) as u64;
                        report.served = bytes;
                        measured = Instant::now();
                        publish(*report);
                    }
                }
            }
        };
        match reply {
            Ok(Reply::Accepted(id)) => {
                task_id = Some(id);
                report.stage = Stage::Waiting;
            }
            Ok(Reply::Progress(progress)) => {
                if report
                    .progress
                    .is_none_or(|prev| progress.percent > prev.percent)
                {
                    active = Instant::now();
                }
                report.progress = Some(progress);
                if progress.percent == 100.0 {
                    break Ok(());
                }
                report.stage = Stage::Tracking;
                report.fault = None;
                failures = 0;
            }
            Err(e) if task_id.is_none() || e == Fault::ConsoleError => break Err(e),
            Err(e) => {
                failures += 1;
                report.stage = Stage::Reconnecting;
                report.fault = Some(if matches!(e, Fault::Rejected | Fault::Protocol) {
                    Fault::ProgressUnavailable
                } else {
                    e
                });
            }
        }
        publish(*report);
    };
    report.served = server.bytes();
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
    receiver
        .stop(id)
        .await
        .map_err(|_| Fault::CancelUnconfirmed)?;
    Err(Fault::Cancelled)
}

enum Reply {
    Accepted(u64),
    Progress(Progress),
}
