# PKG Nexus v1.0.0 · 12 December 2026

**READY FOR PUBLICATION, pending explicit approval.** The owner authorized local promotion conditional on refreshed checks. Those checks passed. No mandatory blocker remains for the documented scope. No remote repository, release, website change or installation was authorized by this decision.

## Evidence

- The [operator's PS4 Pro retest](PHYSICAL-VALIDATION.md) covered rawblue33 V3.58 (recommended) and flatz v1.02 Classic. Four transfers across two queues produced 480 requests, zero 404s and no new protocol faults. Automatic advancement succeeded on both receivers. Stable carries forward this rc.2 evidence. No fresh hardware test of the stable executable was performed.
- [Local tests](TEST-RESULTS.txt) passed on rc.2 and stable. Each suite covered 63 engine, seven desktop, one separately invoked native taskbar and 16 frontend tests. Optimized tests also passed with the final path remapping. Formatting, lint, strict Clippy, TypeScript, embedded UI and Windows builds passed. Existing settings coverage includes legacy inputs. Hosted CI awaits an approved push.
- The initialization exception remains limited to the initial successful response with zero counters and unknown time values. It consumes bounded polling attempts. Invalid replies, receiver errors and cancellation retain their handling. Tests cover recovery, immediate completion candidates, persistent invalidity, both profiles, Activity recovery and advancement. Zero counts cannot complete a transfer. Matching valid completion reports remain necessary. HTTP byte counts never authorize advancement.
- The final extracted executable and loader ran outside the workspace as a standard user with developer tools off PATH and no engineering files. Four synthetic items loaded. This exercised the installed WebView2 Runtime on the build host. A pristine second OS installation remains unverified.

## Security and distribution

Review of the accepted source found no change to explicit interface binding, private subnet and peer restrictions, temporary random URLs, read-only authorized handles, range validation, resource and retry bounds, metadata and artwork limits, Tauri restrictions or diagnostic redaction. No telemetry, external artwork lookup or cloud account. Ambiguous submissions are never automatically repeated.

A preliminary binary contained private build paths. Its artifacts were isolated locally. Rust now remaps compiler paths and the packaging script checks for recurrence. The replacement passed the privacy scan. Keep older local builds and logs private. Tracked files and reachable history were reviewed for credentials, personal data, private paths, logs, archives, packages, binaries and artwork. Address examples and test fixtures are synthetic. Preserve upstream contact details in license notices. No confirmed leaked credential or release-blocking vulnerability was found. Pattern scans have limited coverage.

npm audit and cargo-deny advisory checks passed on the same locked dependency versions. No known applicable advisory required a change. [License review](../../THIRD-PARTY-NOTICES.md) supports retaining MIT for project code. The distribution preserves component terms including WebView2 SDK notices, Rust standard library attribution and Windows GNU runtime terms. No unresolved licensing blocker identified. The CycloneDX 1.5 inventory covers 483 components plus the application, including build dependencies. Schema structure, lock counts, unique references, version, runtime hashes and repeat generation were checked.

HTTP is cleartext. IP restrictions provide no cryptographic identity. Use a trusted LAN. The receiver is independent software. Automatic advancement remains experimental. Verify installation and launch on the console. Remote storage can delay cancellation. Windows may warn about the unsigned application. The loader signature verified. Checksums alone cannot establish publisher identity.

## Changes from 4e31efb

- Only version substitutions in Cargo.toml, Cargo.lock, package.json, package-lock.json, desktop/tauri.conf.json and ui/main.tsx. No transfer, settings, UI behavior or dependency change.
- scripts/portable.ps1, SBOM.cdx.json, .gitignore, synthetic queue screenshot, repository guidance, release documents, validation results, issue templates and a read-only CI workflow. Use `git diff --name-status v1.0.0-rc.2 v1.0.0` for the exact inventory.

## Local outputs

| Path | Bytes | SHA-256 |
| --- | ---: | --- |
| artifacts/PKG-Nexus-v1.0.0-windows-x64.zip | 6,048,069 | `39422AC42230831F36FF43D61F2A93F040DAD3ABBA5678FFAE0F5B60DEC8BEEC` |
| artifacts/SBOM.cdx.json | 179,623 | `EEF779E86C9BD03F52C895DC9D8A0D0727613354FDC189070D62138FEE2CDD35` |
| artifacts/SHA256SUMS.txt | 181 | `628F0A7FB7C41961221AD826D68300421041C960E76FFE70BDBAFAC9C0B5FDFF` |

The ZIP contains pkg-nexus.exe, WebView2Loader.dll, LICENSE, README.txt, 12 licensing files and an internal manifest. All 16 payload hashes and both external hashes verified. The external manifest excludes itself. The independent review copy at `artifacts/PKG-Nexus-v1.0.0-source.zip` contains the Git tree plus an internal manifest. Its separate .sha256 file and `artifacts/FINAL-REPORT.md` record post-checkpoint results outside the source tree to avoid circular hashes. Keep the review archive off the release.

## Next gates

See [draft notes](RELEASE-NOTES.md), [exact GitHub commands and configuration](PUBLICATION.md) and [website handoff](WEBSITE-RELEASE-INFO.md). Plan private BigDyno/PKG-Nexus on main, then verify CI, draft assets, security settings and visibility under separate approvals. GitHub reporting availability is unconfirmed. No website URL has been announced.

Follow up on clean offline deployment, longer queues, physical stop and outage recovery, disconnected shares, mixed-DPI and shell behavior, file symlink privileges and signing. See the [acceptance checklist](PHYSICAL-VALIDATION.md) before expanding support claims.
