# Threat model for v0.1.2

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
| Supply chain compromise | Version locks, advisory checks, license collection and loader hash | Unsigned artifacts depend on trusted local build and distribution. |

The test suite exercises the network and file boundaries using loopback and synthetic input. It does not model hardware behavior, adversarial routing, OS vulnerabilities or a compromised administrator.
