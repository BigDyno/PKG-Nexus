<img src="branding/nexus.svg" width="72" alt="PKG Nexus folded N">

# PKG Nexus — PS4 PKG Sender for Windows

**Free · Open source · Portable · Windows x64**

Send legally obtained single-file PKGs and homebrew from your Windows PC to a PlayStation 4 over a trusted local network. PKG Nexus runs on your PC. Your PS4 needs a compatible Remote Package Installer (RPI) receiver.

**[Download for Windows](https://github.com/BigDyno/PKG-Nexus/releases/latest)** · [Setup guide](https://pkg-nexus.dvdata.ca/guide/) · [PS4 receivers](https://pkg-nexus.dvdata.ca/receivers/) · [Official website](https://pkg-nexus.dvdata.ca/) · [All releases](https://github.com/BigDyno/PKG-Nexus/releases)

- Discover your PS4 and connect to Flatz Classic or rawblue33.
- Queue base games, updates and add-ons. Review dependency warnings and enable **Auto advance** when you want hands-free transfers.
- Track live progress, pause and resume an active task, or restore pending items after restarting Nexus.

**v1.2.1 · Transfer Reliability · Rust + Tauri**  
[Release notes](docs/release/v1.2.1/RELEASE-NOTES.md) · [Package and checksums](docs/release/v1.2.1/RELEASE-NOTES.md#windows-x64-package) · [Download centre](https://pkg-nexus.dvdata.ca/download/)

The executable includes the static WebView2 loader. Microsoft Edge WebView2 Runtime remains required.

**Automatic Console Check is on by default.** Disable it under Settings → Console intelligence before verification if you want manual checks only. Checks send queued title IDs to the selected receiver over unencrypted LAN HTTP. See the [v1.1.0 release notes](docs/release/RELEASE-NOTES.md) for changes and limitations. Screenshots below show v1.1.0 with fictional demonstration data.

![PKG Nexus v1.1.0 dashboard with a verified receiver and demonstration queue](docs/screenshots/v1.1.0/dashboard.png)

[Documentation index](docs/README.md) · [Security reporting](SECURITY.md)

## PKG Nexus v1.2.1 — Transfer Reliability

Classic and RawBlue now use the same rules for moving from one game or update to the next. A receiver can report **Initializing** several times while it prepares statistics. Small updates can finish on the first progress reading. With **Auto advance** enabled, Nexus confirms completion on the same task even when the receiver status word stays unchanged.

**Pause** and **Resume** keep the original task and file available while Nexus is open. If an update reports only the bytes remaining after resume, Nexus includes the earlier progress. Closing the app ends sharing. Restoring a saved queue brings back pending work and lets you review interrupted transfers.

## Introduced in v1.1.0 — Intelligent Console Discovery

**Discover. Understand. Transfer. Stay in control.**

- Native PlayStation discovery finds awake PS4 consoles and verifies compatible RPI endpoints; TCP search remains available as a fallback.
- Automatic Console Check identifies title presence and advisory base-game dependency warnings before transfers.
- Queue filters let you review relevant packages without changing the transfer order.
- Reconnect validates the last verified receiver; rawblue33 V3.58 also offers on-demand receiver logs.

| Native PlayStation discovery | Console intelligence |
| --- | --- |
| ![Native discovery](docs/screenshots/v1.1.0/native-discovery.png) | ![Console Check](docs/screenshots/v1.1.0/console-check.png) |
| **Queue filtering** | **Receiver diagnostics** |
| ![Queue filtering](docs/screenshots/v1.1.0/queue-filtering.png) | ![Receiver diagnostics](docs/screenshots/v1.1.0/receiver-diagnostics.png) |

[View all seven screenshots and demonstration notes](docs/screenshots/v1.1.0/README.txt) · [Settings screenshot](docs/screenshots/v1.1.0/settings.png)

## What you can do

- Discover a PS4 or reconnect to the last verified receiver. Check queued titles and dependencies before starting a transfer.
- Drop files or folders, preview scan results and reorder the queue. Transfers run one at a time.
- Identify base games, updates and DLC by category, version and embedded artwork. Related packages can share cached artwork without a network lookup.
- Inspect package details, copy a filename or title ID and reveal a selected file in Explorer.
- Monitor receiver progress alongside PC throughput, bytes served, elapsed time, queue estimates and Windows taskbar progress.
- Pause or resume a live task on compatible rawblue33 or Classic receivers, stop after the current package or request cancellation. Manual confirmation is the default.
- Restore pending items after closing the app. Review interrupted attempts before deciding whether to start again.

![Synthetic transfer showing the throughput graph and separate PC and console counts](docs/screenshots/v1.1.0/active-transfer.png)

All seven screenshots show the released production frontend rendered with simulated IPC, fictional package and console data, and original demonstration artwork. Transfer metrics are illustrative, not measured performance. No console was contacted during screenshot capture.

<a id="requirements-and-receivers"></a>

## System requirements and supported PS4 Remote Package Installers

Windows x64 with [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download-section), a trusted private IPv4 subnet and a PS4 running a compatible receiver. The Windows validation host reported build 26300 x64. No specific firmware support or comprehensive Windows version matrix is claimed. The sender uses bundled assets and requires no account. WebView2 installation and updates may require Internet access.

### Flatz and rawblue33 configuration

Follow the [Flatz Classic setup](https://pkg-nexus.dvdata.ca/receivers/#flatz) or [rawblue33 setup](https://pkg-nexus.dvdata.ca/receivers/#rawblue33). If your receiver shows a different port, use the one on the console.

| Receiver | PKG Nexus profile | Port | Evidence |
| --- | --- | --- | --- |
| rawblue33 V3.58 | rawblue33 | 12801 | Earlier v1.2.0 R4 physical run with six transfers, five automatic transitions and four live pause/resume cycles. |
| flatz Classic | Classic | 12800 | Before the version change, the operator transferred six packages, advanced automatically four times and paused and resumed one update. Earlier PS4 Pro tests identified flatz v1.02. |
| rawblue33 V3.53 | rawblue33 | 12801 is the profile default. Verify on receiver. | Hardware unverified. |
| Other versions and forks | As applicable | Verify on receiver | Unverified. |

[rawblue33 releases](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) lists V3.58 under the V3.53 project name. [flatz source](https://github.com/flatz/ps4_remote_pkg_installer) is the developer repository. [PKG-Zone](https://pkg-zone.com/details/FLTZ00003) is a third-party listing for Remote PKG Installer v1.02 (FLTZ00003). Obtain the receiver separately. Neither receiver is bundled.

The rebuilt v1.2.1 executable was validated locally. The physical results above apply to the indicated builds. See the [protocol notes](docs/architecture/ARCHITECTURE.md) and [physical validation record](docs/release/PHYSICAL-VALIDATION.md) for the limits of this evidence.

<a id="install-and-transfer"></a>

## How to send PKG files from PC to PS4

1. Download `PKG-Nexus-v1.2.1-windows-x64.zip` and `SHA256SUMS.txt` from the [v1.2.1 release](https://github.com/BigDyno/PKG-Nexus/releases/tag/v1.2.1). Compare the ZIP hash with a trusted copy of the manifest. The executable is unsigned. [SmartScreen](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation) may show a warning. Leave protections on and stop if you cannot verify the source.
2. Extract the entire ZIP to a new folder you control. Keep the license and notices. No adjacent DLL is needed. Run the executable as a normal user. No development tools or installer are required.
3. Open **Console**, choose the PC interface on the PS4's private subnet, choose **Discover Console** and verify the selected result, or enter the console IP, receiver and port manually and choose **Test connection**. The verification time records a past check.
4. Use **Add files**, **Scan folder** or drag and drop. Review folder matches before adding them. Enable recursive scanning in Settings if needed. Right-click a row or press Shift+F10 for details and actions.
5. Review the destination and order. **Start queue** submits a real installation request. Keep both devices and the source storage awake. The PS4 must be able to connect back to the selected PC interface.
6. **100% means the receiver reported transfer completion.** Check Downloads on the console to confirm installation. In manual mode, wait until the receiver has finished using the file before selecting **Confirm & continue**.

To check the ZIP in PowerShell, run

```powershell
Get-FileHash .\PKG-Nexus-v1.2.1-windows-x64.zip -Algorithm SHA256
```

### Transfer performance

Use local drives or a trusted SMB share accessible to the current Windows account. PKG Nexus streams directly from the selected file. Speed depends on source storage, network conditions and receiver behavior. Keep the share connected during transfer.

## Discover Console and reconnect

Open **Console** or **Settings**, select the PC interface on a trusted network you have permission to check, then choose **Discover Console**. One [native PS4 search](docs/development/NATIVE-DISCOVERY.md) broadcasts on UDP 987. The app verifies responding consoles on TCP 12800 and 12801. With no usable replies it checks those ports across the selected subnet. Silence leaves power state unknown. If a console is missing, **Search Network** replaces native results with a fresh TCP search. Only verified receivers can be selected. Cancel with the button or Escape. Compare the address with the PS4 before choosing **Select**. Selection saves the connection settings and runs a fresh test. Starting a transfer remains a separate action.

Discovery requires a subnet with at most 254 usable hosts. Enter the IP, profile and port manually on larger networks or if the receiver is slow, uses another port or lacks a compatible status reply. **Classic compatible · Version unknown** means the application lookup passed without confirmed rawblue33 identity. Only a native rawblue33 hint enables optional status on 12800 during discovery. For other mappings choose the profile manually and test. Receiver names and versions cannot authenticate a device. Enable **Settings → Protocol log** before discovery for [aggregate diagnostics](docs/guides/DIAGNOSTICS.md).

The last successfully verified endpoint and PC interface address are restored on launch. **Reconnect** runs one targeted validation. Check the IP carefully after DHCP changes. If disconnected, refresh adapters, select the current interface and use discovery or manual entry. Startup never contacts a receiver.

## Console intelligence

Confirm the address before testing or starting a queue. Verification, package additions, confirmed folder imports and a potentially changed console after transfer schedule a read-only check when idle. Each new eligible title ID is queried once per batch. **Cancel check** stops the batch. Use **Check Console** or **Refresh check** to query all current titles manually. Automatic checking stops on a connection failure until revalidation. The footer counts unique titles.

- **Present** means the receiver found the title. **Base present** says nothing about the specific update or DLC. Open **View package details** for receiver-reported application size when available.
- **Base queued** means a matching base is pending earlier in the queue. **Base queued later** and **Base not found** are advisory warnings. You control the order and all transfers.
- **Unknown** means classification, title data or a lookup was unavailable. **Not checked** means no current result. Reordering updates warnings immediately.

**Title present** and **Title not found** show base games only. **Base present** shows dependent updates and DLC. Other filters show dependency warnings or unknown and unchecked rows. Selection and removal apply to visible rows. Switch to **All packages** to reorder or clear. Transfer order and totals always cover the full queue.

Results stay in memory. Receiver revalidation, destination changes and transfer start invalidate the cache. Refresh after changes made outside PKG Nexus. No check installs, skips or removes packages.

Under **Activity**, PC diagnostics work with either profile. After a connection test confirms rawblue33 V3.58 log support, open **Receiver logs** and choose **Refresh Receiver Logs**. Treat the history as untrusted and private. **Copy sanitized summary** copies aggregate counts only. Classic supports automatic checks, remembered settings and filtering without receiver logs or exact version reporting.

## Queue modes

Leave **Auto advance** unchecked for manual confirmation. Enable it to save your preference for future queues. Classic and RawBlue use the same checks. Nexus confirms completion with a second poll of the accepted task after four seconds, even if a small package finished on the first poll. Both replies must report zero error and consistent, complete byte counts for the file, a validated update image or the remainder after resume. Nexus drains the HTTP listener and checks for missing bytes or delivery failures. Overlapping, repeated or interrupted requests alone do not stop progression. Queue edits, an uncertain command or a failed save can prevent the next start. Verify installation on the PS4. **Notify on finish** enables a local completion dialog.

**Pause** and **Resume** act on the same receiver task while Nexus remains open. Keep the source and network available. The controls depend on receiver support. A rejected or uncertain command needs operator attention. **Stop after current** prevents the next automatic start.

### Recover a saved queue

On launch, restore pending packages or review the saved queue. Locate moved files if prompted. A settled queue can clear automatically. Check PS4 Downloads before deciding what happened to an interrupted attempt. **Verified by you**, **Skip package** and **Remove package** are local decisions. **Restart transfer** requires an explicit Start and submits a fresh request from the beginning. Queue recovery never starts a transfer automatically or reconnects to a partial download.

The summary excludes skipped rows from the transfer workload. Failed or cancelled rows count as fully outstanding until skipped or removed. Queue ETA estimates transfer time only. The final average uses package bytes divided by elapsed time from submission to reported transfer completion. The PC rate separately includes repeated HTTP reads.

## Understanding progress

For a diagnostic run, enable **Protocol log** in **Settings** before testing or submitting. It starts off each time you launch the app. The [diagnostic guide](docs/guides/DIAGNOSTICS.md) explains how to read `%LOCALAPPDATA%\local.pkgnexus.desktop\protocol.log`. Error codes, task ID and package connection status are also available in the UI with tracing off. This also enables up to five detailed auto-advance logs of up to 8 MiB each.

The bar, received bytes and ETA reflect RPI data. A dash indicates unavailable data. During retries, the bar retains the last report. **PC bytes served** counts HTTP body bytes produced, including repeats, probes and buffered bytes. Throughput averages that counter over roughly five seconds. Completion describes the receiver's transfer report. Verify installation on the PS4.

While the session is live the receiver may request byte ranges again. Closing the app ends local sharing and cannot guarantee remote cancellation. Keep `queue.json`, its backup, recovery copies and `settings.json` private. They can contain paths, console addresses and attempt metadata. The standard activity log is `%LOCALAPPDATA%\local.pkgnexus.desktop\diagnostic.log`. Startup never scans for receivers or submits packages.

## Frequently asked questions

**Do I need both receivers?**  
No. Run one receiver on the PS4. Select **Classic** for Flatz v1.02 or **rawblue33** for V3.58.

**Can I resume after closing Nexus?**  
Pause and resume work while Nexus stays open. After a restart, restore the queue and review interrupted items on the PS4 before deciding which ones to send again.

**Does 100% mean the package is installed?**  
It means the receiver reported transfer completion. Check **Downloads** on the PS4 for the installation result.

<a id="troubleshooting"></a>

## PS4 PKG sender troubleshooting

[Step-by-step connection and transfer checks](https://pkg-nexus.dvdata.ca/guide/#troubleshooting)

| Symptom | First check |
| --- | --- |
| Window fails to open | Check WebView2 Runtime and extract the verified ZIP to a fresh folder. No adjacent loader DLL is required. |
| Connection test fails | Check RPI, the profile, receiver port and selected private interface. Avoid guest network isolation and unintended VPN routes. |
| Waiting for receiver to initialize transfer statistics | Classic may need one poll to populate counters. Leave the current task running. Repeated invalid polls trigger the existing retry warning. |
| Test works but no download starts | Check inbound access for the app on the trusted private network. Keep the firewall enabled. A successful control request only tests one direction. |
| Failure or uncertain submission | Check PS4 Downloads and the task error code before retrying. Retry returns the item to the queue for a new Start. |
| File changed or unavailable | Restore access to the share or remove and re-add the file after verifying it. |
| Missing artwork | Protected, malformed or unsupported entries and ambiguous base matches use local fallback artwork. |

See [Troubleshooting](docs/guides/TROUBLESHOOTING.md) for receiver-specific steps.

## Privacy and limits

RPI and package downloads use unencrypted HTTP. IP checks cannot authenticate a console cryptographically. Use a trusted LAN, never forward ports and avoid untrusted shares. PKG Nexus itself has no telemetry or online artwork service. The installed Microsoft WebView2 Runtime is a separate component with its own diagnostic and privacy settings. Settings include private paths and addresses. Review screenshots, clipboard history and log excerpts before sharing. Read [Security](SECURITY.md) and the [threat model](docs/security/THREAT-MODEL.md).

One selected receiver and one active transfer. A sleeping PS4 may be silent. Discovery never wakes a console. Private IPv4 only. Up to 2,048 queued packages. One scan can check 100,000 entries and 4,096 directories for 2,048 candidates. Use smaller folders if the limit is reached. Network shares use the current account. Slow storage can delay cancellation until the current OS operation returns. No library, persistent resume, split packages, public URLs, payloads, installers for the receiver, or background service. Basic header checks cannot establish authenticity, ownership or installability.

## Build from source

Use Node 26 with npm, rustup and a Visual Studio x64 developer PowerShell with MSVC C++ tools, DUMPBIN and the Windows SDK. The repository pins Rust 1.100.1 with rustfmt and Clippy and defaults to `x86_64-pc-windows-msvc`. Rustup installs the pin on first use.

```powershell
npm.cmd ci --ignore-scripts
npm.cmd run build
cargo build --locked --workspace
.\target\msvc\x86_64-pc-windows-msvc\debug\pkg-nexus.exe
```

Use `npm.cmd run desktop` to rebuild the frontend and run from source. Run `.\scripts\portable.ps1` from the repository root to build and verify the release, collect notices and write the ZIP, CycloneDX inventory and external checksum manifest in `artifacts/v1.2.1/`. Run `.\scripts\verify-portable.ps1` to repeat verification independently. Internet access is used for dependency acquisition and auditing during development. The application bundles its assets and has no hosted service.

See [Architecture and compatibility](docs/architecture/ARCHITECTURE.md), [Testing](docs/development/TESTING.md), [Security](SECURITY.md), [Threat model](docs/security/THREAT-MODEL.md), [Notices](THIRD-PARTY-NOTICES.md), [Roadmap](docs/development/ROADMAP.md) and [Changelog](CHANGELOG.md).

For release builds, use a clean shell without custom Rust flags. The packaging script remaps local source prefixes and checks the executable for private paths. Development executables can retain these paths. Build times and embedded metadata may vary between toolchains. Verify the published file with its own checksum.

See [Contributing](CONTRIBUTING.md) for the development workflow. Report sensitive issues according to [Security](SECURITY.md).

## License

PKG Nexus is distributed under the [MIT license](LICENSE). See [third-party notices](THIRD-PARTY-NOTICES.md) for component terms. PKG Nexus is independent of Sony Interactive Entertainment.
