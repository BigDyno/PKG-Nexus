# Architecture and protocol decisions

## Boundaries

- `engine` is an independent Rust crate. A validated `Receiver` binds outbound requests to the chosen local address. `Package` pins an open read-only handle. `run` consumes one pair and a cancellation channel and publishes typed reports. It has no dependency on Tauri, a database or a UI.
- `engine/src/queue.rs` tracks entry IDs, ordered references, guarded edits, revision numbers and terminal states. `scan.rs` performs explicit single-worker discovery. Neither component contacts a receiver.
- `desktop` owns native inputs, preferences, cancellation, activity history and the transfer slot. Commands accept IDs and a receiver configuration. Rust resolves authorized paths. Details can request the parent directory as display text. The webview polls about every 350 ms, requesting rows only when the queue revision changes. Live progress comes from the active report.
- `ui` uses React and TypeScript embedded by Tauri 2. Pointer capture on the row grip keeps reordering separate from native file drops. Buttons offer keyboard reordering. The webview has no filesystem, HTTP, shell or opener plugin.
- `engine/src/server.rs` uses Axum with a Hyper HTTP/1 accept loop so admission checks precede HTTP parsing. Each accepted connection has bounded headers, a watchdog and one response. Disk reads use explicit 64-bit offsets on the selected handle, one block at a time, under backpressure. The 12-slot read semaphore also covers reads still completing after cancellation. There is no rate limiter.

## v0.4.1 changes from a408791

- The sole engine addition is PackageRef::source_path in engine/src/package.rs. It borrows the existing authorized path for Explorer and the source field. Validation, preview, scanning, queue and transfers remain unchanged.
- desktop/src/main.rs resolves a numeric ID with preview_source. Showing the directory requires no I/O. Opening uses one blocking worker, revalidates the package and invokes system Explorer with fixed selection mode and a separate path argument. The model lock is released before storage access.
- desktop/src/settings.rs stores optional logical client size, physical desktop origin and maximize state in version 1. Move and resize update memory. Accepted close saves through the existing temporary-file mechanism. Restore checks minimum dimensions and monitor work areas at current scale before positioning.
- The UI observes the existing preview cache. The graph retains at most 180 samples across 60 seconds. The summary uses queue totals. No new dependencies or permission grants.

## Precision Dark in v0.4.0

See [Design system](DESIGN-SYSTEM.md) and [Embedded metadata](EMBEDDED-METADATA.md). The new preview module is exported from lib.rs. The only queue change is a read-only accessor returning a cloned file reference for an existing ID. It neither reserves nor changes the row. Desktop artwork requests use a single worker outside snapshot and serving paths. The log folder command opens only the app's fixed local directory.

Compared with d58d548, package validation, scanning, RPI, HTTP, diagnostics and transfer modules are unchanged. The queue policy is unchanged. The frontend retains bounded speed samples from existing reports and discards graph state on item change. No additional telemetry or network traffic is needed.

## Discovery and identity

Native multi-selection and file drops append directly. Only a folder dialog or explicit folder drop starts directory discovery. Folder matches enter a review list. Malformed files cannot be selected. A scan ID prevents adding stale results. Case-insensitive normalized path keys reject duplicates. Different hard-link paths remain distinct.

One blocking worker checks up to 2,048 inputs, 4,096 directories, 100,000 visits and 2,048 candidates. Each queue holds up to 2,048 entries. A visited set, 96-component depth bound and reparse rejection limit traversal. Cancellation is cooperative between filesystem operations. Windows can block on an unavailable drive or share. The worker publishes counts without exposing paths in activity logs.

A pending entry keeps its native path, metadata, fixed 1,080-byte header, file identity and timestamps. It holds no open file. Windows checks directory components from the root with reparse-aware handles. At the head of the queue the worker repeats validation and compares the volume serial, file index, creation time, last write, size and header. It hands that same read-only handle to the server. Storage must provide reliable file information. The checks cannot authenticate the entire body.

## Queue and completion decisions

Start validates the current revision and a private IPv4 receiver against the selected local adapter, captures configuration and pins the first pending row. Each explicit continuation validates that captured destination again. A single task owns the slot until its terminal report. Active removal, direct reorder, bulk removal including the active item, and queue clearing are refused. Failure, cancellation and uncertainty block the next task. Retry resets just the blocked entry and moves it to the front. Skip excludes it. Either requires a new Start. Stop after current releases the configuration when the active item ends.

The [flatZ handler](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/server.c) reports progress and task errors. The [API examples](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/README) and available V3.58 observations establish no reliable signal for release of the package URL or installation of this specific task. A title lookup could match pre-existing content. PKG Nexus therefore has no automatic installed state for these profiles.

In manual mode at 100%, the server allows one second for late callbacks, closes admission, then waits at most four seconds for already accepted requests. Expiry aborts the server and produces an uncertain outcome. A clean drain yields **Transfer reported complete**. These time bounds limit resource use and do not establish console finality. If another item is pending, **Confirm & continue** requires an operator check. The old URL expires even if confirmation is delayed. A five-second rolling rate uses HTTP body bytes, separate from receiver totals.

### Experimental progression in v0.2.1

[PS Package Pusher](https://github.com/pinkyBOZZ/PS-Package-Pusher) describes a queue with progress polling and error handling. [Loopayeh](https://github.com/Loopayeh/pkg-sender) describes serial PS4 submissions. Neither description establishes a reliable V3.58 URL-release signal. The flatZ response and available V3.58 evidence support transfer accounting only. The following timing and policy are local experimental choices.

Manual remains the default. With explicit automatic opt-in, keep serving for four extra seconds and poll the same task again before normal grace and drain. A lower second sample resumes tracking. A missing or invalid response stops with uncertainty. Explicit console errors fail the task. Advance only after two full received/total pairs matching the selected file size, at least that many HTTP body bytes produced, no local 404s and successful drain. Partial evidence requires manual review. Overlapping requests can inflate PC counts, so the gate cannot prove delivery or installation. Later callbacks can still fail.

The desktop consumes the terminal report and reserves the next slot under the same mutex. The current revision must match the start revision, cancellation or stopping invalidates progression, and the destination is rebuilt from the captured configuration with fresh interface validation. A stale cancel command cannot affect the next row. No new RPI calls beyond the existing progress operation were introduced.

Overall progress weights finished and active shares by package size. Skipped items are excluded and unsuccessful items count as outstanding in full. Receiver byte rate since submission, or finished bytes divided by accumulated duration, estimates remaining transfer time. Duration ends at the reported 100% sample and excludes verification and drain. HTTP throughput retains its independent rolling counter. Taskbar updates use the native window API. Optional completion uses a local message dialog with counts only.

Version 1 preferences are replaced via a temporary file in local app data. Missing automatic and notification preferences default to false. Loading checks structure, private addresses, port, profile and folder syntax without opening the folder. The preferred interface must still be present to start. No queue, task history or tracing preference is restored. Closing during transfer or confirmation triggers a native warning.

## Reference review

Reviewed public snapshots on 2026-12-12. Links pin the GitHub trees examined. No source, branding, fixtures, binaries or protocol libraries from these projects were imported.

| Reference | Findings and decision |
| --- | --- |
| [PS Package Pusher](https://github.com/pinkyBOZZ/PS-Package-Pusher/tree/b33b3267fa4eada7c999510e42b3b7effb0b644c) · MIT | Rust desktop app with an engine, queue, synchronous RPI client, manual HTTP parser, package reader and mock. Reviewed `src/rpi`, `src/server/http.rs`, `src/pkg/header.rs` and 3.58 response fixtures. Its numeric aliases and header layout were useful evidence. Extracting the blocking network path, broad operations and related error types would require replacing most of the integration. The small header subset and async transport were implemented independently. |
| [Loopayeh/pkg-sender](https://github.com/Loopayeh/pkg-sender/tree/73804c41c079b1d32c60bf3fd555f90fba1af2e4) · MIT | C# core separates installer dispatch and range sources. Reviewed `Ps4Installer.cs` and `RangeFileServer.cs`. Kept single-file serving and explicit RPI selection. Omitted automatic transport discovery, alternate payloads and manifests. |
| [Gkiokan sender](https://github.com/Gkiokan/ps4-remote-pkg-sender/tree/edbc04c4ed28a77e0e3791fdbee759b688b8e8b2) · no usable license identified | Electron/Vue, server configuration, store modules and a flatZ API plugin. Useful functional reference for connection, progress and logging. No directory hosting or copied implementation. |
| [ps4upload](https://github.com/phantomptr/ps4upload/tree/c9f24a8336e771ce073ba39d0adf6021540dad1a) · GPL-3.0-or-later with separate component terms | Tauri/React client launches a Rust engine sidecar and probes readiness. A single in-process library avoids a second control socket, process supervision and persistent service for this scope. |
| [rawblue33](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53) · no source license found | The default tree contains a README and donation image. The README discusses 3.55 and earlier features. [Release notes](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) covered 3.55 through 3.58. No receiver source or 3.53 release asset was available in that listing. No receiver was downloaded or executed. |

## Compatibility matrix

The [original protocol](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/README) and [handler table](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/server.c) establish the classic POST operations. The [3.58 captures](https://github.com/pinkyBOZZ/PS-Package-Pusher/tree/b33b3267fa4eada7c999510e42b3b7effb0b644c/tests/fixtures/rpi-3.58) provide independent evidence for the lookup and progress fields. The operator confirmed a single v0.1.2 transfer on V3.58. The operator also confirmed automatic progression through two packages on v0.2.1.

| Receiver | Starting port | Detection and expected support | Evidence limits |
| --- | ---: | --- | --- |
| rawblue33 3.53 | 12801 | Try classic lookup, direct install, progress with computed percent or bytes, best-effort stop. Version can remain unknown. | Project description and retrospective 3.55 README mention 3.53 dashboard and progress enhancements. Exact 3.53 API and port need confirmation. |
| rawblue33 3.58 (recommended) | 12801 | Same direct family, optional GET `/api/status`, numeric host, decimal JSON, progress aliases, best-effort stop. | [V3.58 notes](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases/tag/V3.58) describe a status version, host checks, earlier concurrent-request crashes and a 30 s download stall timeout. A physical run reached 6,770,851,840 bytes in about 138 seconds with 137 successful polls. All 410 requests succeeded, including 407 with queries. |
| Classic · flatz v1.02 | 12800 | POST family, no version request. Accepts string booleans and legacy bare hexadecimal numbers. | Physically transfer-tested with automatic advancement on PS4 Pro using rc.1. Other forks may differ. |
| Other compatible variants | User supplied | Select the closest profile. Unknown status fields leave version blank. A failed lookup blocks submission. | No scanning, guessing ports or switching transports. Non-classic endpoints need an additional profile implementation. |

`Profile` controls optional probing, with defaults editable in the UI. Every request uses a numeric address. UI strings come from the application. Only validated numeric version, task and progress fields and error codes cross from RPI. The following operations are sequential.

1. Test and preflight POST `/api/is_exists` with a fixed valid-shaped title ID `CUSA00001`. Require success and a boolean or boolean string. This discloses no selection. Optionally read status and accept numeric `version` or `rpi_version`.
2. Bind the server, then POST `/api/install` with `type=direct` and a single URL in `packages`. Accept a successful nonnegative task ID. Never automatically resubmit. Any ambiguous result revokes the URL.
3. POST `/api/get_task_progress` with that task ID. Prefer transferred and total byte pairs, then numeric `progress_percent`. ETA uses reported remaining seconds. Poll about once per second and back off to 2, 4, 8 and 16 seconds after failures. Existing HTTP clients and new ranges remain possible while polling recovers. A console task error ends sharing. Completion is a receiver report, not independent verification of installation.
4. Cancellation drops the server and attempts POST `/api/stop_task` if the task ID is known. There is no deletion or unregistration. A missing reply or in-flight submission leaves the remote outcome uncertain.

## File and request contract

Validate a single regular .pkg with the PS4 magic, big-endian entry count at 0x10, table offset at 0x18, bounded table extent, content ID at 0x40 and package size at 0x430 matching disk length. Required validation does not parse SFO, artwork or executables. Strict checks may exclude unconventional homebrew.

GET returns 200 or 206 for a single inclusive, open-ended or suffix byte range. Clamp end offsets at EOF. Invalid, unsatisfiable, repeated or multipart ranges return 416 and the file length. HEAD returns the full representation headers with no body and ignores Range. Without a stored validator, If-Range yields the full representation. Only the exact temporary path is served. Counters record bytes yielded to HTTP, so retransmissions count again and a disconnect may leave buffered bytes unreceived.

Starting with v0.1.2 the lookup compares the raw origin-form path with the session path. The receiver may append a query string. No query parameters are interpreted, logged or passed to filesystem operations. Absolute-form URIs and mismatched paths remain invalid.

## Transfer diagnostics

The RPI layer separates transport, HTTP, API rejection and task status. A successful progress envelope can still report a terminal task error. The engine normalizes signed and unsigned 32-bit decimal codes, hexadecimal values, numeric strings and explicit BGFT tokens to unsigned bits. Error codes reach IPC as exact numbers. Logs and the interface format the same bits in hexadecimal and decimal. Malformed progress is retried with the existing backoff. Failed control calls retain their own error codes. See [Diagnostics](DIAGNOSTICS.md) for the evidence and limits.

Only the configured peer contributes to connection and parsed-request counters. A trace sink is installed per operation when enabled. It receives allowlisted summaries, never raw HTTP or JSON. Each accepted connection handles one request, so its local connection number correlates headers and final body counts. The desktop sends protocol lines to a bounded writer queue outside the transfer workers.

## Windows status in v0.2.2

The single main window caches the last attempted taskbar state. Snapshot polling still runs every 350 ms. Only a transition or changed integer percentage emits a native call. Active transfers use Normal and the weighted queue percentage. Without an active row, including confirmation pauses, the app sends None without a value. The Windows backend processes the numeric setter after the state setter, so sending both previously re-enabled progress. A Tauri error adds a sanitized activity event without aborting a transfer or repeating identical requests.

A successful manual test or the first Submitting report after receiver preflight records the destination and time in session memory. The UI matches profile, port, adapter and IP before displaying the last verification time. No heartbeat or extra receiver request is made.

## Classic v1.02 compatibility

The operator physically tested flatz Remote Package Installer v1.02 on a PS4 Pro using Classic on port 12800 with PKG Nexus v1.0.0-rc.1. Two base-game and update queues transferred successfully with automatic advancement. In the latest run the base package was 3.46 GiB and averaged 83.41 MiB/s. The queue averaged 79.23 MiB/s with 2/2 transferred, 241 HTTP requests, zero HTTP 404s and no final transfer faults. These are reported transfer observations, not installation confirmation or an rc.2 hardware run.

Classic v1.02 can return a successful first task poll with explicit zero error, all four length and transferred counters zero, both remaining-time fields equal to 4294967295 and no percentage or alternate size counters. Only this shape on the first poll after an accepted Classic submission gets the informational Initializing stage. No bit mask is required. The trace keeps the sanitized numeric fields and reports result=Initializing. The response provides no progress or evidence of completion.

The next check uses the existing two-second delay. A repeated placeholder or malformed poll follows the existing protocol retry path with capped backoff and unchanged inactivity and session deadlines. Nonzero task errors retain priority. Initialization during automatic verification cannot advance the queue. An explicit zero total cannot establish 100% via a conflicting percentage. rawblue33 V3.58 remains recommended and can report a valid explicit 0% while waiting for counters.

## Physical V3.58 observation

The operator's v0.2.1 physical V3.58 test advanced automatically through two packages totaling 11.87 GiB. The reported average was 59.77 MiB/s over 3 minutes 23 seconds. Both sessions reported completion without faults. The server recorded 776 package requests and zero HTTP 404s.

During transfer the receiver reported `bits=522`. At 100%, two consecutive replies showed `bits=526`, `error=0` and matching received and total byte counts. The difference is bit mask `0x04`. This is a candidate completion flag. One run cannot establish its meaning, installation success or when URL access ends. The field remains diagnostic only. Neither progression mode uses it.
