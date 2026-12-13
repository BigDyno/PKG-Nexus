# PKG Nexus v1.1.0 — Intelligent Console Discovery

Find your PS4, reconnect to a verified receiver and check queued titles before you start a transfer. PKG Nexus is a portable Windows sender for legally obtained PS4 packages and homebrew.

## What’s new

- **Discover Console** uses native PlayStation discovery to find PS4s on your selected private network. It automatically checks for compatible Classic and rawblue33 receivers. You can see the console name, availability and reported application. Only receivers that pass an API check offer **Select**. Confirm the IP on your PS4 before selecting it.
- **Reconnect** tests your last verified destination. Opening PKG Nexus restores the address without making a connection.
- **Console Check** shows whether a title or its base is present. Review warnings when an update or DLC appears before its base. Refresh after changes on the console. A title match cannot prove the installed version or confirm individual updates or DLC.
- **Queue filters** help you review missing bases, order warnings and unchecked titles. Switch to **All packages** to review the complete order. Starting the queue includes hidden packages.
- **Receiver logs** in Activity let you request history from a verified rawblue33 V3.58 receiver. The sanitized summary copies counts only. Classic keeps PC diagnostics and can work without reporting a version.

**Automatic Console Check is on by default.** Once you verify a receiver, PKG Nexus sends distinct queued title IDs to it over unencrypted LAN HTTP when idle. For manual checks only, turn this off in Settings → Console intelligence before connecting. Checks never start transfers.

## Requirements

Windows x64 with [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download-section), a trusted private IPv4 subnet and a PS4 running a compatible receiver. No specific firmware support or comprehensive Windows version matrix is claimed.

| Receiver | PKG Nexus profile | Port | Evidence |
| --- | --- | --- | --- |
| rawblue33 V3.58 | rawblue33 | 12801 | Recommended. Native discovery confirmed before stable promotion. Earlier transfers tested on PS4 Pro. |
| flatz v1.02 | Classic | 12800 | Native discovery confirmed before stable promotion. Earlier transfers tested on PS4 Pro. |
| rawblue33 V3.53 | rawblue33 | 12801 is the profile default. Verify on receiver. | Hardware unverified. |
| Other versions and forks | As applicable | Verify on receiver | Unverified. |

[rawblue33 releases](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) lists V3.58 under the V3.53 project name. [flatz source](https://github.com/flatz/ps4_remote_pkg_installer) is the developer repository. [PKG-Zone](https://pkg-zone.com/details/FLTZ00003) is a third-party listing for Remote PKG Installer v1.02 (FLTZ00003). Obtain the receiver separately. Neither receiver is bundled.

During physical testing of the build promoted to v1.1.0, the operator reported successful native discovery with both supported receivers and no observed issues. The operator also completed the final v1.1.0 smoke test successfully.

## Getting started

1. Obtain `PKG-Nexus-v1.1.0-windows-x64.zip` and `SHA256SUMS.txt`. Run `Get-FileHash .\PKG-Nexus-v1.1.0-windows-x64.zip -Algorithm SHA256` in PowerShell. Check the entire hash against a trusted manifest. A CycloneDX inventory is provided as `SBOM.cdx.json`.
2. Extract the ZIP into a new user-controlled folder. Keep WebView2Loader.dll beside pkg-nexus.exe. The executable is unsigned. If SmartScreen warns, verify the source and checksum. Keep security controls on.
3. Start Remote Package Installer on the PS4. Open **Console**, choose the PC interface on the same private subnet and use **Discover Console** or enter the receiver manually. Select a verified result to test the connection again.
4. Add packages and review the full queue. **Start queue** sends a real installation request. Keep the PC and storage awake. Manual confirmation is the default. **Auto advance remains experimental and opt-in.** Confirm installation in PS4 Downloads even after a transfer reaches 100%. Check uncertain submissions before retrying.

## If discovery misses your console

Discovery supports private IPv4 subnets with up to 254 usable hosts. A sleeping PS4 may be silent. PKG Nexus never wakes it. When no usable consoles reply, a TCP search runs automatically. Choose **Search Network** to replace native results with a fresh search on ports 12800 and 12801. Use manual setup for custom ports or larger networks.

## Privacy and limits

Traffic uses unencrypted HTTP with IP restrictions. Use a trusted LAN. The app has no telemetry, cloud requirement or online artwork service. Settings and logs stay local. Windows and network storage can communicate independently. Throughput depends on storage, network conditions and receiver behavior. There is no persistent queue or installation guarantee.

PKG Nexus is MIT-licensed. Thanks to rawblue33 and flatz for their independent receivers and to the Rust, Tauri, React and WebView2 projects. The archive includes component licenses and notices. This project is independent of Sony Interactive Entertainment.
