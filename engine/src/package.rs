use crate::{Fault, Result};
use serde::Serialize;
use std::{
    fs::{File, OpenOptions},
    io::{self, Read},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

#[derive(Clone, Serialize)]
pub struct Metadata {
    pub name: String,
    pub size: u64,
    pub content_id: String,
    pub category: Option<String>,
}

#[derive(Clone)]
pub struct Package {
    file: Arc<File>,
    pub(crate) meta: Metadata,
    fingerprint: Fingerprint,
}

impl Package {
    pub fn metadata(&self) -> &Metadata {
        &self.meta
    }

    pub(crate) fn header(&self) -> &[u8] {
        &self.fingerprint.header
    }

    // A single patch image must account for the entire file after promotion.
    // A malformed or unfamiliar layout only disables the alternate count.
    pub(crate) fn patch_offset(&self) -> Option<u64> {
        let h = self.header();
        let word = |i: usize| u32::from_be_bytes(h[i..i + 4].try_into().unwrap());
        let wide = |i: usize| u64::from_be_bytes(h[i..i + 8].try_into().unwrap());
        let flags = word(0x78);
        let offset = wide(0x410);
        let image = wide(0x418);
        let size = self.meta.size;
        // First/subsequent patch, excluding remasters and delta patches.
        let patch = flags & 0x4010_0000 != 0 && flags & 0x0140_0000 == 0;
        (word(0x74) == 0x1a
            && patch
            && word(0x404) == 1
            && wide(0x20) >= h.len() as u64
            && wide(0x28) > 0
            && wide(0x20).checked_add(wide(0x28)) == Some(offset)
            && u64::from(word(0x7c)) == offset
            && image > 0
            && offset.checked_add(image) == Some(size)
            && wide(0x420) == 0
            && wide(0x428) == size
            && wide(0x430) == size)
            .then_some(offset)
    }

    /// Keep the validated handle for the entire transfer. No request ever reopens a path.
    pub fn open(path: &Path) -> Result<Self> {
        #[cfg(test)]
        assert!(
            !crate::tests::FORBID_QUEUE_IO.get(),
            "package open during decode"
        );
        if !path.is_absolute()
            || !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("pkg"))
        {
            return Err(Fault::FileType);
        }
        check_path(path)?;
        let _parents = guard_dirs(path.parent().ok_or(Fault::FileType)?)?;
        let mut options = OpenOptions::new();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(1).custom_flags(0x00200000); // READ, OPEN_REPARSE_POINT
        }
        #[cfg(unix)]
        if std::fs::symlink_metadata(path)
            .map_err(|_| Fault::FileAccess)?
            .is_symlink()
        {
            return Err(Fault::FileType);
        }
        let mut file = options
            .read(true)
            .open(path)
            .map_err(|_| Fault::FileAccess)?;
        let attrs = file.metadata().map_err(|_| Fault::FileAccess)?;
        reject_link(&attrs)?;
        let size = attrs.len();
        if !attrs.is_file() || size < 0x440 {
            return Err(Fault::Header);
        }
        let mut h = [0u8; 0x438];
        file.read_exact(&mut h).map_err(|_| Fault::FileAccess)?;
        let id = header_id(&h, size)?;
        let name = display_name(path)?;
        Ok(Self {
            fingerprint: Fingerprint {
                identity: identity(&file)?,
                modified: attrs.modified().map_err(|_| Fault::FileAccess)?,
                header: h,
            },
            file: Arc::new(file),
            meta: Metadata {
                name,
                size,
                content_id: String::from_utf8_lossy(id).into_owned(),
                category: None,
            },
        })
    }
}

pub(crate) fn header_id(h: &[u8; 0x438], size: u64) -> Result<&[u8]> {
    let word = |i: usize| u32::from_be_bytes(h[i..i + 4].try_into().unwrap()) as u64;
    let count = word(0x10);
    let table = word(0x18);
    let declared = u64::from_be_bytes(h[0x430..].try_into().unwrap());
    let id = &h[0x40..0x64];
    if &h[..4] != b"\x7fCNT"
        || !(1..=65536).contains(&count)
        || table < 0x438
        || table + 32 * count > size
        || declared != size
        || id[6] != b'-'
        || id[16] != b'_'
        || id[19] != b'-'
        || !id
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err(Fault::Header);
    }
    Ok(id)
}

pub(crate) fn display_name(path: &Path) -> Result<String> {
    Ok(path
        .file_name()
        .ok_or(Fault::FileType)?
        .to_string_lossy()
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(255)
        .collect())
}

impl Package {
    pub(crate) fn read(&self, offset: u64, count: usize) -> io::Result<Vec<u8>> {
        let mut data = vec![0; count];
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_read(&*self.file, &mut data, offset)?;
        #[cfg(unix)]
        let n = std::os::unix::fs::FileExt::read_at(&*self.file, &mut data, offset)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        data.truncate(n);
        Ok(data)
    }
}

/// Diagnose only an already authorized source. Never follow an ancestor link.
pub fn missing_source(path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    let Ok(_pins) = guard_dirs(parent) else {
        return false;
    };
    std::fs::symlink_metadata(path).is_err_and(|e| e.kind() == io::ErrorKind::NotFound)
}

// Lexical only. Also usable for checking stored folder preferences without I/O.
pub fn check_path(path: &Path) -> Result<()> {
    if !path.is_absolute() || path.as_os_str().len() > 8192 || path.components().count() > 96 {
        return Err(Fault::FileType);
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return Err(Fault::FileType);
        };
        match prefix.kind() {
            Prefix::Disk(_) | Prefix::VerbatimDisk(_) => {}
            Prefix::UNC(host, share) | Prefix::VerbatimUNC(host, share) => {
                for part in [host, share] {
                    let text = part.to_string_lossy();
                    if text.is_empty()
                        || text.ends_with([' ', '.'])
                        || text.contains(['@', ':', '/', '\\'])
                    {
                        return Err(Fault::FileType);
                    }
                }
                if ["pipe", "mailslot", "DavWWWRoot"]
                    .iter()
                    .any(|s| share.eq_ignore_ascii_case(s))
                {
                    return Err(Fault::FileType);
                }
            }
            _ => return Err(Fault::FileType),
        }
    }
    for c in path.components() {
        match c {
            Component::CurDir | Component::ParentDir => return Err(Fault::FileType),
            Component::Normal(s) => {
                let part = s.to_string_lossy();
                let base = part
                    .split('.')
                    .next()
                    .unwrap_or_default()
                    .trim_end()
                    .to_ascii_uppercase();
                if part.ends_with([' ', '.'])
                    || part.contains([':', '\\', '/', '\0'])
                    || matches!(
                        base.as_str(),
                        "NUL" | "AUX" | "PRN" | "CON" | "CONIN$" | "CONOUT$"
                    )
                    || (base.starts_with("COM") || base.starts_with("LPT"))
                        && base.chars().count() == 4
                        && base.ends_with([
                            '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', '¹', '²', '³',
                        ])
                {
                    return Err(Fault::FileType);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub(crate) fn reject_link(m: &std::fs::Metadata) -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err(Fault::FileType);
        }
    }
    if m.is_symlink() {
        return Err(Fault::FileType);
    }
    Ok(())
}

// Walk from the root down, opening the reparse point itself. On Windows deny
// delete sharing while traversing so an ancestor cannot be swapped for a link.
pub(crate) fn guard_dirs(dir: &Path) -> Result<Vec<File>> {
    check_path(dir)?;
    let mut guards = Vec::new();
    let parents: Vec<_> = dir.ancestors().filter(|p| p.is_absolute()).collect();
    for p in parents.into_iter().rev() {
        let mut opts = OpenOptions::new();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            opts.access_mode(0x80)
                .share_mode(3)
                .custom_flags(0x02200000);
        }
        #[cfg(unix)]
        {
            reject_link(&std::fs::symlink_metadata(p).map_err(|_| Fault::FileAccess)?)?;
            opts.read(true);
        }
        let file = opts.open(p).map_err(|_| Fault::FileAccess)?;
        let m = file.metadata().map_err(|_| Fault::FileAccess)?;
        reject_link(&m)?;
        if !m.is_dir() {
            return Err(Fault::FileType);
        }
        guards.push(file);
    }
    Ok(guards)
}

/// Pin every component of an existing application data directory. Unlike
/// package inputs, persistence must never traverse a share or mapped drive.
pub fn pin_local_directory(dir: &Path) -> Result<Vec<File>> {
    check_path(dir)?;
    #[cfg(windows)]
    {
        use std::path::Prefix;
        use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, QueryDosDeviceW};
        let Some(Component::Prefix(prefix)) = dir.components().next() else {
            return Err(Fault::FileType);
        };
        let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
            return Err(Fault::FileType);
        };
        let drive = [letter as u16, 58, 0];
        let root = [letter as u16, 58, 92, 0];
        let mut target = [0u16; 1024];
        // SAFETY: terminated input strings and writable buffer of the supplied length.
        let count =
            unsafe { QueryDosDeviceW(drive.as_ptr(), target.as_mut_ptr(), target.len() as u32) };
        let device = String::from_utf16_lossy(&target[..count as usize]);
        let volume = device.split('\0').next().unwrap_or_default();
        if !volume.strip_prefix(r"\Device\HarddiskVolume").is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
            // SAFETY: root is a terminated drive root string. DRIVE_FIXED = 3.
            || unsafe { GetDriveTypeW(root.as_ptr()) } != 3
        {
            return Err(Fault::FileType);
        }
    }
    guard_dirs(dir)
}

#[cfg(windows)]
fn identity(file: &File) -> Result<(u64, u64, u64)> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{
        BY_HANDLE_FILE_INFORMATION, GetFileInformationByHandle,
    };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: file owns the live handle and info is a writable output buffer.
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(Fault::FileAccess);
    }
    let pair = |hi: u32, lo: u32| ((hi as u64) << 32) | lo as u64;
    Ok((
        info.dwVolumeSerialNumber as u64,
        pair(info.nFileIndexHigh, info.nFileIndexLow),
        pair(
            info.ftCreationTime.dwHighDateTime,
            info.ftCreationTime.dwLowDateTime,
        ),
    ))
}
#[cfg(unix)]
fn identity(file: &File) -> Result<(u64, u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = file.metadata().map_err(|_| Fault::FileAccess)?;
    Ok((m.dev(), m.ino(), m.ctime_nsec() as u64))
}

#[derive(Clone, PartialEq)]
pub(crate) struct Fingerprint {
    pub(crate) identity: (u64, u64, u64),
    pub(crate) modified: std::time::SystemTime,
    pub(crate) header: [u8; 0x438],
}

#[derive(Clone)]
pub struct PackageRef {
    path: PathBuf,
    pub(crate) fingerprint: Fingerprint,
    pub(crate) meta: Metadata,
}
impl PackageRef {
    pub fn inspect(path: &Path) -> Result<Self> {
        let mut p = Package::open(path)?;
        // Keep classification independent of visible artwork and thumbnail eviction.
        p.meta.category = crate::preview::category(&p);
        Ok(Self {
            path: path.to_owned(),
            fingerprint: p.fingerprint,
            meta: p.meta,
        })
    }
    pub fn metadata(&self) -> &Metadata {
        &self.meta
    }
    /// Authorized source for the desktop's queue-scoped folder action.
    pub fn source_path(&self) -> &Path {
        &self.path
    }
    pub fn reopen(&self) -> Result<Package> {
        let p = Package::open(&self.path)?;
        if self.fingerprint != p.fingerprint || self.meta.size != p.meta.size {
            return Err(Fault::Changed);
        }
        Ok(p)
    }
    pub(crate) fn key(&self) -> String {
        path_key(&self.path)
    }
}

pub(crate) fn path_key(p: &Path) -> String {
    let normalized: PathBuf = p.components().collect();
    let s = normalized
        .to_string_lossy()
        .replace('/', "\\")
        .to_lowercase();
    if let Some(rest) = s.strip_prefix(r"\\?\unc\") {
        format!(r"\\{rest}")
    } else {
        s.trim_start_matches(r"\\?\").to_owned()
    }
}
