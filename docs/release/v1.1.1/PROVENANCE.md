# Windows x64 build provenance · PKG Nexus 1.1.1

## Build inputs

The production target is `x86_64-pc-windows-msvc`. From the repository root, rustup selected the exact repository override, Rust 1.100.1 (20ddd0171, LLVM 23.1.5), with Cargo 1.100.1, rustfmt and Clippy. A fresh rustup installation used the official static.rust-lang.org 2026-11-27 distribution. The compiler archive SHA-256 in its channel manifest is `89d7f3846c892f5c025dfbb8b9a0291895cf51c80441b9e9e4a1139b7218ea6c`. The project pins Rust, its target and dependency graphs. Windows servicing, the hosted runner and PE metadata can vary. No byte-for-byte reproducibility claim is made.

For a new workstation use Visual Studio Build Tools with the x64 C++ workload and Windows SDK in x64 developer PowerShell. This workstation has no system installation. Its local environment uses separately staged, verified Microsoft packages and a private Rust home under `.tools/prod111`. Run `. .\scripts\local-tools.ps1` to select them in the current shell. The original private GNU default, experiment, release folders and global settings remain separate. See the [validation procedure](../../development/TESTING.md).

## Visual Studio catalog exception

The proof of concept received Visual Studio 17.14.47 catalog bytes with SHA-256 `BD78F6C7CB9EDC1E9247EF071A42C47FB0A5FE5C5636A118744C8388D801DAE1` (17,957,851 bytes) twice. The channel declared `F026598C793676FAD0C8DFD413108F108123689687C6F04063D6D8119C11BCB4` (30,443,625 bytes). The cause remains unknown. Do not use the catalog as proof of integrity. Neither the production recipe nor CI retrieves or trusts that catalog.

For this release the five cached Microsoft VC 14.44.17.14 packages matched their individual SHA-256 values. The OPC package signature manager returned Success for each signed package. The Microsoft Corporation signer chains validated at the recorded signing times. A present-day check had flagged expired signer certificates. The signing-time check alone does not establish a trusted timestamp. Windows independently reported valid Microsoft Authenticode signatures on cl.exe, c1xx.dll, c2.dll, link.exe, lib.exe, dumpbin.exe, rc.exe and rcdll.dll after fresh extraction. No tool was shipped.

| VC package suffix | SHA-256 |
| --- | --- |
| CRT.Headers.base | 852382A9AA73502B7849C1BCADFB603BA7175C4E8B60E6ABA03C7DE711D4ECE5 |
| CRT.x64.Desktop.base | F01F701A7BCD9587A340898C851424F6A52BB913A70C185FF0D5BF0288C5831A |
| CRT.x64.Store.base | 9135B03C0DF53C7A0AA9BEF7230A1C2FF4263A0EE7BAA7E419D034F484F6BB56 |
| Tools.HostX64.TargetX64.base | FB0EB9097FCAC86AE264917FA543AECB6AB88C6656F29D912DE56BFDE802C541 |
| Tools.HostX64.TargetX64.Res.base.enu | AA79883C5534ACAD5F506F66A6E4F40C0A1F89B6867C3733D82583C34D7F0B30 |

The Microsoft-signed NuGet CLI 8.0.1.101 verified the Microsoft author signatures, timestamps and NuGet repository countersignatures for [SDK headers and tools](https://www.nuget.org/packages/Microsoft.Windows.SDK.CPP/10.0.26100.9457), [x64 SDK libraries](https://www.nuget.org/packages/Microsoft.Windows.SDK.CPP.x64/10.0.26100.9457) and [WebView2](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47).

| Input | SHA-256 |
| --- | --- |
| cl.exe 19.44.35230.0 | E87E78B3EF6580B75AEBDA843F8A22E874612D9F766344046551399F898EB226 |
| link.exe 14.44.35230.0 | 49A5DF25C3182A22684375B1D62A025016DEFFCCEA247894FE5CA2C85610C6A6 |
| rc.exe 10.0.26100.9457 | 9E2EE68DA28B3318F50A9F1008D64567A9B402BDA384A007A9B71A3F16BD011B |
| Microsoft.Windows.SDK.CPP | 1C8B332ABBA402808880DDBA4D70E663F834DED44CF4771A2C191E9485E7CDCD |
| Microsoft.Windows.SDK.CPP.x64 | 52BD17C63D3B6D268F385C358F34D0EB595B9C1DEB3273855ABD2EC5C095D132 |
| Microsoft.Web.WebView2 | 56C9F26BDD07916A2D1949FB58A5C7E434DFA1173577DCA879206050C4E718DB |
| WebView2LoaderStatic.lib x64 | 89C6B872783B8F6C3CEDBFF618ADB42082D455C615453AE10CFC753F1E8F25D8 |

## Static loader and runtime

All 281 registry archives in the MSVC Cargo metadata matched the lock-derived hashes. The webview2-com-sys 0.39.1 archive matched `b3a07132775117d6065853d9d1178157b8c90e228de47129d6bce2c7edebedfb`. Its MSVC configuration statically links the exact x64 library from the signed Microsoft package. The matching release PDB locates CreateCoreWebView2EnvironmentWithOptions and GetAvailableCoreWebView2BrowserVersionString in .text at offsets 0x61358F and 0x613B7F. No custom loader, extraction or packing was added.

The SDK's LICENSE.txt and NOTICE.txt match the two WebView2 files in the archive byte for byte. The [license](../../../licenses/WebView2-LICENSE.txt) requires keeping the copyright, conditions and disclaimer with binary distributions and restricts endorsement. Keep all accompanying notices even when deploying just the EXE. [Microsoft's distribution guidance](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) describes static linking and the separate Runtime. Tauri's existing settings link the VC runtime statically and import Windows Universal CRT APIs. The SBOM lists locked inputs across platforms, including tools, and identifies the static library by its own digest. It does not assert that every component is shipped separately.

## Control Flow Guard

The [release headers](PE.txt) show 0x8160, no Guard CF characteristic, zero function count and no Guard CF function table. The 0x100 load configuration flag alone does not establish enforcement. A separate Rust probe with `-C control-flow-guard=yes` linked the verified x64 static library, called the runtime version API through an indirect function pointer and exited 0. Its headers showed 0xC160, CF instrumentation, 0x17500 Guard Flags and 0x12D function entries. This establishes basic compiler, linker and loader compatibility only. Full application instrumentation, third-party coverage and regression testing remain a separate change. The production flags were left unchanged. See [rustc options](https://doc.rust-lang.org/rustc/codegen-options/index.html#control-flow-guard) and [Microsoft CFG guidance](https://learn.microsoft.com/en-us/cpp/build/reference/guard-enable-control-flow-guard?view=msvc-170).
