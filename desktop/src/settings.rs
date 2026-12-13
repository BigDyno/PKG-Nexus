use super::*;
use std::{io::Read, net::Ipv4Addr, path::Path};
#[derive(Serialize, Deserialize)]
struct Endpoint {
    local: Ipv4Addr,
    ip: Ipv4Addr,
    port: u16,
    profile: Profile,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Saved {
    version: u8,
    #[serde(default)]
    last_verified: Option<Endpoint>,
    #[serde(default)]
    pub(super) window: Option<Placement>,
    pub(super) settings: Settings,
    pub(super) folder: Option<PathBuf>,
}
impl Default for Saved {
    fn default() -> Self {
        Self {
            version: 1,
            last_verified: None,
            window: None,
            folder: None,
            settings: Settings {
                local: String::new(),
                ip: String::new(),
                port: 12801,
                profile: Profile::Rawblue,
                recursive: false,
                automatic: false,
                auto_check: true,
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
    pub(super) fn remember(&mut self, verified: &Settings) {
        if let (Ok(local), Ok(ip)) = (verified.local.parse(), verified.ip.parse()) {
            self.last_verified = Some(Endpoint {
                local,
                ip,
                port: verified.port,
                profile: verified.profile,
            });
        }
    }
    pub(super) fn remembered(&self) -> bool {
        self.last_verified.as_ref().is_some_and(|e| {
            self.settings.ip.parse() == Ok(e.ip)
                && self.settings.local.parse() == Ok(e.local)
                && self.settings.port == e.port
                && self.settings.profile == e.profile
        })
    }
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
        // Restore the destination, never session trust. Receiver::new checks today's subnet.
        if let Some(e) = &value.last_verified {
            if !e.local.is_private() || !e.ip.is_private() || e.local == e.ip || e.port == 0 {
                return None;
            }
            s.ip = e.ip.to_string();
            s.local = e.local.to_string();
            s.profile = e.profile;
            s.port = e.port;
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

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Placement {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    maximized: bool,
}
impl Placement {
    // Outer origin is in virtual desktop pixels. Client size is in logical pixels.
    fn fits(self, origin: (i32, i32), size: (u32, u32), scale: f64) -> bool {
        let dx = i64::from(self.x) - i64::from(origin.0);
        let dy = i64::from(self.y) - i64::from(origin.1);
        self.width >= 760
            && self.height >= 630
            && dx >= -16
            && dy >= -16
            && dx as f64 + f64::from(self.width) * scale <= f64::from(size.0)
            && dy as f64 + f64::from(self.height) * scale <= f64::from(size.1)
    }
    pub(super) fn restore(self, w: &tauri::WebviewWindow) -> tauri::Result<()> {
        for monitor in w.available_monitors()? {
            let area = monitor.work_area();
            if self.fits(
                (area.position.x, area.position.y),
                (area.size.width, area.size.height),
                monitor.scale_factor(),
            ) {
                w.set_position(tauri::PhysicalPosition::new(self.x, self.y))?;
                w.set_size(tauri::LogicalSize::new(self.width, self.height))?;
                if self.maximized {
                    w.maximize()?;
                }
                return Ok(());
            }
        }
        w.center()
    }
    pub(super) fn capture(
        w: &tauri::Window,
        previous: Option<Self>,
    ) -> tauri::Result<Option<Self>> {
        if w.is_minimized()? {
            return Ok(previous);
        }
        if w.is_maximized()? {
            return Ok(Some(Self {
                maximized: true,
                ..previous.unwrap_or(Self {
                    x: w.outer_position()?.x,
                    y: w.outer_position()?.y,
                    width: 760,
                    height: 630,
                    maximized: false,
                })
            }));
        }
        let pos = w.outer_position()?;
        let pixels = w.inner_size()?;
        // Windows can send the move before the maximized flag changes.
        if let Some(screen) = w.current_monitor()? {
            let area = screen.work_area();
            if pixels.width >= area.size.width && pos.y <= area.position.y {
                return Ok(previous);
            }
        }
        let size = pixels.to_logical::<u32>(w.scale_factor()?);
        Ok(Some(Self {
            x: pos.x,
            y: pos.y,
            width: size.width,
            height: size.height,
            maximized: false,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loads_frozen_v041_settings_with_window_and_queue_preferences() {
        // Independent of the current serializer, so field renames cannot silently pass.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(
            &path,
            br#"{
            "version":1,
            "window":{"x":12,"y":34,"width":1040,"height":750,"maximized":true},
            "settings":{"local":"192.168.1.8","ip":"192.168.1.9","port":12801,
                "profile":"Rawblue","recursive":true,"automatic":true,"notify":true},
            "folder":null
        }"#,
        )
        .unwrap();
        let saved = Saved::load(&path).unwrap();
        let window = saved.window.unwrap();
        assert_eq!(
            (window.x, window.y, window.width, window.height),
            (12, 34, 1040, 750)
        );
        assert!(window.maximized);
        let s = saved.settings;
        assert_eq!(s.profile, Profile::Rawblue);
        assert_eq!(s.ip, "192.168.1.9");
        assert!(s.auto_check);
        assert!(s.automatic && s.recursive && s.notify && !s.diagnostics);
    }
    #[test]
    fn remembered_endpoint_survives_form_edits_but_requires_live_validation() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut prefs = Saved::default();
        let mut verified = prefs.settings.clone();
        verified.ip = "192.168.2.8".into();
        verified.local = "192.168.2.7".into();
        verified.profile = Profile::Classic;
        verified.port = 12800;
        prefs.remember(&verified);
        prefs.settings.ip = "192.168.2.5".into();
        prefs.settings.auto_check = false;
        prefs.write(&path).unwrap();
        let restored = Saved::load(&path).unwrap();
        assert!(restored.remembered() && restored.settings.same_receiver(&verified));
        assert!(!restored.settings.auto_check);
        let model = Model {
            prefs: restored,
            ..Default::default()
        };
        assert!(model.verified.is_none());
        for bad in ["8.8.8.8", "192.168.2.7"] {
            verified.ip = bad.into();
            prefs.remember(&verified);
            prefs.write(&path).unwrap();
            assert!(Saved::load(&path).is_none());
        }
    }

    #[test]
    fn missing_interface_cannot_reconnect() {
        let mut s = Saved::default().settings;
        s.ip = "192.168.1.20".into();
        // No private adapter enumeration can return the unspecified address.
        s.local = "0.0.0.0".into();
        assert!(matches!(s.receiver(None), Err(Fault::Interface)));
    }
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
        let mut legacy = serde_json::to_value(&prefs).unwrap();
        legacy.as_object_mut().unwrap().remove("window");
        fs::write(&path, legacy.to_string()).unwrap();
        assert!(Saved::load(&path).unwrap().window.is_none());
        prefs.window = Some(Placement {
            x: -900,
            y: 20,
            width: 800,
            height: 650,
            maximized: true,
        });
        prefs.write(&path).unwrap();
        let placement = Saved::load(&path).unwrap().window.unwrap();
        assert!(placement.maximized && placement.fits((-1000, 0), (1000, 1000), 1.));
        assert!(!placement.fits((0, 0), (1920, 1080), 1.));
        assert!(!placement.fits((-1000, 0), (1000, 1000), 2.));
        for invalid in [
            Placement {
                width: 759,
                ..placement
            },
            Placement {
                height: 0,
                ..placement
            },
            Placement {
                x: i32::MAX,
                ..placement
            },
            Placement {
                y: i32::MIN,
                ..placement
            },
        ] {
            assert!(!invalid.fits((-1000, 0), (1000, 1000), 1.));
        }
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
