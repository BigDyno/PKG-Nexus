# PKG Nexus v0.2.0 development summary

12 December 2026 · Windows x64 · private local build

## Delivered

The working v0.1.2 receiver integration was checkpointed locally as `5f355df`. This release uses the updated working tree. The RPI client, request authorization and query-compatible range handling are preserved. The sender adds a session queue, native multi-file selection, file and folder drops, manual scans with optional recursion, result selection, progress, duplicate filtering, reordering and bulk cleanup. The UI shows validated header information and the rolling PC rate alongside receiver progress.

The operator selects the destination and starts one item. Pending packages hold no open handles. Revalidation checks the path, identity, timestamps, header and length before the selected file can be served. A single active transfer owns the pinned handle. Changes and inaccessible files stop the queue. Retry and skip are explicit local edits. Neither submits a task. The app never automatically repeats an ambiguous installation or deletes existing console tasks.

## Compatibility and limits

The previous server compared the request path plus query with a path-only token. This reproduced HTTP 404 locally and explains the V3.58 retest code `0x80991404`. The original failed request was unavailable. The v0.1.2 fix compares only the exact raw authorized path. A subsequent physical run transferred 6,770,851,840 bytes in about 138 seconds at approximately 49.1 MB/s. All 410 requests succeeded, including 407 with queries. All 137 progress polls succeeded. A separate duplicate task rejection (`0x80990015`) needs review in Downloads.

No supported profile establishes successful installation or guarantees the last package request has occurred at 100%. We allow one second of late arrivals and four seconds of draining. A timeout leaves the outcome uncertain. A clean transfer report pauses before the next package for **Confirm & continue**. Keep the console visible. A remote request after shutdown cannot use the expired URL. See [Architecture](ARCHITECTURE.md) for evidence and bounds.

One scanner, 2,048 queue entries and 2,048 scan candidates keep memory and disk access bounded. No file watchers, automatic rescans, whole-file hashing or persistent queue. Offline drives may delay cancellation. Trusted Windows storage must supply consistent file identity. Local settings include a private folder and addresses. Keep them private. Package serving uses plaintext on a trusted private IPv4 subnet with a random URL and peer restriction. The Windows package is unsigned and requires WebView2.

## Verification and recommended hardware checks

- 45 engine tests and two desktop tests passed in debug and release. Three UI tests passed. Lint, formatting and compilation passed. See TEST-RESULTS.txt and [Testing](TESTING.md).
- The Windows window was inspected at both supported sizes with an empty queue and six synthetic files. The real junction regression passed. Windows did not grant file symlink creation. Physical drag gestures, real UNC shares, removable storage, high DPI and a clean-machine installation still need manual validation.
- No physical receiver was contacted for v0.2.0. With explicit authorization, test two independent packages on V3.58. Check late HTTP requests, verify installation at the console, confirm progression manually, then exercise stop after current, cancellation and connectivity loss in separate runs. Check for existing tasks before retry. Validate V3.53 and classic receivers separately.

## Local artifacts

- `artifacts/PKG-Nexus-v0.2.0-windows-x64.zip` contains the portable executable, loader, licenses and documentation.
- `artifacts/PKG-Nexus-v0.2.0-source.zip` contains the working source, tests, manifests, lockfiles, scripts and documentation.
- Each ZIP has a SHA-256 sidecar and an internal SHA256SUMS.txt. No repository or release was published.
