# Native PlayStation discovery · 1.1.0

## Evidence and limits

The operator independently sent an ASCII UDP search from PowerShell and received PS4 replies on the ephemeral sending socket. Four awake scenarios established protocol feasibility. The table omits identifying details and uses a synthetic title for the unrelated application.

| Scenario | Reported application fields | Target order |
| --- | --- | --- |
| flatz Classic | Remote PKG installer, FLTZ00003 | 12800 then 12801 if needed |
| rawblue33 | Remote PKG Installer, ARIR00001 | 12801 then 12800 if needed |
| Idle | Both absent | Check both |
| Other application | Synthetic Adventure, CUSA00002 | Check both |

A subsequent independent test received no response in rest mode via either broadcast or direct UDP. Silence leaves availability unknown. These observations were independent of the subsequent application tests. A [community standby report](https://github.com/dhleong/playactor/issues/54) provides evidence for the 620 status. Both accepted standby forms remain physically unverified here. The implementation uses protocol observations only. No reference code was imported.

The operator later reported successful native discovery on both supported receivers with beta.3 and no observed issues. See the [physical record](../release/PHYSICAL-VALIDATION.md) for the scope of that report.

## Search contract

Discover Console resolves the selected private IPv4 address against current interfaces. The same contiguous subnet limit of 254 usable hosts applies to both paths. The engine computes the directed broadcast as local address OR inverted mask. It binds UDP to that local address and port zero, enables socket-local broadcast and sends once to port 987. No limited broadcast is used because the selected adapter must constrain delivery even on multi-interface PCs. No retry, direct UDP probe, pairing, wake, application launch or follow-up to a reported port occurs.

The exact request has LF after each line, including the last, with no extra blank line.

```text
SRCH * HTTP/1.1
device-discovery-protocol-version:00020020
```

The socket closes before verification, after at most one second or 64 datagrams including invalid ones. A full UDP receive buffer avoids prefix parsing on truncation. The parser accepts at most 2048 bytes of UTF-8, LF or CRLF, 24 unique case-insensitive field names of up to 48 ASCII letters, digits or hyphens and nonempty values of up to 128 bytes. Controls and directional overrides are rejected. No body is expected.

A synthetic reply looks like this.

```text
HTTP/1.1 200 Ok
host-type:PS4
device-discovery-protocol-version:00020020
host-name:Lab PS4
host-id:ABCDEF123456
host-request-port:997
system-version:00001234
running-app-name:Remote PKG installer
running-app-titleid:FLTZ00003
```

The first three lines carry mandatory status, type and version. Header order is flexible. Standby forms are `HTTP/1.1 620 Server Standby` and `620 Server Standby * HTTP/1.1`. Optional hostname, hexadecimal ID, numeric system string and application title ID have limits of 64, 32, 16 and 16 bytes respectively. System version stays raw. Host ID and system version stay inside the engine. The UDP source must be an eligible remote host on the selected subnet. Duplicate descriptions collapse by IP. Conflicting valid descriptions at one address suppress its native result. Equal IDs at distinct sources never merge or replace remembered addresses.

## Verification and fallback

Up to 16 consoles run concurrently with one outstanding endpoint each. Each attempt has a 1.2 s connection limit and 3 s budget including optional status. At most 128 POSTs and 128 optional GETs are possible. Known titles stop at first compatible lookup with no identity conflict. Unknown or absent titles try both ports even when the first succeeds. Only a successful fixed POST to `/api/is_exists` with the shared strict response checks qualifies. GET `/api/status` runs on 12801 and also on 12800 with the rawblue33 hint. Only full identity validation can grant version and optional capabilities. Missing status retains lookup-only compatibility under the beta.2 rules.

With no usable native replies, including blocked UDP, the corrected TCP search runs automatically. A console with no verified receiver remains visible without Select. **Search Network** explicitly replaces the current list with a fresh TCP-only sweep. This avoids retaining stale verifications. The sweep checks at most 506 endpoints at concurrency 16, with 550 ms connect and 1.25 s total per endpoint. It skips optional status on 12800. Use manual profile selection for unusual mappings and custom ports.

Only explicit selection updates the form and triggers a fresh connection test. No discovery result alone changes the remembered endpoint. No search initiates transfer. The operation lock, cancellation channel and close handler cover all stages. See [aggregate diagnostics](../guides/DIAGNOSTICS.md) and [physical validation](../release/PHYSICAL-VALIDATION.md).
