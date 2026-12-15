# Third-party notices

Original PKG Nexus source is under the MIT license in LICENSE. The five projects listed in the source archive's ARCHITECTURE.md were engineering references. No reference implementation code or assets are included. PS Package Pusher and Loopayeh/pkg-sender are MIT-licensed. ps4upload identifies GPL-3.0-or-later and additional component terms. No applicable reuse grant was identified for Gkiokan or rawblue33. Classic flatZ protocol information was checked against the public handler definitions. The mock and all test data were authored for this repository.

## Independent receivers

The [rawblue33 project](https://codeberg.org/rawblue33/Remote-PKG-Installer-v3.53/releases) and [flatz](https://github.com/flatz/ps4_remote_pkg_installer) develop their own receivers. [PKG-Zone](https://pkg-zone.com/details/FLTZ00003) is a third-party distribution listing. Neither receiver nor any receiver assets are redistributed. The application logo and screenshot artwork are original synthetic material. References to upstream projects do not imply endorsement.

## Distributed components

The portable archive groups notices under licenses/. Rust-COPYRIGHT-library.html is the standard library notice supplied with Rust 1.100.1 for x86_64-pc-windows-msvc. The Windows build uses Microsoft Visual C++ build tools and the Windows SDK. Tauri selects the static VC runtime and Windows Universal CRT imports. The compiler and SDK tools are not bundled.

- The Windows build uses Rust, Tokio, Axum, Hyper, Reqwest, Tauri, rfd, if-addrs, getrandom, Serde, React and their dependency graphs. Exact versions are recorded in Cargo.lock and package-lock.json. The portable ZIP includes licenses/DEPENDENCY-LICENSES.txt with dependency notices collected by scripts/notices.mjs. It includes build and test dependencies for completeness. Component license terms apply independently.
- The source of each unmodified Rust crate, including Mozilla Public License 2.0 dependencies, can be downloaded via its versioned crates.io link in that file. The selectors package uses MPL 2.0. The notice generator includes the same license text from cssparser. Supplemental upstream licenses cover [webview2-rs](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE) and [alloc-stdlib](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE).
- WebView2LoaderStatic.lib x64 is copyright Microsoft Corporation. The library supplied by webview2-com-sys 0.39.1 and linked into pkg-nexus.exe matches build/native/x64/WebView2LoaderStatic.lib in the [Microsoft.Web.WebView2 1.0.3800.47 SDK](https://www.nuget.org/packages/Microsoft.Web.WebView2/1.0.3800.47) by SHA-256. Retain the SDK copyright, conditions, disclaimer and notices in licenses/WebView2-LICENSE.txt and licenses/WebView2-NOTICE.txt with binary distributions. The [WebView2 Runtime](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution) remains a separate system prerequisite.

PS4 and PlayStation are used to identify compatibility. This project is independent of Sony Interactive Entertainment.

## v0.4.0 references and branding

[Loopayeh/pkg-viewer](https://github.com/Loopayeh/pkg-viewer) and [Loopayeh/pkg-sender](https://github.com/Loopayeh/pkg-sender) list MIT. [LibOrbisPkg](https://github.com/maxton/LibOrbisPkg) lists LGPL-3.0. [FlowPKG](https://github.com/Ziad-Yousfi/FlowPKG) describes MIT in its README. They were consulted for format and workflow evidence only. No source, images or assets were imported. The Nexus SVG, package illustration and synthetic QA graphics were created for this project.

The preview reader uses png 0.18.1 for decoding and re-encoding and base64 0.23.1 for local PNG data URLs. Both are direct dependencies. Their notices are included in the generated dependency report.
