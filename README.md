# PKG Nexus v0.1.2

A Windows x64 LAN sender for a single legally owned PS4 package or homebrew file. A compatible Remote Package Installer (RPI) must already be running on the console. This build has been tested with a loopback mock. Physical console compatibility is unverified.

## Run

1. Extract the entire `artifacts/PKG-Nexus-v0.1.2-windows-x64.zip` into a writable user folder. Keep `WebView2Loader.dll` beside `pkg-nexus.exe`. Windows 10/11 x64 with the Evergreen WebView2 Runtime is the intended environment. The ZIP is unsigned.
2. Start `pkg-nexus.exe` as a normal user. Choose the PC interface that shares a trusted private IPv4 subnet with the PS4.
3. Select rawblue33 (default 12801) or Classic (default 12800), enter the PS4 IP, and use the actual port shown by the receiver. Click **Test connection**. This performs a read-only lookup. A successful probe establishes API compatibility for that call only.
4. Drop one complete `.pkg` into the window or use **Browse files**. Accessible UNC shares work through the current Windows account. Use only trusted LAN storage. Check the filename, size and content ID.
5. **Install on PS4** starts sharing and submits a real task. Keep the app, PC, receiver and storage online. **Cancel transfer** revokes sharing and asks RPI to stop a known task. Check the console for the final result. **Clear** releases the selected file.

The server binds a temporary TCP port on the selected interface. A successful control connection does not prove the PS4 can fetch the file. If it cannot connect back, check client isolation and private firewall policy. Keep Windows Firewall enabled. The application creates no rules.

## Understanding progress

For a diagnostic run, enable **Protocol log** beside **Activity** before testing or submitting. It starts off each time you launch the app. The [diagnostic guide](DIAGNOSTICS.md) explains how to read `%LOCALAPPDATA%\local.pkgnexus.desktop\protocol.log`. Error codes, task ID and package connection status are also available in the UI with tracing off.

The bar, received bytes and ETA reflect RPI data. A dash indicates unavailable data. During retries, the bar retains the last report. **PC bytes served** counts HTTP body bytes produced, including repeats, probes and buffered bytes. Throughput samples that counter. RPI reporting 100% ends sharing. Verify installation on the PS4.

A dropped HTTP request can restart with a byte range while the session is active. If the submission result is uncertain, check the PS4 before retrying. Exiting ends local sharing and discards the selection, address and task. It cannot guarantee remote cancellation. Logs are stored at `%LOCALAPPDATA%\local.pkgnexus.desktop\diagnostic.log` when writable.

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

One console, one package and one active task. IPv4 only. No library, queue, persistent resume, split packages, discovery, public URLs, payloads, installers for the receiver, or background service. Basic header checks cannot establish authenticity, ownership or installability. No performance comparison has been measured.
