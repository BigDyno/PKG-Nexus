# Run from the repository root in an x64 MSVC developer shell after npm ci.
$ErrorActionPreference = 'Stop'
$target = 'x86_64-pc-windows-msvc'
$root = $pwd.Path
$pin = (Get-Content -Raw rust-toolchain.toml | Select-String 'channel = "([^"]+)"').Matches[0].Groups[1].Value
$compiler = rustc -vV
if ($LASTEXITCODE -or $compiler -notcontains "host: $target" -or
    $compiler -notcontains "release: $($pin.Replace("-$target",''))") { throw "Use $pin." }
if ($env:CARGO_ENCODED_RUSTFLAGS -or $env:RUSTFLAGS -or $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS) {
    throw 'Use a clean shell without custom Rust flags.'
}
$version = (Get-Content -Raw package.json | ConvertFrom-Json).version
if ($version -notmatch '^\d+\.\d+\.\d+$' -or [version]$version -lt [version]'1.1.1' -or
    (Get-Content -Raw desktop/tauri.conf.json | ConvertFrom-Json).version -ne $version -or
    (Get-Content README.txt -TotalCount 1) -ne "PKG Nexus $version" -or
    !(Select-String -Quiet -SimpleMatch -Path ui/main.tsx -Pattern ">v$version</small>")) { throw 'Inconsistent MSVC release version.' }
$name = "PKG-Nexus-v$version-windows-x64"
$output = "$root\artifacts\v$version"
$build = "$root\target\msvc"
$stage = "$build\portable"
$dir = "$stage\$name"
$zip = "$stage\$name.zip"
$licenses = "$dir\licenses"
$exe = "$build\$target\release\pkg-nexus.exe"
$cargoRoot = if ($env:CARGO_HOME) { (Resolve-Path $env:CARGO_HOME).Path } else { Join-Path $env:USERPROFILE '.cargo' }
$sysroot = rustc --print sysroot
if ($LASTEXITCODE) { throw 'Rust sysroot unavailable.' }

npm.cmd run build
if ($LASTEXITCODE) { throw 'Frontend build failed.' }
New-Item -ItemType Directory -Path $licenses -Force | Out-Null
$metadata = cargo metadata --locked --format-version 1 --filter-platform $target
if ($LASTEXITCODE) { throw 'Cargo metadata failed.' }
[IO.File]::WriteAllText("$stage\metadata.json",($metadata -join "`n"))
$loader = node scripts/notices.mjs "$licenses\DEPENDENCY-LICENSES.txt" "$stage\metadata.json"
if ($LASTEXITCODE -or !$loader) { throw 'License or static SDK verification failed.' }
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$root=/workspace","--remap-path-prefix=$cargoRoot=/cargo") -join [char]31
try {
    cargo build --release --workspace --locked --target $target --target-dir $build
    if ($LASTEXITCODE) { throw 'Cargo build failed.' }
} finally { $env:CARGO_ENCODED_RUSTFLAGS = $null }

& "$PSScriptRoot\check-exe.ps1" -Exe $exe
Copy-Item -LiteralPath $exe,'README.txt','LICENSE' -Destination $dir -Force
Copy-Item -LiteralPath 'THIRD-PARTY-NOTICES.md' -Destination $licenses -Force
$notices = @('alloc-stdlib-BSD.txt','webview2-rs-MIT.txt','WebView2-LICENSE.txt','WebView2-NOTICE.txt')
foreach ($file in $notices) { Copy-Item -LiteralPath "licenses\$file" -Destination $licenses -Force }
Copy-Item -LiteralPath "$sysroot\share\doc\rust\COPYRIGHT-library.html" -Destination "$licenses\Rust-COPYRIGHT-library.html" -Force
node scripts/sbom.mjs "$stage\SBOM.cdx.json" "$dir\pkg-nexus.exe" $loader
if ($LASTEXITCODE) { throw 'SBOM generation failed.' }

$files = @('pkg-nexus.exe','README.txt','LICENSE','licenses/Rust-COPYRIGHT-library.html',
    'licenses/THIRD-PARTY-NOTICES.md','licenses/DEPENDENCY-LICENSES.txt')
$files += $notices | ForEach-Object { "licenses/$_" }
function Test-ReleasePaths([string]$Path) {
    $image = [IO.File]::ReadAllBytes($Path)
    # Scan UTF-8 and both possible UTF-16LE byte alignments.
    foreach ($mode in 'utf8','even','odd') {
        $encoding = if ($mode -eq 'utf8') { [Text.Encoding]::UTF8 } else { [Text.Encoding]::Unicode }
        $skip = [int]($mode -eq 'odd')
        $strings = $encoding.GetString($image,$skip,$image.Length-$skip).Replace('/','\')
        foreach ($prefix in @($root,$env:USERPROFILE,$cargoRoot,$sysroot,$env:TEMP)) {
            if ($prefix -and $strings.IndexOf($prefix,[StringComparison]::OrdinalIgnoreCase) -ge 0) {
                throw 'Private path in release. Check remapping.'
            }
        }
    }
}
Test-ReleasePaths "$stage\SBOM.cdx.json"
$hashes = foreach ($file in ($files | Sort-Object)) {
    Test-ReleasePaths "$dir\$file"
    "$((Get-FileHash -LiteralPath "$dir\$file").Hash)  $file"
}
$hashes | Set-Content -LiteralPath "$dir\SHA256SUMS.txt" -Encoding ASCII
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$stream = [IO.File]::Create($zip)
try {
    $archive = [IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($file in ($files + 'SHA256SUMS.txt')) {
            $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,"$dir\$file","$name/$file")
        }
    } finally { $archive.Dispose() }
} finally { $stream.Dispose() }
@("$((Get-FileHash $zip).Hash)  $name.zip",
  "$((Get-FileHash "$stage\SBOM.cdx.json").Hash)  SBOM.cdx.json") |
    Set-Content "$stage\SHA256SUMS.txt" -Encoding ASCII

# Only materialize files that passed the allowlist and path checks.
New-Item -ItemType Directory -Path "$output\$name\licenses" -Force | Out-Null
foreach ($file in ($files + 'SHA256SUMS.txt')) { Copy-Item -LiteralPath "$dir\$file" -Destination "$output\$name\$file" -Force }
Copy-Item -LiteralPath $zip,"$stage\SBOM.cdx.json","$stage\SHA256SUMS.txt" -Destination $output -Force
& "$PSScriptRoot\verify-portable.ps1"
Get-Item "$output\$name.zip"
