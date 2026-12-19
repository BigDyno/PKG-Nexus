use super::*;
use nexus_engine::{
    Package, PackageRef,
    queue::persistence::{Attempt, AttemptPhase, Destination},
};
use persistence::{Receipt, Storage};

pub(super) struct Job {
    log: advance_log::AttemptLog,
    id: u64,
    revision: u64,
    config: Settings,
    file: PackageRef,
    cancel: oneshot::Receiver<()>,
    intent: Receipt,
}

fn failed(fault: Fault) -> Report {
    Report {
        stage: Stage::Failed,
        fault: Some(fault),
        ..Report::default()
    }
}

impl Model {
    fn destination_current(&self, config: &Settings) -> bool {
        self.prefs.settings.same_receiver(config)
            && self
                .config
                .as_ref()
                .is_some_and(|c| c.same_receiver(config))
    }

    // The only production path into Queue::begin, including automatic advancement.
    pub(super) fn begin(
        &mut self,
        settings: Settings,
        revision: u64,
        confirm: bool,
    ) -> Result<Job> {
        self.persistence.writable()?;
        if self.testing || self.confirming || self.closing || self.sealing.is_some() {
            return Err(Fault::Busy);
        }
        let config = if confirm {
            self.config.clone().ok_or(Fault::Busy)?
        } else {
            settings.clone()
        };
        if !settings.same_receiver(&config) || !self.prefs.settings.same_receiver(&config) {
            return Err(Fault::Unverified);
        }
        let id = self.queue.next_pending().ok_or(Fault::NoPackage)?;
        let previous = self.persistence.attempts.get(&id);
        // Retry permission exists only after an explicit operator decision.
        if previous.is_some() && !self.retry_authorized.contains(&id) {
            return Err(Fault::Busy);
        }
        let attempt = Attempt {
            number: previous
                .map_or(0, |a| a.number)
                .checked_add(1)
                .ok_or(Fault::Limit)?,
            phase: AttemptPhase::Intent,
            destination: Destination {
                local: config.local.parse().map_err(|_| Fault::Interface)?,
                remote: config.ip.parse().map_err(|_| Fault::Address)?,
                port: config.port,
                profile: config.profile,
            },
            submitted_at_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| Fault::Internal)?
                .as_millis() as u64,
            task_id: None,
            received: None,
            total: None,
        };
        let file = self.queue.begin(revision, confirm)?;
        self.logged_stop_after = false;
        let mut log = advance_log::AttemptLog::start(
            self.advance_log.as_mut(),
            &config,
            file.metadata().size,
        );
        self.persistence.attempts.insert(id, attempt);
        self.retry_authorized.remove(&id);
        if !confirm {
            self.inventory.invalidate();
        }
        if !self
            .verified
            .as_ref()
            .is_some_and(|(v, _)| v.same_receiver(&config))
        {
            self.detection = None;
        }
        let (sender, cancel) = oneshot::channel();
        self.config = Some(config.clone());
        self.cancel = Some(sender);
        self.control = None;
        self.report = None;
        let intent = match self.persistence.barrier(&self.queue) {
            Ok(receipt) => receipt,
            Err(e) => {
                log.note("intent_persistence_failure");
                self.publish(failed(e));
                return Err(e);
            }
        };
        self.record("Revalidating", None);
        Ok(Job {
            log,
            id,
            revision: self.queue.revision,
            config,
            file,
            cancel,
            intent,
        })
    }

    fn current(&self, id: u64, revision: u64, config: &Settings) -> bool {
        self.persistence.status() == Storage::Ready
            && !self.closing
            && !self.confirming
            && self.cancel.is_some()
            && !self.queue.stopping
            && self.queue.active == Some(id)
            && self.queue.revision == revision
            && self.destination_current(config)
    }

    pub(super) fn observe(&mut self, r: Report) {
        let Some(id) = self.queue.active else { return };
        self.publish(r);
        if let Some(task) = r.task_id
            && let Some(attempt) = self.persistence.attempts.get_mut(&id)
            && attempt.task_id.is_none()
        {
            self.submitting = false;
            attempt.task_id = Some(task as u32); // bounded by Receiver::submit
            attempt.phase = AttemptPhase::Accepted;
            // FIFO: a failed acceptance also fails every later barrier. Never
            // block the running server or revoke the URL on a storage fault.
            if self.persistence.changed(&self.queue).is_err() {
                self.persistence.fail();
            }
        }
    }

    fn finish(&mut self, id: u64, report: Report) -> Result<Receipt> {
        self.submitting = false;
        self.control = None;
        self.sealing = Some(id);
        if let Some(a) = self.persistence.attempts.get_mut(&id) {
            if let Some(task) = report.task_id {
                a.task_id = Some(task as u32);
                a.phase = match report.stage {
                    Stage::ReportedComplete => AttemptPhase::Draining,
                    Stage::Stopped => AttemptPhase::Stopping,
                    _ => AttemptPhase::Tracking,
                };
                if let Some(p) = report.progress {
                    a.received = p.received;
                    a.total = p.total;
                }
            } else if matches!(
                report.fault,
                Some(Fault::UnknownSubmission | Fault::CancelUnconfirmed)
            ) {
                a.phase = AttemptPhase::SubmissionUnknown;
            }
        }
        self.publish(report);
        self.persistence.barrier(&self.queue)
    }
}

pub(super) async fn transfer(
    shared: Shared,
    package: Package,
    config: Settings,
    cancel: oneshot::Receiver<()>,
    revision: u64,
    evidence: nexus_engine::Evidence,
) -> Report {
    let (control_tx, control_rx) = tokio::sync::mpsc::channel(4);
    let log = {
        let mut s = shared.lock().unwrap();
        s.control = Some(control_tx);
        s.protocol.clone()
    };
    let receiver = match config.receiver(log) {
        Ok(r) => r.with_evidence(evidence),
        Err(e) => return failed(e),
    };
    let mut terminal = None;
    run_controlled(receiver, package, cancel, control_rx, |r| {
        if matches!(
            r.stage,
            Stage::ReportedComplete | Stage::Stopped | Stage::Failed
        ) {
            terminal = Some(r);
        } else {
            let mut s = shared.lock().unwrap();
            // First Submitting is synchronous, before the engine's biased
            // cancellation check and the first poll of its single install POST.
            if r.stage == Stage::Submitting
                && s.report.is_none_or(|p| p.stage != Stage::Submitting)
                && !s.current(s.queue.active.unwrap_or_default(), revision, &config)
            {
                if let Some(tx) = s.cancel.take() {
                    let _ = tx.send(());
                }
                return;
            }
            s.observe(r);
        }
    })
    .await;
    terminal.unwrap_or_else(|| failed(Fault::UnknownSubmission))
}

pub(super) async fn drive<F, Fut>(
    shared: Shared,
    mut job: Job,
    mut close: oneshot::Receiver<()>,
    send: F,
) where
    F: Fn(Shared, Package, Settings, oneshot::Receiver<()>, u64, nexus_engine::Evidence) -> Fut,
    Fut: std::future::Future<Output = Report>,
{
    loop {
        let Job {
            mut log,
            id,
            revision,
            config,
            file,
            cancel,
            intent,
        } = job;
        let ack = intent.acknowledged().await;
        let allowed = {
            let mut s = shared.lock().unwrap();
            if !ack {
                log.note("intent_persistence_failure");
                s.persistence.fail();
                s.publish(failed(Fault::QueueStorage));
                return;
            }
            s.current(id, revision, &config)
        };
        let opened = if allowed {
            tokio::task::spawn_blocking(move || file.reopen())
                .await
                .unwrap_or(Err(Fault::Internal))
        } else {
            Err(Fault::Cancelled)
        };
        let permitted = {
            let mut s = shared.lock().unwrap();
            s.submitting = opened.is_ok() && s.current(id, revision, &config);
            s.submitting
        };
        let report = match opened {
            Ok(package) if permitted => tokio::select! {
                biased;
                // Drop the server without issuing stop_task on application exit.
                // The durable intent or accepted task remains unresolved.
                _=&mut close=>{log.note("closing");return},
                report=send(shared.clone(),package,config.clone(),cancel,revision,log.evidence.clone())=>report,
            },
            Err(e) if e != Fault::Cancelled => failed(e),
            _ => Report {
                stage: Stage::Stopped,
                fault: Some(Fault::Cancelled),
                ..Report::default()
            },
        };
        log.terminal(report);
        let (receipt, unchanged, terminal_revision) = {
            let mut s = shared.lock().unwrap();
            log.observe_queue(&s, revision, &config);
            if s.cancel.is_none() {
                log.note("cancelled");
            }
            // The accepted-task write can still be in flight. The FIFO terminal
            // receipt below covers it before we require Storage::Ready.
            let unchanged = s.queue.revision == revision
                && !s.confirming
                && !s.queue.stopping
                && s.cancel.is_some()
                && s.destination_current(&config);
            let receipt = s.finish(id, report);
            (receipt, unchanged, s.queue.revision)
        };
        let durable = match receipt {
            Ok(r) => r.acknowledged().await,
            Err(_) => false,
        };
        let mut s = shared.lock().unwrap();
        s.sealing = None;
        log.observe_queue(&s, terminal_revision, &config);
        if !durable {
            log.note("terminal_persistence_failure");
            s.persistence.fail();
            return;
        }
        if s.persistence.status() != Storage::Ready {
            log.note("storage_not_ready");
            return;
        }
        if s.closing || s.confirming || s.queue.revision != terminal_revision {
            return;
        }
        let next = s.queue.next_pending();
        if next.is_none() {
            log.note("no_remaining_packages");
        } else if next.is_some_and(|id| s.retry_authorized.contains(&id)) {
            log.note("reviewed_retry");
        } else if unchanged
            && config.automatic
            && s.prefs.settings.automatic
            && s.destination_current(&config)
            && s.queue.can_advance(report)
        {
            let Ok(next) = s.begin(config, terminal_revision, true) else {
                log.note("next_begin_failed");
                return;
            };
            log.advanced = true;
            job = next;
            continue;
        }
        let stats = s.queue.summary();
        if config.notify
            && report.stage == Stage::ReportedComplete
            && stats.total == stats.completed
        {
            drop(s);
            tauri::async_runtime::spawn_blocking(move || {
                rfd::MessageDialog::new().set_title("PKG Nexus").set_description(format!("Queue finished. {} transfers reported complete, {} skipped. Verify installation on the console.",stats.completed,stats.skipped)).show();
            });
        }
        return;
    }
}
