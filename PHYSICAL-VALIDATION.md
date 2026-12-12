# Final physical validation · v1.0.0-rc.2

Record tester, date, artifact SHA-256, Windows build, WebView2 version, receiver build and result for each item. Leave unexecuted checks open. Share only redacted evidence.

## Prior acceptance evidence

The operator physically tested flatz Remote Package Installer v1.02 on a PS4 Pro using Classic on port 12800 with PKG Nexus v1.0.0-rc.1. Two base-game and update queues transferred successfully with automatic advancement. In the latest run the base package was 3.46 GiB and averaged 83.41 MiB/s. The queue averaged 79.23 MiB/s with 2/2 transferred, 241 HTTP requests, zero HTTP 404s and no final transfer faults. These are reported transfer observations, not installation confirmation or an rc.2 hardware run.

## Windows and storage

- [ ] Verify the ZIP against a trusted manifest. Extract to a clean directory on a second Windows x64 PC without developer tools. Use a standard account with WebView2 installed.
- [ ] With Internet disconnected, launch, import local synthetic files, reorder, inspect details, open the containing folder and copy the expected filename and title ID. Confirm no developer or elevation prompt.
- [ ] Start with v0.4.1 settings. Check destination, manual or experimental mode, notification preference, window size, maximization, monitor removal and changed display scale.
- [ ] On a trusted share check selection, missing files and disconnection. Confirm explicit recovery, no alternate-file access and responsive cancellation after the OS returns. Exercise file symlinks on a suitably configured test machine.
- [ ] Check keyboard menu access, protected active row, drag/drop, long names, large queues, artwork reuse, fallback labels and cache eviction.

## Receiver tests requiring explicit installation authorization

Obtain authorization for the target console and each test package before starting. Use legally obtained, independent packages. Keep the LAN isolated from untrusted peers. Check console storage and existing tasks first.

- [ ] On flatz v1.02 (Classic, 12800), record the first progress response after submission. When the known placeholder occurs, check that Activity shows initialization with no warning or completion claim. Verify recovery to measured progress or direct completion, then review expanded history.
- [ ] Repeat an authorized two-item Classic queue. Check the final transferred count, PS4 verification reminder, automatic safeguards and cancellation during startup if feasible.
- [ ] Confirm the actual receiver version and private interface. Test connection, then monitor one V3.58 transfer above 4 GiB with normal callback traffic and query-bearing ranges.
- [ ] Test two items in manual mode. Confirm the second waits. Verify actual installation in Downloads separately from reported transfer completion.
- [ ] Explicitly opt into experimental automatic advancement for two independent items. Observe one submission per item, late requests, final byte counts, summary and taskbar clearing. Restore the chosen preference.
- [ ] Exercise Stop After Current and cancellation on approved test items. Check remote state and taskbar clearing. If a result is uncertain, stop and inspect Downloads before any retry.
- [ ] Confirm any protocol log is redacted and disabled after restart. Record issues without private paths, addresses, tokens or artwork. Keep V3.53 unverified until tested separately. rawblue33 V3.58 remains recommended.

## Sign-off

- [ ] Record defects and disposition, repeat regression and advisory checks after changes, verify release hashes and review unsigned distribution. Obtain separate publication approval.
