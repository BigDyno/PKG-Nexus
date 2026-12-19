//! One opt-in log per process, independent of protocol rotation and queue storage.
use super::*;
use nexus_engine::Evidence;
use std::sync::mpsc::SyncSender;

use std::{
    io::{self, BufRead, Read},
    path::Path,
};

const MAX_LOGS: usize = 5;
const MAX_BYTES: u64 = 8 * 1024 * 1024;

// Recognize the exact per-process name and the first record emitted by
// AttemptLog. Never prune other user files, directories or reparse points.
fn owned_log(entry: &fs::DirEntry) -> Option<(u64, u32)> {
    let name = entry.file_name();
    let name = name.to_str()?;
    let (time, pid) = name
        .strip_prefix("auto-advance-")?
        .strip_suffix(".log")?
        .split_once('-')?;
    let key = (time.parse::<u64>().ok()?, pid.parse::<u32>().ok()?);
    if key.0 == 0
        || key.1 == 0
        || format!("auto-advance-{}-{}.log", key.0, key.1) != name
        || !entry.file_type().ok()?.is_file()
    {
        return None;
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
        if entry.metadata().ok()?.file_attributes() & 0x400 != 0 {
            return None;
        }
        options.custom_flags(0x00200000); // OPEN_REPARSE_POINT
    }
    let mut header = String::new();
    io::BufReader::new(options.open(entry.path()).ok()?.take(128))
        .read_line(&mut header)
        .ok()?;
    let (size, flags) = header
        .strip_suffix('\n')?
        .strip_prefix("opened=1 expected=")?
        .split_once(" profile=")?;
    size.parse::<u64>().ok()?;
    let (profile, automatic) = flags.split_once(" automatic=")?;
    (matches!(profile, "Rawblue" | "Classic") && matches!(automatic, "true" | "false"))
        .then_some(key)
}

fn create_log(path: &Path) -> io::Result<fs::File> {
    // The application owns the local storage lock. Reserve this leaf before
    // pruning, so a name collision cannot evict an older session.
    let file = OpenOptions::new().create_new(true).write(true).open(path)?;
    let mut recent = Vec::with_capacity(MAX_LOGS);
    for entry in fs::read_dir(path.parent().ok_or(io::ErrorKind::InvalidInput)?)? {
        let entry = entry?;
        if let Some(key) = owned_log(&entry) {
            recent.push((key, entry.path()));
            recent.sort_unstable();
            if recent.len() == MAX_LOGS {
                fs::remove_file(recent.remove(0).1)?;
            }
        }
    }
    Ok(file)
}

fn write_records(
    path: &Path,
    lines: impl IntoIterator<Item = String>,
    limit: u64,
) -> io::Result<()> {
    let mut lines = lines.into_iter().peekable();
    if lines.peek().is_none() {
        return Ok(());
    }
    let mut file = create_log(path)?;
    let mut remaining = limit;
    for line in lines {
        let Some(left) = remaining.checked_sub(line.len() as u64 + 1) else {
            break;
        };
        writeln!(file, "{line}")?;
        remaining = left;
    }
    Ok(())
}

pub(super) struct Log {
    tx: SyncSender<String>,
    worker: std::thread::JoinHandle<()>,
    number: u64,
}

impl Log {
    pub(super) fn new(base: &std::path::Path) -> Option<Self> {
        let path = base.with_file_name(format!(
            "auto-advance-{}-{}.log",
            timestamp(),
            std::process::id()
        ));
        let (tx, rx) = sync_channel::<String>(32);
        let worker = std::thread::Builder::new()
            .name("advance-log".into())
            .spawn(move || {
                // Failure or capacity exhaustion stops only this opt-in writer.
                let _ = write_records(&path, rx, MAX_BYTES);
            })
            .ok()?;
        Some(Self {
            tx,
            worker,
            number: 0,
        })
    }

    pub(super) fn finish(self) {
        drop(self.tx);
        let _ = self.worker.join();
    }
}

#[derive(Default)]
pub(super) struct AttemptLog {
    tx: Option<SyncSender<String>>,
    number: u64,
    automatic: bool,
    pub evidence: Evidence,
    pub report: Option<Report>,
    pub advanced: bool,
    reasons: Vec<&'static str>,
}

impl AttemptLog {
    pub(super) fn start(log: Option<&mut Log>, config: &Settings, size: u64) -> Self {
        let Some(log) = log.filter(|_| config.diagnostics) else {
            return Self::default();
        };
        log.number = log.number.saturating_add(1);
        // Breadcrumb only. Forced process termination cannot run Drop.
        let _ = log.tx.try_send(format!(
            "opened={} expected={size} profile={:?} automatic={}",
            log.number, config.profile, config.automatic
        ));
        Self {
            tx: Some(log.tx.clone()),
            number: log.number,
            automatic: config.automatic,
            evidence: Evidence::new(size),
            report: None,
            advanced: false,
            reasons: Vec::new(),
        }
    }

    pub(super) fn note(&mut self, reason: &'static str) {
        if self.tx.is_some() && !self.reasons.contains(&reason) {
            self.reasons.push(reason)
        }
    }

    pub(super) fn before_finish(&mut self, s: &Model, revision: u64, config: &Settings) {
        if self.tx.is_none() {
            return;
        }
        if s.queue.revision != revision {
            self.note("queue_revision_changed")
        }
        if s.logged_stop_after || (s.queue.stopping && s.cancel.is_some()) {
            self.note("stop_after_current")
        }
        if s.cancel.is_none() {
            self.note("cancelled")
        }
        if s.confirming {
            self.note("confirmation_pending")
        }
        if !s.prefs.settings.same_receiver(config) {
            self.note("destination_changed")
        }
    }

    pub(super) fn after_finish(
        &mut self,
        s: &Model,
        revision: u64,
        config: &Settings,
        report: Report,
    ) {
        if self.tx.is_none() {
            return;
        }
        if s.closing {
            self.note("closing")
        }
        if s.logged_stop_after {
            self.note("stop_after_current")
        }
        if s.confirming {
            self.note("confirmation_pending")
        }
        if s.queue.revision != revision {
            self.note("queue_revision_changed")
        }
        if s.persistence.status() != persistence::Storage::Ready {
            self.note("storage_not_ready")
        }
        if !config.automatic {
            self.note("manual_mode")
        }
        if config.automatic != s.prefs.settings.automatic {
            self.note("settings_changed")
        }
        if !s.prefs.settings.same_receiver(config) {
            self.note("destination_changed")
        }
        if !report.advance {
            self.note("engine_withheld")
        }
        if report.control_fault.is_some() {
            self.note("control_fault")
        }
        if s.queue.blocked.is_some() {
            self.note("blocked")
        }
        match s.queue.next_pending() {
            None => self.note("no_remaining_packages"),
            Some(id) => {
                if s.retry_authorized.contains(&id) {
                    self.note("reviewed_retry")
                }
                if !s.queue.paused {
                    self.note("queue_not_paused")
                }
                if s.queue.paused && !s.config.as_ref().is_some_and(|c| c.same_receiver(config)) {
                    self.note("destination_changed")
                }
            }
        }
    }
}

impl Drop for AttemptLog {
    fn drop(&mut self) {
        if self.tx.is_none() {
            return;
        }
        if !self.advanced && self.reasons.is_empty() {
            self.note("execution_interrupted")
        }
        if let Some(tx) = self.tx.take() {
            let line = format!(
                "attempt={} {}\n  desktop={} reasons={:?}\n",
                self.number,
                self.evidence.summary(self.automatic, self.report),
                if self.advanced {
                    "next_intent"
                } else {
                    "withheld"
                },
                self.reasons
            );
            let _ = tx.try_send(line);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const OPEN: &str = "opened=1 expected=4096 profile=Rawblue automatic=true\n";

    #[test]
    fn disabled_does_no_io_and_enabled_retains_only_five_owned_sessions() {
        let dir = tempfile::tempdir().unwrap();
        let path = |n| dir.path().join(format!("auto-advance-{n}-18.log"));
        for n in [23, 2, 4, 9, 11, 12, 10] {
            fs::write(path(n), OPEN).unwrap();
        }
        fs::write(path(1), "private").unwrap();
        fs::write(dir.path().join("auto-advance-3-18.log.bak"), OPEN).unwrap();
        fs::create_dir(path(5)).unwrap();
        let base = dir.path().join("diagnostic.log");
        let mut log = Log::new(&base).unwrap();
        let mut settings = Saved::default().settings;
        assert!(!settings.diagnostics);
        drop(AttemptLog::start(Some(&mut log), &settings, 4096));
        log.finish();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 10);
        let mut log = Log::new(&base).unwrap();
        settings.diagnostics = true;
        drop(AttemptLog::start(Some(&mut log), &settings, 4096));
        log.finish();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 8);
        assert_eq!(
            fs::read_dir(dir.path())
                .unwrap()
                .flatten()
                .filter_map(|e| owned_log(&e))
                .count(),
            5
        );
        for n in [10, 11, 12, 23] {
            assert!(path(n).exists());
        }
        assert_eq!(fs::read_to_string(path(1)).unwrap(), "private");
        assert!(path(5).is_dir());
        assert!(dir.path().join("auto-advance-3-18.log.bak").exists());
    }

    #[test]
    fn size_limit_preserves_whole_records_and_collisions_never_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("auto-advance-1-88.log");
        let lines = [OPEN.trim().to_owned(), "too large".to_owned()];
        write_records(&path, lines.clone(), OPEN.len() as u64).unwrap();
        assert!(write_records(&path, lines, MAX_BYTES).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), OPEN);
    }
}
