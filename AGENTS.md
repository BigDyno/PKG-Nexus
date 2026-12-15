# PKG Nexus contributor instructions

Production Windows builds must use the repository pin in rust-toolchain.toml (Rust 1.100.1 x86_64-pc-windows-msvc) and .cargo/config.toml. In this checkout dot-source `. .\scripts\local-tools.ps1` in each PowerShell session. Else use an x64 Visual Studio developer shell with the Windows SDK and rustup. Verify the rustc host. Never fall back to GNU, change global defaults or reuse GNU release output.

For a release, run the full MSVC sequence in docs/development/TESTING.md, including the native taskbar test, advisories, `.\scripts\portable.ps1`, archive integrity verification and an EXE-only launch with clean shutdown. Keep the native static WebView2 loader, SDK hash and notices, path remapping, PE checks and both manifests. Never ship an external loader, DLL extraction or a packed executable. Keep the WebView2 Runtime prerequisite explicit. Preserve prior versions and proof-of-concept evidence. Stop at a local candidate unless explicitly authorized to publish.

Keep the engine independent of the desktop. Use the build and validation commands in README.md and docs/development/TESTING.md. Build the embedded UI before workspace tests. Keep Cargo.lock and package-lock.json current.

Preserve the LAN boundary, explicit file authorization, read-only handles and separation of HTTP byte counters from receiver progress. Keep diagnostics free of user data. Add loopback mock tests for protocol changes. Do not contact a physical console or submit a real installation without explicit authorization. Do not inject payloads, weaken firewall policy, publish artifacts or add cloud requirements.

Review license terms before importing any reference code. Record provenance and preserve notices. Keep release documentation and the compatibility matrix consistent with verified behavior.
