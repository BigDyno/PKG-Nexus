# Validation

Run in PowerShell from the repository root with the toolchain described in README. The UI must be built before workspace commands so Tauri can embed it. Engine-only tests do not need the frontend.

```powershell
npm.cmd ci --ignore-scripts
npm.cmd run lint
npm.cmd test
npm.cmd run build
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo test --workspace --release --locked
cargo build --workspace --locked
cargo build --workspace --release --locked
npm.cmd audit
cargo deny --locked --target x86_64-pc-windows-msvc check advisories
cargo deny --locked check advisories
./scripts/portable.ps1
./scripts/verify-portable.ps1
```

## 1.1.1 and later Windows releases

Use the pinned MSVC toolchain. Check `rustup show active-toolchain` and `rustc -vV` from the repository root. The release host and target must be `x86_64-pc-windows-msvc`. Use cargo-deny 0.22.3 and the SDK and Microsoft tools described in [build provenance](../release/v1.1.1/PROVENANCE.md). Earlier GNU instructions below are historical. CI runs the noninteractive suite and validates a local package without uploading it.

Run `cargo test --locked -p pkg-nexus windows_taskbar_smoke -- --ignored --nocapture` on an interactive Windows desktop. Require 10%, 50%, 100% and clear. Keep receiver operations out of smoke tests.

For packaging, use a clean shell without custom compiler flags. The script builds the embedded UI, checks the SDK hashes, remaps source paths and uses `target/msvc`. Review both manifests under `artifacts/v<version>/`. Verification checks exact archive paths, hashes, SBOM identity, file version, x64 GUI headers, normal dependencies, empty delay imports, ASLR, high-entropy ASLR and DEP. Investigate any new import before changing the allowlist. Check the full CycloneDX 1.5 schema and both lockfile inventories independently.

Extract the verified ZIP. Copy only its EXE into an empty user-controlled directory. With a system-only PATH and a fresh external WEBVIEW2_USER_DATA_FOLDER, start there as a normal user. Verify the titled window, enabled Add files control, WebView2 children, no loaded external loader or VC redistributable in the app, normal close and child shutdown. Do not interact with a console. Repeat on a clean Windows x64 host with WebView2 installed and no separate VC++ redistributable where available. Use the same host, fresh profiles and alternating order for comparisons. See [1.1.1 results](../release/v1.1.1/TEST-RESULTS.txt).

## 1.1.0 stable

Run the sequence above, the separate Windows taskbar smoke test and the three advisory checks below. The [stable results](../release/v1.1.0/TEST-RESULTS.txt) separate repeated release-profile cases from distinct passes. The portable script writes to `artifacts/v1.1.0/`. Verify the external manifest and extract the ZIP to verify its internal manifest. The source archive has its own checksum. See [physical evidence](../release/PHYSICAL-VALIDATION.md).

## 1.1.0-beta.3 · local checks

Run the full sequence above, the interactive taskbar test and the three advisory commands below. Run `cargo test --locked -p nexus-engine discovery::` for the synthetic DDP and HTTP cases. The tests inject loopback destinations, use synthetic metadata and evaluate subnet plans without broadcasting. Build with `./scripts/portable.ps1` and verify both manifests under `artifacts/v1.1.0-beta.3/`. See [results](BETA3-TEST-RESULTS.txt), [protocol](NATIVE-DISCOVERY.md) and [pending physical validation](BETA-VALIDATION.md).

## 1.1.0-beta.2 · local checks

Follow the commands above with the separate taskbar and advisory checks below. For the isolated discovery cases run `cargo test --locked -p nexus-engine discovery:: -- --nocapture`. The tests bind only loopback listeners on ephemeral ports and inject the discovery policy. They exercise silent and late status responses, early socket close, legacy hexadecimal replies, unrelated services, identity conflicts, concurrency, target counts and cancellation. See the [analysis](CLASSIC-DISCOVERY.md), [transcript](BETA2-TEST-RESULTS.txt) and [physical checklist](BETA-VALIDATION.md). The portable output is under `artifacts/v1.1.0-beta.2/`.

## 1.1.0-beta.1 · local checks

See the [automated transcript](BETA1-TEST-RESULTS.txt) and [physical checklist](BETA-VALIDATION.md). Run the commands above and the separate Windows taskbar test below. Use `npm.cmd audit`, `cargo deny --locked --target x86_64-pc-windows-gnu check advisories` and `cargo deny --locked check advisories`. The beta.1 portable script wrote to `artifacts/v1.1.0-beta.1/`.

Desktop tests use synthetic queue files, injected lookup outcomes and explicit state transitions. Engine HTTP tests use loopback. Node tests exercise visible selection, dependency classification and title summaries. The synthetic intake test reports local timings without a timing assertion. A simulated webview is separate from a portable smoke test or physical validation.

## 1.1.0-alpha.2 · local checks

See the [alpha.2 transcript](ALPHA2-TEST-RESULTS.txt) and [physical checklist](ALPHA-VALIDATION.md). The workspace suite includes synthetic metadata, loopback lookup and discovery, worker admission, queue edits, generation invalidation, cancellation and partial failure tests. Node tests exercise presentation independently of the network. The separate interactive taskbar test uses `cargo test --locked -p pkg-nexus windows_taskbar_smoke -- --ignored --nocapture`.

The alpha.2 portable script wrote to `artifacts/v1.1.0-alpha.2/`. Do not use a real receiver for automated tests.

## 1.1.0-alpha.1 · local checks

See [test results](ALPHA-TEST-RESULTS.txt) and the [physical checklist](ALPHA-VALIDATION.md). The engine tests in `discovery/tests.rs` inject only loopback endpoints into a private helper. Subnet fixtures are evaluated without sending traffic. The tests in `tests/read_only.rs` cover title and log requests. The desktop tests exercise the operation lock. Run the ignored `windows_taskbar_smoke` separately with an interactive Windows session.

Run `./scripts/portable.ps1` in a clean Windows GNU Rust environment for the prerelease package. The ZIP, SBOM and manifest go under `artifacts/v1.1.0-alpha.1/`. The script builds the embedded frontend before compiling the application.

## 1.0.0 stable release validation

[TEST-RESULTS.txt](../release/TEST-RESULTS.txt) contains the local v1.0.0 command output. See [physical evidence](../release/PHYSICAL-VALIDATION.md) and [release readiness](../release/RELEASE-READINESS.md). Earlier sections below are historical records. The release toolchain is GNU x64. The GitHub workflow targets a hosted Windows runner using default stable Rust and is unexecuted on GitHub. It excludes the interactive taskbar smoke test and never publishes artifacts.

## Automated coverage

`engine/src/tests.rs` starts a real Axum mock on an ephemeral loopback socket, submits synthetic tasks, inspects request bodies and drives HTTP downloads. No physical receiver, real package or external server is needed. Production address checks reject loopback. The tests call an internal constructor. Windows sparse-file tests run `fsutil sparse setflag` against a new temporary file and require a volume supporting sparse files.

| Area | Checks |
| --- | --- |
| Address and protocol | Private subnet host restrictions, malformed addresses, silent receiver timeout, absent version field, legacy bare hex data, 3.58-style version and counters, invalid progress, redirect and response-size rejection |
| Files | Wrong extension, truncated or malformed header, ID, entry count, table and length, Windows special namespaces and streams |
| HTTP | Full GET and HEAD, explicit, open and suffix ranges, end clipping, 416 errors, repeated and conditional ranges, sparse tail beyond 4 GiB, concurrent offsets and interrupted reads |
| Authorization | Wrong peer, invalid path, traversal, query strings, invalid method and old token after server restart |
| Session | Single direct submission, poll failure and recovery, separate PC and console metrics, uncertain replies, stop with ID, cancel during submission and URL revocation |

## v1.0.0-rc.2 validation on 2026-12-12

The [transcript](../release/TEST-RESULTS.txt) covers 87 distinct passes. The seven new Rust loopback cases and two new Activity tests are described in [Release readiness](../release/RELEASE-READINESS.md). The Classic receiver hardware evidence belongs to rc.1. No physical rc.2 installation was attempted. See [pending physical checks](../release/PHYSICAL-VALIDATION.md).

## v1.0.0-rc.1 validation on 2026-12-12

See [Release readiness](../release/RELEASE-READINESS.md) and [actual results](../release/TEST-RESULTS.txt). The new frozen settings sample protects v0.4.1 compatibility independently of the current serializer. The 56 engine and seven desktop tests passed in each profile. Run the graphical test separately with `cargo test --locked -p pkg-nexus windows_taskbar_smoke -- --ignored --nocapture`. Together with 14 Node tests and the native smoke test this gives 78 distinct passes. Windows junction checks ran. Creating a file symlink was unavailable.

The packaged RC ran with a fresh WebView2 profile and only its two runtime files in an external temporary directory, under a non-elevated token and system-only PATH. The existing local settings profile was retained. See the [physical checklist](../release/PHYSICAL-VALIDATION.md) for untested conditions.

## v0.4.1 validation on 2026-12-12

14 Node tests, 56 engine tests and 6 regular desktop tests passed. Both Rust profiles passed. The separate Windows taskbar smoke test accepted 10%, 50%, 100% and clear. Total 77 distinct tests. Windows did not grant file symlink privilege. Junction checks ran. TypeScript, Prettier, Vite, rustfmt, strict Clippy, debug and release builds, npm audit and Windows GNU cargo-deny advisories passed. See ../release/TEST-RESULTS.txt.

New checks cover independent artwork slots, exact and ambiguous matches, session retention and eviction, labels and defaults, copy success and denial, removal policy, stepped scale, average availability, invalid IDs and paths, old settings, invalid bounds and changes in scale.

The optimized Windows app loaded four synthetic files through the native picker and exercised reordering at 1040×750. The initial automation attempt timed out finding the picker. The retry succeeded. A separate compiled development window used a local fixture adapter and isolated identifier. Captures include empty, related and unrelated rows, embedded and fallback identities, active base and update, completed, failed, cancelled, uncertain, settings, diagnostics, menu, details, minimum and maximized views. Normal relaunch preserved the 1004×771 client area at outer position (120,100). Maximized relaunch produced a 1920×1009 client area. This was one physical display configuration. The UI fixture adapter and synthetic packages are excluded from release archives.

Manual follow-up should cover Explorer selection on local and trusted UNC storage, disconnecting a share, real clipboard policy, mixed-DPI displays, monitor removal and a large queue. Physical receiver work requires explicit authorization.

## v0.4.0 validation on 2026-12-12

All 56 engine tests and five noninteractive desktop tests passed in debug and release. The interactive Windows taskbar test ran separately and passed. Eight Node tests passed, for 70 distinct tests. TypeScript, Prettier, rustfmt, Clippy with warnings denied, Vite, both workspace builds and advisory checks passed. The existing Windows file symlink subcase lacked creation privileges. The directory junction case ran.

The preview fixtures cover readable icon0, pic0 and pic1, absent and encrypted entries, short and oversized data, invalid offsets, excessive image width, truncated files, bounded SFO strings and preserved package reads. The UI suite checks the 96-result cache, graph time and count bounds, sample gaps, labels, selection, receiver edits and completion semantics. The earlier queue, cancellation, settings, HTTP and taskbar tests remain in place.

### Visual inspection

- Native Windows v0.2.2 rollback and v0.4.0 release windows at 1040×750 and 760×630. The v0.4.0 release picker loaded four synthetic packages, including a missing image, long names and three SFO categories. Verified reorder and inspected fallback, icons and truncation.
- A separate debug identifier tested first launch without touching existing preferences. The app started empty with the console untested.
- An isolated local Vite configuration fed synthetic states to a compiled Tauri development window for active graph and backdrop, completion, failure, uncertainty, diagnostics, empty queue, settings, minimum and maximized inspection. These scenarios are illustrative. The production Vite build was regenerated without the fixture adapter. No synthetic telemetry or package files are distributed.
- Native scaling was 100%. WebView2 device-scale overrides simulated 125% and 150%. These do not exercise physical multi-monitor DPI transitions.
- With authorization, compare real readable and unsupported artwork, local and UNC packages, transfer and idle taskbar behavior, manual and automatic progression, cancellation, notification and final console state on a physical V3.58 receiver. Verify that unavailable media cannot block unrelated UI commands.

## v0.2.2 validation on 2026-12-12

The regression suite includes 52 engine tests, five noninteractive desktop tests and three frontend tests. New checks exercise no-value clears, repeated idle polls, changed integer progress, dropped updates and verification retained after preflight and completion. The Windows file symlink fixture requires privileges unavailable on this host. The junction regression ran.

The additional native test opens a real Tauri window and runs separately from the default suite. Run it from an interactive Windows session after building the frontend.

```powershell
cargo test --locked -p pkg-nexus windows_taskbar_smoke -- --ignored --nocapture
```

The smoke test passed with four accepted native updates (10%, 50%, 100% and clear). Duplicate percentages and subsequent idle polls produced no additional updates. This verifies dispatch, not the pixels drawn by Explorer. On the target PC, observe the icon through completion, cancellation, failure and a manual pause. Leave each state idle across several polls and check that animation stays off. Verify that a new transfer restores determinate progress. Check the console label after transfer without a manual test, then change the destination and verify that the earlier time is hidden.

## v0.2.1 results on 2026-12-12

52 engine and two desktop tests passed in both profiles. Three Node tests passed. Rustfmt, strict Clippy, TypeScript, Prettier, Vite, debug and release compilation passed. npm audit reported zero vulnerabilities and cargo-deny reported advisories OK for Windows GNU. Windows symlink privilege remained unavailable. The junction test ran.

New cases exercise two sequential automatic submissions with fresh URLs on the same mock receiver, percentage-only review, missing verification, delayed console error, cancellation during verification, Stop After Current and unequal-size weighting. The settings round trip now checks manual defaults and opt-in persistence. Existing tests cover manual confirmation, callback queries, late arrivals, drain timeout, ambiguous POST handling and active item protection. These tests use the engine and queue policy, not a physical console or an end-to-end desktop transfer.

## v0.2.0 results on 2026-12-12

All 45 engine and two desktop tests passed in both debug and release. All three Node tests passed. Strict Clippy, Rust formatting, TypeScript, Prettier, Vite and both workspace builds succeeded. See ../release/TEST-RESULTS.txt for actual command output. These are 50 distinct tests. Repeating the Rust tests in release verifies the optimized code.

The queue regressions in `engine/src/tests/queue.rs` cover multi-file insertion and duplicates, reordering and removal, active protection, clearing completed rows, explicit confirmation and stop after current. Loopback tests cover one submission per package, cancellation, registration refusal, ambiguous replies, late query requests and a stalled drain. Other cases cover recursion, a Windows directory held exclusively, malformed files, 303 entries, a 5 GiB sparse file, replacement, deletion, case folding, a real junction loop, scan cancellation and input bounds. The additional Windows file symlink fixture needs symlink privileges, which were unavailable. The junction and file symlink use the same reparse rejection condition. Desktop tests cover settings round trips, missing folders, unsupported versions, invalid data and bounded logging.

The Windows interface was inspected at 1040×750 and 760×630 at 100% scaling in empty and populated states. Six synthetic files were added with the native picker. Moving the second item up changed the on-screen order. The package list scrolled separately at each width. No console connection or real installation was initiated.

## v0.1.2 results on 2026-12-12

The query regression first returned 404 on v0.1.1. With v0.1.2 the mock receiver probes the original URL and downloads the complete synthetic package with a query and Range header after a single submission. Additional checks cover HEAD, full GET, invalid ranges, wrong peers, absolute URIs, traversal and token mismatches. The query cannot pick another file. No physical installation was attempted.

The duplicate task regression reproduces a 200, two 206 responses and 527,300 bytes served before an RPI rejection with no new task ID. It verifies that there is no resubmission, polling or stop request for the rejected installation.

All 29 engine tests passed in debug and optimized profiles, along with one desktop test and three frontend tests. Rustfmt, Clippy, TypeScript, Prettier and the frontend build passed.

## v0.1.1 results on 2026-12-12

All 26 engine tests passed in debug and optimized profiles. The desktop logging queue test and all three Node UI tests passed. The UI tests use Node's native TypeScript support. TypeScript, Prettier, Vite, rustfmt and strict workspace Clippy passed. npm audit and the Windows GNU cargo-deny advisory check passed.

The new `engine/src/tests/diagnostics.rs` suite covers signed and unsigned status words, quoted and bare hex, empty and malformed fields, V3.58-style progress and missing-task replies, rejection of an installation or stop, loss of submission confirmation, malformed-poll recovery, callbacks, request ranges, status, bytes and log redaction. The two-poll reproduction uses an illustrative error code. The original code was lost. No physical console or real installation was used for this development run.

## v0.1.0 results on 2026-12-12

Windows x64 GNU debug and optimized builds succeeded. All 15 tests passed under both profiles. Rustfmt, strict Clippy, TypeScript and Prettier passed. npm audit reported zero vulnerabilities and cargo-deny reported advisories OK for the Windows GNU graph. The development and optimized windows opened with WebView2. UI Automation observed the untested console state, package and installation controls and native startup activity. The local release window was visually inspected. No hardware or external installation was attempted.

## Remaining manual validation

- On Windows with a trusted share, test native dialog and drag/drop selection of a lawful package from local and UNC storage. Check duplicate drops, drag reordering, scan selection and cancellation, and confirm invalid candidates cannot be added. Disconnect storage during reading and verify error handling. No real SMB share was exercised in the automated suite.
- Check keyboard navigation, resizing, high DPI, WebView2 availability and operation under standard user permissions on a clean machine.
- Only with explicit authorization for the specific console and installation, validate each receiver version, status method, callback connectivity, completion semantics, cancellation and reconnect behavior. Use two independent packages, verify no second submission until confirmation, and check late callbacks after 100%. Record redacted protocol differences.
- Measure CPU, memory and network throughput before making performance comparisons. The sparse test checks offsets and response correctness, not sustained speed.
