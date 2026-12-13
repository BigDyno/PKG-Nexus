<img src="branding/nexus.svg" width="72" alt="PKG Nexus folded N">

# PKG Nexus

**Windows x64 · v1.0.0 · Rust + Tauri**

**[Official website](https://pkg-nexus.dvdata.ca/)** · [Download centre](https://pkg-nexus.dvdata.ca/download/) · [Setup guide](https://pkg-nexus.dvdata.ca/guide/) · [GitHub release](https://github.com/BigDyno/PKG-Nexus/releases/tag/v1.0.0)

PKG Nexus sends legally obtained single-file PS4 packages and homebrew from a Windows PC to a compatible Remote Package Installer (RPI) on your console. Build a queue, review its order and monitor each transfer over a trusted private network.

![PKG Nexus with four synthetic packages in the transfer queue](docs/screenshots/queue.png)

[Documentation index](docs/README.md) · [Security reporting](SECURITY.md)

## What you can do

- Drop files or folders, preview scan results and reorder the queue. Transfers run one at a time.
- Identify base games, updates and DLC by category, version and embedded artwork. Related packages can share cached artwork without a network lookup.
- Inspect package details, copy a filename or title ID and reveal a selected file in Explorer.
- Monitor receiver progress alongside PC throughput, bytes served, elapsed time, queue estimates and Windows taskbar progress.
- Stop after the current package or request cancellation. Manual confirmation is the default. **Auto advance is experimental.**

![Synthetic transfer showing the throughput graph and separate PC and console counts](docs/screenshots/transfer.png)

Both screenshots use original synthetic artwork. The images use a demonstration address and simulated status. The transfer example illustrates the interface and does not measure performance. Neither image contains commercial game artwork.

## Requirements and receivers

Windows x64 with [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download-section), a trusted private IPv4 subnet and a PS4 running a compatible receiver. The Windows validation host reported build 26300 x64. No specific firmware support or comprehensive Windows version matrix is claimed. The sender uses bundled assets and requires no account. WebView2 installation and updates may require Internet access.

| Receiver | PKG Nexus profile | Port | Evidence |
| --- | --- | --- | --- |
| rawblue33 V3.58 | rawblue33 | 12801 | Recommended. Physically transfer-tested on PS4 Pro. |
| flatz v1.02 | Classic | 12800 | Physically transfer-tested on PS4 Pro. |
| rawblue33 V3.53 | rawblue33 | 12801 is the profile default. Verify on receiver. | Hardware unverified. |
| Other versions and forks | As applicable | Verify on receiver | Unverified. |

[rawblue33 releases](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) lists V3.58 under the V3.53 project name. [flatz source](https://github.com/flatz/ps4_remote_pkg_installer) is the developer repository. [PKG-Zone](https://pkg-zone.com/details/FLTZ00003) is a third-party listing for Remote PKG Installer v1.02 (FLTZ00003). Obtain the receiver separately. Neither receiver is bundled.

See the [protocol notes](docs/architecture/ARCHITECTURE.md) and [physical validation record](docs/release/PHYSICAL-VALIDATION.md) for the limits of this evidence.

## Install and transfer

1. Open the [v1.0.0 release](https://github.com/BigDyno/PKG-Nexus/releases/tag/v1.0.0). Choose `PKG-Nexus-v1.0.0-windows-x64.zip` and `SHA256SUMS.txt`. Compare the ZIP hash with a trusted copy of the manifest. The executable is unsigned. [SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation) may show a warning. Leave protections on and stop if you cannot verify the source.
2. Extract the entire ZIP to a new folder you control. Keep `WebView2Loader.dll` beside `pkg-nexus.exe`. Run the executable as a normal user. No development tools or installer are required.
3. Open **Console**, choose the PC interface on the PS4's private subnet, enter the console IP, receiver and port, then choose **Test connection**. The verification time records a past check.
4. Use **Add files**, **Scan folder** or drag and drop. Review folder matches before adding them. Enable recursive scanning in Settings if needed. Right-click a row or press Shift+F10 for details and actions.
5. Review the destination and order. **Start queue** submits a real installation request. Keep both devices and the source storage awake. The PS4 must be able to connect back to the selected PC interface.
6. **100% means the receiver reported transfer completion.** Check Downloads on the console to confirm installation. In manual mode, wait until the receiver has finished using the file before selecting **Confirm & continue**.

To check the ZIP in PowerShell, run

```powershell
Get-FileHash .\PKG-Nexus-v1.0.0-windows-x64.zip -Algorithm SHA256
```

Use local drives or a trusted SMB share accessible to the current Windows account. PKG Nexus streams directly from the selected file. Speed depends on source storage, network conditions and receiver behavior. Keep the share connected during transfer.

## Queue modes

Leave **Auto advance (experimental)** unchecked for manual confirmation. Enabling it is a saved opt-in for future queues. Use only with independent packages and monitor the console during initial trials. A second progress check four seconds later, matching byte totals, callback counts and a clean shutdown allow the next submission. These checks cannot guarantee that the receiver has finished using the URL or installed the package. An edit or insufficient evidence can still pause the queue. **Notify on finish** saves a preference for a local completion dialog.

The summary excludes skipped rows from the transfer workload. Failed or cancelled rows count as fully outstanding until skipped or removed. Queue ETA estimates transfer time only. The final average uses package bytes divided by elapsed time from submission to reported transfer completion. The PC rate separately includes repeated HTTP reads.

## Understanding progress

For a diagnostic run, enable **Protocol log** in **Settings** before testing or submitting. It starts off each time you launch the app. The [diagnostic guide](docs/guides/DIAGNOSTICS.md) explains how to read `%LOCALAPPDATA%\local.pkgnexus.desktop\protocol.log`. Error codes, task ID and package connection status are also available in the UI with tracing off.

The bar, received bytes and ETA reflect RPI data. A dash indicates unavailable data. During retries, the bar retains the last report. **PC bytes served** counts HTTP body bytes produced, including repeats, probes and buffered bytes. Throughput averages that counter over roughly five seconds. Completion describes the receiver's transfer report. Verify installation on the PS4.

A dropped HTTP request can restart with a byte range while the session is active. If the submission result is uncertain, check the PS4 before retrying. Exiting ends local sharing and discards the queue. The app remembers your private console address, receiver, port, PC interface address, last folder and recursion preference in `settings.json` beside the logs. Delete that file while the app is closed to reset. Startup never scans or connects. It cannot guarantee remote cancellation. Logs are stored at `%LOCALAPPDATA%\local.pkgnexus.desktop\diagnostic.log` when writable.

## Troubleshooting

| Symptom | First check |
| --- | --- |
| Window fails to open | Check WebView2 Runtime and extract both runtime files together from the verified ZIP. |
| Connection test fails | Check RPI, the profile, receiver port and selected private interface. Avoid guest network isolation and unintended VPN routes. |
| Waiting for receiver to initialize transfer statistics | Classic may need one poll to populate counters. Leave the current task running. Repeated invalid polls trigger the existing retry warning. |
| Test works but no download starts | Check inbound access for the app on the trusted private network. Keep the firewall enabled. A successful control request only tests one direction. |
| Failure or uncertain submission | Check PS4 Downloads and the task error code before retrying. Retry returns the item to the queue for a new Start. |
| File changed or unavailable | Restore access to the share or remove and re-add the file after verifying it. |
| Missing artwork | Protected, malformed or unsupported entries and ambiguous base matches use local fallback artwork. |

See [Troubleshooting](docs/guides/TROUBLESHOOTING.md) for receiver-specific steps.

## Privacy and limits

RPI and package downloads use unencrypted HTTP. IP checks cannot authenticate a console cryptographically. Use a trusted LAN, never forward ports and avoid untrusted shares. The app has no telemetry or online artwork service. Settings include private paths and addresses. Review screenshots, clipboard history and log excerpts before sharing. Read [Security](SECURITY.md) and the [threat model](docs/security/THREAT-MODEL.md).

One console and one active transfer. Private IPv4 only. Up to 2,048 queued packages. One scan can check 100,000 entries and 4,096 directories for 2,048 candidates. Use smaller folders if the limit is reached. Network shares use the current account. Slow storage can delay cancellation until the current OS operation returns. No library, persistent resume, split packages, discovery, public URLs, payloads, installers for the receiver, or background service. Basic header checks cannot establish authenticity, ownership or installability.

## Build from source

Use Node.js with npm, stable Rust with Cargo, rustfmt and Clippy, and a Windows x64 linker. This checkout was built with Node 26, Rust 1.100.1 GNU and MinGW-w64 GCC 16.2 with windres. WebView2 is required at run time. If this workspace has the ignored private toolchain, first run `. .\scripts\local-tools.ps1` in PowerShell. Other checkouts need their own toolchain.

```powershell
npm.cmd ci --ignore-scripts
npm.cmd run build
cargo build --locked --workspace
.\target\debug\pkg-nexus.exe
```

Use `npm.cmd run desktop` to rebuild the frontend and run from source. To package the tested GNU target run `.\scripts\portable.ps1`. Include the Rust standard-library copyright notice in the toolchain and review the bundled MinGW notices if changing toolchains. It builds the frontend and release executable, collects notices and writes the ZIP, CycloneDX inventory and external checksum manifest in `artifacts`. Internet access is used for dependency acquisition and auditing during development. The application bundles its assets and has no hosted service.

See [Architecture and compatibility](docs/architecture/ARCHITECTURE.md), [Testing](docs/development/TESTING.md), [Security](SECURITY.md), [Threat model](docs/security/THREAT-MODEL.md), [Notices](THIRD-PARTY-NOTICES.md), [Roadmap](docs/development/ROADMAP.md) and [Changelog](CHANGELOG.md).

For release builds, use a clean shell without custom Rust flags. The packaging script remaps local source prefixes and checks the executable for private paths. Development executables can retain these paths. Build times and embedded metadata may vary between toolchains. Verify the published file with its own checksum.

See [Contributing](CONTRIBUTING.md) for the development workflow. Report sensitive issues according to [Security](SECURITY.md).

## License

PKG Nexus is distributed under the [MIT license](LICENSE). See [third-party notices](THIRD-PARTY-NOTICES.md) for component terms. PKG Nexus is independent of Sony Interactive Entertainment.
