# PKG Nexus v1.0.0 — Initial Stable Release

**Pre-launch handoff** · Version 1.0.0 · Tag `v1.0.0` · Windows x64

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

The upstream release index, developer source and Microsoft runtime page were checked. The Classic listing details come from the operator. Its dynamic content and download were not independently verified. Avoid presenting a mirror as an official release.

## Highlights and limits

Precision Dark puts file and folder selection, queue order, embedded and inherited artwork, package categories and live throughput together. Transfer lawful packages from disk or an accessible network share. Use manual progression or opt into experimental automatic advancement. Verify installation and launch separately on PS4.

The operator reported successful local and SMB transfers. Storage latency, network conditions and the receiver can limit throughput. No guaranteed speed or receiver ranking. Remote reads can stall.

No account, telemetry or online artwork service. Temporary read-only access is limited to authorized files and a selected console IP. HTTP is unencrypted and IP checks cannot authenticate a device cryptographically. Use only a trusted private network. See [security](SECURITY.md) and [physical evidence](PHYSICAL-VALIDATION.md).

## Proposed addresses · unpublished

- Repository · `https://github.com/BigDyno/PKG-Nexus`
- Release · `https://github.com/BigDyno/PKG-Nexus/releases/tag/v1.0.0`
- Download · `https://github.com/BigDyno/PKG-Nexus/releases/download/v1.0.0/PKG-Nexus-v1.0.0-windows-x64.zip`
- Checksums · `https://github.com/BigDyno/PKG-Nexus/releases/download/v1.0.0/SHA256SUMS.txt`
- SBOM · `https://github.com/BigDyno/PKG-Nexus/releases/download/v1.0.0/SBOM.cdx.json`
- Issues · `https://github.com/BigDyno/PKG-Nexus/issues`
- Security policy · `https://github.com/BigDyno/PKG-Nexus/security/policy`

## Activation checklist

Keep pre-launch indexing disabled and downloads inactive until publication is approved. Confirm the final site URL, repository visibility, tag and release assets. Test every destination signed out, download again and compare size and SHA-256 with this handoff. Confirm private reporting works before advertising it. Recheck receiver listings. Use only the synthetic images in docs/screenshots with the version context from the README. Obtain separate approval for the Cloudflare Workers static assets deployment via Wrangler and the indexing change. No website changes or deployment were made.
