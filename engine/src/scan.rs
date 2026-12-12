//! Synchronous, single-worker discovery. Call only on a blocking worker.
use crate::{
    Fault, PackageRef, check_path,
    package::{guard_dirs, path_key, reject_link},
};
use serde::Serialize;
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

pub const LIMIT: usize = 2048;
const MAX_DIRS: usize = 4096;
const MAX_VISITS: usize = 100_000;
#[derive(Default, Clone, Copy, Serialize)]
pub struct Counts {
    pub visited: usize,
    pub found: usize,
    pub skipped: usize,
    pub duplicates: usize,
    pub limited: bool,
    pub cancelled: bool,
}
#[derive(Serialize)]
pub struct Candidate {
    pub name: String,
    pub fault: Option<Fault>,
    #[serde(skip)]
    pub file: Option<PackageRef>,
}
#[derive(Default)]
pub struct Discovery {
    pub direct: Vec<PackageRef>,
    pub results: Vec<Candidate>,
    pub folder: Option<PathBuf>,
    pub counts: Counts,
}
fn is_pkg(p: &Path) -> bool {
    p.extension().is_some_and(|s| s.eq_ignore_ascii_case("pkg"))
}
fn classify(p: &Path) -> crate::Result<bool> {
    check_path(p)?;
    let _parents = p.parent().map(guard_dirs).transpose()?;
    let attrs = fs::symlink_metadata(p).map_err(|_| Fault::FileAccess)?;
    reject_link(&attrs)?;
    Ok(attrs.is_dir())
}
impl Discovery {
    fn consider(&mut self, p: &Path, seen: &mut HashSet<String>, direct: bool) {
        if !is_pkg(p) {
            if direct {
                self.counts.skipped += 1;
            }
            return;
        }
        if !seen.insert(path_key(p)) {
            self.counts.duplicates += 1;
            return;
        }
        self.counts.found += 1;
        let pkg = PackageRef::inspect(p);
        if pkg.is_err() {
            self.counts.skipped += 1;
        }
        if direct {
            if let Ok(file) = pkg {
                self.direct.push(file);
            } else {
                self.results.push(candidate(p, pkg));
            }
        } else {
            self.results.push(candidate(p, pkg));
        }
    }
}
fn candidate(p: &Path, r: crate::Result<PackageRef>) -> Candidate {
    let name = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(255)
        .collect();
    Candidate {
        name,
        fault: r.as_ref().err().copied(),
        file: r.ok(),
    }
}

pub fn discover(
    inputs: Vec<PathBuf>,
    recursive: bool,
    mut cancelled: impl FnMut(Counts) -> bool,
) -> Discovery {
    let mut out = Discovery::default();
    let mut seen = HashSet::new();
    let mut dirs = Vec::new();
    let mut visited = HashSet::new();
    out.counts.limited = inputs.len() > LIMIT;
    for p in inputs.into_iter().take(LIMIT) {
        if cancelled(out.counts) {
            out.counts.cancelled = true;
            return out;
        }
        out.counts.visited += 1;
        match classify(&p) {
            Ok(true) => {
                out.folder = Some(p.clone());
                dirs.push(p);
            }
            Ok(false) => out.consider(&p, &mut seen, true),
            Err(_) => out.counts.skipped += 1,
        }
    }
    'walk: while let Some(dir) = dirs.pop() {
        if cancelled(out.counts) {
            out.counts.cancelled = true;
            break;
        }
        if !visited.insert(path_key(&dir)) {
            continue;
        }
        let Ok(_guard) = guard_dirs(&dir) else {
            out.counts.skipped += 1;
            continue;
        };
        let Ok(entries) = fs::read_dir(&dir) else {
            out.counts.skipped += 1;
            continue;
        };
        for entry in entries {
            if cancelled(out.counts) {
                out.counts.cancelled = true;
                break 'walk;
            }
            if out.counts.visited >= MAX_VISITS || out.counts.found >= LIMIT {
                out.counts.limited = true;
                break 'walk;
            }
            out.counts.visited += 1;
            let Ok(entry) = entry else {
                out.counts.skipped += 1;
                continue;
            };
            let Ok(attrs) = entry.metadata() else {
                out.counts.skipped += 1;
                continue;
            };
            if reject_link(&attrs).is_err() {
                out.counts.skipped += 1;
                continue;
            }
            if attrs.is_dir() {
                if recursive {
                    if dirs.len() + visited.len() >= MAX_DIRS || check_path(&entry.path()).is_err()
                    {
                        out.counts.limited = true;
                        continue;
                    }
                    dirs.push(entry.path());
                }
            } else if attrs.is_file() {
                out.consider(&entry.path(), &mut seen, false);
            }
        }
    }
    out
}
