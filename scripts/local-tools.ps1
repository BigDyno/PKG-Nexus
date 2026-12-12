# Optional, for this checkout's private Rust GNU toolchain. Dot-source to use it.
$tools = Join-Path $PSScriptRoot '..\.tools'
if (!(Test-Path -LiteralPath "$tools\cargo\bin\cargo.exe") -or
    !(Test-Path -LiteralPath "$tools\mingw64\bin\windres.exe")) {
    throw 'This checkout has no local toolchain. Use a system Rust toolchain as described in README.md.'
}
$tools = (Resolve-Path -LiteralPath $tools).Path
$env:CARGO_HOME = "$tools\cargo"
$env:RUSTUP_HOME = "$tools\rustup"
$env:Path = "$tools\cargo\bin;$tools\mingw64\bin;$tools\cargo-deny-0.22.3-x86_64-pc-windows-msvc;$env:Path"
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
