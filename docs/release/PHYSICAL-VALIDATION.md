# Physical validation

## PKG Nexus 1.2.1 · Transfer Reliability

The operator accepted the implementation on Classic before the version change. Across two batches, three base games and three updates transferred successfully, totaling approximately 20.28 GiB. The queue advanced automatically four times. One update paused and resumed on its original task, and Nexus reconciled the remaining-byte counters. The run included a 7,143,424-byte update. The operator reported zero missing bytes and zero engine vetoes of automatic advancement.

The tested Windows executable was 12,368,384 bytes. Its SHA-256, recorded before rebuilding, was `8107334DE1B5F2834A6DA95D8D9B152E8ACE846D49B985EE04661BF916E71178`. These are operator-supplied observations for the accepted implementation. The RawBlue evidence below belongs to the earlier v1.2.0 R4 implementation. The newly packaged v1.2.1 executable received local automated and Windows launch tests only. Receiver completion describes transfer. Check PS4 Downloads for installation.

## PKG Nexus 1.2.0

The operator accepted the R4 completion implementation on rawblue33 V3.58. Six consecutive packages (three base games and three updates) completed with four pause/resume cycles, five automatic transitions, zero missing bytes, zero completion vetoes and successful HTTP drain for every session. One resumed update rebased its counters successfully. The queue ended with `no_remaining_packages`.

This acceptance applies to the promoted implementation. The final packaged binary was checked locally. Classic discovery and transfers have separate earlier evidence. Native pause/resume and automatic base/update sequencing have no equivalent flatz physical confirmation. No test establishes installation or cross-launch transfer continuation.

## PKG Nexus 1.1.1

The operator confirmed that the exact 1.1.1 executable passed physical regression testing and a clean Windows x64 test with WebView2 installed and no separate VC++ Redistributable. Its SHA-256 is `D7F23BCDCAE76CEC2DDE28F4271EDCB066A2EF1C1D07231E0C504F08543A1650`. The operator did not specify the Windows build, receiver version or individual regression steps. No broader Windows or receiver compatibility is inferred.

Separately, the operator reported successful operation and a PS4 package transfer on a second Windows computer with the **1.1.0 MSVC experiment** (SHA-256 `98D5010CCBB3D73360B23593100D56C24F5CAF8A1A4530BFAC7859E7CB6867AF`).

## PKG Nexus 1.1.0

The operator physically tested v1.1.0-beta.3 and reported no observed issues, including successful native discovery on both supported receivers, rawblue33 V3.58 and flatz Classic v1.02. The stable build carries forward that implementation with updated version metadata. The report did not enumerate individual checklist outcomes. The operator subsequently reported a successful final v1.1.0 smoke test. No additional transfer measurements or installation results were reported.

## Physical acceptance · PKG Nexus 1.0.0

**Decision** · The owner accepted rc.2 on a physical PS4 Pro and authorized local stable promotion conditional on refreshed checks. The stable application changes only the displayed and packaged version. No physical console was contacted during release preparation. A transfer report does not prove console installation or a successful launch.

## Operator's rc.2 retest

| PS4 Pro receiver | Profile | Port | Completed | Requests | 404s | New protocol faults | Automatic advancement | Final state |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- | --- |
| rawblue33 V3.58 (recommended) | rawblue33 | 12801 | 2/2 | 239 | 0 | 0 | Passed | ReportedComplete, no fault |
| flatz v1.02 | Classic | 12800 | 2/2 | 241 | 0 | 0 | Passed | ReportedComplete, no fault |

Four transfers and 480 requests. The operator observed Classic move from Initializing to valid progress, with no new protocol fault or perceived regression. This resolves the misleading rc.1 warning for the reported case. rawblue33 V3.53, other forks and other hardware or firmware combinations remain unverified.

These totals come from the owner's supplied evidence. Local logs available for review cover different runs. One earlier two-item run recorded 385 and 391 requests with zero 404s. The retained tail for the latter showed two reports four seconds apart with zero error and matching received and total counts of 6,386,417,664 bytes, followed by clean completion. The workspace log separately showed a 410-request completion. None of these were counted as the 480-request retest. The full latest paired samples for each new task were unavailable. No private logs are distributed.

## Evidence by area

| Area | Evidence and limits |
| --- | --- |
| Portable deployment | Owner reports two Windows PCs. Stable Windows runtime checked separately outside the workspace under a non-elevated token with developer tools off PATH. |
| Large files and ranges | Physically tested by owner, including range reads and V3.58 query callbacks. Automated sparse file above 4 GiB and concurrent range tests. |
| Multiple items and manual progression | Owner reports successful queues and manual progression. Loopback tests require explicit confirmation and prevent duplicate submits. |
| Automatic progression | Physical retests above plus loopback matching and late-error checks. Remains experimental. |
| Direct SMB | Owner accepted direct V3.58 streaming with zero 404s across referenced successful local and SMB queues. Independent storage tests showed environment constraints. The remaining difference is unattributed. No SMB benchmark is generalized. |
| Cancellation and Stop After Current | Automated tests include cancellation during initialization and completion, stop rejection and advancement suppression. Physical stop behavior remains unverified. |
| Recovery and unreachable receiver | Classic initialization physically retested. Malformed progress, ambiguous install, rejected tasks and silent endpoint exercised by mocks. No live outage test claimed. |
| Artwork, metadata and classification | Owner reports embedded and inherited artwork and package classification. Automated synthetic cases cover parser limits and cache eviction. Reliable homebrew detection remains unavailable. |
| Explorer and clipboard | Owner reports native integrations broadly. Source review and automated ID/path, menu and write-policy checks. Individual system policy, Explorer selection and disconnected share behavior lack separate physical sign-off. |
| Taskbar | Automated native window test exercises 10%, 50%, 100% and clearing. Visual behavior across Windows shells remains unverified. |
| Notifications | Source inspection confirms an opt-in local completion dialog. No dedicated physical observation supplied. |
| Settings and placement | Old settings and invalid placement tested automatically. Prior Windows relaunch checks reproduced normal and maximized placement. Monitor removal on mixed-DPI hardware remains unverified. |
| Stability and offline use | Repeated physical queues and local startup without developer tools. No extended soak or fully disconnected clean-machine run. WebView2 and OS servicing are independent. |

## Test-specific performance context

On PS4 Pro the owner estimated roughly 77–81 MiB/s over 44–46 seconds for a 3.46 GiB local V3.58 base transfer using log timestamps. On Classic v1.02 with rc.1 the application reported 83.41 MiB/s for a roughly 3.46 GiB base and 79.23 MiB/s for the two-item queue. These use different timing sources. They do not establish a receiver ranking or guaranteed throughput.

## Follow-up checklist

No outstanding item below was designated a mandatory gate for the supported scope. Record the artifact hash, Windows build, receiver, environment and result before extending any claims.

- [ ] Verify fully disconnected startup on a second clean PC with WebView2 already installed.
- [ ] Test Explorer and clipboard policy, notifications, visual taskbar clearing, mixed-DPI restoration and privileged file symlink checks.
- [ ] With specific installation authorization, test physical cancellation, network interruption, SMB disconnect and longer queues. Check Downloads before any retry.
- [ ] Confirm installation and launch independently if making either claim. Keep untested receiver variants outside the verified matrix.
