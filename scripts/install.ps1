# PowerShell | scripts/install.ps1 | Build & register standalone UltiKey TSF IME + Control Panel GUI (Run as Administrator)
$ErrorActionPreference = "Stop"

$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $isAdmin) {
    Write-Error "Can chay PowerShell bang quyen Administrator de dang ky TSF COM DLL (regsvr32)."
    exit 1
}

$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    # Stop running GUI / legacy daemon before rebuild so binaries are never locked
    Get-Process -Name "UltiKey", "ultikey-daemon", "ultikey-gui" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

    # Hot-swap support: sweep unlocked old backups, and if current DLL is loaded, rename to a unique timestamped backup
    $DllPath = Join-Path $Root "target\release\ultikey_tsf.dll"
    $ReleaseDir = Join-Path $Root "target\release"
    Get-ChildItem -Path $ReleaseDir -Filter "ultikey_tsf.old*.dll" -ErrorAction SilentlyContinue | ForEach-Object {
        Remove-Item $_.FullName -Force -ErrorAction SilentlyContinue
    }
    if (Test-Path $DllPath) {
        try {
            $fs = [System.IO.File]::Open($DllPath, 'Open', 'ReadWrite', 'None')
            $fs.Close()
        } catch {
            $Stamp = Get-Date -Format "yyyyMMdd_HHmmss"
            $BackupPath = Join-Path $ReleaseDir "ultikey_tsf.old.$Stamp.dll"
            Write-Host "[Hot-Swap] ultikey_tsf.dll dang duoc nap -> doi ten tam sang ultikey_tsf.old.$Stamp.dll..." -ForegroundColor Yellow
            Move-Item -Path $DllPath -Destination $BackupPath -Force
        }
    }

    Write-Host "[1/4] Building UltiKey (TSF DLL + Control Panel GUI + CLI)..." -ForegroundColor Cyan
    cargo build --release --workspace

    if (-not (Test-Path $DllPath)) {
        Write-Error "Khong tim thay $DllPath"
        exit 1
    }

    Write-Host "[2/4] Preparing C:\ProgramData\UltiKey (AppContainer-readable config & writable logs)..." -ForegroundColor Cyan
    $CfgDir = "C:\ProgramData\UltiKey"
    $LogDir = Join-Path $CfgDir "logs"
    if (-not (Test-Path $CfgDir)) {
        New-Item -ItemType Directory -Path $CfgDir -Force | Out-Null
    }
    if (-not (Test-Path $LogDir)) {
        New-Item -ItemType Directory -Path $LogDir -Force | Out-Null
    }
    # Grant ALL APPLICATION PACKAGES (Edge/UWP/Notepad) read access to config, and write access ONLY to logs subfolder
    & icacls.exe $CfgDir /grant "*S-1-15-2-1:(OI)(CI)(RX)" /grant "*S-1-5-32-545:(OI)(CI)(M)" /Q | Out-Null
    & icacls.exe $LogDir /grant "*S-1-15-2-1:(OI)(CI)(M)" /grant "*S-1-5-32-545:(OI)(CI)(M)" /Q | Out-Null

    $CtlPath = Join-Path $Root "target\release\ultikey-ctl.exe"
    if ((Test-Path $CtlPath) -and (-not (Test-Path (Join-Path $CfgDir "config.json")))) {
        & $CtlPath method telex | Out-Null
    }

    Write-Host "[3/4] Registering TSF COM DLL: $DllPath" -ForegroundColor Cyan
    $regProc = Start-Process -FilePath "regsvr32.exe" -ArgumentList "/s `"$DllPath`"" -Wait -NoNewWindow -PassThru
    if ($regProc.ExitCode -ne 0) {
        Write-Error "regsvr32.exe that bai voi ma $($regProc.ExitCode) cho $DllPath"
        exit $regProc.ExitCode
    }

    Write-Host "[4/4] Copying executables to $Root and launching UltiKey.exe..." -ForegroundColor Cyan
    $GuiBuild = Join-Path $Root "target\release\ultikey-gui.exe"
    $CtlBuild = Join-Path $Root "target\release\ultikey-ctl.exe"
    $RootGui = Join-Path $Root "UltiKey.exe"
    $RootCtl = Join-Path $Root "ultikey-ctl.exe"

    Get-Process -Name "UltiKey", "ultikey-gui" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    if (Test-Path $GuiBuild) {
        Copy-Item -Path $GuiBuild -Destination $RootGui -Force
    }
    if (Test-Path $CtlBuild) {
        Copy-Item -Path $CtlBuild -Destination $RootCtl -Force
    }
    if (Test-Path $RootGui) {
        Start-Process -FilePath $RootGui
    }

    Write-Host "Hoan tat! Da xuat $RootGui, $RootCtl va bat icon V/E duoi khay he thong." -ForegroundColor Green
} finally {
    Pop-Location
}
