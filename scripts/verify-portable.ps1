# Independently check the distribution, including exact ZIP contents and SBOM linkage.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$version = (Get-Content -Raw package.json | ConvertFrom-Json).version
$name = "PKG-Nexus-v$version-windows-x64"
$output = "$pwd\artifacts\v$version"
$dir = "$output\$name"
$files = @('pkg-nexus.exe','README.txt','LICENSE','licenses/Rust-COPYRIGHT-library.html',
    'licenses/THIRD-PARTY-NOTICES.md','licenses/DEPENDENCY-LICENSES.txt','licenses/alloc-stdlib-BSD.txt',
    'licenses/webview2-rs-MIT.txt','licenses/WebView2-LICENSE.txt','licenses/WebView2-NOTICE.txt')
function Test-Manifest([string]$Folder,[string[]]$Expected) {
    $lines = @(Get-Content -LiteralPath "$Folder\SHA256SUMS.txt")
    $wanted = foreach ($file in $Expected) { "$((Get-FileHash -LiteralPath "$Folder\$file").Hash)  $file" }
    if (Compare-Object $wanted $lines -CaseSensitive) { throw 'Incorrect manifest or digest.' }
}
Test-Manifest $output @("$name.zip",'SBOM.cdx.json')
Test-Manifest $dir $files
$files += 'SHA256SUMS.txt'
$actual = Get-ChildItem -LiteralPath $dir -Recurse -File -Force | ForEach-Object { $_.FullName.Substring($dir.Length+1).Replace('\','/') }
if (Compare-Object $files $actual -CaseSensitive) { throw 'Unexpected staged files.' }
$archive = [IO.Compression.ZipFile]::OpenRead("$output\$name.zip")
try {
    $expected = $files | ForEach-Object { "$name/$_" }
    if (Compare-Object $expected $archive.Entries.FullName -CaseSensitive) { throw 'ZIP allowlist mismatch.' }
    foreach ($file in $files) {
        $stream = $archive.GetEntry("$name/$file").Open()
        try {
            if ((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath "$dir\$file").Hash) { throw "Archive mismatch in $file" }
        } finally { $stream.Dispose() }
    }
} finally { $archive.Dispose() }
$bom = Get-Content -LiteralPath "$output\SBOM.cdx.json" -Raw -Encoding UTF8 | ConvertFrom-Json
$app = $bom.metadata.component
$loader = @($bom.components | Where-Object name -like 'WebView2Loader*')
if ($bom.bomFormat -ne 'CycloneDX' -or $bom.specVersion -ne '1.5' -or $app.version -ne $version -or
    $app.hashes[0].alg -ne 'SHA-256' -or $app.hashes[0].content -ne (Get-FileHash "$dir\pkg-nexus.exe").Hash -or
    $loader.Count -ne 1 -or $loader[0].name -ne 'WebView2LoaderStatic.lib' -or
    $loader[0].version -ne '1.0.3800.47' -or $loader[0].hashes[0].alg -ne 'SHA-256' -or
    $loader[0].hashes[0].content -ne '89C6B872783B8F6C3CEDBFF618ADB42082D455C615453AE10CFC753F1E8F25D8') {
    throw 'Unexpected SBOM identity or hash.'
}
& "$PSScriptRoot\check-exe.ps1" -Exe "$dir\pkg-nexus.exe"
'Verified both manifests, exact ZIP entries, SBOM and staged executable.'
