# Security boundary

Use a trusted private LAN and trusted Windows storage. The user is responsible for the package, rights to install it, the selected adapter and the console address. LAN HTTP is cleartext and provides no cryptographic peer identity.

## Reporting a vulnerability

Please keep suspected vulnerabilities private. Sign in to GitHub and [report a vulnerability privately](https://github.com/BigDyno/PKG-Nexus/security/advisories/new) using **Security → Report a vulnerability**. Do not post sensitive details in public issues or discussions.

Include the affected build, prerequisites, observed impact and minimal synthetic reproduction. Redact private names, addresses, package URLs, tokens and paths. Do not send packages or credentials. Maintainers should acknowledge privately, assess affected versions, coordinate mitigation and agree on disclosure timing and credit. The current stable version is the focus for fixes.

## Runtime policy

- **Discover Console** is an explicit exception to single-target operation. Run it only on an authorized private subnet. The backend validates the local adapter, limits discovery to 254 usable hosts, excludes local addresses and sends at most one directed UDP broadcast on 987 before probing TCP 12800 and 12801. Console names and running apps are untrusted session hints. Only the source address can identify a probe target. A valid application lookup is mandatory. Classic-compatible describes protocol behavior only. Rawblue33 identification requires strict status validation. The compatibility result cannot prove identity. Optional discovery diagnostics record one aggregate summary without network addresses or response bodies. Check the address independently. The engine never retrieves receiver logs during discovery. Raw log text can contain filenames and temporary credentials and must stay out of application logs.
- **Check Console** submits distinct queue title IDs to the verified receiver via read-only POST. The destination and observers on the LAN can learn these IDs. Automatic Console Check is enabled by default. Disable it in Settings before verifying a receiver to avoid automatic title disclosure. Verification, queue additions and transfer sessions can schedule idle checks. A saved address never establishes trust. Reconnect checks the current interface and subnet, but DHCP can assign the address to another host. Responses remain in session memory and bypass both diagnostic logs. Cancelling invalidates outstanding replies. Receiver-provided application sizes and presence reports are advisory.
- No background discovery, DNS for RPI, proxy use, redirects, public URL input, telemetry, external web assets, updater, payload injection, port forwarding, privilege elevation or firewall configuration. Normal RPI operations address a single numeric private IPv4 host on the chosen interface subnet. Both outgoing control traffic and the ephemeral listener bind its local IP. Loopback receivers are only constructed in engine tests.
- Native file and folder pickers and drops authorize explicit inputs. Folder candidates require selection. One blocking scanner skips reparse points including symlinks and junctions. It holds checked directory handles during enumeration. File selection and reopening check path components, device names, alternate streams and unsafe UNC prefixes. The browser cannot name arbitrary paths via IPC. Windows file handles use read access and FILE_SHARE_READ. Required validation reads a fixed header. Separate [optional previews](docs/architecture/EMBEDDED-METADATA.md) read selected entries under independent limits. Metadata cannot create URLs, decide a server path, or inject markup. This is structural validation only.
- UNC paths use Windows credentials and resolution. Avoid public shares, mapped cloud drives, untrusted links, remote files and VPN adapters you do not control. The app cannot determine the physical location of a share, reparse target or private address. Windows, WebView2 servicing and network storage are separate trust boundaries.
- Only the exact raw path with a 192-bit OS-generated random token is routed. A query string cannot select or change a file. No directory mapping or decoding into paths. Peer IP is checked at socket admission. The URL expires with the session, after 15 minutes without HTTP body or console progress, or after 24 hours. Cancellation aborts listener and connection tasks. Outstanding OS reads may still finish.
- Maximum 12 simultaneous HTTP clients and 12 in-flight 256 KiB file reads. One request per connection. Header deadline 8 seconds, 16 KiB HTTP buffer setting and 48 headers. A watchdog drops clients with no emitted bytes across a 20-second sampling interval. RPI has a 3 s connect deadline, 5 s request deadline, 45 s install deadline and 32 KiB response body cap.
- Local Tauri window only. No plugin permissions, remote capabilities or generic shell, path or fetch commands. CSP defaults to deny and limits scripts and styles to local assets, with IPC destinations for Tauri. Dev builds use the same embedded UI. Treat a compromised local renderer as capable of invoking the app commands.
- Receiver history is fetched only with **Refresh Receiver Logs** on a verified supported profile. The viewer displays at most 64 KiB as untrusted plain text. Raw history can include credentials. Avoid screenshots. Copy exports only fixed event labels and counts. History is separate from PC logs.
- Activity history retains 80 events. The standard diagnostic log contains epoch seconds, internal event names, typed fault codes and a terminal summary of connection, request, query and 404 counts plus whether any body bytes were produced. Optional protocol logging is off on launch and adds numeric task IDs, HTTP and RPI status, normalized progress, request methods, byte ranges and counts. Both local files truncate on the next write at 256 KiB. The protocol queue holds up to 256 records and reports dropped lines on a subsequent write. OS and console logs may have different policies.
- Neither log stores addresses, URLs, tokens, query values, paths, titles, raw receiver text, raw header values or package contents. Review excerpts before sharing. Even sanitized sizes, task IDs and timestamps can identify activity. See [Diagnostics](docs/guides/DIAGNOSTICS.md).

## Queue and preferences

- A pending entry keeps its native path and fixed-size header and identity information in memory. Before submission the app checks the path again and compares file identity, timestamps, header and size. A changed or unreadable package halts the queue. A storage server able to forge these properties is outside this protection. No whole-file hash is taken.
- The renderer sees display metadata and IDs. It cannot submit arbitrary paths or URLs. A queue revision binds Start to the reviewed order. The console configuration is held during transfer and confirmation. Only explicit cancellation can request a stop on the current known task. No automatic replay, removal or alteration of old console tasks.
- Manual confirmation is the default. Opt-in automatic progression allows bounded delayed progress checks on the same task. Confirmed rawblue33 V3.58 additionally requires validated receiver counts and complete HTTP coverage. Accepted connections have four seconds to drain after a one-second grace period. Check Downloads before continuing or retrying.
- With Protocol log enabled, session summaries include numeric sizes, byte ranges, counters and decision reasons. Up to five application-owned logs of 8 MiB each are retained separately. Both detailed logs start disabled.
- Local settings and queue files are private, unencrypted user data. Protect `settings.json`, `queue.json`, its backup and any recovery copies. These may identify files, network shares, destinations and receiver tasks. The app does not persist callback tokens or credentials. Restore never resubmits a task. Verify the console before explicitly restarting an uncertain attempt.

## Display-only data

Only a queued ID can request a preview. The renderer cannot provide a path. Only the active entry can request a background. No raw package image reaches the browser. CSP and Tauri capabilities are unchanged. The native Open log folder command starts Windows Explorer with a single fixed app-local folder and takes no target from the renderer. This directory also contains private settings. Share only reviewed log excerpts.

The package folder command accepts an existing queue ID and an open flag. The renderer can see the selected parent folder. Explorer starts only after a read-only identity recheck, with a fixed executable and separate arguments. An unavailable share can stall the single worker. Explorer resolves the path itself and may report an error if storage changes. Copy actions use WebView2 clipboard writes for the displayed filename or validated title ID. No clipboard reader or shell permission was added. Clipboard history and screenshots may contain private data. Shared artwork can remain in memory after row removal until eviction or exit.

## Release review · 12 December 2026

The v1.0.0 review covered the source, locked dependencies, loopback tests, packaged executable and limited process observations. No confirmed high or critical defect was identified in that scope. This is a point-in-time assessment. See [Release readiness](docs/release/RELEASE-READINESS.md) for coverage and remaining work.

- Use the reviewed ZIP rather than a raw output from a development directory. Rust can embed absolute compiler source paths even in a stripped executable. The release script remaps workspace and registry prefixes and checks for residual private paths. Never redistribute unreviewed development or historical builds.
- Verify the archive using a checksum obtained through a trusted channel. The executable is unsigned. Extract to a fresh user-owned directory. The MSVC executable includes the loader. Never add DLLs, run elevated or mix files from different builds.
- Version checks and IP filtering do not establish peer identity. Prior physical transfer evidence covers recommended rawblue33 V3.58 and flatz v1.02 on Classic (rc.2). V3.53 remains unverified. Treat automatic advancement as experimental. Completion cannot establish installation or guarantee that the receiver has released the URL.
- The production renderer uses local assets and Tauri IPC. No app analytics, public API, background updater or online image provider was found. Windows, WebView2 servicing and authorized network shares can generate independent traffic. The portable smoke test sampled the app process only.
- The CycloneDX inventory covers locked inputs across targets, including development packages. It does not enumerate every Windows component or determine whether a dependency is reachable. Keep reviewing advisories and license terms before distribution.

## Dependency review

Both lockfiles are versioned. Inspect lockfile and license changes, review upstream advisories, regenerate the distribution notices and re-run the tests before distribution. Build-time audit tools require network access.

```powershell
npm.cmd audit
cargo deny --locked --target x86_64-pc-windows-msvc check advisories
cargo deny --locked check advisories
```

The second command requires cargo-deny. An advisory check does not verify code quality or the absence of vulnerabilities. Keep WebView2 current. Validate the ZIP against a trusted checksum. Do not run an executable beside an untrusted DLL. Complete hardware, dependency and licensing review before publishing future releases.

If a problem arises, stop sharing, isolate affected machines as appropriate and report privately to the maintainer. Include build and receiver versions, a minimal synthetic reproduction and redacted error codes. Omit real packages, addresses, paths, credentials and live URLs.
