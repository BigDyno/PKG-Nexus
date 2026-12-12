# PKG Nexus v0.2.2 development summary

12 December 2026 · Windows x64 · local checkpoint `86a2a8a` preserves v0.2.1.

## Desktop fixes

Every idle snapshot previously sent a clear followed by a progress value. Windows could reactivate the indicator each time. The desktop now sends an explicit no-value clear once and uses determinate whole percentages only during an active transfer. It caches the attempted state and records Tauri dispatch errors without stopping transfers. Errors internal to Explorer may be invisible to the application.

The connection label previously depended entirely on the manual Test connection result. The desktop now records successful receiver preflight as well. The panel shows the time of verification for the matching destination, without continuous network polling.

## Physical baseline

The operator's v0.2.1 physical V3.58 test advanced automatically through two packages totaling 11.87 GiB. The reported average was 59.77 MiB/s over 3 minutes 23 seconds. Both sessions reported completion without faults. The server recorded 776 package requests and zero HTTP 404s.

During transfer the receiver reported `bits=522`. At 100%, two consecutive replies showed `bits=526`, `error=0` and matching received and total byte counts. The difference is bit mask `0x04`. This is a candidate completion flag. One run cannot establish its meaning, installation success or when URL access ends. The field remains diagnostic only. Neither progression mode uses it.

## Validation and limits

See [Testing](TESTING.md) and TEST-RESULTS.txt for automated results. The native Windows smoke test accepted four updates, ending with a single clear. Explorer rendering during a real transfer still needs a visual check. The Windows file symlink privilege was unavailable. The junction test ran. No new dependency, transfer engine edit or progression policy change was made. No physical receiver was contacted during development. The portable build remains unsigned and requires WebView2.

With explicit authorization, repeat the two-package run while observing the taskbar and verification time. Check idle behavior after cancellation, failure and manual pause. Compare sanitized bits across those states and completed tasks, including any late HTTP callbacks, before interpreting the flag.

## Local artifacts

- `artifacts/PKG-Nexus-v0.2.2-windows-x64.zip` contains the portable executable, loader, licenses and documentation.
- `artifacts/PKG-Nexus-v0.2.2-source.zip` contains the working source, tests, manifests, lockfiles, scripts and documentation.
- Each ZIP has a SHA-256 sidecar and an internal SHA256SUMS.txt. No repository or release was published.
