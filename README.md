# PKG Nexus v0.4.1

A Windows x64 LAN sender for legally owned, single-file PS4 packages and homebrew. A compatible Remote Package Installer (RPI) must already be running on the console. The v0.1.2 baseline completed a physical transfer with rawblue33 V3.58. The v0.2.1 queue also completed a physical two-package automatic transfer with V3.58. The same transfer engine is used here.

## Run

1. Extract the entire `artifacts/PKG-Nexus-v0.4.1-windows-x64.zip` into a writable user folder. Keep `WebView2Loader.dll` beside `pkg-nexus.exe`. Windows 10/11 x64 with the Evergreen WebView2 Runtime is the intended environment. The ZIP is unsigned.
2. Start `pkg-nexus.exe` as a normal user. Choose the PC interface that shares a trusted private IPv4 subnet with the PS4.
3. Select rawblue33 (default 12801) or Classic (default 12800), enter the PS4 IP, and use the actual port shown by the receiver. Click **Test connection**. This performs a read-only lookup. A successful probe establishes API compatibility for that call only.
4. Choose **Add files** or drop files to append them. **Scan folder** and dropped folders open a results list. Enable **Include subfolders when scanning** in Settings first if needed. Review the matches, select the packages and choose **Add selected**. Scans run only on request. The queue shows filename, size, header validation, content ID and a title ID when recognizable.
5. Drag a row by its grip or use the arrow buttons. Select rows to remove them. **Start queue** submits a real task for the first pending package. Check the destination first. Only one item can transfer at a time.
6. Keep the app, PC, receiver and storage online. At 100%, let the server finish outstanding requests. Check Downloads on the PS4 and verify it has finished using this package before choosing **Confirm & continue**. No supported profile confirms successful installation. **Stop after current** returns to idle after this item. Starting again is an explicit action.
7. **Cancel transfer** revokes sharing and requests a stop for the known current task. On a failure, cancellation or uncertain outcome, inspect Downloads first. **Skip package** excludes that entry. **Retry package** puts it first for a new Start. Remove and re-add changed files. Existing console tasks are never removed automatically.

The server binds a temporary TCP port on the selected interface. A successful control connection does not prove the PS4 can fetch the file. If it cannot connect back, check client isolation and private firewall policy. Keep Windows Firewall enabled. The application creates no rules.

The console panel shows **Verified** with the local time of the last successful manual check or transfer preflight for this destination. It is a historical check. The app does not continuously probe the console. Windows taskbar progress follows the active queue and clears on pause or termination.

## Precision Dark

Expand **Console** to edit the destination. **Settings** groups connection fields, manual or experimental automatic progression, recursive scanning, notifications and session-only protocol logging. **Open log folder** opens local app data. Click **Activity** to expand recent diagnostics.

Right-click a package or press Shift+F10 on its row. Use the arrows or Tab to choose an action and Escape to dismiss. Copy the displayed filename or validated title ID, inspect details, reveal the file in Explorer or remove an inactive row. Details show current artwork sources. An unread background may change when the transfer starts. Window size, position and maximization persist across launches.

The queue displays available embedded titles, categories, versions and icons. Hover over a package for the full filename and IDs. The grip accepts dragging or arrow keys. The active view shows a rolling PC speed graph and console progress separately. See [Design system](DESIGN-SYSTEM.md) and [Embedded metadata](EMBEDDED-METADATA.md) for limits.

## Queue modes

Leave **Auto advance (experimental)** unchecked for manual confirmation. Enabling it is a saved opt-in for future queues. Use only with independent packages and monitor the console during initial trials. A second progress check four seconds later, matching byte totals, callback counts and a clean shutdown allow the next submission. These checks cannot guarantee that the receiver has finished using the URL or installed the package. An edit or insufficient evidence can still pause the queue. **Notify on finish** saves a preference for a local completion dialog.

The summary excludes skipped rows from the transfer workload. Failed or cancelled rows count as fully outstanding until skipped or removed. Queue ETA estimates transfer time only. The final average uses package bytes divided by elapsed time from submission to reported transfer completion. The PC rate separately includes repeated HTTP reads.

## Understanding progress

For a diagnostic run, enable **Protocol log** in **Settings** before testing or submitting. It starts off each time you launch the app. The [diagnostic guide](DIAGNOSTICS.md) explains how to read `%LOCALAPPDATA%\local.pkgnexus.desktop\protocol.log`. Error codes, task ID and package connection status are also available in the UI with tracing off.

The bar, received bytes and ETA reflect RPI data. A dash indicates unavailable data. During retries, the bar retains the last report. **PC bytes served** counts HTTP body bytes produced, including repeats, probes and buffered bytes. Throughput averages that counter over roughly five seconds. Completion describes the receiver's transfer report. Verify installation on the PS4.

A dropped HTTP request can restart with a byte range while the session is active. If the submission result is uncertain, check the PS4 before retrying. Exiting ends local sharing and discards the queue. The app remembers your private console address, receiver, port, PC interface address, last folder and recursion preference in `settings.json` beside the logs. Delete that file while the app is closed to reset. Startup never scans or connects. It cannot guarantee remote cancellation. Logs are stored at `%LOCALAPPDATA%\local.pkgnexus.desktop\diagnostic.log` when writable.

## Build from source

Use Node.js with npm, stable Rust with Cargo, rustfmt and Clippy, and a Windows x64 linker. This checkout was built with Node 26, Rust 1.100.1 GNU and MinGW-w64 GCC 16.2 with windres. WebView2 is required at run time. If this workspace has the ignored private toolchain, first run `. .\scripts\local-tools.ps1` in PowerShell. Other checkouts need their own toolchain.

```powershell
npm.cmd ci --ignore-scripts
npm.cmd run build
cargo build --locked --workspace
.\target\debug\pkg-nexus.exe
```

Use `npm.cmd run desktop` to rebuild the frontend and run from source. To package the tested GNU target run `.\scripts\portable.ps1`. It builds the frontend and release executable, collects notices and writes the ZIP and SHA-256 sidecar in `artifacts`. Internet access is used for dependency acquisition and auditing during development. The application bundles its assets and has no hosted service.

See [Architecture and compatibility](ARCHITECTURE.md), [Testing](TESTING.md), [Security](SECURITY.md), [Threat model](THREAT-MODEL.md), [Notices](THIRD-PARTY-NOTICES.md), [Roadmap](ROADMAP.md) and [Changelog](CHANGELOG.md).

## Scope

One console and one active transfer. Private IPv4 only. Up to 2,048 queued packages. One scan can check 100,000 entries and 4,096 directories for 2,048 candidates. Use smaller folders if the limit is reached. Network shares use the current account. Slow storage can delay cancellation until the current OS operation returns. No library, persistent resume, split packages, discovery, public URLs, payloads, installers for the receiver, or background service. Basic header checks cannot establish authenticity, ownership or installability. No performance comparison has been measured.
