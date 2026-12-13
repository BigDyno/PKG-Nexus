# PKG Nexus v1.1.0-alpha.2 physical checklist

**Operator evidence:** The operator confirmed alpha.1 discovery and alpha.2 manual Console Check on rawblue33 V3.58. Network prefix, cancellation and multi-receiver coverage were not reported. Existing [stable transfer results](../release/PHYSICAL-VALIDATION.md) concern earlier builds. The detailed scenarios below are unconfirmed. See the [beta checklist](BETA-VALIDATION.md) for current behavior.

Use only authorized private networks and lawful fixtures. Record build checksum, Windows version, profile, receiver version and observations. Exclude addresses, filenames, credentials and private logs.

- [ ] Verify the ZIP and launch from a clean user-owned directory with WebView2. Check Console should remain unavailable before a connection test. Confirm no automatic queue lookup on startup or file addition.
- [ ] Test discovery, selection and manual validation separately on rawblue33 V3.58 and flatz v1.02 Classic where available. Verify that discovery alone never starts installation.
- [ ] Check a queue containing a known present title, an absent title, matching update and DLC, and an unrecognized package. Confirm one lookup per distinct valid ID, separate transfer statuses and an accurate size above 4 GiB when reported. Compare with the console independently.
- [ ] For an absent title, move its base before and after an update, then remove it. Verify advisory warnings update without a new check. Add a matching item and a new title during a check. Verify only the latter needs refresh.
- [ ] Exercise partial failure, cancellation, manual refresh, revalidation, destination changes, application exit and restart. Confirm no stale badges, no automatic submissions and no inventory in settings or logs.
- [ ] Check keyboard navigation, compact layout, package details and classification on a trusted SMB share. Compare intake responsiveness with alpha.1.
- [ ] Only with separate installation authorization, verify transfer start clears results, discovery and checks remain unavailable during active or paused queues, and existing completion safeguards hold.
