# Threat model for v0.4.1

The protected assets are the selected package, unrelated PC files, network credentials, console state, private filenames and availability of the sender. The operator, local Windows installation and build chain are trusted. LAN hosts, HTTP inputs, received JSON and package metadata may be hostile.

| Scenario | Controls | Residual exposure |
| --- | --- | --- |
| Another host requests the package | Selected private NIC, single peer, random per-session path, short lifetime and no listings | A network observer can see plaintext. A compromised or impersonated receiver can copy the package. |
| Malicious paths or metadata | Native selection, pinned read handle, fixed header, checked table bounds and content ID, literal URL comparison and escaped UI text | Structural validity cannot establish provenance, integrity or safety on the console. |
| Wrong receiver or request redirection | Same-subnet host check, fixed operations, no proxies, no redirects, explicit test and preflight | A compatible-looking host can lie. Private networks can include VPN routes. |
| Slow clients, repeated requests, malformed replies | Admission limit, bounded disk reads, HTTP deadlines, bounded responses and activity expiry | Resource exhaustion or prolonged SMB stalls remain possible. No bandwidth throttle. |
| Interrupted install | Idempotent progress polling, temporary range retries, explicit stop by task ID, no replay of submission | Task state after timeouts, app exit or ambiguous replies must be checked at the console. |
| Webview compromise | Bundled assets, CSP, minimum IPC surface and native file authorization | A compromised UI can request operations on an already selected package. Local malware is outside this boundary. |
| Credential or URL leakage | Local-only diagnostics, strict field allowlist, no server path based on names | Windows may authenticate to user-selected UNC storage. RPI may persist the temporary URL. Opt-in logs reveal task IDs, timing and transfer sizes. |
| Link loops and excessive scans | Native input, root-to-leaf checks, reparse exclusion, one bounded worker, limits on paths, visits, directories and matches | OS calls on unavailable drives may block. Trust storage providers and share configuration. |
| Substitution between scan and start | Recheck handle identity, size, timestamps and header. Pin the validated handle for transfer. | Same-identity edits that preserve all checked fields can evade detection. A hostile SMB server can misreport identity. |
| Stale UI, duplicate submit or premature advancement | Revision checks, protected active row, single active slot, per-run destination, explicit retry, manual default or opt-in repeated byte checks and bounded draining | A human or the experimental policy can advance too early. RPI can report progress without a completed installation. |
| Preferences disclosure or tampering | Local versioned settings, lexical validation, no automatic storage or console access, runtime subnet checks | The profile contains private addresses and a folder path. Local account access allows tampering. Review settings before use. |
| Malicious SFO, encrypted payloads or malformed images | [Preview limits](EMBEDDED-METADATA.md), checked extents, one read worker, UTF-8 filtering, strict IDs, fresh still PNGs, static fallback | Hostile files can waste bounded CPU or hold a network read. Avoid trusting displayed titles and images as proof of identity. |
| Folder reveal and copying | Queue ID lookup, read-only recheck before Explorer, fixed executable, no shell or clipboard read | Parent folders reach the webview. Windows may remember paths and clipboard contents. A share can disappear after recheck. |
| Thumbnail privacy | Explicit queued inputs only, session memory, no remote requests, no log values, no persistent cache | Artwork, filenames and identifiers are visible on screen and can appear in screenshots or process memory. |
| Supply chain compromise | Version locks, advisory checks, license collection and loader hash | Unsigned artifacts depend on trusted local build and distribution. |

The test suite exercises the network and file boundaries using loopback and synthetic input. It does not model hardware behavior, adversarial routing, OS vulnerabilities or a compromised administrator.
