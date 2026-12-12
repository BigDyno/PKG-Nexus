# Validation

Run in PowerShell from the repository root with the toolchain described in README. The UI must be built before workspace commands so Tauri can embed it. Engine-only tests do not need the frontend.

```powershell
npm.cmd ci --ignore-scripts
npm.cmd run lint
npm.cmd run build
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --workspace --locked
cargo test --release --locked -p nexus-engine
cargo build --workspace --locked
cargo build --workspace --release --locked
```

## Automated coverage

`engine/src/tests.rs` starts a real Axum mock on an ephemeral loopback socket, submits synthetic tasks, inspects request bodies and drives HTTP downloads. No physical receiver, real package or external server is needed. Production address checks reject loopback. The tests call an internal constructor. Windows sparse-file tests run `fsutil sparse setflag` against a new temporary file and require a volume supporting sparse files.

| Area | Checks |
| --- | --- |
| Address and protocol | Private subnet host restrictions, malformed addresses, silent receiver timeout, absent version field, legacy bare hex data, 3.58-style version and counters, invalid progress, redirect and response-size rejection |
| Files | Wrong extension, truncated or malformed header, ID, entry count, table and length, Windows special namespaces and streams |
| HTTP | Full GET and HEAD, explicit, open and suffix ranges, end clipping, 416 errors, repeated and conditional ranges, sparse tail beyond 4 GiB, concurrent offsets and interrupted reads |
| Authorization | Wrong peer, invalid path, traversal, query strings, invalid method and old token after server restart |
| Session | Single direct submission, poll failure and recovery, separate PC and console metrics, uncertain replies, stop with ID, cancel during submission and URL revocation |

## Local results on 2026-12-12

Windows x64 GNU debug and optimized builds succeeded. All 15 tests passed under both profiles. Rustfmt, strict Clippy, TypeScript and Prettier passed. npm audit reported zero vulnerabilities and cargo-deny reported advisories OK for the Windows GNU graph. The development and optimized windows opened with WebView2. UI Automation observed the untested console state, package and installation controls and native startup activity. The local release window was visually inspected. No hardware or external installation was attempted.

## Remaining manual validation

- On Windows with a trusted share, test native dialog and drag/drop selection of a lawful package from local and UNC storage. Confirm invalid files clear the selection. Disconnect storage during reading and verify error handling. No real SMB share was exercised in the automated suite.
- Check keyboard navigation, resizing, high DPI, WebView2 availability and operation under standard user permissions on a clean machine.
- Only with explicit authorization for the specific console and installation, validate each receiver version, status method, callback connectivity, completion semantics, cancellation and reconnect behavior. Record redacted protocol differences.
- Measure CPU, memory and network throughput before making performance comparisons. The sparse test checks offsets and response correctness, not sustained speed.
