use crate::{Fault, Package, Receiver, Result, rpi::Progress, server::Server};
use serde::{Deserialize, Serialize};
use std::time::Duration;
use tokio::{
    sync::{mpsc, oneshot},
    time::{self, Instant},
};

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum Control {
    Pause,
    Resume,
}

#[derive(Debug, Copy, Clone, Serialize, PartialEq, Eq)]
pub enum Stage {
    Checking,
    Submitting,
    Waiting,
    Initializing,
    Tracking,
    Pausing,
    Paused,
    Resuming,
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
    pub control_fault: Option<Fault>,
    pub pause_supported: Option<bool>,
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
            control_fault: None,
            pause_supported: None,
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
    cancel: oneshot::Receiver<()>,
    publish: impl FnMut(Report),
) {
    let (_tx, control) = mpsc::channel(1);
    run_controlled(receiver, package, cancel, control, publish).await;
}

/// Run one installation with native receiver pause/resume control messages.
pub async fn run_controlled(
    mut receiver: Receiver,
    package: Package,
    mut cancel: oneshot::Receiver<()>,
    mut control: mpsc::Receiver<Control>,
    mut publish: impl FnMut(Report),
) {
    let mut report = Report::default();
    publish(report);
    let result = drive(
        &mut receiver,
        package,
        &mut cancel,
        &mut control,
        &mut report,
        &mut publish,
    )
    .await;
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

fn pause_eligible(stage: Stage, task_id: Option<u64>, supported: Option<bool>) -> bool {
    task_id.is_some()
        && supported != Some(false)
        && matches!(
            stage,
            Stage::Waiting | Stage::Initializing | Stage::Tracking | Stage::Reconnecting
        )
}

fn active_elapsed_ms(
    start: Instant,
    paused_total: Duration,
    pause_started: Option<Instant>,
) -> u64 {
    let paused = paused_total + pause_started.map_or(Duration::ZERO, |t| t.elapsed());
    start.elapsed().saturating_sub(paused).as_millis() as u64
}

async fn drive(
    receiver: &mut Receiver,
    package: Package,
    cancel: &mut oneshot::Receiver<()>,
    control: &mut mpsc::Receiver<Control>,
    report: &mut Report,
    publish: &mut impl FnMut(Report),
) -> Result<()> {
    let detection = tokio::select! {
        _ = &mut *cancel => return Err(Fault::Cancelled),
        result = receiver.probe() => result?,
    };
    let expected = package.metadata().size;
    let rawblue = detection.profile == crate::Profile::Rawblue
        && detection.capabilities.status == crate::Support::Confirmed
        && detection.version.as_deref() == Some("3.58");
    let offset = package.patch_offset();
    let mut tracked = receiver.automatic
        && rawblue
        && receiver.evidence.track_patch(expected, offset.unwrap_or(0));
    if rawblue {
        receiver.evidence.native_transfer(expected, offset);
    }
    let mut server = Server::listen(
        receiver.local,
        *receiver.remote.ip(),
        package,
        receiver.trace.clone(),
        receiver.evidence.clone(),
    )
    .await?;
    report.connections = Some(0);
    let mut task_id = None;
    let start = Instant::now();
    let mut measured = start;
    let mut history = std::collections::VecDeque::from([(start, 0u64)]);
    let mut active = start;
    let mut paused_total = Duration::ZERO;
    let mut pause_started: Option<Instant> = None;
    let mut pause_unresolved = false;
    let mut pending_progress: Option<Progress> = None;
    let mut sample = time::interval(Duration::from_millis(500));
    sample.set_missed_tick_behavior(time::MissedTickBehavior::Skip);
    let mut failures = 0;
    report.stage = Stage::Submitting;
    receiver.trace.emit(|| "install submitting".into());
    publish(*report);

    // Retain the pending request across samples. A slow install must never be replayed.
    let result = 'session: loop {
        let reply = if let Some(progress) = pending_progress.take() {
            Ok(Reply::Progress(Some(progress)))
        } else {
            let waiting = report.stage == Stage::Waiting;
            let is_paused = report.stage == Stage::Paused;
            let backoff = failures;
            let request = async {
                match task_id {
                    None => receiver.submit(&server.url).await.map(Reply::Accepted),
                    Some(id) => {
                        if is_paused {
                            time::sleep(Duration::from_secs(5)).await;
                        } else if !waiting {
                            time::sleep(Duration::from_secs(1 << backoff.min(4))).await;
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
                    Some(cmd) = control.recv() => {
                        let Some(id) = task_id else { continue; };
                        match cmd {
                            Control::Pause if pause_eligible(report.stage, task_id, report.pause_supported) => {
                                let prior = report.stage;
                                report.stage = Stage::Pausing;
                                report.control_fault = None;
                                publish(*report);
                                receiver.evidence.pause_requested();
                                let pause_reply = tokio::select! {
                                    biased;
                                    _ = &mut *cancel => break 'session Err(Fault::Cancelled),
                                    res = receiver.pause(id) => res,
                                };
                                if pause_reply.is_err() {
                                    receiver.evidence.pause_failed();
                                }
                                match pause_reply {
                                    Ok(()) => {
                                        let check = tokio::select! {
                                            biased;
                                            _ = &mut *cancel => break 'session Err(Fault::Cancelled),
                                            res = receiver.progress(id, false) => res,
                                        };
                                        match check {
                                            Ok(Some(p)) if p.percent == 100.0 => {
                                                receiver.evidence.pause_failed();
                                                report.control_fault = None;
                                                pending_progress = Some(p);
                                                continue 'session;
                                            }
                                            Ok(Some(p)) => {
                                                receiver.evidence.paused(p);
                                                report.progress = Some(p);
                                                report.control_fault = None;
                                            }
                                            Ok(None) => {
                                                pause_unresolved = true;
                                                report.control_fault = None;
                                            }
                                            Err(e @ Fault::ConsoleError(_)) => break 'session Err(e),
                                            Err(e) => {
                                                report.control_fault = Some(e);
                                                pause_unresolved = true;
                                            }
                                        }
                                        let now = Instant::now();
                                        pause_started = Some(now);
                                        active = now;
                                        report.rate = 0;
                                        report.elapsed_ms = active_elapsed_ms(start, paused_total, pause_started).max(1);
                                        report.stage = Stage::Paused;
                                        receiver.trace.emit(|| format!("task paused task_id={id} unresolved={pause_unresolved}"));
                                        publish(*report);
                                        continue 'session;
                                    }
                                    Err(Fault::Unsupported) => {
                                        report.pause_supported = Some(false);
                                        report.control_fault = Some(Fault::Unsupported);
                                        report.stage = prior;
                                        receiver.trace.emit(|| format!("pause unsupported task_id={id}"));
                                        publish(*report);
                                    }
                                    Err(e @ (Fault::Rejected | Fault::RejectedCode(_))) => {
                                        report.control_fault = Some(e);
                                        report.stage = prior;
                                        receiver.trace.emit(|| format!("pause rejected task_id={id} fault={e:?}"));
                                        publish(*report);
                                    }
                                    Err(e) => {
                                        // Ambiguous outcome: never assume paused or running without reconciliation.
                                        pause_unresolved = true;
                                        report.control_fault = Some(e);
                                        receiver.trace.emit(|| format!("pause ambiguous task_id={id} fault={e:?}"));
                                        let check = tokio::select! {
                                            biased;
                                            _ = &mut *cancel => break 'session Err(Fault::Cancelled),
                                            res = receiver.progress(id, false) => res,
                                        };
                                        match check {
                                            Ok(Some(p)) if p.percent == 100.0 => {
                                                pending_progress = Some(p);
                                                continue 'session;
                                            }
                                            Ok(Some(p)) => {
                                                report.progress = Some(p);
                                                report.stage = prior;
                                            }
                                            Ok(None) => report.stage = prior,
                                            Err(err @ Fault::ConsoleError(_)) => break 'session Err(err),
                                            Err(_) => report.stage = Stage::Reconnecting,
                                        }
                                        publish(*report);
                                        continue 'session;
                                    }
                                }
                            }
                            Control::Resume if report.stage == Stage::Paused => {
                                let baseline = report.progress.and_then(|p| p.received);
                                report.stage = Stage::Resuming;
                                report.control_fault = None;
                                publish(*report);
                                receiver.evidence.resume_requested();
                                let resume_reply = tokio::select! {
                                    biased;
                                    _ = &mut *cancel => break 'session Err(Fault::Cancelled),
                                    res = receiver.resume(id) => res,
                                };
                                receiver.evidence.resume_result(resume_reply.is_ok());
                                match resume_reply {
                                    Ok(()) => {
                                        let check = tokio::select! {
                                            biased;
                                            _ = &mut *cancel => break 'session Err(Fault::Cancelled),
                                            res = receiver.progress(id, false) => res,
                                        };
                                        if let Some(t) = pause_started.take() {
                                            paused_total += t.elapsed();
                                        }
                                        let now = Instant::now();
                                        active = now;
                                        measured = now;
                                        history.clear();
                                        history.push_back((now, server.bytes()));
                                        report.rate = 0;
                                        failures = 0;
                                        match check {
                                            Ok(Some(p)) if p.percent == 100.0 => {
                                                report.control_fault = None;
                                                pending_progress = Some(p);
                                                continue 'session;
                                            }
                                            Ok(Some(p)) => {
                                                report.control_fault = None;
                                                report.progress = Some(p);
                                                report.stage = Stage::Tracking;
                                            }
                                            Ok(None) => {
                                                pause_unresolved = true;
                                                report.control_fault = None;
                                                report.stage = Stage::Initializing;
                                            }
                                            Err(e @ Fault::ConsoleError(_)) => break 'session Err(e),
                                            Err(e) => {
                                                pause_unresolved = true;
                                                report.control_fault = Some(e);
                                                report.stage = Stage::Reconnecting;
                                            }
                                        }
                                        receiver.trace.emit(|| format!("task resumed task_id={id} unresolved={pause_unresolved}"));
                                        publish(*report);
                                        continue 'session;
                                    }
                                    Err(Fault::Unsupported) => {
                                        report.pause_supported = Some(false);
                                        report.control_fault = Some(Fault::Unsupported);
                                        report.stage = Stage::Paused;
                                        pause_unresolved = true;
                                        receiver.trace.emit(|| format!("resume unsupported task_id={id}"));
                                        publish(*report);
                                    }
                                    Err(e @ (Fault::Rejected | Fault::RejectedCode(_))) => {
                                        report.control_fault = Some(e);
                                        report.stage = Stage::Paused;
                                        receiver.trace.emit(|| format!("resume rejected task_id={id} fault={e:?}"));
                                        publish(*report);
                                    }
                                    Err(e) => {
                                        // Ambiguous resume: reconcile before deciding; never auto-advance.
                                        pause_unresolved = true;
                                        report.control_fault = Some(e);
                                        receiver.trace.emit(|| format!("resume ambiguous task_id={id} fault={e:?}"));
                                        let check = tokio::select! {
                                            biased;
                                            _ = &mut *cancel => break 'session Err(Fault::Cancelled),
                                            res = receiver.progress(id, false) => res,
                                        };
                                        match check {
                                            Ok(Some(p)) if p.percent == 100.0 => {
                                                if let Some(t) = pause_started.take() {
                                                    paused_total += t.elapsed();
                                                }
                                                pending_progress = Some(p);
                                                continue 'session;
                                            }
                                            Ok(Some(p)) if baseline.zip(p.received).is_some_and(|(a, b)| b > a) => {
                                                if let Some(t) = pause_started.take() {
                                                    paused_total += t.elapsed();
                                                }
                                                let now = Instant::now();
                                                active = now;
                                                measured = now;
                                                history.clear();
                                                history.push_back((now, server.bytes()));
                                                report.rate = 0;
                                                report.progress = Some(p);
                                                report.stage = Stage::Tracking;
                                            }
                                            Ok(Some(p)) => {
                                                report.progress = Some(p);
                                                report.stage = Stage::Paused;
                                            }
                                            Ok(None) => report.stage = Stage::Paused,
                                            Err(err @ Fault::ConsoleError(_)) => break 'session Err(err),
                                            Err(_) => report.stage = Stage::Paused,
                                        }
                                        publish(*report);
                                        continue 'session;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    response = &mut request => break response,
                    _ = sample.tick() => {
                        if let Some(fault) = server.failure() {
                            break 'session Err(fault);
                        }
                        if report.stage == Stage::Paused {
                            let now = Instant::now();
                            active = now;
                            measured = now;
                            report.rate = 0;
                            report.elapsed_ms = active_elapsed_ms(start, paused_total, pause_started);
                            report.served = server.bytes();
                            report.sample_requests(&server);
                            publish(*report);
                            continue;
                        }
                        if active.elapsed() >= Duration::from_secs(900)
                            || active_elapsed_ms(start, paused_total, pause_started) >= 86_400_000 {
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
                        let span = now.duration_since(since).as_secs_f64();
                        report.rate = if span > 0.0 {
                            ((bytes.saturating_sub(previous)) as f64 / span) as u64
                        } else {
                            0
                        };
                        history.push_back((now, bytes));
                        report.elapsed_ms = active_elapsed_ms(start, paused_total, pause_started);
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
                if rawblue {
                    receiver.evidence.expect_task(id);
                }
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
                report.elapsed_ms = active_elapsed_ms(start, paused_total, pause_started).max(1);
                report.progress = Some(progress);
                if progress.percent == 100.0 {
                    if let Some(t) = pause_started.take() {
                        paused_total += t.elapsed();
                    }
                    receiver.evidence.terminal(progress);
                    report.stage = Stage::Draining;
                    report.rate = 0;
                    report.fault = None;
                    publish(*report);
                    if receiver.automatic {
                        let mut extra = 2;
                        loop {
                            // Keep serving late ranges while checking for a delayed task error.
                            let verify = async {
                                time::sleep(Duration::from_secs(4)).await;
                                receiver
                                    .progress(task_id.unwrap(), false)
                                    .await?
                                    .ok_or(Fault::Protocol)
                            };
                            let before = receiver.evidence.polls();
                            let second = tokio::select! {
                                biased;
                                _ = &mut *cancel => break 'session Err(Fault::Cancelled),
                                reply = verify => reply,
                            };
                            if tracked
                                && extra > 0
                                && let Ok(next) = &second
                                && next.percent == 100.0
                                && receiver.evidence.transitional_pair(before)
                            {
                                extra -= 1;
                                receiver.evidence.terminal(*next);
                                continue;
                            }
                            receiver
                                .evidence
                                .confirmation(before, second.as_ref().ok().copied());
                            let exact = |p: &crate::rpi::Progress| {
                                p.received == Some(expected) && p.total == Some(expected)
                            };
                            match second {
                                Ok(next) if next.percent < 100.0 => {
                                    report.progress = Some(next);
                                    report.stage = Stage::Tracking;
                                    publish(*report);
                                    continue 'session;
                                }
                                Ok(next) => {
                                    report.advance = !rawblue && exact(&progress) && exact(&next)
                                }
                                Err(e @ Fault::ConsoleError(_)) => break 'session Err(e),
                                Err(_) => break 'session Err(Fault::ProgressUnavailable),
                            }
                            break;
                        }
                    }
                    receiver.evidence.drain("in_progress");
                    break tokio::select! {
                        biased;
                        _ = &mut *cancel => { receiver.evidence.drain("cancelled"); Err(Fault::Cancelled) },
                        outcome = server.drain() => {
                            receiver.evidence.drain(if outcome.is_ok() {"ok"} else {"failed"});
                            outcome
                        }
                    };
                }
                if report.stage == Stage::Paused {
                    active = Instant::now();
                    report.rate = 0;
                } else {
                    report.stage = Stage::Tracking;
                    report.fault = None;
                }
                failures = 0;
            }
            Err(e) if task_id.is_none() => {
                receiver.trace.emit(|| format!("install result={e:?}"));
                break Err(e);
            }
            Err(e @ Fault::ConsoleError(_)) => break Err(e),
            Err(e) if report.stage == Stage::Paused => {
                failures += 1;
                pause_unresolved = true;
                report.control_fault = Some(e);
                report.rate = 0;
                active = Instant::now();
            }
            Err(e) => {
                tracked = false;
                receiver.evidence.native_poll_failed();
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
    let clean_session = result.is_ok() && report.served >= expected && report.not_found == 0;
    if pause_unresolved {
        receiver.evidence.unresolved_control();
    }
    report.advance = clean_session
        && receiver.automatic
        && !pause_unresolved
        && if rawblue {
            tracked && receiver.evidence.verified_complete(report.served)
        } else {
            receiver.evidence.native_clean() && report.advance
        };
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
