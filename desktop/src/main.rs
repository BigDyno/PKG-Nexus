#![windows_subsystem = "windows"]

use nexus_engine::{
    Adapter, Detection, Fault, Profile, Receiver, Report, Result, Stage, interfaces,
    queue::{Edit, Queue, Row},
    run,
    scan::{self, Candidate, Counts},
};
mod settings;
use serde::{Deserialize, Serialize};
use settings::Saved;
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

// Single main window. Cache attempted updates, including clears, so even a
// failing native API cannot cause a retry loop on every snapshot.
#[derive(Default)]
struct Taskbar {
    last: Option<Option<u64>>,
}
impl Taskbar {
    fn change(
        &mut self,
        active: Option<u64>,
        percent: f64,
    ) -> Option<tauri::window::ProgressBarState> {
        use tauri::window::{ProgressBarState, ProgressBarStatus};
        let progress = active.map(|_| percent.clamp(0., 100.).floor() as u64);
        if self.last == Some(progress) {
            return None;
        }
        self.last = Some(progress);
        Some(ProgressBarState {
            status: Some(if progress.is_some() {
                ProgressBarStatus::Normal
            } else {
                ProgressBarStatus::None
            }),
            progress,
        })
    }
}

#[derive(Default)]
struct Model {
    taskbar: Taskbar,
    verified: Option<(Settings, u64)>,
    queue: Queue,
    config: Option<Settings>,
    prefs: Saved,
    prefs_path: Option<PathBuf>,
    scan: Option<Arc<AtomicBool>>,
    scan_id: u64,
    counts: Counts,
    results: Vec<Candidate>,
    testing: bool,
    confirming: bool,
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

#[derive(Deserialize, Serialize, Clone)]
struct Settings {
    local: String,
    ip: String,
    port: u16,
    profile: Profile,
    recursive: bool,
    #[serde(default)]
    automatic: bool,
    #[serde(default)]
    notify: bool,
    #[serde(default, skip_serializing)]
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
        let receiver = receiver.with_automatic(self.automatic);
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
        if s.queue.active.is_some() || s.queue.paused || s.testing {
            return Err(Fault::Busy);
        }
        s.testing = true;
        s.record("Testing", None);
        s.protocol.clone()
    };
    let result = async { settings.receiver(log)?.probe().await }.await;
    let mut s = state.lock().unwrap();
    s.testing = false;
    s.verified = result.is_ok().then(|| (settings, timestamp()));
    match &result {
        Ok(_) => s.record("Connected", None),
        Err(e) => s.record("ConnectionFailed", Some(*e)),
    }
    result
}

impl Model {
    fn save(&mut self) {
        if self
            .prefs_path
            .as_ref()
            .is_none_or(|path| self.prefs.write(path).is_err())
        {
            self.record("SettingsFailed", Some(Fault::Settings));
        }
    }
    fn insert(&mut self, files: Vec<nexus_engine::PackageRef>) -> Result<()> {
        let count = files.len();
        let added = self.queue.append(files)?;
        self.counts.duplicates += count - added;
        if added != 0 {
            self.record("Added", None);
        }
        Ok(())
    }
    fn publish(&mut self, report: Report) {
        // Submitting is reached only after a successful receiver probe.
        if report.stage == Stage::Submitting
            && self.report.is_none_or(|r| r.stage != Stage::Submitting)
        {
            self.verified = self.config.clone().map(|config| (config, timestamp()));
        }
        if self
            .report
            .is_none_or(|prev| prev.stage != report.stage || prev.fault != report.fault)
        {
            self.record(&format!("{:?}", report.stage), report.fault);
        }
        self.report = Some(report);
        self.queue.update(report);
        if self.queue.active.is_none() {
            self.log_callback_summary(&report);
            self.cancel = None;
            if !self.queue.paused {
                self.config = None;
            }
        }
    }
}

#[derive(Serialize)]
struct View {
    verified: Option<(Settings, u64)>,
    summary: nexus_engine::queue::Summary,
    revision: u64,
    rows: Option<Vec<Row>>,
    active: Option<u64>,
    blocked: Option<u64>,
    paused: bool,
    stopping: bool,
    scanning: bool,
    scan_id: u64,
    results: usize,
    counts: Counts,
    dragging: bool,
    report: Option<Report>,
    entries: VecDeque<Entry>,
    logging: bool,
    protocol_available: bool,
}

#[tauri::command]
fn snapshot(window: tauri::Window, state: State<Shared>, revision: Option<u64>) -> View {
    let mut s = state.lock().unwrap();
    let q = &s.queue;
    let view = View {
        verified: s.verified.clone(),
        summary: q.summary(),
        revision: q.revision,
        rows: (revision != Some(q.revision)).then(|| q.rows()),
        active: q.active,
        blocked: q.blocked,
        paused: q.paused,
        stopping: q.stopping,
        scanning: s.scan.is_some(),
        scan_id: s.scan_id,
        results: s.results.len(),
        counts: s.counts,
        dragging: s.dragging,
        report: s.report,
        entries: s.entries.clone(),
        logging: s.log.is_some(),
        protocol_available: s
            .protocol
            .as_ref()
            .is_some_and(|log| !log.failed.load(Ordering::Relaxed)),
    };
    let change = s.taskbar.change(view.active, view.summary.percent);
    drop(s);
    if let Some(update) = change
        && window.set_progress_bar(update).is_err()
    {
        state.lock().unwrap().record("TaskbarUnavailable", None);
    }
    view
}

// A single optional read worker, independent of the serving read slots.
// The renderer schedules visible rows only and caches successes and misses.
static PREVIEW_SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
#[tauri::command]
async fn artwork(
    state: State<'_, Shared>,
    id: u64,
    hero: bool,
) -> Result<nexus_engine::preview::Preview> {
    let slot = PREVIEW_SLOT.try_acquire().map_err(|_| Fault::Busy)?;
    let source = {
        let s = state.lock().unwrap();
        if hero && s.queue.active != Some(id) || !hero && s.queue.active.is_some() {
            return Err(Fault::Busy);
        }
        s.queue.preview_source(id).ok_or(Fault::NoPackage)?
    };
    tokio::task::spawn_blocking(move || {
        let _guard = slot;
        nexus_engine::preview::extract(&source, hero)
    })
    .await
    .map_err(|_| Fault::Internal)
}

fn folder_source(queue: &Queue, id: u64) -> Result<nexus_engine::PackageRef> {
    let source = queue.preview_source(id).ok_or(Fault::NoPackage)?;
    nexus_engine::check_path(source.source_path())?;
    Ok(source)
}

#[tauri::command]
async fn package_folder(state: State<'_, Shared>, id: u64, open: bool) -> Result<String> {
    let source = folder_source(&state.lock().unwrap().queue, id)?;
    let folder = source
        .source_path()
        .parent()
        .ok_or(Fault::FileType)?
        .to_owned();
    if open {
        let _slot = FOLDER_SLOT.try_acquire().map_err(|_| Fault::Busy)?;
        tokio::task::spawn_blocking(move || {
            let _guard = _slot;
            let _file = source.reopen()?;
            let windows = std::env::var_os("SystemRoot").ok_or(Fault::Settings)?;
            std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
                .arg("/select,")
                .arg(source.source_path())
                .spawn()
                .map_err(|_| Fault::FileAccess)?;
            Ok::<_, Fault>(())
        })
        .await
        .map_err(|_| Fault::Internal)??;
    }
    Ok(folder.to_string_lossy().into_owned())
}
static FOLDER_SLOT: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(1);
#[cfg(test)]
#[test]
fn explorer_requires_authorized_existing_source() {
    assert!(matches!(
        folder_source(&Queue::default(), u64::MAX),
        Err(Fault::NoPackage)
    ));
    let temp = tempfile::tempdir().unwrap();
    assert!(nexus_engine::PackageRef::inspect(&temp.path().join("gone.pkg")).is_err());
    assert!(nexus_engine::check_path(&temp.path().join("../escape.pkg")).is_err());
}

#[tauri::command]
fn show_logs(app: tauri::AppHandle) -> Result<()> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|_| Fault::Settings)?;
    let windows = std::env::var_os("SystemRoot").ok_or(Fault::Settings)?;
    std::process::Command::new(PathBuf::from(windows).join("explorer.exe"))
        .arg(dir)
        .spawn()
        .map_err(|_| Fault::Settings)?;
    Ok(())
}

#[tauri::command]
fn preferences(state: State<Shared>) -> Settings {
    state.lock().unwrap().prefs.settings.clone()
}
#[tauri::command]
fn save_settings(state: State<Shared>, settings: Settings) {
    let mut s = state.lock().unwrap();
    s.prefs.update(settings);
    s.save();
}
#[tauri::command]
fn adapters() -> Result<Vec<Adapter>> {
    interfaces()
}

enum Input {
    Files,
    Folder,
    Drop(Vec<PathBuf>),
}
fn select(shared: Shared, input: Input) -> Result<()> {
    let cancel = Arc::new(AtomicBool::new(false));
    let (folder, recursive) = {
        let mut s = shared.lock().unwrap();
        s.dragging = false;
        if s.scan.is_some() || !s.results.is_empty() {
            return Err(Fault::Busy);
        }
        s.scan = Some(cancel.clone());
        s.scan_id += 1;
        s.counts = Counts::default();
        (s.prefs.folder.clone(), s.prefs.settings.recursive)
    };
    tauri::async_runtime::spawn_blocking(move || {
        let paths = match input {
            Input::Files => rfd::FileDialog::new()
                .add_filter("PS4 packages", &["pkg"])
                .pick_files(),
            Input::Folder => {
                let dialog = rfd::FileDialog::new();
                let dialog = if let Some(p) = folder {
                    dialog.set_directory(p)
                } else {
                    dialog
                };
                dialog.pick_folder().map(|p| vec![p])
            }
            Input::Drop(paths) => Some(paths),
        };
        let mut last = std::time::Instant::now();
        let out = scan::discover(paths.unwrap_or_default(), recursive, |counts| {
            if last.elapsed().as_millis() >= 120 {
                shared.lock().unwrap().counts = counts;
                last = std::time::Instant::now();
            }
            cancel.load(Ordering::Relaxed)
        });
        let mut s = shared.lock().unwrap();
        s.scan = None;
        s.counts = out.counts;
        if let Some(folder) = out.folder {
            s.prefs.folder = Some(folder);
            s.save();
        }
        if cancel.load(Ordering::Relaxed) || out.counts.cancelled {
            s.counts.cancelled = true;
            s.record("ScanCancelled", None);
            return;
        }
        s.results = out.results;
        if let Err(e) = s.insert(out.direct) {
            s.record("SelectionFailed", Some(e));
        }
        if out.counts.visited > 0 {
            s.record("Checked", None);
        }
    });
    Ok(())
}
#[tauri::command]
fn choose(state: State<Shared>, folder: bool) -> Result<()> {
    select(
        state.inner().clone(),
        if folder { Input::Folder } else { Input::Files },
    )
}
#[tauri::command]
fn cancel_scan(state: State<Shared>) {
    if let Some(flag) = &state.lock().unwrap().scan {
        flag.store(true, Ordering::Relaxed);
    }
}
type Preview = (String, Option<Fault>, Option<nexus_engine::Metadata>);
#[tauri::command]
fn results(state: State<Shared>, id: u64) -> Result<Vec<Preview>> {
    let s = state.lock().unwrap();
    if s.scan_id != id {
        return Err(Fault::Busy);
    }
    Ok(s.results
        .iter()
        .map(|r| {
            (
                r.name.clone(),
                r.fault,
                r.file.as_ref().map(|f| f.metadata().clone()),
            )
        })
        .collect())
}
#[tauri::command]
fn include(state: State<Shared>, id: u64, indices: Vec<usize>) -> Result<()> {
    let mut s = state.lock().unwrap();
    if s.scan_id != id || s.scan.is_some() || indices.len() > scan::LIMIT {
        return Err(Fault::Busy);
    }
    let files = indices
        .into_iter()
        .map(|idx| {
            s.results
                .get(idx)
                .and_then(|r| r.file.clone())
                .ok_or(Fault::NoPackage)
        })
        .collect::<Result<_>>()?;
    s.insert(files)?;
    s.results.clear();
    Ok(())
}

#[tauri::command]
fn edit(state: State<Shared>, op: Edit) -> Result<()> {
    let mut s = state.lock().unwrap();
    let previous = s.queue.blocked;
    s.queue.edit(op)?;
    if previous.is_some() && s.queue.blocked.is_none() {
        s.report = None;
    }
    if !s.queue.paused && s.queue.active.is_none() {
        s.config = None;
    }
    if s.queue.is_empty() {
        s.report = None;
    }
    s.record("QueueUpdated", None);
    Ok(())
}

#[tauri::command]
fn start(state: State<Shared>, settings: Settings, revision: u64, confirm: bool) -> Result<()> {
    let shared = state.inner().clone();
    let (sender, cancel) = oneshot::channel();
    let (receiver, file) = {
        let mut s = shared.lock().unwrap();
        if s.testing || s.confirming {
            return Err(Fault::Busy);
        }
        let config = if confirm {
            s.config.clone().ok_or(Fault::Busy)?
        } else {
            settings
        };
        let receiver = config.receiver(s.protocol.clone())?;
        let file = s.queue.begin(revision, confirm)?;
        s.config = Some(config);
        s.cancel = Some(sender);
        s.report = None;
        s.record("Revalidating", None);
        (receiver, file)
    };
    tauri::async_runtime::spawn(async move {
        let mut job = (receiver, file, cancel);
        let mut expected_revision = revision + 1;
        loop {
            let (receiver, file, cancel) = job;
            let opened = tokio::task::spawn_blocking(move || file.reopen())
                .await
                .unwrap_or(Err(Fault::Internal));
            match opened {
                Err(fault) => shared.lock().unwrap().publish(Report {
                    stage: Stage::Failed,
                    fault: Some(fault),
                    ..Report::default()
                }),
                Ok(package) => {
                    let mut terminal = None;
                    run(receiver, package, cancel, |r| {
                        if matches!(
                            r.stage,
                            Stage::ReportedComplete | Stage::Stopped | Stage::Failed
                        ) {
                            terminal = Some(r);
                        } else {
                            shared.lock().unwrap().publish(r)
                        }
                    })
                    .await;
                    let Some(report) = terminal else { return };
                    let mut s = shared.lock().unwrap();
                    let unchanged = s.queue.revision == expected_revision && !s.confirming;
                    let notify = s.config.as_ref().is_some_and(|c| c.notify);
                    s.publish(report);
                    if unchanged && s.queue.can_advance(report) {
                        let Some(config) = s.config.as_ref().filter(|c| c.automatic) else {
                            return;
                        };
                        let Ok(next) = config.receiver(s.protocol.clone()) else {
                            s.record("ConnectionFailed", Some(Fault::Interface));
                            return;
                        };
                        let revision = s.queue.revision;
                        let Ok(reference) = s.queue.begin(revision, true) else {
                            return;
                        };
                        let (sender, rx) = oneshot::channel();
                        s.cancel = Some(sender);
                        s.report = None;
                        s.record("Revalidating", None);
                        expected_revision = s.queue.revision;
                        job = (next, reference, rx);
                        continue;
                    }
                    let stats = s.queue.summary();
                    if notify
                        && report.stage == Stage::ReportedComplete
                        && stats.total == stats.completed
                    {
                        drop(s);
                        tauri::async_runtime::spawn_blocking(move || {
                            rfd::MessageDialog::new().set_title("PKG Nexus").set_description(format!("Queue finished. {} transfers reported complete, {} skipped. Verify installation on the console.",stats.completed,stats.skipped)).show();
                        });
                    }
                }
            }
            break;
        }
    });
    Ok(())
}
#[tauri::command]
fn stop_after(state: State<Shared>) {
    let mut s = state.lock().unwrap();
    s.queue.stop_after();
    if s.queue.active.is_none() {
        s.config = None;
    }
    s.record("QueueStopped", None);
}
#[tauri::command]
fn cancel(state: State<Shared>, id: u64) {
    let mut s = state.lock().unwrap();
    if s.queue.active != Some(id) {
        return;
    }
    s.queue.stop_after();
    if let Some(tx) = s.cancel.take() {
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
            let prefs_path=log.as_ref().map(|p|p.with_file_name("settings.json"));
            let prefs=prefs_path.as_deref().and_then(Saved::load).unwrap_or_default();
            let mut s = Model {
                prefs_path,prefs,
                protocol: log
                    .as_ref()
                    .and_then(|path| ProtocolLog::new(path.with_file_name("protocol.log"))),
                log,
                ..Default::default()
            };
            if let (Some(placement),Some(window))=(s.prefs.window,app.get_webview_window("main")){
                let _=placement.restore(&window);
            }
            s.record("Ready", None);
            app.manage(Arc::new(Mutex::new(s)));
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event,WindowEvent::Moved(_)|WindowEvent::Resized(_)|WindowEvent::CloseRequested{..})
                && let Some(state)=window.try_state::<Shared>() {
                let previous=state.lock().unwrap().prefs.window;
                if let Ok(position)=settings::Placement::capture(window,previous){
                    state.lock().unwrap().prefs.window=position;
                }
            }
            if let WindowEvent::CloseRequested{api,..}=event{
                let shared=window.state::<Shared>().inner().clone();
                let mut s=shared.lock().unwrap();
                if s.queue.active.is_some()||s.queue.paused||s.confirming{
                    api.prevent_close();
                    if s.confirming{return;}
                    s.confirming=true;
                    drop(s);
                    let window=window.clone();
                    tauri::async_runtime::spawn_blocking(move||{
                        let answer=rfd::MessageDialog::new().set_parent(&window).set_title("Close PKG Nexus?")
                            .set_description("Closing stops package sharing and may interrupt the console’s download. The queue will be lost. Close anyway?")
                            .set_level(rfd::MessageLevel::Warning).set_buttons(rfd::MessageButtons::YesNo).show();
                        if answer==rfd::MessageDialogResult::Yes{shared.lock().unwrap().save();let _=window.destroy();}
                        shared.lock().unwrap().confirming=false;
                    });
                } else {s.save();}
            }
            if let WindowEvent::DragDrop(drag) = event {
                let state = window.state::<Shared>();
                match drag {
                    DragDropEvent::Drop { paths, .. } => {
                        let _ = select(state.inner().clone(), Input::Drop(paths.clone()));
                    }
                    DragDropEvent::Enter { .. } => state.lock().unwrap().dragging = true,
                    DragDropEvent::Leave => state.lock().unwrap().dragging = false,
                    _ => {}
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,artwork,package_folder,show_logs,
            adapters,
            test_connection,
            choose,
            cancel_scan, preferences, save_settings, results, include, edit, start, stop_after,
            cancel
        ])
        .run(tauri::generate_context!())
        .expect("Cannot start the PKG Nexus desktop window");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    #[ignore = "opens a native Windows taskbar test window"]
    fn windows_taskbar_smoke() {
        let app = tauri::Builder::default()
            .any_thread()
            .setup(|app| {
                let window = app.get_webview_window("main").unwrap();
                window.set_title("PKG Nexus taskbar test")?;
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    let mut bar = Taskbar::default();
                    let mut calls = 0;
                    for value in [
                        Some(10),
                        Some(50),
                        Some(50),
                        Some(100),
                        None,
                        None,
                        None,
                        None,
                    ] {
                        std::thread::sleep(std::time::Duration::from_millis(500));
                        if let Some(change) =
                            bar.change(value.map(|_| 1), value.unwrap_or(100) as f64)
                        {
                            if window.set_progress_bar(change).is_err() {
                                handle.exit(1);
                                return;
                            }
                            calls += 1;
                        }
                    }
                    println!("Native updates: {calls} (10%, 50%, 100%, clear)");
                    handle.exit(if calls == 4 { 0 } else { 1 });
                });
                Ok(())
            })
            .build(tauri::generate_context!())
            .unwrap();
        assert_eq!(app.run_return(|_, _| {}), 0);
    }

    #[test]
    fn idle_polls_clear_once_without_numbers() {
        let mut bar = Taskbar::default();
        for pct in [0., 15., 100.] {
            let update = bar.change(Some(1), pct).unwrap();
            assert!(matches!(
                update.status,
                Some(tauri::window::ProgressBarStatus::Normal)
            ));
            assert_eq!(update.progress, Some(pct as u64));
            let clear = bar.change(None, pct).unwrap();
            assert!(matches!(
                clear.status,
                Some(tauri::window::ProgressBarStatus::None)
            ));
            assert!(clear.progress.is_none());
            for _ in 0..20 {
                assert!(bar.change(None, 100.).is_none());
            }
        }
    }
    #[test]
    fn taskbar_deduplicates_displayed_percentage_even_after_dropped_update() {
        let mut bar = Taskbar::default();
        assert_eq!(bar.change(None, 0.).unwrap().progress, None);
        assert_eq!(bar.change(Some(1), 22.2).unwrap().progress, Some(22));
        assert!(bar.change(Some(2), 22.9).is_none());
        assert_eq!(bar.change(Some(2), 23.).unwrap().progress, Some(23));
        assert_eq!(bar.change(Some(2), 101.).unwrap().progress, Some(100));
    }
    #[test]
    fn preflight_verification_survives_completion() {
        let mut model = Model {
            config: Some(Saved::default().settings),
            ..Default::default()
        };
        model.publish(Report {
            stage: Stage::Checking,
            ..Report::default()
        });
        assert!(model.verified.is_none());
        model.config = Some(Saved::default().settings);
        model.publish(Report {
            stage: Stage::Submitting,
            ..Report::default()
        });
        model.publish(Report {
            stage: Stage::ReportedComplete,
            ..Report::default()
        });
        assert!(model.verified.is_some());
    }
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
