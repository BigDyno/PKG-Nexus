# Changelog

## 1.2.1 · Transfer Reliability · Publication pending

- Classic and RawBlue share automatic progression through games and updates. Nexus confirms complete, error-free byte counts on the same task, including small updates that finish immediately.
- Repeated valid initialization replies keep the queue eligible to advance. Unexpected resets after progress still require review.
- Live pause and resume retain the original task and reconcile cumulative or remaining-byte counters. Restoring a saved queue after closing the app brings back pending work. Restarting an interrupted transfer begins at byte zero.
- Overlapping or interrupted reads alone no longer stop a verified transfer. Missing bytes, receiver errors, failed saves and Stop After Current still prevent automatic progression.

See the [release notes](docs/release/v1.2.1/RELEASE-NOTES.md) for receiver testing and limitations.

## 1.2.0 · 2026-12-19

- Restore pending work from a saved queue. Review uncertain attempts, locate moved sources and choose whether to restart. A restart requires a new Start and begins at byte zero.
- Pause and resume the same live receiver task on rawblue33 V3.58. Closing the app ends local sharing.
- Improve opt-in automatic progression across base games, updates and resumed transfers on confirmed rawblue33 V3.58. Manual confirmation remains the default.
- Keep protocol and detailed session logs off at launch. Limit detailed queue logs to five files of up to 8 MiB each.
- Retain the single-executable Windows x64 distribution and static WebView2 loader. See the [release notes](docs/release/v1.2.0/RELEASE-NOTES.md).

## 1.1.1 · 2026-12-15

- Run `pkg-nexus.exe` by itself. The Windows x64 production build now uses pinned Rust MSVC and links the native WebView2 loader statically. Microsoft Edge WebView2 Runtime is still required.
- The executable and portable ZIP are smaller than v1.1.0. The download retains the user guide, license and attribution notices.
- Packaging verifies the static SDK input, executable protections and imports, ZIP contents, checksums and CycloneDX inventory. Transfer, queue and receiver behavior is unchanged.

## 1.1.0 · 2026-12-13

- **Discover Console** finds nearby PS4s on the selected private network and verifies Remote Package Installer before offering selection. A TCP search runs when native discovery finds no usable consoles. Choose **Search Network** to look for additional receivers.
- **Reconnect** checks the last verified destination. Startup restores the address without contacting the console. Manual setup still supports custom ports.
- **Automatic Console Check** is on by default. After verification, it checks distinct queued title IDs over unencrypted LAN HTTP when idle. Disable it in Settings before connecting for manual checks only. Cancel or refresh checks at any time while idle.
- See whether a title or its base is present, spot updates and DLC queued before their base, and filter the queue for review. Filters leave the full transfer order intact. Package details show receiver-reported size when available.
- Classic remains compatible when optional identification is unavailable. Confirmed rawblue33 V3.58 receivers offer on-demand history in Activity with a counts-only copy option. Optional discovery logging records aggregate results.
- Manual confirmation remains the default. **Auto advance** is experimental and opt-in. Check installation separately in PS4 Downloads.

## 1.0.0 · 2026-12-12

Initial stable version prepared locally after the operator verified rc.2 on both tested receivers. Includes the Precision Dark queue, local and SMB streaming, optional experimental advancement, bounded artwork previews, transfer diagnostics and native Windows integration. The runtime is unchanged from rc.2 apart from the version. The portable ZIP now has a versioned top-level folder. Release materials include a CycloneDX SBOM and separate SHA-256 manifest.

## 1.0.0-rc.2 · 2026-12-12

- Recognize the first Classic v1.02 initialization reply without asserting progress. Preserve subsequent retry, cancellation and completion checks.
- Prevent an explicit zero length from completing via a conflicting percentage.
- Show recovered status or queue completion in Activity and retain warning history.
- Record physical rc.1 Classic transfer evidence. Keep rawblue33 V3.58 recommended.

## 1.0.0-rc.1 · 2026-12-12

Feature freeze at v0.4.1. Updated version and Windows resource attribution. Added a fixed settings compatibility test, audited dependencies and grouped notices under licenses/. Added the CycloneDX inventory, portable quick start, public screenshots, release notes and validation checklist. No transfer or UI behavior changes.

The 0.1 series established single-file LAN transfers, task diagnostics and V3.58 query compatibility. The 0.2 series added discovery of local files, sequential queues, optional experimental advancement and Windows progress. The 0.4 series introduced Precision Dark, embedded previews, category-aware artwork reuse, a live graph and native package actions.

## 0.4.1 · 2026-12-12

- Add category symbols and local fallbacks. Reuse available base-game art independently for update and DLC thumbnails and backgrounds.
- Enlarge current speed, label the stepped 60-second graph and retain package identity with completion statistics.
- Add row actions, read-only details, clipboard writes and queue-scoped Explorer selection. Remember valid bounds and maximization.
- Preserve transfer, validation, scanning and progression behavior. No dependency changes.

## 0.4.0 · 2026-12-12

- Introduce Precision Dark, a new SVG mark and native multi-size Windows icon, compact console, grouped settings and collapsible diagnostics.
- Show optional embedded thumbnails, SFO labels and a subdued active background. Bound reads, image decoding and session storage. Retain the original filename and safety checks.
- Plot existing PC speed samples for the last minute. Separate active counters, receiver-reported completion, failure and uncertain outcomes.
- Preserve the v0.2.2 transfer architecture and defer the planned v0.3.0 performance work.

## 0.2.2 · 2026-12-12

- Clear the Windows taskbar without a numerical value and suppress repeated state updates. Record native dispatch failures without interrupting transfers.
- Show the last verified receiver check after transfer preflight as well as manual testing.
- Document the two-package V3.58 hardware run and the potential completion flag. Keep transfer and advancement logic unchanged.

## 0.2.1 · 2026-12-12

- Keep manual progression by default. Offer saved experimental automatic progression with repeated byte checks, extended callback availability and a conservative stop policy.
- Bind cancellation to the active entry and preserve receiver configuration across transitions.
- Add byte-weighted queue progress, transfer ETA, elapsed times, final averages, taskbar progress and optional local completion dialog.
- Expand mock coverage and check dependency advisories. No new dependencies.

## 0.2.0 · 2026-12-12

- Add a session queue, native multi-selection, file and folder drops, reorder controls, bulk removal and completion cleanup.
- Add explicit, cancellable folder scans with recursion, result selection, duplicate detection and bounded resource use. Skip links, junctions and other reparse points.
- Revalidate read-only files before submission and protect the active entry. Stop for errors, uncertain outcomes and operator confirmation between packages.
- Allow late HTTP callbacks for one second, then drain accepted requests for up to four seconds. Show a rolling rate and prompt before closing an active queue.
- Remember validated local settings. Startup leaves package storage and the receiver alone.

## 0.1.2 · 2026-12-12

- Fix a reproducible HTTP 404 when the receiver appends a query to a valid package path. Preserve exact random path authorization, peer restrictions, range semantics and single submission.
- Add a sanitized callback summary to the standard log so a failed attempt can be checked even when the optional protocol log is off.
- Explain duplicate download task errors and test rejection after successful metadata requests.

## 0.1.1 · 2026-12-12

- Preserve 32-bit RPI task and rejection codes with signed, unsigned and hexadecimal displays. Separate malformed progress, refused operations and explicit task errors.
- Show task ID and callback activity. Add optional sanitized protocol logging with per-connection request and body counts. Keep exact URL checks and single submission.
- Add regression coverage for V3.58-style response fields, the first-poll failure sequence, log redaction, HTTP callbacks and message formatting. The original physical failure remains undiagnosed because v0.1.0 discarded its code.

## 0.1.0 · 2026-12-12

Initial private Windows x64 development and portable builds.

- Added an independent Rust transfer engine, manual interface and receiver configuration, read-only RPI checks, direct task submission, progress polling and cancellation.
- Added local and accessible UNC package selection, header checks and per-session HTTP serving with peer restriction, HEAD and concurrent 64-bit byte ranges.
- Added the dark Tauri desktop UI, separate HTTP and receiver metrics, local diagnostics, synthetic mock tests and project documentation.

Hardware compatibility remains pending. No public release was made.
