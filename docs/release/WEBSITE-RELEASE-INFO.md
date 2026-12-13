# PKG Nexus v1.0.0 — Initial Stable Release

**Published 12 December 2026** · Version 1.0.0 · Tag `v1.0.0` · Windows x64

| Portable download | Verified local value |
| --- | --- |
| File | `PKG-Nexus-v1.0.0-windows-x64.zip` |
| Size | 6,048,069 bytes (5.77 MiB) |
| SHA-256 | `39422AC42230831F36FF43D61F2A93F040DAD3ABBA5678FFAE0F5B60DEC8BEEC` |
| Windows signature | Unsigned pkg-nexus.exe. Microsoft WebView2Loader.dll signature verified. |

SmartScreen may warn about the executable. Verify the archive hash and origin before extracting it. Keep Windows protections enabled. Extract the entire directory and launch pkg-nexus.exe.

## Requirements and compatibility

Windows x64 with [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/#download-section), a trusted private IPv4 subnet and a PS4 running a compatible receiver. The Windows validation host reported build 26300 x64. No specific firmware support or comprehensive Windows version matrix is claimed.

| Receiver | PKG Nexus profile | Port | Evidence |
| --- | --- | --- | --- |
| rawblue33 V3.58 | rawblue33 | 12801 | Recommended. Physically transfer-tested on PS4 Pro. |
| flatz v1.02 | Classic | 12800 | Physically transfer-tested on PS4 Pro. |
| rawblue33 V3.53 | rawblue33 | 12801 is the profile default. Verify on receiver. | Hardware unverified. |
| Other versions and forks | As applicable | Verify on receiver | Unverified. |

[rawblue33 releases](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) lists V3.58 under the V3.53 project name. [flatz source](https://github.com/flatz/ps4_remote_pkg_installer) is the developer repository. [PKG-Zone](https://pkg-zone.com/details/FLTZ00003) is a third-party listing for Remote PKG Installer v1.02 (FLTZ00003). Obtain the receiver separately. Neither receiver is bundled.

The upstream release index, developer source and Microsoft runtime page were checked. The PKG-Zone listing was checked in a signed-out browser and identified flatz v1.02 and FLTZ00003. The receiver binary was not downloaded or audited.

## Highlights and limits

Precision Dark puts file and folder selection, queue order, embedded and inherited artwork, package categories and live throughput together. Transfer lawful packages from disk or an accessible network share. Use manual progression or opt into experimental automatic advancement. Verify installation and launch separately on PS4.

The operator reported successful local and SMB transfers. Storage latency, network conditions and the receiver can limit throughput. No guaranteed speed or receiver ranking. Remote reads can stall.

No account, telemetry or online artwork service. Temporary read-only access is limited to authorized files and a selected console IP. HTTP is unencrypted and IP checks cannot authenticate a device cryptographically. Use only a trusted private network. See [security](../../SECURITY.md) and [physical evidence](PHYSICAL-VALIDATION.md).

## Verified public links

- [Repository](https://github.com/BigDyno/PKG-Nexus)
- [Latest stable release](https://github.com/BigDyno/PKG-Nexus/releases/latest)
- [Versioned release](https://github.com/BigDyno/PKG-Nexus/releases/tag/v1.0.0)
- [Windows portable ZIP](https://github.com/BigDyno/PKG-Nexus/releases/download/v1.0.0/PKG-Nexus-v1.0.0-windows-x64.zip)
- [Checksums](https://github.com/BigDyno/PKG-Nexus/releases/download/v1.0.0/SHA256SUMS.txt)
- [CycloneDX SBOM](https://github.com/BigDyno/PKG-Nexus/releases/download/v1.0.0/SBOM.cdx.json)
- [Issue tracker](https://github.com/BigDyno/PKG-Nexus/issues)
- [Security policy](https://github.com/BigDyno/PKG-Nexus/security/policy)
- [Release notes](https://github.com/BigDyno/PKG-Nexus/blob/v1.0.0/RELEASE-NOTES.md)

## Publication verification

GitHub designated v1.0.0 as the latest stable release on 12 December 2026 at 23:50:36 UTC. The tag still identifies `2da39189357dc4d6e183150ea84895fa375a62f9`. The screenshot update on main did not change the distribution. The operator accepted the stable executable smoke test.

All links above returned HTTP 200 without authentication, following redirects. All three published files were downloaded and matched the approved sizes and SHA-256 digests. The ZIP digest is listed above.

| Additional file | Bytes | SHA-256 |
| --- | ---: | --- |
| SHA256SUMS.txt | 181 | `628F0A7FB7C41961221AD826D68300421041C960E76FFE70BDBAFAC9C0B5FDFF` |
| SBOM.cdx.json | 179,623 | `EEF779E86C9BD03F52C895DC9D8A0D0727613354FDC189070D62138FEE2CDD35` |

GitHub secret scanning, push protection and private vulnerability reporting were verified enabled. Private reporting requires a GitHub sign-in. Direct sensitive reports to the security policy.

## Website activation

Use the versioned URLs with the corresponding file sizes and hashes. The latest release link can change over time. Use the synthetic screenshots from main at `c7cb4f5ba0dd6a162af41e18602c65e505e4726e`. The displayed address, status and transfer metrics are illustrative.

Website activation, final domain, indexing and Cloudflare deployment remain under separate management. No website changes were made.
