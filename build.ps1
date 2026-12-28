# Builds Gennium.exe, Gennium-Setup.exe, and Gennium-Portable.zip into dist\.  Usage: .\build.ps1 [-Test]
param([switch]$Test)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\target" }
function Invoke-Cargo { cargo @args; if ($LASTEXITCODE) { throw "cargo $args failed" } }

# Stops the build when a program would also load libraries from its own folder; see build.rs.
function Assert-SystemLibraries($file) {
    $b = [IO.File]::ReadAllBytes((Resolve-Path $file))
    $pe = [BitConverter]::ToInt32($b, 0x3c)
    $rva = [BitConverter]::ToUInt32($b, $pe + 24 + 112 + 80)
    $table = $pe + 24 + [BitConverter]::ToUInt16($b, $pe + 20)
    foreach ($i in 0..([BitConverter]::ToUInt16($b, $pe + 6) - 1)) {
        $s = $table + 40 * $i
        $from = [BitConverter]::ToUInt32($b, $s + 12)
        if ($rva -ge $from -and $rva -lt $from + [BitConverter]::ToUInt32($b, $s + 16)) {
            $at = $rva - $from + [BitConverter]::ToUInt32($b, $s + 20)
            if ([BitConverter]::ToUInt16($b, $at + 0x4e) -eq 0x800) { return }
        }
    }
    throw "$file may load libraries from its own folder"
}

# Keep local folder names out of the released programs.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
# vcruntime140.dll is linked in because a clean Windows does not have it. The rest (ucrt) comes with Windows 10.
$env:RUSTFLAGS = "-C target-feature=+crt-static -C link-arg=/NODEFAULTLIB:libucrt.lib -C link-arg=/DEFAULTLIB:ucrt.lib --remap-path-prefix=$cargoHome=cargo --remap-path-prefix=$PSScriptRoot=gennium"
New-Item -ItemType Directory -Force dist | Out-Null
if ($Test) { Invoke-Cargo test --locked -p gennium }
Invoke-Cargo build --locked --release -p gennium
Copy-Item "$target\release\gennium.exe" dist\Gennium.exe -Force
# The installer embeds dist\Gennium.exe, so it is built second.
if ($Test) { Invoke-Cargo test --locked -p gennium-setup }
Invoke-Cargo build --locked --release -p gennium-setup
Copy-Item "$target\release\gennium-setup.exe" dist\Gennium-Setup.exe -Force
foreach ($f in 'Gennium.exe', 'Gennium-Setup.exe') { Assert-SystemLibraries "dist\$f" }
# Portable: Gennium keeps everything in a "data" folder when one sits next to Gennium.exe.
$portable = "$target\portable\Gennium"
if (Test-Path "$target\portable") { Remove-Item "$target\portable" -Recurse -Force }
New-Item -ItemType Directory -Force "$portable\data" | Out-Null
Copy-Item dist\Gennium.exe $portable
Copy-Item assets\portable.txt "$portable\data\README.txt"
Copy-Item LICENSE "$portable\LICENSE.txt"
Copy-Item NOTICE "$portable\NOTICE.txt"
Copy-Item THIRD-PARTY.md "$portable\THIRD-PARTY.txt"
# The source code goes along: only files that Git tracks, so nothing private can slip in.
# In a copy without Git (an unpacked source folder) every file came from such a list, except what is built here.
if (Test-Path .git) {
    $files = git -c core.quotepath=off ls-files
    if ($LASTEXITCODE) { throw 'git ls-files failed' }
} else {
    $files = Get-ChildItem -Recurse -File -Force | ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1).Replace('\', '/') } |
        Where-Object { $_ -notmatch '^(target|dist|data)/|^(Gennium\.exe|Gennium-lama\.exe)$' }
}
foreach ($f in $files | Where-Object { $_ -notmatch '^(docs/assets|store/screenshots)/' }) {
    $to = "$portable\source\$f"
    New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null
    Copy-Item -LiteralPath $f $to
}
Compress-Archive -Path $portable -DestinationPath dist\Gennium-Portable.zip -Force
# The installer in one line, for this version.
[IO.File]::WriteAllText("$PSScriptRoot\dist\install.ps1", [IO.File]::ReadAllText("$PSScriptRoot\setup\install.ps1").Replace('@VERSION@', (Get-Content Cargo.toml | Select-String '^version = "(.*)"').Matches[0].Groups[1].Value))
Get-ChildItem dist\*.exe, dist\*.zip | ForEach-Object { '{0,-20} {1,8:N0} KB  {2}' -f $_.Name, ($_.Length / 1KB), (Get-FileHash $_ -Algorithm SHA256).Hash }
