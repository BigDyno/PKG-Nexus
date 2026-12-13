# PKG Nexus 1.1.0-beta.3 physical validation

**Historical checklist.** The operator later confirmed native discovery with both receivers and reported no observed issues. Individual checklist outcomes were not supplied. See the [physical record](../release/PHYSICAL-VALIDATION.md). The operator reported Classic detection with beta.2. The specific correction has automated verification only. Independent PowerShell results establish [protocol feasibility](NATIVE-DISCOVERY.md). Previous [stable transfers](../release/PHYSICAL-VALIDATION.md) cover both receivers. The operator confirmed alpha.1 discovery and alpha.2 manual Console Check on rawblue33 V3.58 and observed timestamped plain text from its log endpoint. During beta.1 testing the operator found rawblue33 V3.58 successfully. The running flatz Classic v1.02 receiver was absent from discovery and connected successfully through manual configuration. The exact failed stage is unknown. No beta.2 hardware result is inferred from the [loopback reproduction](CLASSIC-DISCOVERY.md).

Use a trusted, authorized private LAN and lawful test packages. Record ZIP hash, Windows and WebView2 versions, receiver build, results and timing. Omit addresses, paths, titles, raw log text and tokens.

| Receiver | Usual port | Shared checks | Optional diagnostics |
| --- | --- | --- | --- |
| rawblue33 V3.58, recommended | 12801 | Pending | Confirm version and receiver history after targeted test |
| flatz v1.02, Classic | 12800 | Pending | Unknown exact version is acceptable. PC logs only |

## Native discovery

- [ ] Use the beta.3 manifest and a fresh extraction. On a multihomed PC, check one directed UDP 987 request on the selected adapter, no requests to 997 and no open discovery socket afterward. Keep normal firewall policy.
- [ ] With each receiver, compare the PS4 address and reported application with the console. Expect native details and the preferred verified port. Confirm no automatic sweep or transfer.
- [ ] With no app and then another app, check the reported state, both verification attempts and absence of Select for an unverified console. Record only the category. Repeat with multiple consoles if available.
- [ ] Check rest mode without wake commands. Silence should lead to TCP fallback and leave power state unknown. Record standby only if actually reported. Verify TCP-only results contain no native details.
- [ ] Use Search Network after native detection. Verify a fresh list, including a receiver missed by native discovery if available. Compare manual connection on a custom port.
- [ ] Cancel and close separately during UDP, targeted verification and TCP search. Confirm no stale results, no retained listener and successful next search. Check active and paused queue interlocks only during separately authorized transfers.
- [ ] Confirm a changed DHCP address requires explicit selection and successful verification. Check preferences and logs for absent host IDs, names and running application data. Inspect layout at minimum size with long names.

## Priority discovery retest

- [ ] Start Classic v1.02 on its usual port 12800. Confirm the selected interface matches the manual test and is eligible. Enable Protocol log. Run Discover Console once and record whether Classic compatible and Version unknown appear. Confirm the aggregate indicates skipped status after a valid lookup.
- [ ] Select the result and confirm a fresh successful Classic check. If missing, test manually on that same endpoint and record the sanitized [aggregate categories](../guides/DIAGNOSTICS.md), including timeout counts. Record no assumption about the failing stage.
- [ ] Repeat with rawblue33 V3.58 on 12801. Verify strict version reporting, manual verification and receiver log availability. Cancel a search and ensure no partial candidate can be selected. Disable diagnostics and verify another search adds no discovery summary.
- [ ] Keep the physical Classic issue open until the operator confirms successful discovery and selection.

## Repeat shared checks on each receiver

- [ ] Verify the external SHA-256 manifest, extract into a fresh folder and run as a standard user. Check the automatic setting is on for old preferences without that field. Turn it off before verifying. Confirm no automatic title lookups after adding files. Check manually, relaunch and verify the preference persisted.
- [ ] Confirm the last verified address, port, profile and local interface return even after unverified edits. Expect Disconnected on launch. Reconnect once and verify there is no implicit subnet search or transfer. Try a changed subnet, missing adapter and unavailable receiver. Inspect the address and recover with explicit discovery or manual entry.
- [ ] With automatic checks enabled, verify a queued receiver, add several files rapidly and confirm a folder selection. Check one lookup per new title, including duplicates across base, update and DLC. Review optional size, legacy Classic responses and unknown metadata.
- [ ] Cancel a slow check. Ensure no restart for the same titles. Try Refresh check, change destinations or disconnect during work. Confirm no stale results or automatic retry loop. Reverify to recover.
- [ ] Compare all filters, counts, warning order and full transfer totals. Select visible rows only. Verify hidden packages survive removal. Confirm reorder and full clears are disabled under filters. Check keyboard operation and layout at 760 × 630.
- [ ] Check PC activity on both profiles. On confirmed rawblue33 V3.58, open Receiver logs without fetching, then refresh explicitly. Check version, retrieval time, scrolling, historical entries and sanitized counts. Ensure raw data and inventory are absent from settings, PC logs and clipboard output. Confirm Classic offers no failing log request.
- [ ] Time intake on a large local folder and trusted SMB share. Compare equivalent warm and cold scans, cancellation and UI responsiveness with alpha.2.
- [ ] Only with separate installation authorization, start during an automatic check. Verify cancellation before transfer, full queue order, no inventory during transfer or confirmation, and a single idle refresh after submission. Check actual installation on the console.
