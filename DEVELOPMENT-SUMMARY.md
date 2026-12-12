# PKG Nexus v0.4.0 · Precision Dark

12 December 2026 · Windows x64 · local v0.2.2 checkpoint `d58d548`. The existing v0.2.2 portable ZIP remains available for rollback. Performance work is deferred.

## Experience

An original folded N connects the window icon, header and package fallback. The console expands inline. A settings dialog groups preferences and gives access to the local diagnostic folder. The queue keeps compact thumbnails, friendly titles, original filenames, category and version, selection and reorder controls. Progress, speed, estimated time and byte counters share the active panel. A bounded 60-second SVG trace uses existing PC speed reports. Completion shows aggregate transfer results. No installation claim is inferred.

## Engineering scope

The RPI client, server, transfer controller, package validation, scanner and diagnostics implementations are byte-identical to the checkpoint. The only queue change is a read-only ID lookup for an existing reference. The engine exports the new preview module. The desktop adds a single-worker preview command and fixed log-folder action. CSP and Tauri permissions remain unchanged. Previews are independent of the transfer decision.

The png and base64 crates were already locked and are now direct dependencies to decode bounded images, re-encode pixels and send local data URLs. No new dependency versions, UI framework, chart package, service, telemetry or database were introduced. See [Embedded metadata](EMBEDDED-METADATA.md) and [Security](SECURITY.md).

## Verification and limitations

All 70 distinct tests passed, including a separate native Windows taskbar test. Both build profiles and both dependency advisory checks passed. See [Testing](TESTING.md) for the visual matrix, synthetic fixtures, scaling overrides and unavailable file symlink privilege.

No physical receiver or real installation was used. Artwork testing used synthetic packages. Only supported plaintext entries are read. Missing, unsupported or malformed previews fall back locally. Storage calls can stall on unavailable UNC shares and preview eviction can cause a later targeted read. Large queues and moving between physical monitors need further hardware validation. The unsigned build requires WebView2.

With explicit authorization, test a known package with readable artwork alongside a package without previews on V3.58. Compare manual and experimental automatic progression, PC and receiver metrics, the taskbar, notifications, cancellation and late callbacks. Verify actual installation separately on the console.

## Local artifacts

- `artifacts/PKG-Nexus-v0.4.0-windows-x64.zip` contains the portable executable, loader, licenses and documentation.
- `artifacts/PKG-Nexus-v0.4.0-source.zip` contains the working source, tests, manifests, lockfiles, scripts and documentation.
- Separate branding and screenshot ZIPs contain the review assets.
- Each application ZIP has a SHA-256 sidecar and an internal SHA256SUMS.txt. No repository or release was published.
