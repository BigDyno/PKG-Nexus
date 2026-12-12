# PKG Nexus v1.0.0-rc.2 · Physical acceptance candidate

12 December 2026 · Windows x64 GNU · Based on the rc.1 source archive

## Compatibility and remaining risk

The operator physically tested flatz Remote Package Installer v1.02 on a PS4 Pro using Classic on port 12800 with PKG Nexus v1.0.0-rc.1. Two base-game and update queues transferred successfully with automatic advancement. In the latest run the base package was 3.46 GiB and averaged 83.41 MiB/s. The queue averaged 79.23 MiB/s with 2/2 transferred, 241 HTTP requests, zero HTTP 404s and no final transfer faults. These are reported transfer observations, not installation confirmation or an rc.2 hardware run.

rawblue33 V3.58 remains the recommended receiver. V3.53 remains provisional. The Classic startup signature is based on an observed reply, not a documented flag. The exception only applies on the first Classic poll after a task ID is accepted. Repeated placeholders intentionally return to protocol retry. Waiting still consumes the first retry interval and never resets the inactivity timer. Nonzero task errors take precedence. Only measured progress can enter completion verification. See [diagnostic rules](DIAGNOSTICS.md).

No physical receiver was used during rc.2 development. Repeat the [acceptance checklist](PHYSICAL-VALIDATION.md) on Classic v1.02 and V3.58 before changing release status. Keep manual confirmation as default. Automatic advancement remains experimental. No task report proves successful installation.

## Modified files relative to rc.1

| Files | Reason |
| --- | --- |
| engine/src/rpi.rs, engine/src/transfer.rs | Identify Classic initialization, preserve diagnostic fields and reject completion when the reported total is zero. Keep the same submission, backoff, cancellation, timeout and verification rules. |
| ui/diagnostics.ts, ui/main.tsx | Select current Activity status, protect unresolved failures, show initialization and final transferred count, and update the visible version. |
| engine/src/tests/queue.rs, engine/src/tests/diagnostics.rs, tests/diagnostics.test.mjs | Extend the scripted loopback receiver, exercise both profiles, adapt the lookup test and add Activity regressions. |
| Cargo.toml, Cargo.lock, package.json, package-lock.json, desktop/tauri.conf.json, SBOM.cdx.json | Update versions and build inventory. Dependency versions are unchanged. |
| ARCHITECTURE.md, DIAGNOSTICS.md, README.md, README.txt, SECURITY.md, THREAT-MODEL.md, ROADMAP.md | Update protocol guidance and compatibility evidence. |
| CHANGELOG.md, DEVELOPMENT-SUMMARY.md, PHYSICAL-VALIDATION.md, RELEASE-NOTES.md, RELEASE-READINESS.md, TESTING.md, TEST-RESULTS.txt | Record the scope, results and remaining physical checks. |

No changes to package serving, buffers, authorization, queue policy, scan logic, preview handling, settings, native integration or security boundaries.

## Automated evidence

[Command transcript](TEST-RESULTS.txt) · [Test guide](TESTING.md)

- 16 Node tests, 63 engine tests and seven regular desktop tests passed. Rust tests ran in debug and release. The separate Windows taskbar test accepted 10%, 50%, 100% and clear. Total 87 distinct passes.
- TypeScript, Prettier, Vite, rustfmt and strict Clippy passed. Windows junction checks ran. File symlink creation lacked privilege.
- Loopback tests verify one submission, a transition to 25% and then completion, direct completion with a second exact report, escalation on a repeated placeholder, cancellation with one stop request, malformed responses and console errors. A placeholder on the second confirmation leaves the outcome uncertain. The persistence test cancels after observing protocol retry. It does not simulate the full 15-minute inactivity deadline.
- The optimized Windows package launched under a non-elevated account in an external temporary directory with only the executable and loader. Four synthetic files loaded into the queue. This smoke test did not exercise a physical receiver.
- The existing rc.1 security review and dependency audits are historical evidence. This patch introduces no dependency changes and does not claim a new full security audit.

## Security assessment carried forward from rc.1

| Area | Evidence and remaining risk |
| --- | --- |
| Network and authorization | Reviewed lib.rs, rpi.rs and server.rs. Private same-subnet host checks, explicit binding, peer filtering before HTTP, OS-generated 192-bit session paths, no redirects, proxy or automatic request retry. Plain HTTP permits observation and IP filtering cannot authenticate the peer. |
| Package serving | Only the exact origin-form path maps to one pinned handle. Query content cannot pick a file. GET and HEAD, bounded range handling, read slots, connection limits, deadlines and revocation are covered in source and loopback tests. Repeated requests can still consume bandwidth. |
| File and input boundaries | Native selection and queue IDs restrict paths. Checked ancestors, reparse rejection, read-only identity recheck and header bounds protect ordinary local use. A hostile share can misreport identity. Header validation cannot determine ownership or safety. SMB requests can stall or use Windows credentials. |
| Images and metadata | Reviewed preview.rs and the renderer. Checked extents, limited SFO text, restricted PNG input, allocation ceilings, resized re-encoding and bounded session reuse. Cache holds 96 thumbnail results and one background. Matches use metadata only and can still be misleading. See [limits](EMBEDDED-METADATA.md). |
| Desktop access | No Tauri plugin grants. CSP restricts scripts and local images. Explorer uses a queue reference, recheck and separate arguments. The parent folder is visible to the webview. Copy actions only write requested fields. Windows history may persist them. Local account compromise remains outside scope. |
| Settings and logs | Versioned 32 KiB input limit, address and placement checks, typed faults and sanitized trace fields. Settings are unencrypted. Diagnostic sizes, timestamps and task IDs may identify activity. Raw receiver bodies, paths and tokens must stay out of reports. |
| Recovery | Ambiguous submission stops progression. Retry requires operator action. Cancellation can be unconfirmed. Repeated byte counts and draining cannot prove installation or rule out late requests. |
| Distribution | Unsigned executable, external WebView2 prerequisite and trusted extraction directory. Pinned loader SHA-256, reviewed component notices and locked manifests reduce substitution risk. Checksums require a trusted source. No independent security certification or legal clearance is implied. |

## Inventory and distribution

The portable ZIP contains the two runtime files, README.txt, LICENSE, SHA256SUMS.txt and licenses/. Notices include the generated Cargo and frontend notices, MPL source links, WebView2 terms, Rust library notices and GNU runtime texts. The source ZIP contains engineering documents, tests and public images. The release manifest covers both archives and the CycloneDX JSON.

The flat CycloneDX 1.5 SBOM lists 431 Cargo components including the engine, 51 npm components and the loader, plus the application as the metadata component. It includes build, test and platform-specific inputs. Lockfile hashes identify downloaded packages. The executable and loader hashes identify the distributed files. Unique references, counts, repeat generation and binary hashes were checked. No independent schema certification or complete OS and compiler inventory is claimed.

## Decision before stable release

No known code blocker emerged. Before stable sign-off, record authorized Classic v1.02 and V3.58 runs against this exact artifact, an offline standard-user test on a clean second PC and a decision on unsigned distribution. Exercise real UNC availability, monitor changes, Explorer and clipboard policy, native taskbar appearance and file symlinks where supported. Restrict platform and receiver claims to verified combinations. Repeat advisory and checksum review if any artifact changes.
