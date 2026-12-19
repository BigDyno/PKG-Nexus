//! Locked, inert history. Only native picker results can produce PackageRefs.
//! No receiver I/O or fallback from a damaged primary to the backup.
use super::*;
use nexus_engine::{
    PackageRef,
    queue::{
        Status,
        persistence::{Attempt, AttemptPhase, Invalid, Record, Snapshot},
    },
};
use pkg_nexus::queue_store::{Evidence, Review};
use std::{
    collections::{BTreeMap, HashSet},
    path::Path,
};

#[derive(Clone, Copy, Serialize, Debug, PartialEq, Eq)]
enum SourceState {
    Unchecked,
    Ready,
    Moved,
    Changed,
    Missing,
    Inaccessible,
    Mismatch,
}

#[derive(Clone)]
struct Selection {
    state: SourceState,
    file: Option<PackageRef>,
}

#[derive(Clone)]
pub(super) struct Recovery {
    slots: Arc<Review>,
    conflict: bool,
    picks: BTreeMap<(bool, u64), Selection>,
    revision: u32,
}

#[derive(Serialize)]
struct Remaining {
    count: usize,
    bytes: String,
    ready: bool,
}

#[derive(Serialize)]
pub(super) struct Details {
    remaining: Option<Remaining>,
    revision: u32,
    primary: String,
    backup: String,
    protected: bool,
    repair: bool,
    conflict: bool,
    rows: Vec<HistoryRow>,
    total: String,
}

#[derive(Serialize)]
struct HistoryRow {
    id: u64,
    name: String,
    size: String,
    status: Status,
    source: SourceState,
    selected: Option<String>,
    task: Option<u32>,
    destination: Option<String>,
    evidence: &'static str,
    fault: Option<Fault>,
    pending: bool,
    settled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) enum Choice {
    Queue,
    Keep,
    Skip,
    Remove,
    Verify,
    Retry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Decision {
    revision: u32,
    backup: bool,
    discard: bool,
    choices: Vec<(u64, Choice)>,
}

struct Candidate {
    queue: Queue,
    attempts: BTreeMap<u64, Attempt>,
    retry: HashSet<u64>,
    archive: bool,
    warning: Option<String>,
}

impl Candidate {
    fn confirm(self, ask: impl FnOnce(&str) -> bool) -> Result<Self> {
        if let Some(text) = &self.warning
            && !ask(text)
        {
            return Err(Fault::Cancelled);
        }
        // A picker grant can become stale while reviewing another row.
        for (id, status) in self.queue.states() {
            if matches!(status, Status::Pending | Status::RetryPending) {
                self.queue
                    .preview_source(id)
                    .ok_or(Fault::NoPackage)?
                    .reopen()?;
            }
        }
        Ok(self)
    }
}

fn describe(slot: &Evidence) -> String {
    match slot {
        Evidence::Missing => "Missing".into(),
        Evidence::Historical(s) => format!(
            "Generation {} · {} packages",
            s.generation(),
            s.items().len()
        ),
        Evidence::Invalid(Invalid::Version(n)) => format!("Unsupported version {n}"),
        Evidence::Invalid(Invalid::Size) => "Size limit exceeded".into(),
        Evidence::Invalid(_) => "Damaged".into(),
    }
}

fn settled(r: &Record) -> bool {
    matches!(
        r.status,
        Status::ReportedComplete | Status::Skipped | Status::UserVerified
    )
}
fn pending(r: &Record) -> bool {
    r.status == Status::Pending && r.attempt.is_none() && r.fault.is_none()
}

// A saved label alone cannot settle an outstanding submission. The existing
// driver records Draining on durable completion and retains faults on Skip.
fn safe_terminal(r: &Record) -> bool {
    if !settled(r) {
        return false;
    }
    let phase = r.attempt.as_ref().map(|a| a.phase);
    if r.status == Status::ReportedComplete {
        return r.fault.is_none() && matches!(phase, None | Some(AttemptPhase::Draining));
    }
    match r.fault {
        None => matches!(phase, None | Some(AttemptPhase::Draining)),
        Some(Fault::Rejected | Fault::RejectedCode(_)) => {
            matches!(phase, None | Some(AttemptPhase::Intent))
        }
        Some(Fault::ConsoleError(_)) => matches!(phase, None | Some(AttemptPhase::Tracking)),
        Some(Fault::Cancelled) => matches!(phase, None | Some(AttemptPhase::Stopping)),
        _ => false,
    }
}

// An ordinary terminal checkpoint rotates its own in-flight snapshot into
// the backup. Check attempt identity before treating that evidence as older.
fn conflicts(slots: &Review) -> bool {
    let (Evidence::Historical(primary), Evidence::Historical(backup)) =
        (&slots.primary, &slots.backup)
    else {
        return false;
    };
    let current: BTreeMap<_, _> = primary.items().iter().map(|r| (r.id, r)).collect();
    backup.items().iter().any(|old| {
        let Some(&new) = current.get(&old.id) else {
            return !pending(old) && !safe_terminal(old);
        };
        if old.content_id != new.content_id || old.size != new.size || old.category != new.category
        {
            return true;
        }
        if pending(old) || old == new {
            return false;
        }
        if pending(new) {
            return true;
        }
        if let Some(a) = &old.attempt {
            let Some(b) = &new.attempt else { return true };
            if a.number != b.number
                || a.destination != b.destination
                || a.submitted_at_ms != b.submitted_at_ms
                || (a.task_id.is_some() && a.task_id != b.task_id)
            {
                return true;
            }
        }
        if new.status == Status::ReportedComplete {
            return old.status != Status::Transferring
                || old.fault.is_some()
                || old.source != new.source
                || !old.attempt.as_ref().is_some_and(|a| {
                    matches!(
                        a.phase,
                        AttemptPhase::Intent | AttemptPhase::Accepted | AttemptPhase::Tracking
                    )
                });
        }
        if safe_terminal(new) {
            // Skip/verification may retain a known terminal fault, but may
            // never erase an unknown outcome in the other slot.
            return old.fault != new.fault
                || old.attempt != new.attempt
                || matches!(
                    old.status,
                    Status::Transferring | Status::Uncertain | Status::RetryPending
                );
        }
        false
    })
}

fn outcome(r: &Record) -> &'static str {
    match r.status {
        Status::UserVerified => "Verified by you",
        Status::ReportedComplete => "Receiver reported completion",
        Status::Skipped => "Skipped",
        Status::Transferring => "Interrupted transfer",
        Status::Failed
            if matches!(
                r.fault,
                Some(Fault::ConsoleError(_) | Fault::Rejected | Fault::RejectedCode(_))
            ) =>
        {
            "Receiver failure"
        }
        _ if matches!(
            r.fault,
            Some(Fault::UnknownSubmission | Fault::CancelUnconfirmed)
        ) =>
        {
            "Submission outcome unknown"
        }
        Status::Cancelled => "Cancelled attempt",
        _ if pending(r) => "No recorded attempt",
        _ if r.attempt.as_ref().is_some_and(|a| a.task_id.is_some()) => "Previous receiver task",
        _ => "Unresolved attempt",
    }
}

impl Recovery {
    pub(super) fn new(slots: Review) -> Self {
        Self {
            conflict: conflicts(&slots),
            slots: Arc::new(slots),
            revision: 0,
            picks: BTreeMap::new(),
        }
    }
    // None requires detailed review. Zero means a nonempty, settled queue.
    fn remaining(&self) -> Option<Remaining> {
        if self.conflict || self.slots.protected() || self.slots.committed_generation().is_err() {
            return None;
        }
        let rows = self.snapshot(false)?.items();
        if rows.is_empty() {
            return None;
        }
        let (mut count, mut bytes, mut ready) = (0, 0u128, true);
        for row in rows {
            if pending(row) {
                count += 1;
                bytes += u128::from(row.size);
                ready &= self.picks.get(&(false, row.id)).is_some_and(|p| {
                    matches!(p.state, SourceState::Ready | SourceState::Moved) && p.file.is_some()
                });
            } else if !safe_terminal(row) {
                return None;
            }
        }
        Some(Remaining {
            count,
            bytes: bytes.to_string(),
            ready,
        })
    }

    pub(super) fn can_clear(&self) -> bool {
        self.remaining().is_some_and(|work| work.count == 0)
    }
    fn snapshot(&self, backup: bool) -> Option<&Snapshot> {
        match if backup {
            &self.slots.backup
        } else {
            &self.slots.primary
        } {
            Evidence::Historical(s) => Some(s),
            _ => None,
        }
    }
    // A Pending label cannot erase conflicting evidence in the other slot.
    // This lookup is purely historical and never grants permission to retry.
    fn other_outcomes(&self, backup: bool) -> BTreeMap<u64, &Record> {
        self.snapshot(!backup)
            .into_iter()
            .flat_map(Snapshot::items)
            .filter(|r| !pending(r))
            .map(|r| (r.id, r))
            .collect()
    }

    fn details(&self, backup: bool) -> Details {
        let repair = self.slots.committed_generation().is_err();
        let other = self.other_outcomes(backup);
        let mut total = 0u128;
        let mut rows = Vec::new();
        if let Some(snapshot) = self.snapshot(backup) {
            for r in snapshot.items() {
                total += r.size as u128;
                let pick = self.picks.get(&(backup, r.id));
                let conflict = other.get(&r.id).filter(|_| pending(r));
                let history = conflict.copied().unwrap_or(r);
                rows.push(HistoryRow {
                    id: r.id,
                    name: r.name.clone(),
                    size: r.size.to_string(),
                    status: r.status,
                    source: pick.map_or(SourceState::Unchecked, |p| p.state),
                    selected: pick
                        .and_then(|p| p.file.as_ref())
                        .map(|f| f.metadata().name.clone()),
                    task: history.attempt.as_ref().and_then(|a| a.task_id),
                    destination: history
                        .attempt
                        .as_ref()
                        .map(|a| format!("{}:{}", a.destination.remote, a.destination.port)),
                    evidence: if conflict.is_some() {
                        "Conflicting history in other file"
                    } else if settled(r) && !safe_terminal(r) {
                        "Previous submission needs review"
                    } else {
                        outcome(r)
                    },
                    fault: history.fault,
                    pending: pending(r) && conflict.is_none() && !backup && !repair,
                    settled: safe_terminal(r),
                });
            }
        }
        Details {
            remaining: if backup { None } else { self.remaining() },
            revision: self.revision,
            primary: describe(&self.slots.primary),
            backup: describe(&self.slots.backup),
            protected: self.slots.protected(),
            repair,
            conflict: self.conflict,
            rows,
            total: total.to_string(),
        }
    }

    // A native folder grant covers only matching direct child names. No
    // recursion, saved parent traversal, automatic relocation or path IPC.
    fn authorize(&mut self, backup: bool, id: Option<u64>, picked: &Path) -> Result<()> {
        if self.slots.protected() {
            return Err(Fault::QueueStorage);
        }
        let snapshot = self.snapshot(backup).ok_or(Fault::NoPackage)?;
        let mut updates = Vec::new();
        for r in snapshot.items() {
            if id.is_some_and(|n| n != r.id) || id.is_none() && safe_terminal(r) {
                continue;
            }
            let original = r.source.historical_path().ok_or(Fault::FileType)?;
            let path = if id.is_some() {
                picked.to_owned()
            } else {
                let child = picked.join(original.file_name().ok_or(Fault::FileType)?);
                if child.parent() != Some(picked) {
                    return Err(Fault::FileType);
                }
                // Batch validation may span several directories. Retain prior grants.
                if self
                    .picks
                    .get(&(backup, r.id))
                    .is_some_and(|p| p.file.is_some())
                {
                    continue;
                }
                child
            };
            let (state, file) = match PackageRef::inspect(&path) {
                Ok(f)
                    if f.metadata().content_id != r.content_id
                        || f.metadata().size != r.size
                        || f.metadata().category != r.category =>
                {
                    (SourceState::Mismatch, None)
                }
                Ok(f) => {
                    let state = if !r.source.matches(&f) {
                        SourceState::Changed
                    } else if path != original {
                        SourceState::Moved
                    } else {
                        SourceState::Ready
                    };
                    (state, Some(f))
                }
                Err(Fault::FileAccess) if nexus_engine::missing_source(&path) => {
                    (SourceState::Missing, None)
                }
                Err(Fault::Header | Fault::Changed) => (SourceState::Mismatch, None),
                Err(_) => (SourceState::Inaccessible, None),
            };
            updates.push((r.id, Selection { state, file }));
        }
        if updates.is_empty() {
            return Err(Fault::NoPackage);
        }
        self.revision = self.revision.checked_add(1).ok_or(Fault::Limit)?;
        for (row, pick) in updates {
            self.picks.insert((backup, row), pick);
        }
        Ok(())
    }

    fn plan(&self, d: Decision) -> Result<Candidate> {
        if self.revision != d.revision || self.slots.protected() {
            return Err(Fault::QueueStorage);
        }
        let mut queue = Queue::empty_after(self.slots.limits().1);
        let mut attempts = BTreeMap::new();
        let mut retry = HashSet::new();
        let repair = self.slots.committed_generation().is_err();
        let mut archive = d.backup || repair || self.conflict;
        let mut messages = Vec::new();
        if d.discard {
            if self.remaining().is_some() && !archive {
                messages.push("Discard the previous queue?".into());
            } else {
                archive = true;
                messages.push("Discard the saved queue? This does not cancel console tasks or prove their outcome.".into());
            }
        } else {
            let snapshot = self.snapshot(d.backup).ok_or(Fault::NoPackage)?;
            let other = self.other_outcomes(d.backup);
            if snapshot.items().is_empty() || d.choices.len() != snapshot.items().len() {
                return Err(Fault::NoPackage);
            }
            let mut changed = 0;
            let mut removed = 0;
            let mut verified = 0;
            let mut skipped = 0;
            for (r, (id, choice)) in snapshot.items().iter().zip(d.choices) {
                if id != r.id {
                    return Err(Fault::NoPackage);
                }
                let conflict = other.get(&id).filter(|_| pending(r));
                // Normal rotation would erase the only conflicting evidence
                // if interrupted after replacing the backup.
                archive |= conflict.is_some();
                let (status, file) = match choice {
                    Choice::Keep if safe_terminal(r) => (r.status, None),
                    Choice::Skip => {
                        skipped += 1;
                        (Status::Skipped, None)
                    }
                    Choice::Remove => {
                        removed += 1;
                        continue;
                    }
                    Choice::Verify => {
                        verified += 1;
                        (Status::UserVerified, None)
                    }
                    Choice::Queue | Choice::Retry => {
                        if choice == Choice::Queue
                            && (!pending(r) || conflict.is_some() || d.backup || repair)
                        {
                            return Err(Fault::Busy);
                        }
                        let selection = self.picks.get(&(d.backup, id)).ok_or(Fault::NoPackage)?;
                        let file = selection.file.clone().ok_or(Fault::FileAccess)?;
                        if selection.state == SourceState::Changed {
                            changed += 1;
                        }
                        let status = if choice == Choice::Retry {
                            retry.insert(id);
                            Status::RetryPending
                        } else {
                            Status::Pending
                        };
                        (status, Some(file))
                    }
                    _ => return Err(Fault::Busy),
                };
                let history = conflict.copied().unwrap_or(r);
                if history.content_id == r.content_id
                    && let Some(a) = &history.attempt
                {
                    attempts.insert(id, a.clone());
                }
                queue.push_reviewed(r, status, file)?;
            }
            if !queue.distinct_sources() {
                return Err(Fault::Busy);
            }
            if d.backup {
                messages.push("The backup may predate an installation or a queue clear. Use the reviewed backup instead of the primary?".into());
            }
            if removed + skipped + verified > 0 {
                messages.push(format!("Remove {removed}, skip {skipped}, mark {verified} verified by you. This does not cancel or confirm console tasks."));
            }
            if !retry.is_empty() {
                messages.push("Restart the selected transfers from the beginning? Check console Downloads first. This can duplicate an existing task. You must still select Start.".into());
            }
            if changed > 0 {
                messages.push(format!("Use {changed} changed source files? Their fingerprints differ from the saved files."));
            }
        }
        if repair {
            messages.push(
                "Repair inconsistent storage? The original files will be archived locally.".into(),
            );
        } else if self.conflict && !d.discard {
            messages.push("The two files contain conflicting history. Both will be archived. Check console Downloads before starting.".into());
        }
        Ok(Candidate {
            queue,
            attempts,
            retry,
            archive,
            warning: (!messages.is_empty()).then(|| messages.join("\n\n")),
        })
    }
}

impl Model {
    fn recovery(&self) -> Result<&Recovery> {
        if self.persistence.status() != persistence::Storage::Review
            || self.closing
            || self.confirming
        {
            return Err(Fault::QueueStorage);
        }
        self.persistence.review.as_ref().ok_or(Fault::QueueStorage)
    }
    fn reserve_review(&mut self, revision: u32) -> Result<Recovery> {
        let review = self.recovery()?;
        if self.recovering || revision != review.revision || review.slots.protected() {
            return Err(Fault::Busy);
        }
        let review = review.clone();
        self.recovering = true;
        Ok(review)
    }
}

#[tauri::command]
pub(super) fn review_queue(state: State<Shared>, backup: bool) -> Result<Details> {
    let review = state.lock().unwrap().recovery()?.clone();
    Ok(review.details(backup))
}

#[tauri::command]
pub(super) async fn authorize_source(
    state: State<'_, Shared>,
    window: tauri::Window,
    revision: u32,
    backup: bool,
    id: Option<u64>,
) -> Result<Details> {
    let mut review = state.lock().unwrap().reserve_review(revision)?;
    let result = tauri::async_runtime::spawn_blocking(move || {
        let dialog = rfd::FileDialog::new().set_parent(&window);
        let path = if id.is_some() {
            dialog
                .set_title("Locate and authorize this package")
                .add_filter("PS4 package", &["pkg"])
                .pick_file()
        } else {
            dialog
                .set_title("Locate packages in this folder")
                .pick_folder()
        };
        if let Some(path) = path {
            review.authorize(backup, id, &path)?;
        }
        Ok(review)
    })
    .await
    .unwrap_or(Err(Fault::Internal));
    let mut s = state.lock().unwrap();
    s.recovering = false;
    let review = result?;
    let details = review.details(backup);
    s.persistence.review = Some(review);
    Ok(details)
}

async fn install_candidate(shared: &Shared, candidate: Candidate) -> Result<()> {
    let receipt = {
        let mut s = shared.lock().unwrap();
        s.recovery()?;
        s.persistence
            .resolve(&candidate.queue, &candidate.attempts, candidate.archive)?
    };
    let ack = receipt.acknowledged().await;
    let mut s = shared.lock().unwrap();
    if !ack || s.persistence.status() != persistence::Storage::Review {
        s.persistence.fail();
        return Err(Fault::QueueStorage);
    }
    s.persistence.recovered(candidate.attempts);
    s.retry_authorized = candidate.retry;
    s.queue = candidate.queue;
    s.restored = !s.queue.is_empty();
    s.inventory.invalidate();
    s.config = None;
    s.report = None;
    Ok(())
}

#[tauri::command]
pub(super) async fn resolve_queue(
    state: State<'_, Shared>,
    window: tauri::Window,
    decision: Decision,
) -> Result<()> {
    let review = state.lock().unwrap().reserve_review(decision.revision)?;
    let candidate = tauri::async_runtime::spawn_blocking(move || {
        review.plan(decision)?.confirm(|text| {
            rfd::MessageDialog::new()
                .set_parent(&window)
                .set_title("Confirm queue recovery")
                .set_description(text)
                .set_level(rfd::MessageLevel::Warning)
                .set_buttons(rfd::MessageButtons::YesNo)
                .show()
                == rfd::MessageDialogResult::Yes
        })
    })
    .await
    .unwrap_or(Err(Fault::Internal));
    let result = match candidate {
        Ok(plan) => install_candidate(&state, plan).await,
        Err(e) => Err(e),
    };
    state.lock().unwrap().recovering = false;
    result
}

#[cfg(test)]
mod tests;
