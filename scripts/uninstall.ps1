# PowerShell | scripts/uninstall.ps1 | Unregister UltiKey TSF IME & close Control Panel (Run as Administrator)
$ErrorActionPreference = "Stop"

$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Error "Can chay PowerShell bang quyen Administrator de go dang ky TSF COM DLL."
    exit 1
}

$Root = Split-Path -Parent $PSScriptRoot

Get-Process -Name "UltiKey", "ultikey-daemon", "ultikey-gui" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

$X64Candidates = @(
    "C:\Program Files\UltiKey\ultikey_tsf.dll",
    (Join-Path $Root "target-release\release\ultikey_tsf.dll"),
    (Join-Path $Root "target\release\ultikey_tsf.dll")
) | Where-Object { Test-Path $_ } | Select-Object -Unique

$X86Candidates = @(
    "C:\Program Files\UltiKey\ultikey_tsf_x86.dll",
    (Join-Path $Root "target-release\i686-pc-windows-msvc\release\ultikey_tsf.dll"),
    (Join-Path $Root "target\i686-pc-windows-msvc\release\ultikey_tsf.dll")
) | Where-Object { Test-Path $_ } | Select-Object -Unique

$Unregistered = $false
foreach ($dll in $X64Candidates) {
    $p = Start-Process -FilePath "regsvr32.exe" -ArgumentList "/u /s `"$dll`"" -Wait -NoNewWindow -PassThru
    if ($p.ExitCode -eq 0) {
        Write-Host "Da go dang ky x64 TSF DLL: $dll" -ForegroundColor Green
        $Unregistered = $true
    } else {
        Write-Warning "regsvr32 /u tra ve ma $($p.ExitCode) cho $dll"
    }
}

$SysWow64Regsvr = Join-Path $env:WINDIR "SysWOW64\regsvr32.exe"
if (Test-Path $SysWow64Regsvr) {
    foreach ($dll in $X86Candidates) {
        $p = Start-Process -FilePath $SysWow64Regsvr -ArgumentList "/u /s `"$dll`"" -Wait -NoNewWindow -PassThru
        if ($p.ExitCode -eq 0) {
            Write-Host "Da go dang ky x86 WoW64 TSF DLL: $dll" -ForegroundColor Green
            $Unregistered = $true
        } else {
            Write-Warning "SysWOW64 regsvr32 /u tra ve ma $($p.ExitCode) cho $dll"
        }
    }
}

if (-not $Unregistered) {
    Write-Warning "Khong tim thay ultikey_tsf.dll o C:\Program Files\UltiKey hoac target*\release."
}
