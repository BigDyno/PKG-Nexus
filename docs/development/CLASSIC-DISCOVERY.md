# Classic discovery investigation · 1.1.0-beta.2

**Beta.3 evidence update.** The operator subsequently reported Classic detection with beta.2. Verification of this specific correction remains automated only. The physical failure mechanism and full selection retest are unconfirmed. The following analysis records the beta.2 investigation.

## Finding

On beta.1 the operator reported successful discovery of rawblue33 V3.58. The running flatz Classic v1.02 receiver was missing from discovery, while a manual Classic connection succeeded. No packet capture or discovery counters from that run established whether the lookup, status request or another step failed.

**Confirmed software defect.** After validating Classic compatibility, beta.1 could discard the candidate solely because optional identification failed. A loopback test reproduced this before the fix. With a valid legacy lookup and a silent status handler, targeted Classic verification succeeded but discovery returned zero candidates. The same test now returns one Classic-compatible candidate with no version. This is a demonstrated explanation for the symptom. Confirmation of the specific console's behavior remains open.

## Path comparison

| Step | Manual Classic | Beta.1 discovery | Beta.2 discovery |
| --- | --- | --- | --- |
| Destination | Selected private host on the selected interface, configured port | Selected private subnet with a contiguous mask, up to 254 usable hosts, 12800 and 12801 only | Same subnet and port restrictions |
| Connection | Bound HTTP/1, 3 s connect and 5 s request limit | Same client policy, 550 ms for the entire request, 1.25 s per endpoint | 550 ms connect, mandatory lookup can use the 1.25 s endpoint budget |
| Required response | Successful POST /api/is_exists with fixed probe ID | Same lookup | Shared send, envelope and presence parsing |
| Optional status | No GET | GET /api/status on both ports. Only 404, 405 or a fully valid identity accepted | No GET on 12800. On 12801, identify within the remaining endpoint budget |
| Selection | Explicit connection test | User selects candidate for a fresh targeted test | Same explicit revalidation. No automatic submission |

The existing HTTP client binds the source address, disables proxies, redirects and retries, and keeps no idle connections. The POST opens its own connection. There is no separate TCP preflight. The optional GET can require a second connection. A successful POST does not guarantee that a legacy server will accept it. Closed, silent or unsupported GETs previously turned a valid lookup into a miss. A slow required lookup could also exceed the old 550 ms request limit. A synthetic 680 ms response after connection now succeeds. No evidence identifies a hexadecimal parsing difference. The existing decoder handles bare legacy numbers, and optional size cannot independently establish presence.

## Acceptance rules

1. Require a successful HTTP response, bounded JSON object, success envelope, no receiver error and a boolean or exact lowercase boolean string for existence. Both existence outcomes are valid. Open TCP, HTML, malformed replies and error envelopes alone cannot qualify.
2. On 12800, stop after the valid lookup. On 12801, failure to obtain an identifying response retains Classic compatibility. Closed sockets, timeout, unsupported HTTP responses and non-identifying error pages grant no exact version or log access. HTTP 404 and 405 mark the optional operation unsupported. Other unavailable responses leave it unverified.
3. Require strict matching status, service, author, numeric port and dotted version for rawblue33 identification. Conflicting or malformed structured identity claims and over-limit HTTP 200 status bodies are rejected. No native NextGen profile is inferred. If rawblue33 runs on 12800, discovery reports only Classic compatibility. Manually choose rawblue33 and test to confirm optional capabilities.
4. Cancel drops pending futures. At most 16 endpoints run at once. A /24 with one local address permits 253 remote hosts, 506 mandatory requests and at most 253 optional GETs. No retries or extra sockets are used to gather diagnostics.

## Remaining evidence needed

The physical failure could also involve a changed interface, a different configured port, address exclusions, connection delays, a lookup taking over 1.25 seconds or a service that only responds intermittently. Compare discovery and manual validation on the same interface immediately after each other. [Diagnostics](../guides/DIAGNOSTICS.md) describe the counters and [the checklist](BETA-VALIDATION.md) records what to verify. Aggregates deliberately cannot associate failures with a specific address on a busy network. Do not report physical resolution until the operator retests.
