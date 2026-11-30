# PowerShell | scripts/build-setup.ps1 | Build all release artifacts & package standalone UltiKeySetup.exe
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    # Prefer rustup toolchain ahead of MSI Rust so both x86_64 and i686-pc-windows-msvc targets resolve cleanly
    $RustupBin = Join-Path $env:USERPROFILE ".cargo\bin"
    if (Test-Path $RustupBin) {
        $env:PATH = "$RustupBin;$env:PATH"
        $env:RUSTC = Join-Path $RustupBin "rustc.exe"
    }
    $CargoExe = if (Test-Path (Join-Path $RustupBin "cargo.exe")) { Join-Path $RustupBin "cargo.exe" } else { "cargo" }

    # Dedicated target dir for rustup dual-arch release builds (isolated from any MSI rustc cache in target/)
    $BuildTargetDir = Join-Path $Root "target-release"
    $ReleaseDir = Join-Path $BuildTargetDir "release"
    $DllPath = Join-Path $ReleaseDir "ultikey_tsf.dll"
    if (Test-Path $ReleaseDir) {
        Get-ChildItem -Path $ReleaseDir -Filter "ultikey_tsf.old*.dll" -ErrorAction SilentlyContinue | ForEach-Object {
            Remove-Item $_.FullName -Force -ErrorAction SilentlyContinue
        }
    }
    if (Test-Path $DllPath) {
        try {
            $fs = [System.IO.File]::Open($DllPath, 'Open', 'ReadWrite', 'None')
            $fs.Close()
        } catch {
            $Stamp = Get-Date -Format "yyyyMMdd_HHmmss"
            Move-Item -Path $DllPath -Destination (Join-Path $ReleaseDir "ultikey_tsf.old.$Stamp.dll") -Force
        }
    }

    Write-Host "[1/4] Building UltiKey x64 release binaries (TSF DLL + GUI + CLI)..." -ForegroundColor Cyan
    & $CargoExe build --release --workspace --target-dir $BuildTargetDir
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[2/4] Building UltiKey x86 (32-bit WoW64) TSF DLL..." -ForegroundColor Cyan
    & $CargoExe build --release -p ultikey-tsf --target i686-pc-windows-msvc --target-dir $BuildTargetDir
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Write-Host "[3/4] Staging embedded payloads for UltiKeySetup.exe..." -ForegroundColor Cyan
    $PayloadDir = Join-Path $Root "crates\ultikey-setup\payload"
    New-Item -ItemType Directory -Path $PayloadDir -Force | Out-Null
    Copy-Item (Join-Path $ReleaseDir "ultikey_tsf.dll") (Join-Path $PayloadDir "ultikey_tsf.dll") -Force
    Copy-Item (Join-Path $BuildTargetDir "i686-pc-windows-msvc\release\ultikey_tsf.dll") (Join-Path $PayloadDir "ultikey_tsf_x86.dll") -Force
    Copy-Item (Join-Path $ReleaseDir "ultikey-gui.exe") (Join-Path $PayloadDir "UltiKey.exe") -Force
    Copy-Item (Join-Path $ReleaseDir "ultikey-ctl.exe") (Join-Path $PayloadDir "ultikey-ctl.exe") -Force

    Write-Host "[4/4] Compiling standalone UltiKeySetup.exe..." -ForegroundColor Cyan
    & $CargoExe build --release --manifest-path (Join-Path $Root "crates\ultikey-setup\Cargo.toml")
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $SetupBuilt = Join-Path $Root "crates\ultikey-setup\target\release\ultikey-setup.exe"
    $OutSetup = Join-Path $Root "UltiKeySetup.exe"
    Copy-Item $SetupBuilt $OutSetup -Force

    # Also refresh root UltiKey.exe and ultikey-ctl.exe (only stop workspace copies, never C:\Program Files\UltiKey\UltiKey.exe)
    Get-Process -Name "UltiKey", "ultikey-gui" -ErrorAction SilentlyContinue | Where-Object {
        try { $_.Path -and $_.Path.StartsWith($Root, [System.StringComparison]::OrdinalIgnoreCase) } catch { $false }
    } | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 250
    try { Copy-Item (Join-Path $ReleaseDir "ultikey-gui.exe") (Join-Path $Root "UltiKey.exe") -Force -ErrorAction Stop } catch {}
    try { Copy-Item (Join-Path $ReleaseDir "ultikey-ctl.exe") (Join-Path $Root "ultikey-ctl.exe") -Force -ErrorAction Stop } catch {}

    $Hash = (Get-FileHash -Algorithm SHA256 $OutSetup).Hash.ToLowerInvariant()
    "$Hash  UltiKeySetup.exe" | Set-Content -Encoding UTF8 "$OutSetup.sha256"

    Get-Item $OutSetup | Select-Object FullName, Length, LastWriteTime
    Write-Host "SHA-256: $Hash" -ForegroundColor DarkGray
    Write-Host "Hoan tat! Double-click $OutSetup de cai dat hoac cap nhat UltiKey." -ForegroundColor Green
} finally {
    Pop-Location
}
