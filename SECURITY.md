# Security boundary

Use a trusted private LAN and trusted Windows storage. The user is responsible for the package, rights to install it, the selected adapter and the console address. LAN HTTP is cleartext and provides no cryptographic peer identity.

## Runtime policy

- No scanning, DNS for RPI, proxy use, redirects, public URL input, telemetry, external web assets, updater, payload injection, port forwarding, privilege elevation or firewall configuration. Normal RPI operations address a single numeric private IPv4 host on the chosen interface subnet. Both outgoing control traffic and the ephemeral listener bind its local IP. Loopback receivers are only constructed in engine tests.
- A native picker or native drop registers one regular package. The browser cannot name arbitrary paths via IPC. Windows file handles use read access and FILE_SHARE_READ. A fixed header read bounds metadata work. Metadata cannot create URLs, decide a server path, or inject markup. This is structural validation only.
- UNC paths use Windows credentials and resolution. Avoid public shares, mapped cloud drives, untrusted links, remote files and VPN adapters you do not control. The app cannot determine the physical location of a share, reparse target or private address. Windows, WebView2 servicing and network storage are separate trust boundaries.
- Only the exact raw path with a 192-bit OS-generated random token is routed. A query string cannot select or change a file. No directory mapping or decoding into paths. Peer IP is checked at socket admission. The URL expires with the session, after 15 minutes without HTTP body or console progress, or after 24 hours. Cancellation aborts listener and connection tasks. Outstanding OS reads may still finish.
- Maximum 12 simultaneous HTTP clients and 12 in-flight 256 KiB file reads. One request per connection. Header deadline 8 seconds, 16 KiB HTTP buffer setting and 48 headers. A watchdog drops clients with no emitted bytes across a 20-second sampling interval. RPI has a 3 s connect deadline, 5 s request deadline, 45 s install deadline and 32 KiB response body cap.
- Local Tauri window only. No plugin permissions, remote capabilities or generic shell, path or fetch commands. CSP defaults to deny and limits scripts and styles to local assets, with IPC destinations for Tauri. Dev builds use the same embedded UI. Treat a compromised local renderer as capable of invoking the app commands.
- Activity history retains 80 events. The standard diagnostic log contains epoch seconds, internal event names, typed fault codes and a terminal summary of connection, request, query and 404 counts plus whether any body bytes were produced. Optional protocol logging is off on launch and adds numeric task IDs, HTTP and RPI status, normalized progress, request methods, byte ranges and counts. Both local files truncate on the next write at 256 KiB. The protocol queue holds up to 256 records and reports dropped lines on a subsequent write. OS and console logs may have different policies.
- Neither log stores addresses, URLs, tokens, query values, paths, titles, raw receiver text, raw header values or package contents. Review excerpts before sharing. Even sanitized sizes, task IDs and timestamps can identify activity. See [Diagnostics](DIAGNOSTICS.md).

## Dependency review

Both lockfiles are versioned. Inspect lockfile and license changes, review upstream advisories, regenerate the distribution notices and re-run the tests before distribution. Build-time audit tools require network access.

```powershell
npm.cmd audit
cargo deny --locked --target x86_64-pc-windows-gnu check advisories
```

The second command requires cargo-deny. An advisory check does not verify code quality or the absence of vulnerabilities. Keep WebView2 current. Validate the ZIP against a trusted checksum. Do not run an executable beside an untrusted DLL. Keep the release private until hardware, dependency and licensing review is complete.

If a problem arises, stop sharing, isolate affected machines as appropriate and report privately to the maintainer. Include build and receiver versions, a minimal synthetic reproduction and redacted error codes. Omit real packages, addresses, paths, credentials and live URLs.
