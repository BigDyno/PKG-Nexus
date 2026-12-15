# Require an x64 Visual Studio developer shell. DUMPBIN lists normal and delayed dependencies.
param([Parameter(Mandatory)][string]$Exe)
$ErrorActionPreference = 'Stop'
$path = (Resolve-Path -LiteralPath $Exe).Path
$bytes = [IO.File]::ReadAllBytes($path)
$pe = [BitConverter]::ToInt32($bytes, 60)
$opt = $pe + 24
if ([BitConverter]::ToUInt16($bytes,0) -ne 0x5A4D -or
    [BitConverter]::ToUInt32($bytes,$pe) -ne 0x4550 -or
    [BitConverter]::ToUInt16($bytes,$pe+4) -ne 0x8664 -or
    [BitConverter]::ToUInt16($bytes,$opt) -ne 0x20B -or
    [BitConverter]::ToUInt16($bytes,$opt+68) -ne 2 -or
    [BitConverter]::ToUInt32($bytes,$opt+108) -lt 14) { throw 'Expected x64 PE32+ GUI image.' }
$flags = [BitConverter]::ToUInt16($bytes,$opt+70)
if (($flags -band 0x160) -ne 0x160 -or
    [BitConverter]::ToUInt32($bytes,$opt+112+5*8+4) -eq 0) { throw 'Missing ASLR, high-entropy ASLR, relocations or DEP.' }
$delay = [BitConverter]::ToUInt64($bytes,$opt+112+13*8)
$report = dumpbin.exe /nologo /dependents $path
if ($LASTEXITCODE) { throw 'DUMPBIN failed.' }
$dlls = @($report | ForEach-Object { if ($_ -match '^\s+(\S+\.dll)\s*$') { $Matches[1].ToLowerInvariant() } } | Sort-Object -Unique)
if ($delay -ne 0) { throw 'Unexpected delay imports. Review before shipping.' }
if ($dlls -notcontains 'kernel32.dll') { throw 'Missing PE dependency report.' }
$external = $dlls -match '^(webview2loader|vcruntime|msvcp|msvcr|concrt|vcomp|vccorlib)'
if ($external) { throw "External loader or VC runtime dependency: $external" }
$system = 'advapi32 bcryptprimitives comctl32 combase dwmapi gdi32 imm32 iphlpapi kernel32 msimg32 ntdll ole32 oleaut32 shell32 shlwapi user32 ws2_32'.Split(' ')
foreach ($dll in $dlls) {
    if ($dll -notmatch '^api-ms-win-(core|crt)-[\w-]+\.dll$' -and [IO.Path]::GetFileNameWithoutExtension($dll) -notin $system) {
        throw "Unreviewed dependency $dll"
    }
}
$x = (Get-Item -LiteralPath $path).VersionInfo
$version = (Get-Content -Raw "$PSScriptRoot\..\package.json" | ConvertFrom-Json).version
if ($x.ProductVersion -ne $version -or $x.FileVersion -ne $version -or $x.ProductName -ne 'PKG Nexus') {
    throw 'Release resources disagree with the package manifest.'
}
'PKG Nexus {0} x64, DLL characteristics 0x{1:X4}, CFG bit {2}' -f $version,$flags,[bool]($flags -band 0x4000)
'ASLR, high-entropy ASLR, relocations and DEP present. Delay directory empty.'
$dlls
