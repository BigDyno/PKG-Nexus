# PKG Nexus v1.2.1 — Transfer Reliability

## What changed

- **Auto advance** uses the same receiver checks for Classic and RawBlue. Nexus confirms completion on the same task four seconds later, even when a small update finishes on the first reading.
- Receivers can report **Initializing** repeatedly while preparing progress statistics. Valid startup replies no longer prevent the next game or update from starting automatically.
- **Pause** and **Resume** keep the current task and file available while Nexus stays open. Progress includes earlier bytes even if the receiver starts counting from the resume point.
- Overlapping requests, retries and interrupted reads alone no longer stop the queue. Nexus still checks for missing data, task errors, conflicting counters and a successful HTTP drain.

Manual confirmation remains the default. **Stop after current** prevents the next automatic start. Closing Nexus ends file sharing. Restoring a saved queue recovers pending work and lets you review interrupted rows. A restart requires you to select Start and transfers the file from the beginning.

## Receiver testing

**Classic.** Before the version change, the operator transferred three base games and three updates in two batches, approximately 20.28 GiB in total. The queue advanced automatically four times. One update paused and resumed on the same task, and Nexus reconciled its remaining-byte count. The run included a 7,143,424-byte update. The operator reported zero missing bytes and zero engine vetoes of automatic advancement.

**RawBlue.** The earlier v1.2.0 R4 implementation completed a six-package queue on rawblue33 V3.58 with five automatic transitions and four pause/resume cycles. One resumed update reported a remaining-byte count.

The packaged v1.2.1 executable passed local automated and Windows launch tests. The physical observations apply to the builds identified above. Confirm installation in PS4 Downloads.

See the [physical validation record](../PHYSICAL-VALIDATION.md) for the Classic acceptance build hash and [test results](TEST-RESULTS.txt) for local checks.

## Windows x64 package

Windows x64 with Microsoft Edge WebView2 Runtime, a trusted private IPv4 LAN and a compatible PS4 receiver installed separately. The portable EXE includes the static WebView2 loader and runs without an adjacent loader DLL or a separate Visual C++ Redistributable.

Publication is pending. Once the [GitHub release](https://github.com/BigDyno/PKG-Nexus/releases/tag/v1.2.1) is available, download the [portable ZIP](https://github.com/BigDyno/PKG-Nexus/releases/download/v1.2.1/PKG-Nexus-v1.2.1-windows-x64.zip) and [checksums](https://github.com/BigDyno/PKG-Nexus/releases/download/v1.2.1/SHA256SUMS.txt). Verify the ZIP against a trusted manifest. Extract it to a new folder and run the unsigned `pkg-nexus.exe` as a normal user. Keep the license and notices with the package.

| File | Bytes | SHA-256 |
| --- | ---: | --- |
| `PKG-Nexus-v1.2.1-windows-x64.zip` | 4,143,735 | `D1AD7457E187C96411F6D634BFEE144DF0E002690750DBF8EDA0EACCF4FEAF20` |
| `pkg-nexus.exe` inside the ZIP | 12,365,824 | `44712E93E4A42B2AEF1C0901F092DD01330B93CFD63C3F892609B393A154488F` |
| `SBOM.cdx.json` | 179,819 | `8E8B0D64394CE7CE8E7A633C603F0668E0ECB9F33506AA08D0E8B81A77BF1D42` |

The [external manifest](SHA256SUMS.txt) covers the ZIP and [CycloneDX 1.5 inventory](SBOM.cdx.json). The manifest inside the ZIP covers the EXE, README and licensing files.
