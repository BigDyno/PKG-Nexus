# PKG Nexus v1.0.0 — Initial Stable Release

PKG Nexus is a lightweight Windows sender for legally obtained PS4 packages and homebrew. Build a queue in the Precision Dark interface, check each package and follow the transfer over your own LAN.

## Highlights

- Drag in files or scan a folder on a local drive or trusted SMB share. Review the order before sending one package at a time.
- See embedded titles, versions, category symbols and artwork. Matching updates and DLC can reuse available base artwork.
- Monitor receiver progress, a minute of PC throughput, queue estimates and the final summary. Windows integration includes Explorer selection, clipboard actions, taskbar progress and saved window placement.
- Manual confirmation is the default. Experimental automatic advancement requires repeated completion evidence. Check installation in PS4 Downloads separately. Never retry an ambiguous task without checking its state first.

## Requirements

Windows x64 with [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download-section), a trusted private IPv4 subnet and a PS4 running a compatible receiver. The Windows validation host reported build 26300 x64. No specific firmware support or comprehensive Windows version matrix is claimed.

| Receiver | PKG Nexus profile | Port | Evidence |
| --- | --- | --- | --- |
| rawblue33 V3.58 | rawblue33 | 12801 | Recommended. Physically transfer-tested on PS4 Pro. |
| flatz v1.02 | Classic | 12800 | Physically transfer-tested on PS4 Pro. |
| rawblue33 V3.53 | rawblue33 | 12801 is the profile default. Verify on receiver. | Hardware unverified. |
| Other versions and forks | As applicable | Verify on receiver | Unverified. |

[rawblue33 releases](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) lists V3.58 under the V3.53 project name. [flatz source](https://github.com/flatz/ps4_remote_pkg_installer) is the developer repository. [PKG-Zone](https://pkg-zone.com/details/FLTZ00003) is a third-party listing for Remote PKG Installer v1.02 (FLTZ00003). Obtain the receiver separately. Neither receiver is bundled.

## Getting started

1. Download `PKG-Nexus-v1.0.0-windows-x64.zip` and `SHA256SUMS.txt` from the approved release. Run `Get-FileHash .\PKG-Nexus-v1.0.0-windows-x64.zip -Algorithm SHA256` in PowerShell. Check the entire hash against a trusted manifest. A CycloneDX inventory is provided as `SBOM.cdx.json`.
2. Extract the ZIP into a new user-controlled folder. Keep WebView2Loader.dll beside pkg-nexus.exe. The executable is unsigned. If SmartScreen warns, verify the source and checksum. Keep security controls on.
3. Start RPI, select the matching PC interface and receiver profile and test the connection. Add packages, review the order and choose Start queue. Keep the PC and storage awake.

## Limits and attribution

Traffic uses unencrypted HTTP with IP restrictions. Use a trusted LAN. The app has no telemetry, cloud requirement or online artwork service. Settings and logs stay local. Windows and network storage can communicate independently. Throughput depends on storage, network conditions and receiver behavior. There is no persistent queue or installation guarantee.

PKG Nexus is MIT-licensed. Thanks to rawblue33 and flatz for their independent receivers and to the Rust, Tauri, React and WebView2 projects. The archive includes component licenses and notices. This project is independent of Sony Interactive Entertainment.
