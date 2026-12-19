# Architecture and protocol decisions

## Boundaries

- `engine` is an independent Rust crate. A validated `Receiver` binds outbound requests to the chosen local address. `Package` pins an open read-only handle. `run` consumes one pair and a cancellation channel and publishes typed reports. It has no dependency on Tauri, a database or a UI.
- `engine/src/queue.rs` tracks entry IDs, ordered references, guarded edits, revision numbers and terminal states. `scan.rs` performs explicit single-worker discovery. Neither component contacts a receiver.
- `desktop` owns native inputs, preferences, cancellation, activity history and the transfer slot. Commands accept IDs and a receiver configuration. Rust resolves authorized paths. Details can request the parent directory as display text. The webview polls about every 350 ms, requesting rows only when the queue revision changes. Live progress comes from the active report.
- `ui` uses React and TypeScript embedded by Tauri 2. Pointer capture on the row grip keeps reordering separate from native file drops. Buttons offer keyboard reordering. The webview has no filesystem, HTTP, shell or opener plugin.
- `engine/src/server.rs` uses Axum with a Hyper HTTP/1 accept loop so admission checks precede HTTP parsing. Each accepted connection has bounded headers, a watchdog and one response. Disk reads use explicit 64-bit offsets on the selected handle, one block at a time, under backpressure. The 12-slot read semaphore also covers reads still completing after cancellation. There is no rate limiter.

## Console intelligence · 1.1.0

Settings version 1 accepts an absent auto_check field as enabled. A separate last_verified endpoint records the private IPv4 pair, port and profile after successful validation. Form edits never promote a new endpoint. Startup restores the endpoint into the form only. Reconnect uses the existing targeted probe, including fresh interface and subnet validation. No startup network request, automatic discovery or transfer follows restoration.

The desktop arms one 450 ms deadline on a successful verification, direct or confirmed folder addition, enabling the preference or a transfer reaching submission. The existing UI snapshot consumes a due event only when no scan or scan review, receiver work, transfer, confirmation or pause conflicts. No additional timer, background service or receiver polling is introduced. A delayed webview can delay dispatch. A sequence of transfers shares the pending refresh until idle. A preflight probe verifies reachability, but the log viewer requires a capability-bearing connection test.

Manual and automatic checks share the receiver slot, sequential lookup and generation check. A foreground receiver action cancels automatic work and awaits worker exit outside the mutex. File intake defers automatic work. An explicit cancellation suppresses the affected IDs until manual refresh, invalidation or a fresh session. A transport failure in automatic mode ends the batch and clears verification. Unknown results stay cached until refreshed. The latest check time describes the last batch, which may reuse older results.

The UI calculates indicators against the full queue before filtering. The filtered list controls visible selection and removal. Result updates cannot change selection. Switching filters explicitly clears selection. Reorder and whole-queue clears require All packages. Start and totals always use the complete queue.

### Inventory and intake

The single intake worker reads the bounded entry table and optional SFO category from the already open package handle. This adds metadata reads, especially relevant to SMB intake. There is no extra image decode or transfer read. Missing, mismatched, encrypted or ambiguous metadata can leave the category unavailable. Categories stay with queue metadata independently of thumbnail visibility and eviction.

The desktop accepts settings and a queue revision for `check_console`. It requires a prior successful check of that local IPv4, remote IPv4, port and profile. It reconstructs the receiver through normal runtime interface and subnet validation. The backend extracts strict title IDs from current content IDs and deduplicates in queue order. The IPC caller cannot provide title IDs or request paths. Automatic jobs use only the verified settings in the model.

One asynchronous worker shares admission with discovery and tests. An active or paused transfer blocks it. It holds the model mutex only for short state reads and updates. One POST at a time uses existing timeouts and the 32 KiB response cap. A 120-second overall budget bounds the run. Failed or unanswered lookups are Unknown. A queue edit refreshes the remaining membership check. Removed titles are skipped before their turn. New distinct IDs wait for the next batch.

A generation identifies each in-memory result set for the verified destination. Cancellation drops the pending request and discards the batch. Revalidation, destination changes, transfer start and close invalidate the generation. Discovery defers automatic work without choosing a receiver. A late response cannot repopulate it. Snapshots include the result map only when its revision changes. A refresh replaces the batch and records its completion time. The map is bounded by the queue size and never serialized into preferences or diagnostics.

The UI joins rows to results by title ID. It recomputes warnings from the first pending base in current order. Only gd is a base, gp is an update and ac is DLC. Unknown classifications make no dependency claim. Only a confirmed absence can trigger an order or missing-base warning. A queued base does not establish installation. The summary counts distinct titles and excludes installed sizes from transfer totals. Size crosses IPC as decimal text for exact 64-bit display. No check changes a row, transfer status or progression rule.

## Receiver discovery and read-only operations · 1.1.0

The connection panel sends the selected local IPv4 address, TCP-only flag and session diagnostics flag to `discover_consoles`. The desktop shares the connection-test lock with discovery and queue start. A paused queue also blocks discovery. Snapshots carry the stage and progress by console or TCP endpoint. Cancellation and window close signal a one-shot channel. The search owns its futures and drops them before unlocking.

`engine/src/discovery.rs` enumerates current private interfaces and requires a contiguous /24 or smaller address range. It skips network, broadcast and all local adapter addresses. [Native discovery](../development/NATIVE-DISCOVERY.md) reuses that allowlist for UDP sources. One ephemeral socket bound to the selected address sends SRCH to the directed broadcast on 987 and collects up to 64 replies in one second. The socket drops before targeted verification. At most 16 consoles run concurrently. Each checks up to two ports sequentially with 1.2 s connect and 3 s overall per port. Known applications prefer their usual port and stop on success. Unknown applications try both. The UI receives session details and a list of verified endpoints per console. Only endpoints expose Select. No device identity is saved.

No usable native response or an explicit Search Network action starts the TCP sweep. Two fixed ports per eligible address yield at most 506 endpoints. Sixteen concurrent futures use the existing bound client with a 550 ms connection limit and no retries. The mandatory request can use the 1.25 second endpoint budget. Any optional request uses only the remaining time. At most 506 POSTs and 253 optional GETs are possible. The TCP connection gates request transmission. There is no extra pre-connect, ICMP or HTTP data to closed ports.

Both ports require the same fixed application existence probe as manual verification. A valid lookup on 12800 is sufficient for Classic compatibility, with unknown version and unverified optional capabilities. Only targeted native verification with an ARIR00001 hint tries status there. On 12801, optional identification uses a fresh connection. GET status must report success, the exact PS4 Remote Package Installer service, a nonempty author of at most 64 bytes, a dotted numeric version of at most 16 bytes and a matching numeric port. Absent status, a closed connection, timeout, non-identifying error page or unsupported response leaves Classic compatibility intact. Only 404 and 405 mark status unsupported. Structured identity claims must validate completely. Conflicts and over-limit bodies fail closed. No fallback can manufacture a rawblue33 version or log capability. [Analysis and limitations](../development/CLASSIC-DISCOVERY.md) cover nonstandard mappings. Manual tests tolerate an unavailable optional status endpoint. Selection applies the existing settings and triggers a new manual check. No package is submitted.

The capability record distinguishes confirmed, unsupported and unverified operations. Status absence is based on the endpoint response. GET log support for a validated 3.58 report reflects operator evidence for that version. No device identity is authenticated and no log is read to infer capability.

`Receiver::lookup` validates four uppercase ASCII letters and five digits before posting. A successful boolean or lowercase boolean string is required. A present title may have no size. Decimal and hexadecimal representations must agree after checked u64 conversion. Null and omitted fields provide no size. The 64-bit all-ones sentinel and signed -1 indicate unavailable size. The presence field is authoritative. Malformed, overflowing or conflicting optional sizes leave size unknown without rejecting a valid presence or receiver probe. Negative replies ignore all sizes. Invalid presence, malformed protocol, rejection or transport failure means Unknown with a typed reason. A title match proves no package identity, version, DLC presence or storage location. It never changes a queue entry.

`Receiver::receiver_log` uses GET only and accepts a bounded UTF-8 body. An explicit media type must be text/plain. The existing 3 s connect and 5 s request limits apply. No raw content flows through the JSON diagnostics path. The parameterless receiver_logs command requires a matching verified rawblue33 profile with confirmed log support. It uses the same exclusive receiver slot. Only Refresh Receiver Logs issues GET /api/log. The 64 KiB reply is rendered through a React text node in a scrollable preformatted view. Closing drops the view. Clipboard output uses only hard-coded labels and line counts generated in Rust. No raw line, URL or identifier is exported.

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

### Automatic progression in v1.2.0

[PS Package Pusher](https://github.com/pinkyBOZZ/PS-Package-Pusher) describes a queue with progress polling and error handling. [Loopayeh](https://github.com/Loopayeh/pkg-sender) describes serial PS4 submissions. Neither description establishes a reliable V3.58 URL-release signal. The flatZ response and available V3.58 evidence support transfer accounting only. The following timing and policy are local experimental choices.

Manual confirmation remains the default. Opt-in progression polls the same task again after four seconds. A lower reading returns to tracking. Missing verification, a receiver error, a local 404 or a failed drain stops progression. The general path checks exact full-file counters twice and sufficient aggregate HTTP production.

Only a confirmed rawblue33 V3.58 session uses the enhanced decision. Receiver counters must match the authorized file, a validated update image or a corroborated remainder. Separate bounded interval unions track unique production and clean or interrupted responses by live segment. Retries cover their actual ranges. A retained prefix requires a controlled pause, supported prior production and a matching restart. A revised total must identify the same file position. The frozen sample can lag. No post-terminal body production is allowed. Ambiguous state words can require up to two extra delayed reads. Unresolved gaps, contradictory data and accounting exhaustion prevent advancement even with diagnostics off.

Pause and Resume post `pause_task` and `resume_task` for the active task. They retain the listener and open source during the live session. No restart credentials are saved. Support is established by operation and is physically verified on rawblue33 V3.58.

The desktop durably records intent before submission, tracks acceptance and waits for a terminal storage acknowledgment before reserving a successor. Revision, destination, mode, stopping, cancellation, unresolved outcomes and retry permissions are checked independently of engine eligibility. A stale cancel command cannot affect the next row.

Overall progress weights finished and active shares by package size. Skipped items are excluded and unsuccessful items count as outstanding in full. Receiver byte rate since submission, or finished bytes divided by accumulated duration, estimates remaining transfer time. Duration ends at the reported 100% sample and excludes verification and drain. HTTP throughput retains its independent rolling counter. Taskbar updates use the native window API. Optional completion uses a local message dialog with counts only.

Preferences and queue state are separate. Preferences default to manual progression, notifications off and automatic Console Check on. Session diagnostics always start off. The storage worker uses a single-owner lock, versioned queue snapshots and a backup. Recovery validates the stored generation and file identity. Pending rows can be restored, settled queues can clear and ambiguous attempts require review. Conflicting or damaged storage may require backup review. Unsupported data is protected. Restoration never initiates a transfer. A user-authorized restart is a new submission.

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

Version 1.2.0 retains the static WebView2 loader. See the [physical record](../release/PHYSICAL-VALIDATION.md) for the tested queue and receiver boundaries.

The [original protocol](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/README) and [handler table](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/server.c) establish the classic POST operations. The [3.58 captures](https://github.com/pinkyBOZZ/PS-Package-Pusher/tree/b33b3267fa4eada7c999510e42b3b7effb0b644c/tests/fixtures/rpi-3.58) provide independent evidence for the lookup and progress fields. The operator confirmed a single v0.1.2 transfer on V3.58. The operator also confirmed automatic progression through two packages on v0.2.1.

| Receiver | PKG Nexus profile | Port | Evidence |
| --- | --- | --- | --- |
| rawblue33 V3.58 | rawblue33 | 12801 | Recommended. Discovery and transfers tested. Six-row queue, native pause/resume and automatic progression through games and updates physically validated. |
| flatz v1.02 | Classic | 12800 | Earlier PS4 Pro discovery and transfer tests. Whole-file progression checks only. Native pause/resume and unattended update sequencing unverified. |
| rawblue33 V3.53 | rawblue33 | 12801 is the profile default. Verify on receiver. | Hardware unverified. |
| Other versions and forks | As applicable | Verify on receiver | Unverified. |

[rawblue33 releases](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) lists V3.58 under the V3.53 project name. [flatz source](https://github.com/flatz/ps4_remote_pkg_installer) is the developer repository. [PKG-Zone](https://pkg-zone.com/details/FLTZ00003) is a third-party listing for Remote PKG Installer v1.02 (FLTZ00003). Obtain the receiver separately. Neither receiver is bundled.

Profile labels and editable defaults come from ui/main.tsx. During manual tests and transfer preflight only rawblue33 attempts the optional status GET. Classic uses the POST family and accepts string booleans and legacy bare hexadecimal numbers. The startup exception is limited to the first Classic poll. See [physical evidence](../release/PHYSICAL-VALIDATION.md).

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

The RPI layer separates transport, HTTP, API rejection and task status. A successful progress envelope can still report a terminal task error. The engine normalizes signed and unsigned 32-bit decimal codes, hexadecimal values, numeric strings and explicit BGFT tokens to unsigned bits. Error codes reach IPC as exact numbers. Logs and the interface format the same bits in hexadecimal and decimal. Malformed progress is retried with the existing backoff. Failed control calls retain their own error codes. See [Diagnostics](../guides/DIAGNOSTICS.md) for the evidence and limits.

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
