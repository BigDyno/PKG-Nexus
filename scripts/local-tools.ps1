# Dot-source for this checkout's private, verified MSVC installation.
# A normal x64 Visual Studio developer shell with rustup needs no overrides.
$tools = (Resolve-Path "$PSScriptRoot\..\.tools").Path
$native = "$tools\prod111"
$vc = "$native\vs\Contents\VC\Tools\MSVC\14.44.35207"
$sdk = "$native\sdk\c"
$inc = "$sdk\Include\10.0.26100.0"
$bin = "$vc\bin\Hostx64\x64"
$rc = "$sdk\bin\10.0.26100.0\x64"
foreach ($file in "$tools\cargo\bin\rustup.exe","$bin\link.exe","$rc\rc.exe","$sdk\um\x64\kernel32.lib","$native\rustup\settings.toml") {
    if (!(Test-Path -LiteralPath $file)) { throw 'Private tools unavailable. Use the x64 developer shell described in README.md.' }
}
$env:CARGO_HOME = "$tools\cargo"
$env:RUSTUP_HOME = "$native\rustup"
$env:Path = "$tools\cargo\bin;$bin;$rc;$tools\cargo-deny-0.22.3-x86_64-pc-windows-msvc;$env:Path"
$env:INCLUDE = "$vc\include;$inc\ucrt;$inc\shared;$inc\um;$inc\winrt"
$env:LIB = "$vc\lib\x64;$sdk\um\x64;$sdk\ucrt\x64"
$env:VCToolsInstallDir = "$vc\"
$env:WindowsSdkDir = "$sdk\"
$env:WindowsSDKVersion = '10.0.26100.0\'
$env:CARGO_PROFILE_DEV_DEBUG = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
rustc -vV
if ($LASTEXITCODE) { throw 'Cannot start the pinned Rust toolchain.' }
