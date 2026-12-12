# Run from the repository root after npm ci with the Windows x64 GNU Rust toolchain.
$ErrorActionPreference = 'Stop'
if (!(Test-Path -LiteralPath '.\desktop\tauri.conf.json')) { throw 'Run this from the repository root.' }
if ((rustc -vV) -notcontains 'host: x86_64-pc-windows-gnu') { throw 'This ZIP recipe uses the Windows x64 GNU toolchain.' }
npm.cmd run build
if ($LASTEXITCODE) { throw 'Frontend build failed.' }
cargo build --release --workspace --locked
if ($LASTEXITCODE) { throw 'Cargo build failed.' }

$name = 'PKG-Nexus-v0.4.0-windows-x64'
$dir = Join-Path 'artifacts' $name
$zip = "$dir.zip"
New-Item -ItemType Directory -Path $dir -Force | Out-Null
$loader = 'target\release\WebView2Loader.dll'
if ((Get-FileHash -LiteralPath $loader).Hash -ne '86545B66CDB0603BC26B626FB9AD610CB6E71F28D468F5EA66DF23B03DDA96D5') {
    throw 'Unexpected loader. Review the WebView2 SDK license and hash.'
}
$files = @('target\release\pkg-nexus.exe', $loader, 'LICENSE', 'README.md', 'SECURITY.md',
    'THIRD-PARTY-NOTICES.md', 'ARCHITECTURE.md', 'TESTING.md', 'THREAT-MODEL.md', 'DIAGNOSTICS.md',
    'DESIGN-SYSTEM.md', 'EMBEDDED-METADATA.md', 'CHANGELOG.md', 'ROADMAP.md', 'DEVELOPMENT-SUMMARY.md', 'TEST-RESULTS.txt',
    'licenses\WebView2-LICENSE.txt', 'licenses\WebView2-NOTICE.txt')
Copy-Item -LiteralPath $files -Destination $dir -Force
$notices = Join-Path $dir 'DEPENDENCY-LICENSES.txt'
node scripts/notices.mjs $notices
if ($LASTEXITCODE) { throw 'License collection failed.' }
$included = foreach ($file in $files) { Join-Path $dir (Split-Path -Leaf $file) }
$manifest = Join-Path $dir 'SHA256SUMS.txt'
$hashes = foreach ($item in ($included + $notices | Sort-Object)) {
    "$((Get-FileHash -LiteralPath $item).Hash)  $(Split-Path -Leaf $item)"
}
$hashes | Set-Content -LiteralPath $manifest -Encoding ASCII
Compress-Archive -LiteralPath ($included + $notices + $manifest) -DestinationPath $zip -Force
$hash = (Get-FileHash -LiteralPath $zip).Hash
"$hash  $name.zip" | Set-Content -LiteralPath "$zip.sha256" -Encoding ASCII
Get-Item -LiteralPath $zip
