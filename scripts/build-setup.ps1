# PowerShell | scripts/build-setup.ps1 | Build all release artifacts & package standalone UltiKeySetup.exe
$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
$RootPrefix = if ($Root.EndsWith("\")) { $Root } else { "$Root\" }
$OrigPath = $env:PATH
$OrigRustc = $env:RUSTC
Push-Location $Root
try {
    # Prefer rustup toolchain ahead of MSI Rust so both x86_64 and i686-pc-windows-msvc targets resolve cleanly
    $RustupBin = Join-Path $env:USERPROFILE ".cargo\bin"
    $RustcExe = Join-Path $RustupBin "rustc.exe"
    if (Test-Path $RustcExe) {
        $env:PATH = "$RustupBin;$env:PATH"
        $env:RUSTC = $RustcExe
    }
    $CargoExe = if (Test-Path (Join-Path $RustupBin "cargo.exe")) { Join-Path $RustupBin "cargo.exe" } else { "cargo" }

    # Dedicated target dir for rustup dual-arch release builds (isolated from any MSI rustc cache in target/)
    $BuildTargetDir = Join-Path $Root "target-release"
    $ReleaseDir = Join-Path $BuildTargetDir "release"
    $ReleaseDirX86 = Join-Path $BuildTargetDir "i686-pc-windows-msvc\release"

    foreach ($Dir in @($ReleaseDir, $ReleaseDirX86)) {
        if (Test-Path $Dir) {
            Get-ChildItem -Path $Dir -Filter "ultikey_tsf.old*.dll" -ErrorAction SilentlyContinue | ForEach-Object {
                Remove-Item $_.FullName -Force -ErrorAction SilentlyContinue
            }
        }
        $DllPath = Join-Path $Dir "ultikey_tsf.dll"
        if (Test-Path $DllPath) {
            try {
                $fs = [System.IO.File]::Open($DllPath, 'Open', 'ReadWrite', 'None')
                $fs.Close()
            } catch {
                $Stamp = Get-Date -Format "yyyyMMdd_HHmmss"
                Move-Item -Path $DllPath -Destination (Join-Path $Dir "ultikey_tsf.old.$Stamp.dll") -Force
            }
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
    $StagedFiles = @(
        @{ Src = (Join-Path $ReleaseDir "ultikey_tsf.dll"); Dst = (Join-Path $PayloadDir "ultikey_tsf.dll") },
        @{ Src = (Join-Path $ReleaseDirX86 "ultikey_tsf.dll"); Dst = (Join-Path $PayloadDir "ultikey_tsf_x86.dll") },
        @{ Src = (Join-Path $ReleaseDir "ultikey-gui.exe"); Dst = (Join-Path $PayloadDir "UltiKey.exe") },
        @{ Src = (Join-Path $ReleaseDir "ultikey-ctl.exe"); Dst = (Join-Path $PayloadDir "ultikey-ctl.exe") }
    )
    $NowUtc = [DateTime]::UtcNow
    foreach ($Pair in $StagedFiles) {
        Copy-Item $Pair.Src $Pair.Dst -Force
        # Refresh mtime so Cargo's include_bytes! / rerun-if-changed never misses a rebuilt payload
        (Get-Item $Pair.Dst).LastWriteTimeUtc = $NowUtc
    }

    Write-Host "[4/4] Compiling standalone UltiKeySetup.exe..." -ForegroundColor Cyan
    & $CargoExe build --release --manifest-path (Join-Path $Root "crates\ultikey-setup\Cargo.toml") --target-dir $BuildTargetDir
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $SetupBuilt = Join-Path $ReleaseDir "ultikey-setup.exe"
    $OutSetup = Join-Path $Root "UltiKeySetup.exe"
    Copy-Item $SetupBuilt $OutSetup -Force

    # Also refresh root UltiKey.exe and ultikey-ctl.exe (only stop workspace copies, never C:\Program Files\UltiKey\UltiKey.exe)
    Get-Process -Name "UltiKey", "ultikey-gui" -ErrorAction SilentlyContinue | Where-Object {
        try { $_.Path -and $_.Path.StartsWith($RootPrefix, [System.StringComparison]::OrdinalIgnoreCase) } catch { $false }
    } | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 250
    Copy-Item (Join-Path $ReleaseDir "ultikey-gui.exe") (Join-Path $Root "UltiKey.exe") -Force -ErrorAction Stop
    Copy-Item (Join-Path $ReleaseDir "ultikey-ctl.exe") (Join-Path $Root "ultikey-ctl.exe") -Force -ErrorAction Stop

    $Hash = (Get-FileHash -Algorithm SHA256 $OutSetup).Hash.ToLowerInvariant()
    # Write UTF-8 without BOM + LF so standard `sha256sum -c` / CI verifiers parse it cleanly
    [System.IO.File]::WriteAllText("$OutSetup.sha256", "$Hash  UltiKeySetup.exe`n", [System.Text.UTF8Encoding]::new($false))

    Get-Item $OutSetup | Select-Object FullName, Length, LastWriteTime
    Write-Host "SHA-256: $Hash" -ForegroundColor DarkGray
    Write-Host "Hoan tat! Double-click $OutSetup de cai dat hoac cap nhat UltiKey." -ForegroundColor Green
} finally {
    $env:PATH = $OrigPath
    $env:RUSTC = $OrigRustc
    Pop-Location
}
