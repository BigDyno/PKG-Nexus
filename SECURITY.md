# Security boundary

Use a trusted private LAN and trusted Windows storage. The user is responsible for the package, rights to install it, the selected adapter and the console address. LAN HTTP is cleartext and provides no cryptographic peer identity.

## Reporting a vulnerability

Please keep suspected vulnerabilities private. GitHub private vulnerability reporting is proposed and has not been enabled or verified for this project. Use **Security → Report a vulnerability** only if the repository actually offers it. If unavailable, request a private contact method from the maintainer without disclosing the issue. Do not post sensitive details in public issues or discussions.

Include the affected build, prerequisites, observed impact and minimal synthetic reproduction. Redact private names, addresses, package URLs, tokens and paths. Do not send packages or credentials. Maintainers should acknowledge privately, assess affected versions, coordinate mitigation and agree on disclosure timing and credit. The current stable version is the focus for fixes.

## Runtime policy

- No network discovery, DNS for RPI, proxy use, redirects, public URL input, telemetry, external web assets, updater, payload injection, port forwarding, privilege elevation or firewall configuration. Normal RPI operations address a single numeric private IPv4 host on the chosen interface subnet. Both outgoing control traffic and the ephemeral listener bind its local IP. Loopback receivers are only constructed in engine tests.
- Native file and folder pickers and drops authorize explicit inputs. Folder candidates require selection. One blocking scanner skips reparse points including symlinks and junctions. It holds checked directory handles during enumeration. File selection and reopening check path components, device names, alternate streams and unsafe UNC prefixes. The browser cannot name arbitrary paths via IPC. Windows file handles use read access and FILE_SHARE_READ. Required validation reads a fixed header. Separate [optional previews](EMBEDDED-METADATA.md) read selected entries under independent limits. Metadata cannot create URLs, decide a server path, or inject markup. This is structural validation only.
- UNC paths use Windows credentials and resolution. Avoid public shares, mapped cloud drives, untrusted links, remote files and VPN adapters you do not control. The app cannot determine the physical location of a share, reparse target or private address. Windows, WebView2 servicing and network storage are separate trust boundaries.
- Only the exact raw path with a 192-bit OS-generated random token is routed. A query string cannot select or change a file. No directory mapping or decoding into paths. Peer IP is checked at socket admission. The URL expires with the session, after 15 minutes without HTTP body or console progress, or after 24 hours. Cancellation aborts listener and connection tasks. Outstanding OS reads may still finish.
- Maximum 12 simultaneous HTTP clients and 12 in-flight 256 KiB file reads. One request per connection. Header deadline 8 seconds, 16 KiB HTTP buffer setting and 48 headers. A watchdog drops clients with no emitted bytes across a 20-second sampling interval. RPI has a 3 s connect deadline, 5 s request deadline, 45 s install deadline and 32 KiB response body cap.
- Local Tauri window only. No plugin permissions, remote capabilities or generic shell, path or fetch commands. CSP defaults to deny and limits scripts and styles to local assets, with IPC destinations for Tauri. Dev builds use the same embedded UI. Treat a compromised local renderer as capable of invoking the app commands.
- Activity history retains 80 events. The standard diagnostic log contains epoch seconds, internal event names, typed fault codes and a terminal summary of connection, request, query and 404 counts plus whether any body bytes were produced. Optional protocol logging is off on launch and adds numeric task IDs, HTTP and RPI status, normalized progress, request methods, byte ranges and counts. Both local files truncate on the next write at 256 KiB. The protocol queue holds up to 256 records and reports dropped lines on a subsequent write. OS and console logs may have different policies.
- Neither log stores addresses, URLs, tokens, query values, paths, titles, raw receiver text, raw header values or package contents. Review excerpts before sharing. Even sanitized sizes, task IDs and timestamps can identify activity. See [Diagnostics](DIAGNOSTICS.md).

## Queue and preferences

- A pending entry keeps its native path and fixed-size header and identity information in memory. Before submission the app checks the path again and compares file identity, timestamps, header and size. A changed or unreadable package halts the queue. A storage server able to forge these properties is outside this protection. No whole-file hash is taken.
- The renderer sees display metadata and IDs. It cannot submit arbitrary paths or URLs. A queue revision binds Start to the reviewed order. The console configuration is held during transfer and confirmation. Only explicit cancellation can request a stop on the current known task. No automatic replay, removal or alteration of old console tasks.
- Experimental auto advance holds the same restricted listener for an extra four seconds plus one bounded progress call. Manual mode is the default. After verification, new connections have a one-second grace period. Accepted connections then have four seconds to drain. Timeout leaves the outcome uncertain. Double-check Downloads before continuing or retrying.
- Local `settings.json` is private, unencrypted user data. It contains addresses, profile, port, recursion, progression and notification preferences, optional window bounds and a folder path, which may name a share. Do not share it. No credentials or queue are saved. Readers cap settings at 32 KiB and check the schema, private IPv4 fields, port and path syntax without touching the saved folder. Only opening the folder picker uses that path. Session diagnostics default off.

## Display-only data

Only a queued ID can request a preview. The renderer cannot provide a path. Only the active entry can request a background. No raw package image reaches the browser. CSP and Tauri capabilities are unchanged. The native Open log folder command starts Windows Explorer with a single fixed app-local folder and takes no target from the renderer. This directory also contains private settings. Share only reviewed log excerpts.

The package folder command accepts an existing queue ID and an open flag. The renderer can see the selected parent folder. Explorer starts only after a read-only identity recheck, with a fixed executable and separate arguments. An unavailable share can stall the single worker. Explorer resolves the path itself and may report an error if storage changes. Copy actions use WebView2 clipboard writes for the displayed filename or validated title ID. No clipboard reader or shell permission was added. Clipboard history and screenshots may contain private data. Shared artwork can remain in memory after row removal until eviction or exit.

## Release review · 12 December 2026

The v1.0.0 review covered the source, locked dependencies, loopback tests, packaged executable and limited process observations. No confirmed high or critical defect was identified in that scope. This is a point-in-time assessment. See [Release readiness](RELEASE-READINESS.md) for coverage and remaining work.

- Use the reviewed ZIP rather than a raw output from a development directory. Rust can embed absolute compiler source paths even in a stripped executable. The release script remaps workspace and registry prefixes and checks for residual private paths. Never redistribute unreviewed development or historical builds.
- Verify the archive using a checksum obtained through a trusted channel. The executable is unsigned. Extract to a fresh user-owned directory and retain the supplied loader. Never run elevated or mix files from different builds.
- Version checks and IP filtering do not establish peer identity. Prior physical transfer evidence covers recommended rawblue33 V3.58 and flatz v1.02 on Classic (rc.2). V3.53 remains unverified. Treat automatic advancement as experimental. Completion cannot establish installation or guarantee that the receiver has released the URL.
- The production renderer uses local assets and Tauri IPC. No app analytics, public API, background updater or online image provider was found. Windows, WebView2 servicing and authorized network shares can generate independent traffic. The portable smoke test sampled the app process only.
- The CycloneDX inventory covers locked inputs across targets, including development packages. It does not enumerate every Windows component or determine whether a dependency is reachable. Keep reviewing advisories and license terms before distribution.

## Dependency review

Both lockfiles are versioned. Inspect lockfile and license changes, review upstream advisories, regenerate the distribution notices and re-run the tests before distribution. Build-time audit tools require network access.

```powershell
npm.cmd audit
cargo deny --locked --target x86_64-pc-windows-gnu check advisories
```

The second command requires cargo-deny. An advisory check does not verify code quality or the absence of vulnerabilities. Keep WebView2 current. Validate the ZIP against a trusted checksum. Do not run an executable beside an untrusted DLL. Keep the release private until hardware, dependency and licensing review is complete.

If a problem arises, stop sharing, isolate affected machines as appropriate and report privately to the maintainer. Include build and receiver versions, a minimal synthetic reproduction and redacted error codes. Omit real packages, addresses, paths, credentials and live URLs.
