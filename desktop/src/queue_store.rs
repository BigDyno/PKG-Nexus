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
}

impl Review {
    /// Only an intact primary (or a completely new store) can anchor a write.
    /// In particular, never resolve an interrupted clear in favor of old rows.
    pub fn committed_generation(&self) -> Result<u64, Error> {
        use Evidence::{Historical, Missing};
        match (&self.primary, &self.backup) {
            (Missing, Missing) => Ok(0),
            (Historical(p), Missing) => Ok(p.generation()),
            (Historical(p), Historical(b)) if b.generation() < p.generation() || p == b => {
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

fn read(path: &Path) -> io::Result<Evidence> {
    let file = match open_local(path, false) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Evidence::Missing),
        result => result?,
    };
    if file.metadata()?.len() > MAX_BYTES as u64 {
        return Ok(Evidence::Invalid(Invalid::Size));
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    Ok(match Snapshot::decode(&bytes) {
        Ok(snapshot) => Evidence::Historical(snapshot),
        Err(error) => Evidence::Invalid(error),
    })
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
        Ok(Review {
            primary: read(&self.dir.join("queue.json"))?,
            backup: read(&self.dir.join("queue.json.bak"))?,
        })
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
