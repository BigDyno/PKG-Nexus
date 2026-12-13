# PKG Nexus v1.1.0 · stable release preparation

13 December 2026 · The operator completed the final stable smoke test successfully and authorized publication of the application release.

## Scope

The promoted application retains the beta.3 behavior. A comparison with the beta.3 source archive confirmed only version substitutions in the application, manifests and lockfiles. No dependency, transfer, queue, discovery, settings or security control changed. The portable script writes each version to its own folder to preserve previous manifests and inventories. See the [release notes](../release/RELEASE-NOTES.md) and [changelog](../../CHANGELOG.md).

## Evidence

The operator reported no observed issues during physical testing of beta.3, including successful native discovery on both rawblue33 V3.58 and flatz Classic v1.02. The [physical record](../release/PHYSICAL-VALIDATION.md) separates that report from older transfer evidence. No individual checklist outcomes were inferred. Release preparation did not contact a console or submit an installation.

The [stable validation run](../release/v1.1.0/TEST-RESULTS.txt) passed 146 distinct tests across 96 engine, 24 desktop, 25 frontend and one separate interactive taskbar check. Debug and optimized suites cover the same Rust cases. Frontend lint and build, rustfmt, strict Clippy, both workspace builds, npm audit and both cargo-deny advisory checks passed. Windows lacked file symlink privileges. The junction test ran.

## Local distribution

Files are under `artifacts/v1.1.0/`. The portable ZIP contains 17 entries. Its 16 internal file hashes and both external manifest entries verified. The extracted EXE and loader match the build and [CycloneDX 1.5 inventory](../release/v1.1.0/SBOM.cdx.json) with 483 components plus the application. Prior stable, alpha and beta manifests also verified. The source ZIP uses a separate SHA-256 sidecar.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| PKG-Nexus-v1.1.0-windows-x64.zip | 6,193,588 | `499CD490969DD8B8BBBDA80CED686C73794EA7EDD5CD3D15D7F0A3F6FFA4C8A8` |
| SBOM.cdx.json | 179,623 | `F62565012C214B1FC84B6413735512477727B78D81BA43FDB3D464AA182F898B` |

The executable is unsigned. Use a trusted private LAN. Automatic Console Check is on by default and sends queued title IDs to the verified receiver over unencrypted HTTP. Automatic advancement remains experimental and opt-in. Check installation on the PS4 separately.

---

# Historical development notes

The following entries describe earlier builds at their review dates. The stable record above supersedes pending validation statements.

# PKG Nexus v1.1.0-beta.3 · native discovery review

13 December 2026 · Local working tree on `feature/receiver-discovery-alpha1` based on `fb07183`. Review includes untracked beta sources. No push, publication, website change, console contact or installation.

## Behavior

Discover Console uses one directed UDP 987 search on the selected private interface. It verifies PS4 replies using the existing read-only lookup and strict optional identification. The [protocol notes](NATIVE-DISCOVERY.md) describe field limits, port ordering, broadcast scope, timeouts and spoofing risks. A valid console remains visible when verification fails. Only verified endpoints can be selected for a fresh test. No usable native replies trigger the corrected TCP sweep. Search Network deliberately replaces native results with a TCP-only list when another receiver may be missing.

The desktop retains the operation slot through all stages. Cancellation and shutdown drop pending work. The UI exposes availability, application, method and verified receiver information. Optional logging records aggregate counts and stage timings. Settings, manual ports, remembered receiver behavior, inventory, queue, transfer engine and HTTP serving remain unchanged from beta.2. No new dependencies.

## Evidence and review limits

[Automated results](BETA3-TEST-RESULTS.txt) cover 146 distinct passes across 96 engine, 24 desktop, 25 frontend and one separately run taskbar test. Both Rust profiles passed, as did formatting, strict linting, advisory checks and both builds. The Windows file symlink subcase lacked privilege. The junction test ran. The simulated Edge exercise used local assets with mocked IPC. No packaged desktop or hardware discovery validation is claimed.

The operator reported beta.2 Classic detection. The [specific correction](CLASSIC-DISCOVERY.md) remains verified by automated tests only. Four independent awake PowerShell observations support protocol feasibility. Rest mode yielded no reply via broadcast or direct search. Standby parsing is physically unverified. Silence cannot establish power state. Complete [independent physical testing](BETA-VALIDATION.md) before release-candidate work.

## Local unsigned Windows x64 package

Under `artifacts/v1.1.0-beta.3/` the portable ZIP is 6,193,950 bytes. Its SHA-256 is `9B7B86D1980D8D94305CFE82176F217957459D3E4EF5D3EFFCED367989344F9C`. SHA256SUMS.txt covers the ZIP and SBOM.cdx.json. All 16 internal hashes and both external entries verified. Both shipped binaries match the build and CycloneDX 1.5 inventory with 483 components plus application. Prior stable, alpha and beta manifests still match. The local source review ZIP has a separate checksum.

---

# PKG Nexus v1.1.0-beta.2 · receiver compatibility review

13 December 2026 · Local working tree on `feature/receiver-discovery-alpha1`, based on `fb07183`. Include the untracked sources when reviewing. This work includes the earlier alpha and beta.1 changes. No remote actions, physical receiver operations or website changes.

## Classic discovery

Beta.1 found rawblue33 V3.58 on hardware. The operator reported that flatz Classic v1.02 connected manually but did not appear in discovery. The [root cause analysis](CLASSIC-DISCOVERY.md) records a reproduced software defect. The old discovery path discarded a successful application lookup when the optional status GET produced no reply. No physical trace establishes which step failed on that PS4. Operator confirmation is still needed.

- `engine/src/rpi.rs` and `engine/src/rpi/read_only.rs` share the lookup and envelope checks between manual and discovery paths. Keep bare hexadecimal support. Distinguish connection errors before normal response parsing. Decouple the connect and request limits for discovery only.
- `engine/src/discovery.rs` requires a validated lookup. Omit GET on 12800. On 12801 use only the remaining endpoint budget. Keep lookup-only compatibility when optional status is unavailable. Reject conflicting structured identities. The same address restrictions, 16 concurrent endpoints and 1.25-second endpoint deadline apply.
- `desktop/src/main.rs` and `ui/main.tsx` pass the session logging preference and write one aggregate outcome for each admitted search when enabled. Diagnostics omit addresses, raw replies, title IDs and package information. A cancelled search cannot publish a partial list. Selecting a result still runs a targeted verification.
- `engine/src/discovery/tests.rs` and desktop tests add regression cases for legacy results, incomplete identification, delayed and closed sockets, unrelated services, bounded work, cancellation and logging.
- Version changes cover Cargo and npm manifests and lockfiles, the Tauri configuration, application header and portable README. No dependency or packaging script change from beta.1. Documentation covers the changelog, README, security, architecture, threat model, diagnostics, testing, roadmap and physical validation.

## Regression review

The [automated transcript](BETA2-TEST-RESULTS.txt) covers **134 distinct passes**. These include 85 engine, 24 desktop, 24 frontend and one separately run Windows taskbar test. Debug and optimized Rust suites repeat cases. Windows file symlink privilege remained unavailable. Junction checks ran. Formatting, strict Clippy, frontend checks, debug and release builds and dependency advisory checks passed.

The beta.1 inventory, preferences, receiver history and queue presentation modules were unchanged. Regression tests cover event-driven automatic checks, cancellation, cache invalidation, manual refresh, queue filtering, hidden-row safety, remembered settings, Classic capability degradation and transfer safeguards. A simulated IPC exercise in Edge also checked selection, confirmation of the chosen Classic endpoint, optional logging, filtering, refresh and safe log rendering. The HTTP server, streaming, transfer completion, queue policy and folder traversal remain unchanged.

## Review limits

A compatible lookup cannot prove device identity. A rawblue33 service on 12800 will appear as Classic-compatible until manually configured and tested with the rawblue33 profile. The manual request budget is longer, so very slow receivers can still require manual entry. Aggregate diagnostics intentionally cannot identify individual hosts. See [physical verification](BETA-VALIDATION.md) for both receivers. The executable is unsigned.

## Local Windows x64 package

All files are under `artifacts/v1.1.0-beta.2/`.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| PKG-Nexus-v1.1.0-beta.2-windows-x64.zip | 6,151,101 | `A25AC2F6A4CB5D5F7C0244AE898C100E5CE82BA2506324CE9C9500B6E1216AD5` |
| SBOM.cdx.json | 179,651 | `2FECADDD2615746FD619EE97C8D22D273A3EAB1FE054212784D87F0B514CA3E2` |
| SHA256SUMS.txt | 188 | `4ABB31F22087E2FDC377917ED947896EECD9F3727330838930DE000E54AB0436` |

Verified all 16 internal hashes, both external manifest entries, executable and loader identity, and CycloneDX 1.5 structure with 483 components plus the application. The stable, alpha.1, alpha.2 and beta.1 archives and SBOMs still matched their respective manifests.

---

The following sections preserve the earlier development records. Their validation status is historical.

## PKG Nexus v1.1.0-beta.1 · independent review

13 December 2026 · Local work on `feature/receiver-discovery-alpha1`, based on `fb07183`. The working tree includes the preceding uncommitted alpha work. Include untracked source files when reviewing it. Stable v1.0.0 remains at `2da39189357dc4d6e183150ea84895fa375a62f9`. No publication, push, merge, website action or physical console operation was performed.

### Review decisions and changed files since alpha.2

| Files | Decisions |
| --- | --- |
| `desktop/src/inventory.rs`, `desktop/src/main.rs` | Verification, file intake, accepted scans and submission arm a single 450 ms deadline. Existing UI snapshots dispatch an eligible event once. One cancellable worker deduplicates strict queue-derived IDs and skips cached outcomes. Manual refresh requests all titles. |
| `desktop/src/settings.rs`, `desktop/src/main.rs` | Legacy settings default to automatic checks on. Save the last verified endpoint separately from form edits. Reconnect requires a click and repeats interface, subnet and protocol checks. Startup performs no receiver I/O. |
| `desktop/src/receiver_logs.rs` | Parameterless IPC requires a confirmed matching rawblue33 log capability. Reuse the bounded GET. Only aggregate counts with fixed labels may be copied. |
| `ui/main.tsx`, `ui/presentation.ts`, `ui/style.css`, `tests/presentation.test.mjs` | Introduce the preference, visible and total counts, base-aware filters, scoped selection, automatic status, disconnected state and explicit Activity viewer. Compute warnings before filtering. No selection change on automatic results. Full clears and reorder require All packages. Transfer includes hidden packages. |
| `engine/src/package.rs`, `engine/src/preview.rs`, `engine/src/tests.rs` | Reuse validated header for table bounds, measure local intake with synthetic fixtures and test changed subnet eligibility. No changes to HTTP serving, streaming, queue policy, scan traversal, completion or the alpha receiver protocol. |
| `Cargo.toml`, `Cargo.lock`, `desktop/tauri.conf.json`, `package.json`, `package-lock.json`, header and portable README | Update version. Reuse the isolated prerelease packaging script and existing dependencies. |
| README, SECURITY, CHANGELOG, docs index, architecture, metadata, threat model, diagnostics, roadmap, testing, validation and review notes | Document network disclosure, profile limitations, operator evidence and remaining checks. |

See [architecture](../architecture/ARCHITECTURE.md) and [threat model](../security/THREAT-MODEL.md). Automatic checks send title IDs over cleartext HTTP. Disable them before verification in Settings for manual operation only. Automatic queue advancement remains a separate opt-in. No title result or log history is persisted. PC diagnostics remain separate. A same-subnet address can change owners. Confirm the device before reconnecting.

### Reliability and limitations

- Foreground receiver actions preempt automatic work and wait for the cancelled future to exit. Transfer, pause, scan review and competing work defer dispatch. Obsolete generations cannot publish. Manual cancellation suppresses cancelled IDs until refresh or invalidation. A transport failure stops automatic work and requires verification. No receiver polling timer was added. A delayed UI snapshot can delay dispatch.
- Each batch has a 120-second deadline and one request at a time. Unknown results are cached to avoid loops. Use Refresh check after external installs or a partial reply. A match proves neither version nor DLC. The latest timestamp identifies the last batch, including when older cached entries remain.
- rawblue33 V3.58 is recommended on 12801. An explicit test confirming the capability enables history. Replies above 64 KiB are rejected. The screen may show private text. Copy omits original lines, including timestamps, filenames and URLs. Counts are descriptive and may overlap. Classic flatz v1.02 on 12800 supports the shared checks and legacy hexadecimal sizes. Exact version and receiver logs are unavailable on Classic.
- Local synthetic warm sample, 256 files, optimized run. Header-only open took 59.16 ms, inspection 54.95 ms and the full scan 60.68 ms. These single samples include filesystem and scheduling noise. No speedup can be inferred. Intake avoids a repeated header read but can still read a 128 KiB table and 128 KiB SFO per candidate. Slow SMB reads may delay cancellation. Large real folders and SMB remain unmeasured.

### Validation

[Automated results](BETA1-TEST-RESULTS.txt) show **125 distinct passes** across 24 frontend, 77 engine, 23 desktop and one separately run Windows taskbar test. Debug and release repeat the same Rust cases. The Windows file symlink subcase lacked privilege. The junction check ran. Formatting, strict lint, frontend and both Rust builds passed. npm and cargo-deny advisory checks passed. The simulated Edge exercise and portable Windows smoke test are separate from the suite count.

The operator confirmed **alpha.1 discovery** and **alpha.2 manual Console Check** on rawblue33 V3.58, plus historical text from its log endpoint. Earlier stable transfers cover both profiles. Beta.1 hardware testing is pending. Follow the [physical checklist](BETA-VALIDATION.md) before drawing broader compatibility conclusions. The executable remains unsigned.

### Local Windows x64 package

All paths below are under `artifacts/v1.1.0-beta.1/`.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| PKG-Nexus-v1.1.0-beta.1-windows-x64.zip | 6,150,320 | `5146BD7749FB03B457D1516A8EBF5F5B04AFDA1CB0FBE174BF77E307DE107911` |
| SBOM.cdx.json | 179,651 | `D3E5A99F57FBBB40857C844535F23C15C0DD3A71C4249DC46F2695C922AB34AC` |
| SHA256SUMS.txt | 188 | `0345BD821CDD7D2AEA7768169A2BE91EFDB8054A9FDDDC838E809F022CE7DE3A` |

All 16 internal manifest entries and both external entries verified. The SBOM matched the CycloneDX 1.5 schema, lock counts, app version and binary hashes. Stable, alpha.1 and alpha.2 ZIP and SBOM hashes matched their manifests.

---

### PKG Nexus v1.1.0-alpha.2 · independent review

13 December 2026 · Local branch `feature/receiver-discovery-alpha1` based on `fb07183`. Work continues in the existing uncommitted alpha.1 tree. No push, merge, website change or publication.

#### Review workflow

Verify the selected console first. Add packages, choose **Check Console** and compare title counts in the queue footer. The check is optional. Use **View package details** to inspect a reported size. Reorder the queue to review base warnings. **Refresh check** rechecks the current queue. No row is automatically skipped, moved, removed or installed.

#### Implementation and files

| Area | Changes |
| --- | --- |
| `engine/src/rpi/read_only.rs` | Mandatory success and presence parsing are separate from optional installed size. An invalid or conflicting size is unavailable. A malformed envelope or failed request remains Unknown. |
| `engine/src/package.rs`, `engine/src/preview.rs` | Retain optional category at intake using the existing bounded SFO reader. Offscreen and evicted thumbnails do not change dependency classification. No additional image decode. |
| `desktop/src/inventory.rs`, `desktop/src/main.rs`, `engine/src/lib.rs` | Require verified settings and a current queue revision. Deduplicate strict IDs, run one cancellable worker, handle typed errors and invalidate the in-memory cache. No model lock across network awaits. |
| `ui/main.tsx`, `ui/presentation.ts`, `ui/style.css` | Separate badges, title summary, progress, refresh, completion time, exact size in details and advisory order warnings. Only pending bases count. |
| Rust unit modules, `engine/src/tests/read_only.rs`, `engine/src/discovery/tests.rs`, `tests/presentation.test.mjs` | Add protocol, classification, deduplication, receiver-session, queue-edit, failure and presentation coverage. |
| Cargo and npm manifests and locks, Tauri configuration, portable README and application header | Version 1.1.0-alpha.2. No new dependencies. |
| README, SECURITY, CHANGELOG and docs | Update [architecture](../architecture/ARCHITECTURE.md), [metadata](../architecture/EMBEDDED-METADATA.md), [threat model](../security/THREAT-MODEL.md), [testing](TESTING.md) and [roadmap](ROADMAP.md). |

The temporary server, streaming and completion loop, queue implementation and discovery implementation are unchanged. A check has a 120-second budget, with 5 seconds per request. Unanswered titles remain unknown. Cache results are published as a batch. Cancel discards the current batch. Refresh replaces previous results. The current receiver is identified by interface address, IP, port and profile. Checks use no diagnostic trace sink. No inventory goes into settings.

#### Validation

[Automated results](ALPHA2-TEST-RESULTS.txt) cover 109 distinct passes including the interactive taskbar case. Debug and optimized Rust runs repeat the same cases. The browser exercise used simulated IPC. The extracted portable app was checked without contacting a PS4. Secret and build-path pattern checks are limited in scope.

The operator subsequently confirmed alpha.1 discovery and alpha.2 manual Console Check on rawblue33 V3.58. No alpha.2 installation test was reported. See [pending physical validation](ALPHA-VALIDATION.md). Earlier [alpha.1 results](ALPHA-TEST-RESULTS.txt) and stable release records remain available.

#### Limitations

- Title IDs travel over cleartext HTTP. Verify the destination. The receiver can misreport presence or size. A match cannot establish exact version, update, DLC, storage location or successful installation.
- Missing or unreliable categories produce Unknown. The title count is independent of package classification. Rechecking is necessary after external console changes. A new title added during a run waits for the next check.
- Reading optional SFO metadata at intake adds bounded I/O per candidate, including folder scans. Slow SMB storage may delay intake. No benchmark or transfer speed claim is made.
- The executable is unsigned. Windows file symlink privilege was unavailable. Junction checks ran. Filtering and the diagnostics viewer are deferred.

#### Local Windows x64 package

`artifacts/v1.1.0-alpha.2/PKG-Nexus-v1.1.0-alpha.2-windows-x64.zip` · 6,110,728 bytes

SHA-256 `ECCCDC489CB6671FAFE119221AE43C0BA9FD669E452387EBC07C5F9A0AC28062`

The sibling SHA256SUMS.txt covers the ZIP and SBOM.cdx.json. Stable and alpha.1 archive and SBOM hashes were rechecked. Extract the entire folder and retain the supplied WebView2 loader.
