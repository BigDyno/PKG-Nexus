#![windows_subsystem = "windows"]

use nexus_engine::{
    Adapter, Detection, Fault, Metadata, Package, Profile, Receiver, Report, Result, Stage,
    interfaces, run,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs::{self, OpenOptions},
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{DragDropEvent, Manager, State, WindowEvent};
use tokio::sync::oneshot;

#[derive(Clone, Serialize)]
struct Entry {
    time: u64,
    event: String,
    fault: Option<Fault>,
}

#[derive(Default)]
struct Model {
    selected: Option<Package>,
    selection: u32,
    choosing: bool,
    testing: bool,
    active: bool,
    cancel: Option<oneshot::Sender<()>>,
    report: Option<Report>,
    entries: VecDeque<Entry>,
    log: Option<PathBuf>,
    dragging: bool,
}

type Shared = Arc<Mutex<Model>>;

impl Model {
    fn record(&mut self, event: &str, fault: Option<Fault>) {
        // Only internal event names and error codes reach either log.
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        if let Some(path) = &self.log {
            let rotate = fs::metadata(path).is_ok_and(|m| m.len() >= 256 * 1024);
            let written = OpenOptions::new()
                .create(true)
                .write(true)
                .append(!rotate)
                .truncate(rotate)
                .open(path)
                .and_then(|mut f| writeln!(f, "{time} {event} {fault:?}"));
            if written.is_err() {
                self.log = None
            }
        }
        if self.entries.len() == 80 {
            self.entries.pop_back();
        }
        self.entries.push_front(Entry {
            time,
            event: event.into(),
            fault,
        })
    }
}

#[derive(Serialize)]
struct View {
    package: Option<Metadata>,
    selection: u32,
    choosing: bool,
    active: bool,
    dragging: bool,
    report: Option<Report>,
    entries: VecDeque<Entry>,
    logging: bool,
}

#[tauri::command]
fn snapshot(state: State<Shared>) -> View {
    let s = state.lock().unwrap();
    View {
        package: s.selected.as_ref().map(|p| p.metadata().clone()),
        selection: s.selection,
        choosing: s.choosing,
        active: s.active,
        dragging: s.dragging,
        report: s.report,
        entries: s.entries.clone(),
        logging: s.log.is_some(),
    }
}

#[tauri::command]
fn adapters() -> Result<Vec<Adapter>> {
    interfaces()
}

#[derive(Deserialize)]
struct Settings {
    local: String,
    ip: String,
    port: u16,
    profile: Profile,
}
impl Settings {
    fn receiver(&self) -> Result<Receiver> {
        Receiver::new(
            self.local.parse().map_err(|_| Fault::Interface)?,
            self.ip.parse().map_err(|_| Fault::Address)?,
            self.port,
            self.profile,
        )
    }
}

#[tauri::command]
async fn test_connection(state: State<'_, Shared>, settings: Settings) -> Result<Detection> {
    {
        let mut s = state.lock().unwrap();
        if s.active || s.testing {
            return Err(Fault::Busy);
        }
        s.testing = true;
        s.record("Testing", None);
    }
    let result = async { settings.receiver()?.probe().await }.await;
    let mut s = state.lock().unwrap();
    s.testing = false;
    match &result {
        Ok(_) => s.record("Connected", None),
        Err(e) => s.record("ConnectionFailed", Some(*e)),
    }
    result
}

enum Input {
    Dialog,
    Drop(Vec<PathBuf>),
}

fn select_file(shared: Shared, input: Input) -> Result<()> {
    {
        let mut s = shared.lock().unwrap();
        s.dragging = false;
        if s.active || s.choosing {
            return Err(Fault::Busy);
        }
        s.choosing = true;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let path = match input {
            Input::Dialog => rfd::FileDialog::new()
                .add_filter("PS4 package", &["pkg"])
                .pick_file()
                .map(Ok),
            Input::Drop(mut paths) => Some(if paths.len() == 1 {
                Ok(paths.remove(0))
            } else {
                Err(Fault::FileType)
            }),
        };
        let selected = path.map(|p| p.and_then(|path| Package::open(&path)));
        let mut s = shared.lock().unwrap();
        s.choosing = false;
        if let Some(result) = selected {
            s.selection = s.selection.wrapping_add(1);
            s.report = None;
            s.selected = match result {
                Ok(pkg) => {
                    s.record("Selected", None);
                    Some(pkg)
                }
                Err(e) => {
                    s.record("SelectionFailed", Some(e));
                    None
                }
            }
        }
    });
    Ok(())
}

#[tauri::command]
fn choose(state: State<Shared>) -> Result<()> {
    select_file(state.inner().clone(), Input::Dialog)
}

#[tauri::command]
fn clear_package(state: State<Shared>) -> Result<()> {
    let mut s = state.lock().unwrap();
    if s.active || s.choosing {
        return Err(Fault::Busy);
    }
    s.selected = None;
    s.report = None;
    s.selection = s.selection.wrapping_add(1);
    s.record("Cleared", None);
    Ok(())
}

#[tauri::command]
fn install(state: State<Shared>, settings: Settings, selection: u32) -> Result<()> {
    let shared = state.inner().clone();
    let (sender, cancel) = oneshot::channel();
    let (receiver, package) = {
        let mut s = shared.lock().unwrap();
        if s.active || s.choosing || s.testing {
            return Err(Fault::Busy);
        }
        if selection != s.selection {
            return Err(Fault::NoPackage);
        }
        let package = s.selected.clone().ok_or(Fault::NoPackage)?;
        let receiver = settings.receiver()?;
        s.active = true;
        s.cancel = Some(sender);
        s.report = None;
        (receiver, package)
    };
    tauri::async_runtime::spawn(run(receiver, package, cancel, move |report| {
        let mut s = shared.lock().unwrap();
        if s.report
            .is_none_or(|prev| prev.stage != report.stage || prev.fault != report.fault)
        {
            s.record(&format!("{:?}", report.stage), report.fault);
        }
        s.report = Some(report);
        if matches!(
            report.stage,
            Stage::Failed | Stage::Stopped | Stage::ReportedComplete
        ) {
            s.active = false;
            s.cancel = None;
        }
    }));
    Ok(())
}

#[tauri::command]
fn cancel(state: State<Shared>) {
    if let Some(tx) = state.lock().unwrap().cancel.take() {
        let _ = tx.send(());
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let log = app.path().app_local_data_dir().ok().and_then(|dir| {
                fs::create_dir_all(&dir).ok()?;
                Some(dir.join("diagnostic.log"))
            });
            let mut s = Model {
                log,
                ..Default::default()
            };
            s.record("Ready", None);
            app.manage(Arc::new(Mutex::new(s)));
            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::DragDrop(drag) = event {
                let state = window.state::<Shared>();
                match drag {
                    DragDropEvent::Drop { paths, .. } => {
                        let _ = select_file(state.inner().clone(), Input::Drop(paths.clone()));
                    }
                    DragDropEvent::Enter { .. } => state.lock().unwrap().dragging = true,
                    DragDropEvent::Leave => state.lock().unwrap().dragging = false,
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            adapters,
            test_connection,
            choose,
            clear_package,
            install,
            cancel
        ])
        .run(tauri::generate_context!())
        .expect("Cannot start the PKG Nexus desktop window");
}
