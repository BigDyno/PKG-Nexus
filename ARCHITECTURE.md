# Architecture and protocol decisions

## Boundaries

- `engine` is an independent Rust crate. A validated `Receiver` binds outbound requests to the chosen local address. `Package` pins an open read-only handle. `run` consumes one pair and a cancellation channel and publishes typed reports. It has no dependency on Tauri, a database or a UI.
- `desktop` owns file picking, drag events, adapter selection, single-task exclusion, selection IDs, activity history and logging. A stale selection ID cannot start a new package. Blocking file operations use blocking workers. The UI polls a small snapshot at 400 ms intervals. IPC accepts no arbitrary file path or URL.
- `ui` uses React and TypeScript, built with Vite and embedded by Tauri 2. Native controls handle file paths. The webview has no filesystem, HTTP, shell or opener plugin. Session state is deliberately volatile. SQLite is deferred until there is a library or durable queue.
- `engine/src/server.rs` uses Axum with a Hyper HTTP/1 accept loop so admission checks precede HTTP parsing. Each accepted connection has bounded headers, a watchdog and one response. Disk reads use explicit 64-bit offsets on the selected handle, one block at a time, under backpressure. The 12-slot read semaphore also covers reads still completing after cancellation. There is no rate limiter.

## Reference review

Reviewed public snapshots on 2026-12-12. Links pin the GitHub trees examined. No source, branding, fixtures, binaries or protocol libraries from these projects were imported.

| Reference | Findings and decision |
| --- | --- |
| [PS Package Pusher](https://github.com/pinkyBOZZ/PS-Package-Pusher/tree/b33b3267fa4eada7c999510e42b3b7effb0b644c) · MIT | Rust desktop app with an engine, queue, synchronous RPI client, manual HTTP parser, package reader and mock. Reviewed `src/rpi`, `src/server/http.rs`, `src/pkg/header.rs` and 3.58 response fixtures. Its numeric aliases and header layout were useful evidence. Extracting the blocking network path, broad operations and related error types would require replacing most of the integration. The small header subset and async transport were implemented independently. |
| [Loopayeh/pkg-sender](https://github.com/Loopayeh/pkg-sender/tree/73804c41c079b1d32c60bf3fd555f90fba1af2e4) · MIT | C# core separates installer dispatch and range sources. Reviewed `Ps4Installer.cs` and `RangeFileServer.cs`. Kept single-file serving and explicit RPI selection. Omitted automatic transport discovery, alternate payloads and manifests. |
| [Gkiokan sender](https://github.com/Gkiokan/ps4-remote-pkg-sender/tree/edbc04c4ed28a77e0e3791fdbee759b688b8e8b2) · no usable license identified | Electron/Vue, server configuration, store modules and a flatZ API plugin. Useful functional reference for connection, progress and logging. No directory hosting, scanning or copied implementation. |
| [ps4upload](https://github.com/phantomptr/ps4upload/tree/c9f24a8336e771ce073ba39d0adf6021540dad1a) · GPL-3.0-or-later with separate component terms | Tauri/React client launches a Rust engine sidecar and probes readiness. A single in-process library avoids a second control socket, process supervision and persistent service for this scope. |
| [rawblue33](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53) · no source license found | The default tree contains a README and donation image. The README discusses 3.55 and earlier features. [Release notes](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) covered 3.55 through 3.58. No receiver source or 3.53 release asset was available in that listing. No receiver was downloaded or executed. |

## Compatibility matrix

The [original protocol](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/README) and [handler table](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/server.c) establish the classic POST operations. The [3.58 captures](https://github.com/pinkyBOZZ/PS-Package-Pusher/tree/b33b3267fa4eada7c999510e42b3b7effb0b644c/tests/fixtures/rpi-3.58) provide independent evidence for the lookup and progress fields. All hardware rows remain unverified here.

| Receiver | Starting port | Detection and expected support | Evidence limits |
| --- | ---: | --- | --- |
| rawblue33 3.53 | 12801 | Try classic lookup, direct install, progress with computed percent or bytes, best-effort stop. Version can remain unknown. | Project description and retrospective 3.55 README mention 3.53 dashboard and progress enhancements. Exact 3.53 API and port need confirmation. |
| rawblue33 3.58 | 12801 | Same direct family, optional GET `/api/status`, numeric host, decimal JSON, progress aliases, best-effort stop. | [V3.58 notes](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases/tag/V3.58) describe a status version, host checks, earlier concurrent-request crashes and a 30 s download stall timeout. Exact version field and method are probed opportunistically. |
| Classic flatZ | 12800 | POST family, no version request. Accepts string booleans and legacy bare hexadecimal numeric tokens outside JSON strings. | Original source and README. Forks can differ. |
| Other compatible variants | User supplied | Select the closest profile. Unknown status fields leave version blank. A failed lookup blocks submission. | No scanning, guessing ports or switching transports. Non-classic endpoints need an additional profile implementation. |

`Profile` controls optional probing, with defaults editable in the UI. Every request uses a numeric address. UI strings come from the application. Only validated numeric version, task and progress fields and error codes cross from RPI. The following operations are sequential.

1. Test and preflight POST `/api/is_exists` with a fixed valid-shaped title ID `CUSA00001`. Require success and a boolean or boolean string. This discloses no selection. Optionally read status and accept numeric `version` or `rpi_version`.
2. Bind the server, then POST `/api/install` with `type=direct` and a single URL in `packages`. Accept a successful nonnegative task ID. Never automatically resubmit. Any ambiguous result revokes the URL.
3. POST `/api/get_task_progress` with that task ID. Prefer transferred and total byte pairs, then numeric `progress_percent`. ETA uses reported remaining seconds. Poll about once per second and back off to 2, 4, 8 and 16 seconds after failures. Existing HTTP clients and new ranges remain possible while polling recovers. A console task error ends sharing. Completion is a receiver report, not independent verification of installation.
4. Cancellation drops the server and attempts POST `/api/stop_task` if the task ID is known. There is no deletion or unregistration. A missing reply or in-flight submission leaves the remote outcome uncertain.

## File and request contract

Validate a single regular .pkg with the PS4 magic, big-endian entry count at 0x10, table offset at 0x18, bounded table extent, content ID at 0x40 and package size at 0x430 matching disk length. There is no SFO, icon or executable parsing. Strict checks may exclude unconventional homebrew.

GET returns 200 or 206 for a single inclusive, open-ended or suffix byte range. Clamp end offsets at EOF. Invalid, unsatisfiable, repeated or multipart ranges return 416 and the file length. HEAD returns the full representation headers with no body and ignores Range. Without a stored validator, If-Range yields the full representation. Only the exact temporary path is served. Counters record bytes yielded to HTTP, so retransmissions count again and a disconnect may leave buffered bytes unreceived.

Starting with v0.1.2 the lookup compares the raw origin-form path with the session path. The receiver may append a query string. No query parameters are interpreted, logged or passed to filesystem operations. Absolute-form URIs and mismatched paths remain invalid.

## Transfer diagnostics

The RPI layer separates transport, HTTP, API rejection and task status. A successful progress envelope can still report a terminal task error. The engine normalizes signed and unsigned 32-bit decimal codes, hexadecimal values, numeric strings and explicit BGFT tokens to unsigned bits. Error codes reach IPC as exact numbers. Logs and the interface format the same bits in hexadecimal and decimal. Malformed progress is retried with the existing backoff. Failed control calls retain their own error codes. See [Diagnostics](DIAGNOSTICS.md) for the evidence and limits.

Only the configured peer contributes to connection and parsed-request counters. A trace sink is installed per operation when enabled. It receives allowlisted summaries, never raw HTTP or JSON. Each accepted connection handles one request, so its local connection number correlates headers and final body counts. The desktop sends protocol lines to a bounded writer queue outside the transfer workers.
