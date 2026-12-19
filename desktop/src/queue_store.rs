//! Blocking single-owner store. Use only on a dedicated worker with a trusted,
//! local application directory. No queue/user data selects a storage path.
use nexus_engine::queue::persistence::{Invalid, MAX_BYTES, Snapshot};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;

#[derive(Debug)]
pub enum Evidence {
    Missing,
    Historical(Snapshot),
    Invalid(Invalid),
}

#[derive(Debug)]
pub struct Review {
    pub primary: Evidence,
    pub backup: Evidence,
    counters: (u64, u64),
}

impl Review {
    /// Only an intact primary (or a completely new store) can anchor a write.
    /// In particular, never resolve an interrupted clear in favor of old rows.
    pub fn committed_generation(&self) -> Result<u64, Error> {
        use Evidence::{Historical, Missing};
        match (&self.primary, &self.backup) {
            (Missing, Missing) => Ok(0),
            (Historical(p), Missing) => Ok(p.generation()),
            (Historical(p), Historical(b))
                if (b.generation() < p.generation() && b.last_id() <= p.last_id()) || p == b =>
            {
                Ok(p.generation())
            }
            _ => Err(Error::NeedsReview),
        }
    }
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Invalid(Invalid),
    NeedsReview,
    Stale,
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

pub struct Store {
    _lock: File,
    _ancestors: Vec<File>,
    dir: PathBuf,
    observed: u64,
}

fn open_local(path: &Path, lock: bool) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(lock).create(lock);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // OPEN_REPARSE_POINT. Deny sharing/deletion of the stable lock file.
        options.custom_flags(0x00200000);
        if lock {
            options.share_mode(0);
        }
    }
    let file = options.open(path)?;
    let meta = file.metadata()?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
    }
    if !meta.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    Ok(file)
}

fn raw(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let file = match open_local(path, false) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

fn evidence(bytes: Option<&[u8]>) -> Evidence {
    match bytes.map(Snapshot::decode) {
        None => Evidence::Missing,
        Some(Ok(s)) => Evidence::Historical(s),
        Some(Err(e)) => Evidence::Invalid(e),
    }
}

/// Kept on the owning worker. Byte equality distinguishes two corrupt files
/// that would otherwise have identical error codes.
#[derive(PartialEq)]
pub struct Originals([Option<Vec<u8>>; 2]);

impl Originals {
    pub fn review(&self) -> Review {
        let mut counters = (0u64, 0u64);
        let mut inspect = |bytes: Option<&[u8]>| {
            let slot = evidence(bytes);
            if matches!(slot, Evidence::Invalid(_))
                && let Some((generation, serial)) = bytes.and_then(Snapshot::recovery_limits)
            {
                counters.0 = counters.0.max(generation);
                counters.1 = counters.1.max(serial);
            }
            slot
        };
        Review {
            primary: inspect(self.0[0].as_deref()),
            backup: inspect(self.0[1].as_deref()),
            counters,
        }
    }
}

impl Review {
    pub fn limits(&self) -> (u64, u64) {
        let mut max = self.counters;
        for slot in [&self.primary, &self.backup] {
            if let Evidence::Historical(s) = slot {
                max.0 = max.0.max(s.generation());
                max.1 = max.1.max(s.last_id());
            }
        }
        max
    }

    pub fn protected(&self) -> bool {
        self.limits().0 == u64::MAX
            || [&self.primary, &self.backup]
                .iter()
                .any(|s| matches!(s, Evidence::Invalid(Invalid::Version(_) | Invalid::Size)))
    }
}

fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut temp = NamedTempFile::new_in(path.parent().unwrap())?;
    temp.write_all(bytes)?;
    temp.flush()?;
    temp.as_file().sync_all()?;
    let file = temp.persist(path).map_err(|e| e.error)?;
    file.sync_all()?;
    #[cfg(unix)]
    File::open(path.parent().unwrap())?.sync_all()?;
    Ok(())
}

impl Store {
    /// Only the Tauri per-user directory is a production storage root.
    /// Pin its existing parent before creating the leaf, then overlap pins.
    pub fn application(dir: &Path) -> io::Result<Self> {
        if dir.file_name() != Some(std::ffi::OsStr::new("local.pkgnexus.desktop")) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let parent = dir.parent().ok_or(io::ErrorKind::InvalidInput)?;
        let _pins = nexus_engine::pin_local_directory(parent)
            .map_err(|_| io::ErrorKind::PermissionDenied)?;
        match std::fs::create_dir(dir) {
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => (),
            result => result?,
        }
        Self::open(dir)
    }

    pub fn open(dir: &Path) -> io::Result<Self> {
        if !dir.is_absolute() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let ancestors =
            nexus_engine::pin_local_directory(dir).map_err(|_| io::ErrorKind::PermissionDenied)?;
        let lock = open_local(&dir.join("queue.lock"), true)?;
        lock.try_lock().map_err(io::Error::from)?;
        Ok(Self {
            _lock: lock,
            _ancestors: ancestors,
            dir: dir.to_owned(),
            observed: 0,
        })
    }

    /// Inspect the slots independently. Never silently promote a backup.
    pub fn inspect(&self) -> io::Result<Review> {
        Ok(self.originals()?.review())
    }

    pub fn originals(&self) -> io::Result<Originals> {
        Ok(Originals([
            raw(&self.dir.join("queue.json"))?,
            raw(&self.dir.join("queue.json.bak"))?,
        ]))
    }

    /// Resolve a reviewed decision or a proven settled queue under the existing lock.
    pub fn resolve(
        &mut self,
        old: &Originals,
        next: &Snapshot,
        archive: bool,
    ) -> Result<(), Error> {
        self.resolve_with(old, next, archive, replace)
    }

    fn resolve_with(
        &mut self,
        old: &Originals,
        next: &Snapshot,
        archive: bool,
        mut write: impl FnMut(&Path, &[u8]) -> io::Result<()>,
    ) -> Result<(), Error> {
        let review = old.review();
        let (generation, last_id) = review.limits();
        if review.protected()
            || next.generation() <= generation.max(self.observed)
            || next.last_id() < last_id
            || self.originals()? != *old
        {
            return Err(Error::NeedsReview);
        }
        if !archive && review.committed_generation().is_ok() {
            return self.save(next);
        }
        let bytes = next.encode().map_err(Error::Invalid)?;
        let names = ["queue.json", "queue.json.bak"];
        // Keep the archive even if a later write or sync fails.
        let dir = tempfile::Builder::new()
            .prefix("queue-history-")
            .tempdir_in(&self.dir)?
            .keep();
        let _pins = nexus_engine::pin_local_directory(&dir).map_err(|_| Error::NeedsReview)?;
        for (name, slot) in names.iter().zip(&old.0) {
            if let Some(data) = slot {
                replace(&dir.join(name), data)?;
                if raw(&dir.join(name))?.as_ref() != Some(data) {
                    return Err(Error::NeedsReview);
                }
            }
        }
        if self.originals()? != *old {
            return Err(Error::NeedsReview);
        }
        // A newer backup paired with the old primary is a blocking conflict.
        write(&self.dir.join(names[1]), &bytes)?;
        if raw(&self.dir.join(names[0]))? != old.0[0]
            || raw(&self.dir.join(names[1]))?.as_ref() != Some(&bytes)
        {
            return Err(Error::NeedsReview);
        }
        write(&self.dir.join(names[0]), &bytes)?;
        self.observed = next.generation();
        Ok(())
    }

    pub fn save(&mut self, next: &Snapshot) -> Result<(), Error> {
        self.commit(next, replace)
    }

    fn commit(
        &mut self,
        next: &Snapshot,
        mut write: impl FnMut(&Path, &[u8]) -> io::Result<()>,
    ) -> Result<(), Error> {
        let review = self.inspect()?;
        let committed = review.committed_generation()?;
        if committed < self.observed {
            return Err(Error::NeedsReview);
        }
        self.observed = committed;
        if next.generation() <= committed {
            return Err(Error::Stale);
        }
        let bytes = next.encode().map_err(Error::Invalid)?;
        let backup = self.dir.join("queue.json.bak");
        // Clear the backup first. A crash between the replacements leaves a
        // newer empty backup and an older primary, so subsequent writes fail closed.
        if next.items().is_empty() {
            write(&backup, &bytes)?;
        } else if let Evidence::Historical(old) = review.primary {
            write(&backup, &old.encode().map_err(Error::Invalid)?)?;
        }
        write(&self.dir.join("queue.json"), &bytes)?;
        self.observed = next.generation();
        Ok(())
    }
}

#[cfg(test)]
mod tests;
