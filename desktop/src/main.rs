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
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::sync_channel,
    },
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
    protocol: Option<ProtocolLog>,
    dragging: bool,
}

type Shared = Arc<Mutex<Model>>;

fn timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn append(path: &PathBuf, line: &str) -> std::io::Result<()> {
    let rotate = fs::metadata(path).is_ok_and(|m| m.len() >= 256 * 1024);
    let mut file = OpenOptions::new()
        .create(true)
        .write(true)
        .append(!rotate)
        .truncate(rotate)
        .open(path)?;
    writeln!(file, "{line}")
}

// Bound both the disk log and the queue. Never make a package connection wait for disk logging.
#[derive(Clone)]
struct ProtocolLog {
    tx: std::sync::mpsc::SyncSender<String>,
    failed: Arc<AtomicBool>,
    dropped: Arc<AtomicU64>,
}
impl ProtocolLog {
    fn new(path: PathBuf) -> Option<Self> {
        let (tx, rx) = sync_channel::<String>(256);
        let failed = Arc::new(AtomicBool::new(false));
        let flag = failed.clone();
        std::thread::Builder::new()
            .name("protocol-log".into())
            .spawn(move || {
                for line in rx {
                    if append(&path, &line).is_err() {
                        flag.store(true, Ordering::Relaxed);
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            tx,
            failed,
            dropped: Arc::new(AtomicU64::new(0)),
        })
    }
    fn write(&self, line: String) {
        let dropped = self.dropped.swap(0, Ordering::Relaxed);
        let marker = if dropped > 0 {
            format!(" dropped={dropped}")
        } else {
            String::new()
        };
        if self
            .tx
            .try_send(format!("{}{marker} {line}", timestamp()))
            .is_err()
        {
            self.dropped.fetch_add(dropped + 1, Ordering::Relaxed);
        }
    }
}

impl Model {
    fn log_callback_summary(&mut self, report: &Report) {
        if let (Some(path), Some(connections)) = (&self.log, report.connections) {
            let line = format!(
                "{} CallbackSummary connections={connections} requests={} with_query={} http_404={} body_started={}",
                timestamp(),
                report.requests,
                report.requests_with_query,
                report.not_found,
                report.served > 0
            );
            if append(path, &line).is_err() {
                self.log = None;
            }
        }
    }
    fn record(&mut self, event: &str, fault: Option<Fault>) {
        // The always-on activity log only receives event names and typed faults.
        let time = timestamp();
        if let Some(path) = &self.log {
            let written = append(path, &format!("{time} {event} {fault:?}"));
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
    protocol_available: bool,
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
        protocol_available: s
            .protocol
            .as_ref()
            .is_some_and(|log| !log.failed.load(Ordering::Relaxed)),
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
    #[serde(default)]
    diagnostics: bool,
}
impl Settings {
    fn receiver(&self, log: Option<ProtocolLog>) -> Result<Receiver> {
        let receiver = Receiver::new(
            self.local.parse().map_err(|_| Fault::Interface)?,
            self.ip.parse().map_err(|_| Fault::Address)?,
            self.port,
            self.profile,
        )?;
        if self.diagnostics
            && let Some(log) = log
        {
            return Ok(receiver.with_diagnostics(move |line| log.write(line)));
        }
        Ok(receiver)
    }
}

#[tauri::command]
async fn test_connection(state: State<'_, Shared>, settings: Settings) -> Result<Detection> {
    let log = {
        let mut s = state.lock().unwrap();
        if s.active || s.testing {
            return Err(Fault::Busy);
        }
        s.testing = true;
        s.record("Testing", None);
        s.protocol.clone()
    };
    let result = async { settings.receiver(log)?.probe().await }.await;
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
        let receiver = settings.receiver(s.protocol.clone())?;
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
            s.log_callback_summary(&report);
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
                protocol: log
                    .as_ref()
                    .and_then(|path| ProtocolLog::new(path.with_file_name("protocol.log"))),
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protocol_log_is_opt_in_and_queue_overflow_is_reported() {
        let (tx, rx) = sync_channel(1);
        let log = ProtocolLog {
            tx,
            failed: Arc::default(),
            dropped: Arc::default(),
        };
        let model = Model::default();
        assert!(model.protocol.is_none());
        log.write("first".into());
        log.write("second".into());
        assert!(rx.recv().unwrap().ends_with(" first"));
        log.write("third".into());
        assert!(rx.recv().unwrap().ends_with(" dropped=1 third"));
    }
}
