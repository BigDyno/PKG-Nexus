# Diagnosing a transfer

## Discovery

Enable **Settings → Diagnostics → Protocol log** before choosing **Discover Console**. Use **Open log folder** to inspect the latest `discovery` line in `protocol.log`. Logging resets on launch. Only the summary is needed for review. Omit addresses, file names and surrounding log content.

| Field | Interpretation |
| --- | --- |
| ddp_sent, received, valid, invalid | Successful sends, packets received, valid PS4 replies including repeats and rejected packets including ineligible sources. Silence leaves availability unknown. |
| disputed, consoles | Addresses suppressed due to inconsistent replies and remaining unique native candidates. |
| target_failed, fallback | Rejected targeted endpoints and whether the TCP sweep ran, including explicit Search Network. |
| ddp_ms, verify_ms, tcp_ms | Elapsed milliseconds in native search, targeted verification and TCP sweep. Zero includes skipped or sub-millisecond stages. |
| result, excluded_addresses, endpoints | Completion, cancellation, interface or subnet exclusion. The exclusion count includes network, broadcast and local addresses. Endpoints count scheduled sweep pairs or attempts in completed targeted console checks. |
| tcp_failed, tcp_ok | Connection failures versus replies or failures after the connection stage of the required lookup. These are HTTP client classifications, not a packet trace. |
| lookup_failed, lookup_ok | A connection without valid protocol evidence versus a validated application lookup. A negative existence result still validates the receiver. |
| status_skipped, status_unavailable, status_conflict | Optional GET skipped on 12800 unless a native rawblue33 hint triggers it, unavailable on a queried port, or rejected identity or response bound. Unavailable identification alone does not discard a valid lookup. |
| connect_timeout, lookup_timeout, status_timeout | Timeout subsets of the corresponding stage totals. The optional timeout is included in status_unavailable. |
| accepted, rawblue, classic_compatible | Accepted candidates split by confirmed identity and lookup-only compatibility. Selection still requires a connection test. |

Only completed endpoint outcomes contribute to counters. Cancel discards the result list even if some endpoints had succeeded. Connection failures are common on unoccupied hosts. Compare the aggregate with the targeted manual test. If manual Classic succeeds but discovery still misses it, check the same PC interface, port, subnet and timing. Do not disable the firewall.

## Receiver history

Activity shows PC events. **Receiver logs** becomes available after a targeted connection test confirms compatible rawblue33 V3.58 status. Choose **Refresh Receiver Logs** to fetch the receiver's historical output. Check the retrieval time and compare timestamps carefully. Earlier entries may concern another session. Missing capability on Classic is expected.

If retrieval fails, check the receiver and connection. Replies above 64 KiB, invalid text or an incompatible content type are rejected. The viewer never follows links. Close it to discard the view. Avoid screenshots of private information. **Copy sanitized summary** shares only line counts for a fixed vocabulary. Labels may overlap on a single line. They do not independently verify transfer outcomes.

## Transfer diagnostics

For receiver profiles, sources and network checks see [Troubleshooting](TROUBLESHOOTING.md).

## Initializing transfer statistics

Classic and RawBlue can report **Initializing** on successive polls until the first progress observation. The reply must indicate success and zero error, with all four length and transferred counters zero, both remaining-time fields equal to 4294967295 and no percentage or alternate size counters. No bit mask is required. The trace records the sanitized numeric fields and `result=Initializing`. These replies provide no evidence of completion.

Nexus waits 2, 4, 8 and then at most 16 seconds between initialization polls. These replies do not refresh the inactivity deadline or block later automatic advancement. Once progress has been observed, a return to this placeholder is a protocol error. Malformed replies and receiver errors retain their existing handling. An explicit zero total cannot establish 100% via a conflicting percentage. RawBlue can report explicit 0% as progress.

The Activity headline follows the live retry, blocked outcome or latest event. Once progress recovers, expand Activity to review earlier warnings. The final transferred count excludes skipped rows, which are listed separately. Check installation on PS4.

## What the original run tells us

The v0.1.0 activity sequence reached Waiting and Tracking before failing on the next poll. Submission returned a usable task ID and at least one progress reply parsed. The old parser treated any non-null `error` that failed unsigned conversion as a task failure, just as it did a genuine nonzero code. The log lost the value and recorded no callback evidence. The original cause cannot be recovered from those entries. Storage, a rejected URL and an unexpected reply remain unproven.

The v0.1.1 retest reported `0x80991404`. This is consistent with a package fetch receiving HTTP 404. The request trace was unavailable. A loopback test reproduced a 404 on the correct package path with an appended query. v0.1.2 accepts that request while rejecting incorrect paths, invalid tokens and unauthorized clients. A subsequent operator run on V3.58 completed with 407 query-bearing requests out of 410 and zero local 404s.

A later submission returned `0x80990015` after three successful package reads (200, 206, 206). No task ID was issued. HTTP 200 on the install API means the HTTP request succeeded, while the response body indicates that task registration failed. This is a separate failure from the earlier 404.

## Duplicate download recovery

The [PS4 error catalogue](https://www.psdevwiki.com/ps4/CE) identifies `0x80990015` as a duplicate download task. Open **Notifications → Downloads** on the PS4 and identify the entry for this package. Leave active downloads alone. If the matching download failed, use **Options → Delete** on that failed entry only. Keep installed applications and saves. If the entry is unclear, check the task status before taking action. A failed task may point to a temporary URL that has expired. Use a fresh submission after the conflict is resolved. Nexus never deletes the task or retries submission automatically.

## Collect a trace

1. Open Settings and enable **Protocol log** before testing the connection. This setting is off at launch. The test performs a lookup and an optional status probe. It does not submit an installation.
2. Only for an intended, authorized installation, observe the task ID and callback summary under Installation. Keep the window open through the result. After ambiguous submission or a rejected stop, check the PS4 before another attempt. The app never resubmits automatically.
3. Open `%LOCALAPPDATA%\local.pkgnexus.desktop\protocol.log`. The default `diagnostic.log` in that directory retains activity and error codes even with protocol logging off. Neither file is in the portable folder.
4. Review the time window from `install submitting` to `session outcome`, including nearby connection close records. Times are Unix seconds. Connection numbers restart for each listener. The optional file includes task IDs and byte counts. Review excerpts before sharing. Keep package metadata, IPs, raw console logs and URLs private.

Both files truncate at the next write after reaching 256 KiB. A full protocol queue can drop lines and reports the count on a later record. An abrupt exit can lose pending writes. Callback totals in the session summary are independent of the logging queue.

## Read the evidence

For a transfer that started its listener, PKG Nexus writes a final `CallbackSummary` to `diagnostic.log` even with protocol logging off. `with_query` counts requests carrying a query. `http_404` counts 404 responses from this package listener only. `body_started=true` means the server produced at least one body byte. If the console reports 404 while `http_404=0`, check the console for a previous task using an expired URL. The console code alone cannot identify the server that replied.

| Observation | Interpretation and next check |
| --- | --- |
| `connections=unbound` | No package listener was established. Check the preflight and bind result. |
| `connections=0` after submission | No TCP connection from the configured console IP reached the listener. Verify the selected interface, return route, client isolation and private firewall policy. Keep the firewall enabled. |
| Connections with `requests=0` | TCP reached the listener, but no HTTP request reached the handler. Check the client, connection limits and header timeout. |
| HEAD 200 and zero body bytes | Expected for metadata probes. Look for a later GET. |
| GET 200 or 206 | Full or ranged response. Correlate `connection` with `closed bytes_served`. These count body bytes produced, including buffered bytes and retries. The console may have received less. |
| `path_match=true query_present=true` | The requester appended a query. The server ignores it for package selection. Expect 200 or 206 for valid GETs and 200 for HEAD. |
| 404 with `path_match=false`, 405 or 416 | Check for stale paths, unsupported methods or unsatisfiable ranges respectively. |
| `http=none` or `UnknownSubmission` | No HTTP status or no trustworthy task confirmation. Check the console before another attempt. |
| `Protocol` during polling | An unexpected envelope or malformed field prevented interpretation. The app retries progress only and keeps the last valid report. |
| `RejectedCode` | The API call failed. A failed lookup alone cannot establish the task outcome. |
| `ConsoleError` | A valid progress reply reported a nonzero task code. Sharing ends, even if the same reply also says 100%. |

## Code guidance and sources

| Code | What to investigate |
| --- | --- |
| `0x80990004` | Package refusal. Check whether it is license-only content requiring local installation. |
| `0x80990015` | Check for an existing task for the same content. A running RPI also cannot update itself. No tasks are deleted automatically. |
| `0x80990019` | Task missing. It can already have finished or been removed. Check installed content and Notifications. |
| `0x80991404` | HTTP 404 associated with a package fetch. Check `http_404` in the callback summary and look for stale downloads using old temporary URLs. |

The [rawblue33 V3.58 release notes](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases/tag/V3.58) describe missing tasks after completion, self-update restrictions and a 30-second stall timeout. The published tree contained no V3.58 receiver source. The original [flatZ progress handler](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/server.c) and [installer](https://github.com/flatz/ps4_remote_pkg_installer/blob/master/installer.c) distinguish signed task results from API errors.

[PS Package Pusher captures](https://github.com/pinkyBOZZ/PS-Package-Pusher/tree/b33b3267fa4eada7c999510e42b3b7effb0b644c/tests/fixtures/rpi-3.58), its [client](https://github.com/pinkyBOZZ/PS-Package-Pusher/blob/b33b3267fa4eada7c999510e42b3b7effb0b644c/src/rpi/client.rs), [type handling](https://github.com/pinkyBOZZ/PS-Package-Pusher/blob/b33b3267fa4eada7c999510e42b3b7effb0b644c/src/rpi/types.rs) and [code catalogue](https://github.com/pinkyBOZZ/PS-Package-Pusher/blob/b33b3267fa4eada7c999510e42b3b7effb0b644c/lang/en.json) informed the independent tests. Its [changelog](https://github.com/pinkyBOZZ/PS-Package-Pusher/blob/b33b3267fa4eada7c999510e42b3b7effb0b644c/CHANGELOG.md) describes a query-string compatibility issue. These findings are diagnostic leads. No particular code has been established for the first physical test.

## Queue stops

A changed, inaccessible or malformed file fails revalidation before submission. Add the file again only after checking it. A missing submission reply, an unconfirmed stop or a request drain timeout requires checking the console. Never infer installation from the progress counter. Retry requeues a single entry for a separate Start. Skip leaves it out. Both operations are local. Credentials, settings, filenames and scan paths do not belong in diagnostic reports.

With **Auto advance** enabled, Nexus checks the same task again four seconds after its first complete report. Compare the two replies for zero error and consistent, complete counters. Both profiles can report the whole package, a validated update image or a remaining length after an acknowledged resume. Raw and logical counts may differ. No status word change or intermediate reading is required.

Check `drain`, `unique` and `missing` for delivery problems. Nexus combines the file bytes produced across requests. Interrupted reads count only up to the bytes produced. Repeated or overlapping reads can increase PC bytes but cannot fill a gap elsewhere. An interrupted connection on its own does not prevent progression. Check installation separately.

**Protocol log** also enables a separate `auto-advance-<time>-<pid>.log` in the same folder when a transfer starts. Both are off at every launch. The application keeps up to five recognized session logs, each capped at 8 MiB. A full log stops accepting new records. Logging is best effort. Disabling it does not change verification.

Use the anonymous attempt number to compare `first_veto`, unique and missing bytes, raw and logical progress, terminal readings and drain. `desktop=next_intent` means the next row was reserved. A desktop decision of `no_remaining_packages` is expected at the end. Stop After Current, a changed queue or a failed save can withhold a successor after a successful transfer. Never share queue files, private paths, addresses, tokens or complete logs without review.

After relaunch, check PS4 Downloads before authorizing a restart. Preserve the local queue and backup if a storage error needs investigation. Restoring pending work cannot reopen the previous HTTP session.

## V3.58 progress bits

The operator's v0.2.1 physical V3.58 test advanced automatically through two packages totaling 11.87 GiB. The reported average was 59.77 MiB/s over 3 minutes 23 seconds. Both sessions reported completion without faults. The server recorded 776 package requests and zero HTTP 404s.

During transfer the receiver reported `bits=522`. At 100%, two consecutive replies showed `bits=526`, `error=0` and matching received and total byte counts. The words are diagnostic only. Completion depends on the receiver counters and confirmation.
