# Run from the repository root after npm ci with the Windows x64 GNU Rust toolchain.
$ErrorActionPreference = 'Stop'
if (!(Test-Path -LiteralPath '.\desktop\tauri.conf.json')) { throw 'Run this from the repository root.' }
if ((rustc -vV) -notcontains 'host: x86_64-pc-windows-gnu') { throw 'This ZIP recipe uses the Windows x64 GNU toolchain.' }
npm.cmd run build
if ($LASTEXITCODE) { throw 'Frontend build failed.' }
cargo build --release --workspace --locked
if ($LASTEXITCODE) { throw 'Cargo build failed.' }

$version = (Get-Content -Raw package.json | ConvertFrom-Json).version
$name = "PKG-Nexus-v$version-windows-x64"
$dir = Join-Path 'artifacts' $name
$zip = "$dir.zip"
$exe = 'target\release\pkg-nexus.exe'
$loader = 'target\release\WebView2Loader.dll'
$info = (Get-Item $exe).VersionInfo
if ($info.ProductVersion -ne $version -or $info.FileVersion -ne $version -or $info.ProductName -ne 'PKG Nexus') {
    throw 'Release resources disagree with the package manifest.'
}
if ((Get-FileHash -LiteralPath $loader).Hash -ne '86545B66CDB0603BC26B626FB9AD610CB6E71F28D468F5EA66DF23B03DDA96D5') {
    throw 'Unexpected loader. Review the WebView2 SDK license and hash.'
}
$licenses = Join-Path $dir 'licenses'
New-Item -ItemType Directory -Path $licenses -Force | Out-Null
Copy-Item -LiteralPath $exe,$loader,'README.txt','LICENSE' -Destination $dir -Force
Copy-Item -LiteralPath 'THIRD-PARTY-NOTICES.md' -Destination $licenses -Force
Copy-Item -Path 'licenses\*.txt' -Destination $licenses -Force
$rustNotice = Join-Path (rustc --print sysroot) 'share/doc/rust/COPYRIGHT-library.html'
Copy-Item -LiteralPath $rustNotice -Destination (Join-Path $licenses 'Rust-COPYRIGHT-library.html') -Force
node scripts/notices.mjs (Join-Path $licenses 'DEPENDENCY-LICENSES.txt')
if ($LASTEXITCODE) { throw 'License collection failed.' }
node scripts/sbom.mjs "artifacts/PKG-Nexus-v$version-sbom.cdx.json"
if ($LASTEXITCODE) { throw 'SBOM generation failed.' }

# Build from an allowlist so that older files in staging cannot enter the archive.
$files = @('pkg-nexus.exe','WebView2Loader.dll','README.txt','LICENSE',
    'licenses/Rust-COPYRIGHT-library.html','licenses/THIRD-PARTY-NOTICES.md','licenses/DEPENDENCY-LICENSES.txt')
$files += Get-ChildItem licenses -File -Filter '*.txt' | ForEach-Object { "licenses/$($_.Name)" }
$hashes = foreach ($file in ($files | Sort-Object)) {
    "$((Get-FileHash -LiteralPath (Join-Path $dir $file)).Hash)  $file"
}
$hashes | Set-Content -LiteralPath (Join-Path $dir 'SHA256SUMS.txt') -Encoding ASCII
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$stream = [IO.File]::Create((Join-Path $pwd $zip))
try {
    $archive = [IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($file in ($files + 'SHA256SUMS.txt')) {
            $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,(Join-Path $pwd "$dir/$file"),$file)
        }
    } finally { $archive.Dispose() }
} finally { $stream.Dispose() }
"$((Get-FileHash $zip).Hash)  $name.zip" | Set-Content "$zip.sha256" -Encoding ASCII
Get-Item $zip
