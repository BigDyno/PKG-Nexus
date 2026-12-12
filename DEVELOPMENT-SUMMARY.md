# PKG Nexus v0.2.1 development summary

12 December 2026 · Windows x64 · local checkpoint `4106db1` preserves v0.2.0.

## Queue behavior

Manual confirmation remains the default. Automatic progression is a saved experimental opt-in. It keeps the existing restricted URL alive for four extra seconds and a bounded second progress call before the usual one-second grace and four-second drain. Two received/total pairs must match the file, HTTP production must cover at least the file size and the server must see no 404. Insufficient evidence requires review. A lower second sample resumes tracking. Missing verification, task errors, cancellation or drain failure stop progression.

Only the captured receiver is used. Its interface is revalidated for each new submission. Queue edits invalidate automatic continuation for that item. Stop and cancellation prevent advancement. Cancellation carries the active row ID. No automatic resubmission, deletion, additional endpoints or new dependencies. The existing query-safe path, random token, peer restrictions and read-only validation remain intact.

The compact summary includes completed and skipped counts, weighted progress, remaining bytes, transfer ETA and aggregate rate and duration. Each completed row retains its own rate and duration. PC throughput counts body production separately. Native taskbar progress and an optional local completion dialog use existing APIs.

## Verification and remaining risk

52 engine, two desktop and three frontend tests passed. Both Rust profiles passed. Formatting, lint, compilation and dependency advisory checks passed. Windows file symlink creation was unavailable. The junction regression ran. See TEST-RESULTS.txt and [Testing](TESTING.md).

A physical v0.1.2 transfer previously reached 100% on V3.58. No physical connection was made for this release. Neither repeated counters nor a quiet HTTP server proves installation or guarantees no later callbacks. Buffered and repeated reads inflate server counts. Automatic mode may still advance too soon. Receiver variants, taskbar behavior during real transfers and notification delivery require validation. The portable build is unsigned and requires WebView2.

## Focused physical plan

1. With explicit authorization, use two independent packages of unequal size on V3.58. Start manually and check that the second item waits. Compare console Downloads, reported bytes and redacted callback times.
2. In a separately authorized run, opt in to automatic mode. Observe both full samples, late ranges, task IDs, URL expiry, one submission per item, progress weighting, taskbar and finish dialog. Check installation independently on the PS4.
3. Test Stop After Current and cancellation during verification separately. Interrupt progress polling and verify no replay or second task after uncertainty. Check the console before any retry. Return to manual mode if any callbacks occur after shutdown.

## Local artifacts

- `artifacts/PKG-Nexus-v0.2.1-windows-x64.zip` contains the portable executable, loader, licenses and documentation.
- `artifacts/PKG-Nexus-v0.2.1-source.zip` contains the working source, tests, manifests, lockfiles, scripts and documentation.
- Each ZIP has a SHA-256 sidecar and an internal SHA256SUMS.txt. No repository or release was published.
