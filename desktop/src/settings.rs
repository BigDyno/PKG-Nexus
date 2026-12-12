use super::*;
use std::{io::Read, net::Ipv4Addr, path::Path};
#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    version: u8,
    pub(super) settings: Settings,
    pub(super) folder: Option<PathBuf>,
}
impl Default for Saved {
    fn default() -> Self {
        Self {
            version: 1,
            folder: None,
            settings: Settings {
                local: String::new(),
                ip: String::new(),
                port: 12801,
                profile: Profile::Rawblue,
                recursive: false,
                automatic: false,
                notify: false,
                diagnostics: false,
            },
        }
    }
}
fn valid_ip(ip: &str) -> bool {
    ip.is_empty() || ip.parse::<Ipv4Addr>().is_ok_and(|v| v.is_private())
}
impl Saved {
    pub(super) fn load(path: &Path) -> Option<Self> {
        let mut data = Vec::new();
        fs::File::open(path)
            .ok()?
            .take(32769)
            .read_to_end(&mut data)
            .ok()?;
        if data.len() > 32768 {
            return None;
        }
        let mut value: Self = serde_json::from_slice(&data).ok()?;
        let s = &mut value.settings;
        if value.version != 1 || s.port == 0 || !valid_ip(&s.local) || !valid_ip(&s.ip) {
            return None;
        }
        s.diagnostics = false;
        if value
            .folder
            .as_deref()
            .is_some_and(|p| nexus_engine::check_path(p).is_err())
        {
            value.folder = None;
        }
        Some(value)
    }
    pub(super) fn update(&mut self, mut change: Settings) {
        if !valid_ip(&change.ip) {
            change.ip.clone_from(&self.settings.ip);
        }
        if !valid_ip(&change.local) {
            change.local.clone_from(&self.settings.local);
        }
        if change.port == 0 {
            change.port = self.settings.port;
        }
        change.diagnostics = false;
        self.settings = change;
    }
    pub(super) fn write(&self, path: &Path) -> std::io::Result<()> {
        let mut temp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        serde_json::to_writer(&mut temp, self)?;
        temp.flush()?;
        temp.persist(path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_round_trip_and_validate_without_opening_last_folder() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut prefs = Saved {
            folder: Some(dir.path().join("no-such-directory")),
            ..Saved::default()
        };
        prefs.settings.ip = "192.168.0.4".into();
        prefs.settings.local = "192.168.0.8".into();
        prefs.settings.profile = Profile::Classic;
        prefs.settings.port = 12800;
        assert!(!prefs.settings.automatic);
        prefs.settings.automatic = true;
        prefs.settings.notify = true;
        prefs.settings.recursive = true;
        prefs.settings.diagnostics = true;
        prefs.write(&path).unwrap();
        let restored = Saved::load(&path).unwrap();
        assert!(restored.settings.automatic && restored.settings.notify);
        assert_eq!(restored.folder, prefs.folder);
        assert!(restored.settings.recursive && !restored.settings.diagnostics);
        assert_eq!(restored.settings.profile, Profile::Classic);
        assert_eq!(restored.settings.port, 12800);
        assert_eq!(restored.settings.local, "192.168.0.8");
        assert_eq!(restored.settings.ip, "192.168.0.4");
        prefs.version = 2;
        prefs.write(&path).unwrap();
        assert!(Saved::load(&path).is_none());
        prefs.version = 1;
        prefs.settings.port = 0;
        prefs.write(&path).unwrap();
        assert!(Saved::load(&path).is_none());
        prefs.settings.port = 12801;
        prefs.settings.ip = "8.8.8.8".into();
        prefs.write(&path).unwrap();
        assert!(Saved::load(&path).is_none());
        fs::write(&path, b"{").unwrap();
        assert!(Saved::load(&path).is_none());
    }
}
