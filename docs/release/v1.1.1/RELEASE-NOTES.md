# PKG Nexus v1.1.1 — Smaller. Simpler. Standalone.

The move to MSVC makes the Windows download smaller and lets you run `pkg-nexus.exe` alone. The MSVC build includes the native WebView2 loader. Microsoft Edge WebView2 Runtime must still be installed. Transfer, discovery, console checks, queue handling and network controls are unchanged.

## Install on Windows x64

1. Compare `Get-FileHash .\PKG-Nexus-v1.1.1-windows-x64.zip -Algorithm SHA256` with a trusted copy of [SHA256SUMS.txt](SHA256SUMS.txt). Verify the internal manifest after extraction. The executable is unsigned. Keep SmartScreen and firewall protections enabled.
2. Extract into a fresh user-controlled folder. Keep the supplied license and notices. For standalone testing, copy only the EXE into another empty directory. Do not add a loader DLL or overwrite the 1.1.0 folder. The two versions share the Windows user's settings location.
3. Run as a normal user with WebView2 installed. Check the dashboard and file picker before connecting to a receiver on your trusted private network.

## Compared with stable 1.1.0

| Measurement | GNU 1.1.0 | MSVC 1.1.1 |
| --- | ---: | ---: |
| EXE | 15,674,880 bytes | 11,820,032 bytes |
| Full portable ZIP | 6,193,588 bytes | 3,927,986 bytes |
| Required app files | EXE and loader DLL | EXE |
| Median time to titled window | 46 ms | 46 ms |
| Enabled Add files control, median | 593 ms | 598.5 ms |
| UI readiness range | 568–651 ms | 576–645 ms |
| App working set, median | 32.79 MiB | 32.02 MiB |
| App private bytes, median | 6.29 MiB | 6.23 MiB |
| App and WebView2 private bytes, median | 207.54 MiB | 207.37 MiB |

The EXE is 24.6% smaller. The complete download is 36.6% smaller, including the guide, updated notices and internal manifest. The earlier 37.2% figure compared compressed runtime files only. Startup and total memory measurements overlap. There is no claim of faster transfers or reduced memory use.

[Raw launch results](launches.csv) cover six alternating pairs after an excluded warm-up per build (round 0). Both used the same Windows x64 host, system-only PATH, fresh external WebView2 profiles, restricted browser networking and read-only existing preferences. Elapsed time starts at launch. UI Automation polled for the titled window and enabled Add files control. Memory was sampled four seconds after readiness. Tree private bytes include all six WebView2 descendants. These are local idle measurements.

## Validation limits

The [test transcript](TEST-RESULTS.txt) records 146 distinct passes. [PE inspection](PE.txt) and running-process checks found no external loader or separate Visual C++ redistributable DLL dependency. The development host already had VC++ libraries installed. The [operator confirmed](../PHYSICAL-VALIDATION.md) physical regression and clean Windows x64 testing of this exact EXE with WebView2 and no separate VC++ Redistributable. This is a single clean-machine result. The Windows build and receiver version were unspecified.

See [tool provenance and CFG evaluation](PROVENANCE.md) for the catalog mismatch and independent verification. The executable retains ASLR, high-entropy ASLR and DEP. CFG remains off. Review the [CycloneDX inventory](SBOM.cdx.json) alongside the notices.

## Change scope

- Rust toolchain pin, Cargo target defaults, local shell setup, read-only Windows CI and contributor instructions.
- Version-only changes to Cargo, npm, Tauri and the displayed UI version. No engine or desktop source changes.
- Portable packaging, MSVC notices, CycloneDX generation, PE checks and ZIP validation.
- README files, changelog, security and testing guidance, compatibility notes and release evidence. Historical release files remain in their existing locations.
