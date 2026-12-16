//! Inert historical records only. No conversion back to Queue or PackageRef.
//! Storage and UI must treat all observations, including paths, as untrusted.
use super::{Queue, Status};
use crate::{Fault, Profile, check_path, scan::LIMIT};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    net::Ipv4Addr,
    path::{Path, PathBuf},
};

pub const MAX_BYTES: usize = 64 * 1024 * 1024;
const VERSION: u32 = 1;
// Row IDs cross the existing numeric JavaScript boundary. Other u64s stay in Rust.
pub(super) const MAX_ID: u64 = (1 << 53) - 1;

#[derive(Debug, PartialEq, Eq)]
pub enum Invalid {
    Size,
    Format,
    Version(u64),
    Inconsistent,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Destination {
    pub profile: Profile,
    pub local: Ipv4Addr,
    pub remote: Ipv4Addr,
    pub port: u16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum AttemptPhase {
    Intent,
    SubmissionUnknown,
    Accepted,
    Tracking,
    Draining,
    Stopping,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Attempt {
    pub number: u32,
    pub phase: AttemptPhase,
    pub destination: Destination,
    pub submitted_at_ms: u64,
    pub task_id: Option<u32>,
    pub received: Option<u64>,
    pub total: Option<u64>,
}

impl Attempt {
    fn valid(&self) -> bool {
        let d = &self.destination;
        self.number > 0
            && d.port != 0
            && d.local != d.remote
            && d.local.is_private()
            && d.remote.is_private()
            && self.task_id.is_none()
                == matches!(
                    self.phase,
                    AttemptPhase::Intent | AttemptPhase::SubmissionUnknown
                )
            && self.task_id.is_none_or(|n| n <= i32::MAX as u32)
            && (self.task_id.is_some() || (self.received.is_none() && self.total.is_none()))
            && self.total != Some(0)
            && self.received.zip(self.total).is_none_or(|(r, t)| r <= t)
    }
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub id: u64,
    pub source: Source,
    pub name: String,
    pub size: u64,
    pub content_id: String,
    pub category: Option<String>,
    pub status: Status,
    pub percent: f64,
    pub elapsed_ms: u64,
    pub fault: Option<Fault>,
    pub attempt: Option<Attempt>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    // Encoded OS units avoid lossy Unicode conversions, including lone surrogates.
    #[cfg_attr(windows, serde(rename = "path_utf16le"))]
    #[cfg_attr(unix, serde(rename = "path_unix"))]
    path: String,
    pub identity: (u64, u64, u64),
    pub modified_ns_since_1601: u128,
    pub header: String,
}

#[cfg(windows)]
fn encode_path(path: &Path) -> String {
    use std::os::windows::ffi::OsStrExt;
    STANDARD.encode(
        path.as_os_str()
            .encode_wide()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    )
}

#[cfg(unix)]
fn encode_path(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    STANDARD.encode(path.as_os_str().as_bytes())
}

impl Source {
    /// Display/comparison only. Never grants access to the named file.
    pub fn historical_path(&self) -> Option<PathBuf> {
        if self.path.len() > 21848 {
            return None;
        }
        let bytes = STANDARD.decode(&self.path).ok()?;
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStringExt;
            let (pairs, tail) = bytes.as_chunks::<2>();
            if !tail.is_empty() {
                return None;
            }
            let wide: Vec<_> = pairs.iter().copied().map(u16::from_le_bytes).collect();
            Some(std::ffi::OsString::from_wide(&wide).into())
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStringExt;
            Some(std::ffi::OsString::from_vec(bytes).into())
        }
    }
}

impl Record {
    fn valid(&self) -> bool {
        let Some(path) = self.source.historical_path() else {
            return false;
        };
        let mut header = [0u8; 0x438];
        self.id > 0
            && self.id <= MAX_ID
            && check_path(&path).is_ok()
            && path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("pkg"))
            && crate::package::display_name(&path).as_ref() == Ok(&self.name)
            && self.source.modified_ns_since_1601 <= u128::from(u64::MAX) * 100
            && self.source.header.len() == 1440
            && STANDARD.decode_slice(&self.source.header, &mut header) == Ok(header.len())
            && self.size >= 0x440
            && self.size <= i64::MAX as u64
            && crate::package::header_id(&header, self.size) == Ok(self.content_id.as_bytes())
            && self
                .category
                .as_ref()
                .is_none_or(|c| c.len() <= 8 && c.bytes().all(|b| b.is_ascii_alphanumeric()))
            && (0.0..=100.0).contains(&self.percent)
            && self.attempt.as_ref().is_none_or(Attempt::valid)
    }
}

// Limit the sequence while parsing, before materializing an oversized collection.
fn records<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Record>, D::Error> {
    struct Rows;
    impl<'de> serde::de::Visitor<'de> for Rows {
        type Value = Vec<Record>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("bounded queue")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let mut rows = Vec::new();
            while let Some(row) = seq.next_element()? {
                if rows.len() == LIMIT {
                    return Err(serde::de::Error::custom("queue limit"));
                }
                rows.push(row);
            }
            Ok(rows)
        }
    }
    d.deserialize_seq(Rows)
}

#[derive(Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Data {
    schema_version: u32,
    generation: u64,
    last_id: u64,
    active: Option<u64>,
    blocked: Option<u64>,
    #[serde(deserialize_with = "records")]
    items: Vec<Record>,
}

#[derive(Debug, PartialEq)]
pub struct Snapshot(Data);

impl Snapshot {
    /// Caller assigns the generation before dispatch to a storage worker.
    pub fn capture(
        queue: &Queue,
        generation: u64,
        mut attempt: impl FnMut(u64) -> Option<Attempt>,
    ) -> Result<Self, Invalid> {
        let mut items = Vec::with_capacity(queue.items.len());
        let epoch = std::time::UNIX_EPOCH - std::time::Duration::from_secs(11_644_473_600);
        for item in &queue.items {
            let row = &item.row;
            let fingerprint = &item.file.fingerprint;
            items.push(Record {
                id: row.id,
                source: Source {
                    path: encode_path(item.file.source_path()),
                    identity: fingerprint.identity,
                    modified_ns_since_1601: fingerprint
                        .modified
                        .duration_since(epoch)
                        .map_err(|_| Invalid::Inconsistent)?
                        .as_nanos(),
                    header: STANDARD.encode(fingerprint.header),
                },
                name: row.meta.name.clone(),
                size: row.meta.size,
                category: row.meta.category.clone(),
                content_id: row.meta.content_id.clone(),
                status: row.status,
                percent: row.percent,
                elapsed_ms: row.elapsed_ms,
                fault: row.fault,
                attempt: attempt(row.id),
            });
        }
        Self::validated(Data {
            schema_version: VERSION,
            generation,
            last_id: queue.serial,
            active: queue.active,
            blocked: queue.blocked,
            items,
        })
    }

    fn validated(data: Data) -> Result<Self, Invalid> {
        let mut ids = HashSet::new();
        if data.schema_version != VERSION
            || data.items.len() > LIMIT
            || data.generation == 0
            || data.last_id > MAX_ID
            || (data.active.is_some() && data.blocked.is_some())
            || data.items.iter().any(|r| {
                !ids.insert(r.id)
                    || r.id > data.last_id
                    || !r.valid()
                    || (data.active == Some(r.id)) != (r.status == Status::Transferring)
                    || (data.blocked == Some(r.id))
                        != matches!(
                            r.status,
                            Status::Uncertain | Status::Failed | Status::Cancelled
                        )
            })
            || data
                .active
                .or(data.blocked)
                .is_some_and(|id| !ids.contains(&id))
        {
            return Err(Invalid::Inconsistent);
        }
        Ok(Self(data))
    }

    pub fn generation(&self) -> u64 {
        self.0.generation
    }
    pub fn items(&self) -> &[Record] {
        &self.0.items
    }
    pub fn last_id(&self) -> u64 {
        self.0.last_id
    }
    pub fn active(&self) -> Option<u64> {
        self.0.active
    }
    pub fn blocked(&self) -> Option<u64> {
        self.0.blocked
    }

    pub fn encode(&self) -> Result<Vec<u8>, Invalid> {
        let bytes = serde_json::to_vec(&self.0).map_err(|_| Invalid::Format)?;
        if bytes.len() > MAX_BYTES {
            return Err(Invalid::Size);
        }
        Ok(bytes)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, Invalid> {
        if bytes.len() > MAX_BYTES {
            return Err(Invalid::Size);
        }
        #[derive(Deserialize)]
        struct Version {
            schema_version: u64,
        }
        let version: Version = serde_json::from_slice(bytes).map_err(|_| Invalid::Format)?;
        if version.schema_version != u64::from(VERSION) {
            return Err(Invalid::Version(version.schema_version));
        }
        Self::validated(serde_json::from_slice(bytes).map_err(|_| Invalid::Format)?)
    }
}
