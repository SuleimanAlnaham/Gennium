# Installs Gennium on Windows, or brings it up to date. In PowerShell:
#
#   irm https://github.com/mubaroqadb/Gennium/releases/latest/download/install.ps1 | iex
#
# It downloads the installer from the release this script belongs to, checks its signature, and runs it without a window.
# When the check fails, nothing is installed. Gennium is installed for the present user only, without administrator rights.
# Bookmarks and settings are not touched.
#
# $env:GENNIUM_FROM: another place that has the same files.

# In a block, so that nothing runs before the whole script has arrived, and nothing of it stays behind in this window.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue' # it slows down downloads in Windows PowerShell
    $version = '@VERSION@'
    # The public half of the key that signs every release, as in src/update.rs. The other half is not on GitHub.
    $key = 'MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEmwXDp/5b7aIvo+S44z5i1cm5CuPzfQvxKKbvbnzuKVjjEbB3/wo4pIUsyEmvLfBvOkQPx37gxiEHDuNcSHUOyg=='
    $from = if ($env:GENNIUM_FROM) { $env:GENNIUM_FROM } else { "https://github.com/mubaroqadb/Gennium/releases/download/v$version" }
    $file = if ([Environment]::Is64BitOperatingSystem) { 'Gennium.msi' } else { 'Gennium-32bit.msi' }

    # `text` was signed with the other half of the key. The signature holds two numbers, each with its length in front;
    # Windows wants them as 32 bytes each.
    function Test-Signature([string]$text, [byte[]]$der) {
        $raw = New-Object byte[] 64
        $at = 2
        foreach ($end in 32, 64) {
            if ($der[$at] -ne 2) { return $false }
            $n = $der[$at + 1]
            $number = $der[($at + 2)..($at + 1 + $n)]
            $at += 2 + $n
            if ($n -eq 33 -and $number[0] -eq 0) { $number = $number[1..32]; $n = 32 }
            if ($n -gt 32) { return $false }
            [Array]::Copy([byte[]]$number, 0, $raw, $end - $n, $n)
        }
        $point = [Convert]::FromBase64String($key)[-64..-1]
        $q = New-Object Security.Cryptography.ECPoint
        $q.X = [byte[]]$point[0..31]
        $q.Y = [byte[]]$point[32..63]
        $p = New-Object Security.Cryptography.ECParameters
        $p.Curve = [Security.Cryptography.ECCurve]::CreateFromFriendlyName('nistP256')
        $p.Q = $q
        $check = [Security.Cryptography.ECDsa]::Create($p)
        $check.VerifyData([Text.Encoding]::ASCII.GetBytes($text), $raw, [Security.Cryptography.HashAlgorithmName]::SHA256)
    }

    if ([Environment]::OSVersion.Version.Major -lt 10) { throw 'Gennium needs Windows 10 or 11' }
    $now = Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*, HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\* -ErrorAction SilentlyContinue | Where-Object DisplayName -eq 'Gennium' | Select-Object -First 1
    if ($now.DisplayVersion -and [version]$now.DisplayVersion -gt [version]$version) { Write-Host 'A newer Gennium is installed already.'; return }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $dir = Join-Path ([IO.Path]::GetTempPath()) "gennium-$([Guid]::NewGuid())"
    New-Item -ItemType Directory $dir | Out-Null
    try {
        Write-Host "Downloading Gennium $version"
        Invoke-WebRequest "$from/$file" -OutFile "$dir\$file" -UseBasicParsing
        Invoke-WebRequest "$from/$file.sig" -OutFile "$dir\sig" -UseBasicParsing
        $sum = (Get-FileHash "$dir\$file" -Algorithm SHA256).Hash.ToLower()
        $der = [Convert]::FromBase64String([IO.File]::ReadAllText("$dir\sig").Trim())
        if (-not (Test-Signature "Gennium $version $file $sum" $der)) { throw "Gennium was not installed: the signature of $file is not genuine" }
        Write-Host 'The signature is genuine'
        # Without a window Windows would close an open Gennium by itself.
        $open = Get-Process Gennium -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Path -eq "$env:LOCALAPPDATA\Programs\Gennium\Gennium.exe" }
        if ($open) { throw 'Gennium was not installed: it is open. Close Gennium, then run this again' }
        $run = Start-Process msiexec.exe -ArgumentList "/i `"$dir\$file`" /qn /norestart" -PassThru -Wait
        if ($run.ExitCode -notin 0, 3010) { throw "Gennium was not installed: Windows ended the installation with $($run.ExitCode)" }
        Write-Host "Gennium $version is installed. It is in the Start menu."
        # Web pages are shown by a part of Windows that only an old Windows 10 does not have.
        $id = '{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}'
        $there = 'HKLM:\SOFTWARE\WOW6432Node', 'HKLM:\SOFTWARE', 'HKCU:\Software' | Where-Object { (Get-ItemProperty "$_\Microsoft\EdgeUpdate\Clients\$id" -ErrorAction SilentlyContinue).pv }
        if (-not $there) { Write-Host 'To open websites it also needs the free WebView2 Runtime from Microsoft: https://developer.microsoft.com/microsoft-edge/webview2/' }
    } finally {
        Remove-Item $dir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
