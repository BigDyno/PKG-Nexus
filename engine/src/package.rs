use crate::{Fault, Result};
use serde::Serialize;
use std::{
    fs::{File, OpenOptions},
    io::{self, Read},
    path::Path,
    sync::Arc,
};

#[derive(Clone, Serialize)]
pub struct Metadata {
    pub name: String,
    pub size: u64,
    pub content_id: String,
}

#[derive(Clone)]
pub struct Package {
    file: Arc<File>,
    pub(crate) meta: Metadata,
}

impl Package {
    pub fn metadata(&self) -> &Metadata {
        &self.meta
    }

    /// Keep the validated handle for the entire selection. No request ever reopens a path.
    pub fn open(path: &Path) -> Result<Self> {
        if !path.is_absolute()
            || !path
                .extension()
                .is_some_and(|x| x.eq_ignore_ascii_case("pkg"))
        {
            return Err(Fault::FileType);
        }
        let mut options = OpenOptions::new();
        #[cfg(windows)]
        {
            use std::{
                os::windows::fs::OpenOptionsExt,
                path::{Component, Prefix},
            };
            let Some(Component::Prefix(prefix)) = path.components().next() else {
                return Err(Fault::FileType);
            };
            match prefix.kind() {
                Prefix::Disk(_) | Prefix::VerbatimDisk(_) => {}
                Prefix::UNC(host, share) | Prefix::VerbatimUNC(host, share)
                    if !host.is_empty()
                        && !host.to_string_lossy().contains('@')
                        && !share.is_empty()
                        && !share.eq_ignore_ascii_case("pipe")
                        && !share.eq_ignore_ascii_case("mailslot")
                        && !share.eq_ignore_ascii_case("DavWWWRoot") => {}
                _ => return Err(Fault::FileType),
            }
            if path
                .components()
                .any(|c| matches!(c,Component::Normal(s) if s.to_string_lossy().contains(':')))
            {
                return Err(Fault::FileType);
            }
            options.share_mode(1); // FILE_SHARE_READ
        }
        let mut file = options
            .read(true)
            .open(path)
            .map_err(|_| Fault::FileAccess)?;
        let attrs = file.metadata().map_err(|_| Fault::FileAccess)?;
        let size = attrs.len();
        if !attrs.is_file() || size < 0x440 {
            return Err(Fault::Header);
        }
        let mut h = [0u8; 0x438];
        file.read_exact(&mut h).map_err(|_| Fault::FileAccess)?;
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
        let name = path
            .file_name()
            .ok_or(Fault::FileType)?
            .to_string_lossy()
            .chars()
            .filter(|c| {
                !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            .take(255)
            .collect();
        Ok(Self {
            file: Arc::new(file),
            meta: Metadata {
                name,
                size,
                content_id: String::from_utf8_lossy(id).into_owned(),
            },
        })
    }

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
