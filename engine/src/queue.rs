use crate::{Fault, Metadata, PackageRef, Report, Result, Stage, scan::LIMIT};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub mod persistence;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Pending,
    RetryPending,
    Transferring,
    ReportedComplete,
    UserVerified,
    Failed,
    Cancelled,
    Uncertain,
    Skipped,
}
#[derive(Clone, Serialize)]
pub struct Row {
    pub historical: bool,
    pub id: u64,
    pub meta: Metadata,
    pub status: Status,
    pub percent: f64,
    pub elapsed_ms: u64,
    pub fault: Option<Fault>,
}
#[derive(Clone)]
struct Item {
    row: Row,
    source: ItemSource,
}

#[derive(Clone)]
enum ItemSource {
    Authorized(std::sync::Arc<PackageRef>),
    History(persistence::Source),
}

impl Item {
    fn authorized(&self) -> Option<&PackageRef> {
        match &self.source {
            ItemSource::Authorized(file) => Some(file),
            ItemSource::History(_) => None,
        }
    }
}
#[derive(Deserialize)]
pub enum Edit {
    Remove(Vec<u64>),
    Clear,
    ClearCompleted,
    Move { id: u64, target: u64 },
    Retry(u64),
    Skip(u64),
}

#[derive(Default, Clone)]
pub struct Queue {
    items: Vec<Item>,
    serial: u64,
    pub revision: u64,
    pub active: Option<u64>,
    pub blocked: Option<u64>,
    pub paused: bool,
    pub stopping: bool,
}
impl Queue {
    /// Only the serial may cross a restart. No historical row grants access.
    pub fn empty_after(last_id: u64) -> Self {
        Self {
            serial: last_id,
            ..Self::default()
        }
    }

    pub fn next_pending(&self) -> Option<u64> {
        self.items
            .iter()
            .find(|i| matches!(i.row.status, Status::Pending | Status::RetryPending))
            .map(|i| i.row.id)
    }

    pub fn states(&self) -> impl Iterator<Item = (u64, Status)> + '_ {
        self.items.iter().map(|i| (i.row.id, i.row.status))
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn summary(&self) -> Summary {
        let mut stats = Summary::default();
        let mut done = 0.;
        for item in &self.items {
            let row = &item.row;
            if row.status == Status::UserVerified {
                stats.verified += 1;
                continue;
            }
            if row.status == Status::Skipped {
                stats.skipped += 1;
                continue;
            }
            stats.total += 1;
            let size = row.meta.size as f64;
            stats.bytes += size;
            match row.status {
                Status::ReportedComplete => {
                    stats.completed += 1;
                    done += size;
                    stats.finished_bytes += size;
                    stats.finished_ms = stats.finished_ms.saturating_add(row.elapsed_ms);
                }
                Status::Transferring => done += size * row.percent / 100.,
                _ => {}
            }
        }
        stats.remaining = (stats.bytes - done).max(0.);
        if stats.bytes > 0. {
            stats.percent = 100. * done / stats.bytes;
        }
        stats
    }
    pub fn can_advance(&self, r: Report) -> bool {
        self.paused
            && self.blocked.is_none()
            && r.stage == Stage::ReportedComplete
            && r.advance
            && r.fault.is_none()
    }
    /// Resolve only an existing, user-authorized queue entry for optional display.
    pub fn preview_source(&self, id: u64) -> Option<PackageRef> {
        self.items.get(self.index(id).ok()?)?.authorized().cloned()
    }
    pub fn rows(&self) -> Vec<Row> {
        self.items.iter().map(|i| i.row.clone()).collect()
    }
    pub fn append(&mut self, files: Vec<PackageRef>) -> Result<usize> {
        let mut seen: HashSet<_> = self
            .items
            .iter()
            .filter_map(Item::authorized)
            .map(PackageRef::key)
            .collect();
        let files: Vec<_> = files.into_iter().filter(|f| seen.insert(f.key())).collect();
        if self.items.len() + files.len() > LIMIT
            || self.serial.saturating_add(files.len() as u64) > persistence::MAX_ID
        {
            return Err(Fault::Limit);
        }
        let added = files.len();
        for file in files {
            self.serial += 1;
            self.items.push(Item {
                row: Row {
                    historical: false,
                    id: self.serial,
                    meta: file.metadata().clone(),
                    status: Status::Pending,
                    percent: 0.,
                    elapsed_ms: 0,
                    fault: None,
                },
                source: ItemSource::Authorized(file.into()),
            });
        }
        if added > 0 {
            self.revision += 1;
        }
        Ok(added)
    }
    fn index(&self, id: u64) -> Result<usize> {
        self.items
            .iter()
            .position(|i| i.row.id == id)
            .ok_or(Fault::NoPackage)
    }
    pub fn edit(&mut self, op: Edit) -> Result<()> {
        match op {
            Edit::Clear if self.active.is_some() => return Err(Fault::Busy),
            Edit::Clear => self.items.clear(),
            Edit::ClearCompleted => self.items.retain(|i| {
                !matches!(
                    i.row.status,
                    Status::ReportedComplete | Status::UserVerified
                )
            }),
            Edit::Remove(ids) => {
                if self.active.is_some_and(|id| ids.contains(&id)) {
                    return Err(Fault::Busy);
                }
                self.items.retain(|i| !ids.contains(&i.row.id));
            }
            Edit::Move { id, target } => {
                if self.active == Some(id) || self.active == Some(target) {
                    return Err(Fault::Busy);
                }
                let a = self.index(id)?;
                let b = self.index(target)?;
                let item = self.items.remove(a);
                self.items.insert(b, item);
            }
            Edit::Retry(id) | Edit::Skip(id) => {
                if self.blocked != Some(id) {
                    return Err(Fault::Busy);
                }
                let idx = self.index(id)?;
                let row = &mut self.items[idx].row;
                if matches!(op, Edit::Retry(_)) {
                    row.status = Status::Pending;
                    row.fault = None;
                    row.percent = 0.;
                    row.elapsed_ms = 0;
                    let item = self.items.remove(idx);
                    self.items.insert(0, item);
                } else {
                    row.status = Status::Skipped;
                }
                self.blocked = None;
            }
        }
        if self.blocked.is_some_and(|id| self.index(id).is_err()) {
            self.blocked = None;
        }
        if !self.pending() {
            self.paused = false;
        }
        self.revision += 1;
        Ok(())
    }
    fn pending(&self) -> bool {
        self.next_pending().is_some()
    }
    // The revision ties an explicit Start or Continue to the order the user reviewed.
    pub fn begin(&mut self, revision: u64, confirm: bool) -> Result<PackageRef> {
        if self.active.is_some() || self.blocked.is_some() || self.paused != confirm {
            return Err(Fault::Busy);
        }
        if revision != self.revision {
            return Err(Fault::NoPackage);
        }
        let item = self
            .items
            .iter_mut()
            .find(|i| matches!(i.row.status, Status::Pending | Status::RetryPending))
            .ok_or(Fault::NoPackage)?;
        let file = item.authorized().cloned().ok_or(Fault::NoPackage)?;
        self.active = Some(item.row.id);
        self.paused = false;
        self.stopping = false;
        item.row.status = Status::Transferring;
        self.revision += 1;
        Ok(file)
    }
    pub fn stop_after(&mut self) {
        self.stopping = self.active.is_some();
        self.paused = false;
        self.revision += 1;
    }
    pub fn update(&mut self, r: Report) {
        let Some(id) = self.active else { return };
        let idx = self.index(id).expect("active item is pinned");
        let row = &mut self.items[idx].row;
        row.percent = r.progress.map_or(0., |p| p.percent);
        row.elapsed_ms = r.elapsed_ms;
        row.fault = r.fault;
        row.status = match r.stage {
            Stage::ReportedComplete => Status::ReportedComplete,
            Stage::Stopped if r.fault == Some(Fault::Cancelled) => Status::Cancelled,
            Stage::Stopped => Status::Uncertain,
            Stage::Failed => match r.fault {
                Some(Fault::UnknownSubmission | Fault::Expired | Fault::DrainTimeout) => {
                    Status::Uncertain
                }
                Some(Fault::ConsoleError(_)) => Status::Failed,
                _ if r.task_id.is_some()
                    || r.connections.is_some()
                        && !matches!(r.fault, Some(Fault::Rejected | Fault::RejectedCode(_))) =>
                {
                    Status::Uncertain
                }
                _ => Status::Failed,
            },
            _ => return,
        };
        if row.status == Status::ReportedComplete {
            self.paused = !self.stopping && self.pending();
        } else {
            self.blocked = Some(id);
        }
        self.stopping = false;
        self.active = None;
        self.revision += 1;
    }
}
#[derive(Default, Serialize)]
pub struct Summary {
    pub verified: usize,
    pub completed: usize,
    pub total: usize,
    pub skipped: usize,
    pub bytes: f64,
    pub remaining: f64,
    pub percent: f64,
    pub finished_bytes: f64,
    pub finished_ms: u64,
}
