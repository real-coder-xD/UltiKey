# PowerShell | scripts/sign-local.ps1 | Authenticode signer for UltiKey binaries (PFX or Local Self-Signed)
[Diagnostics.CodeAnalysis.SuppressMessageAttribute('PSAvoidUsingPlainTextForPassword', 'PfxPassword', Justification = 'Passed directly to signtool.exe /p from CI secret env')]
param(
    [string]$PfxPath = "",
    [string]$PfxPassword = "",
    [switch]$CreateSelfSigned,
    [switch]$PayloadsOnly,
    [string]$TimestampUrl = "http://timestamp.digicert.com"
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot

function Find-SignTool {
    $cmd = Get-Command signtool.exe -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $kits = "C:\Program Files (x86)\Windows Kits\10\bin"
    if (Test-Path $kits) {
        $found = Get-ChildItem -Path $kits -Recurse -Filter "signtool.exe" -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match "\\x64\\" } |
            Sort-Object FullName | Select-Object -Last 1
        if ($found) { return $found.FullName }
    }
    throw "signtool.exe not found (install Windows 10/11 SDK)."
}

$SignTool = Find-SignTool
$PayloadTargets = @(
    (Join-Path $Root "crates\ultikey-setup\payload\ultikey_tsf.dll"),
    (Join-Path $Root "crates\ultikey-setup\payload\ultikey_tsf_x86.dll"),
    (Join-Path $Root "crates\ultikey-setup\payload\UltiKey.exe"),
    (Join-Path $Root "crates\ultikey-setup\payload\ultikey-ctl.exe"),
    (Join-Path $Root "target\aarch64-pc-windows-msvc\release\ultikey_tsf.dll")
)
$SetupTargets = @(
    (Join-Path $Root "UltiKeySetup.exe"),
    (Join-Path $Root "UltiKey.exe"),
    (Join-Path $Root "ultikey-ctl.exe")
)
$Candidates = if ($PayloadsOnly) { $PayloadTargets } else { $PayloadTargets + $SetupTargets }
$Targets = $Candidates | Where-Object { Test-Path $_ } | Select-Object -Unique

if ($Targets.Count -eq 0) {
    throw "No built UltiKey binaries found. Run scripts\build-setup.ps1 first."
}

if ($PfxPath) {
    foreach ($file in $Targets) {
        $signArgs = @("sign", "/fd", "SHA256", "/f", $PfxPath, "/tr", $TimestampUrl, "/td", "SHA256")
        if ($PfxPassword) { $signArgs += @("/p", $PfxPassword) }
        $signArgs += $file
        & $SignTool @signArgs
        if ($LASTEXITCODE -ne 0) { throw "signtool failed on $file" }
    }
    Write-Host "Signed $($Targets.Count) binaries using $PfxPath." -ForegroundColor Green
    exit 0
}

if ($CreateSelfSigned) {
    $Subject = "CN=UltiKey Local Code Signing"
    $Cert = Get-ChildItem Cert:\CurrentUser\My | Where-Object { $_.Subject -eq $Subject } | Select-Object -First 1
    if (-not $Cert) {
        $Cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject $Subject `
            -CertStoreLocation Cert:\CurrentUser\My -NotAfter (Get-Date).AddYears(5)
        Write-Host "Created self-signed cert thumbprint: $($Cert.Thumbprint)" -ForegroundColor Cyan
    }
    foreach ($file in $Targets) {
        & $SignTool sign /fd SHA256 /sha1 $Cert.Thumbprint $file
        if ($LASTEXITCODE -ne 0) { throw "signtool failed on $file" }
    }
    Write-Host "Signed $($Targets.Count) binaries with local cert $($Cert.Thumbprint)." -ForegroundColor Green
    Write-Host "Tip: Export cert and import into LocalMachine\Root & TrustedPublisher to trust locally." -ForegroundColor Yellow
    exit 0
}

Write-Host "Usage:"
Write-Host "  .\scripts\sign-local.ps1 -CreateSelfSigned"
Write-Host "  .\scripts\sign-local.ps1 -PfxPath C:\path\cert.pfx -PfxPassword secret"
