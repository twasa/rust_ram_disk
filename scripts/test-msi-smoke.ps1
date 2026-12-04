<#
.SYNOPSIS
    Verify Windows MSI installer metadata, checksums, and silent install/uninstall lifecycle.

.DESCRIPTION
    Platform-Specific Utility (Windows x64 only; requires msiexec.exe and WindowsInstaller COM).
    Validates the built Rust RAM Disk MSI installer before publishing:
      1. Confirms the MSI artifact exists and meets minimum expected size.
      2. Optionally verifies SHA256SUMS.txt matches the MSI hash.
      3. Inspects the MSI database via WindowsInstaller.Installer COM to validate ProductCode & ProductVersion.
      4. Runs silent per-machine install (msiexec /i ... /qn /norestart), verifies installed binaries & PE MZ header,
         then runs silent uninstall (msiexec /x ... /qn /norestart) and verifies clean removal.

.PARAMETER ArtifactsDir
    Directory containing the built MSI and SHA256SUMS.txt. Defaults to "release-artifacts".

.PARAMETER MsiPath
    Explicit path to the MSI file. When omitted, locates RustRAMDisk-v*-x64.msi inside ArtifactsDir.

.PARAMETER ExpectedVersion
    Optional semantic version (e.g. "0.4.0") to verify against the MSI filename and ProductVersion property.

.PARAMETER VerifyChecksums
    Verify that SHA256SUMS.txt exists in ArtifactsDir and matches the MSI's SHA-256 hash.

.PARAMETER SkipInstallTest
    Skip msiexec silent install/uninstall verification (useful for non-elevated local metadata checks).
#>

[CmdletBinding()]
param(
    [string]$ArtifactsDir = "release-artifacts",
    [string]$MsiPath = "",
    [string]$ExpectedVersion = "",
    [switch]$VerifyChecksums,
    [switch]$SkipInstallTest
)

$ErrorActionPreference = "Stop"

if (-not $IsWindows -and $env:OS -ne "Windows_NT") {
    throw "test-msi-smoke.ps1 requires Windows (msiexec.exe and WindowsInstaller COM)."
}

# 1. Locate MSI artifact
if ([string]::IsNullOrWhiteSpace($MsiPath)) {
    if (-not (Test-Path -LiteralPath $ArtifactsDir)) {
        throw "Artifacts directory not found: $ArtifactsDir"
    }
    $pattern = if ([string]::IsNullOrWhiteSpace($ExpectedVersion)) {
        "RustRAMDisk-v*-x64.msi"
    } else {
        "RustRAMDisk-v${ExpectedVersion}-x64.msi"
    }
    $msiFile = Get-ChildItem -LiteralPath $ArtifactsDir -Filter $pattern -File | Select-Object -First 1
    if (-not $msiFile) {
        throw "Expected MSI installer matching '$pattern' not found under $ArtifactsDir"
    }
    $MsiPath = $msiFile.FullName
} else {
    $MsiPath = (Resolve-Path -LiteralPath $MsiPath).Path
}

$msiInfo = Get-Item -LiteralPath $MsiPath
if ($msiInfo.Length -lt 1MB) {
    throw "MSI installer unexpectedly small: $($msiInfo.Length) bytes ($MsiPath)"
}
Write-Host "[OK] Found MSI installer: $($msiInfo.Name) ($([Math]::Round($msiInfo.Length / 1MB, 2)) MB)" -ForegroundColor Green

# 2. Verify SHA256SUMS.txt if requested
if ($VerifyChecksums) {
    $checksumFile = Join-Path (Split-Path -Parent $MsiPath) "SHA256SUMS.txt"
    if (-not (Test-Path -LiteralPath $checksumFile)) {
        throw "SHA256SUMS.txt not found at $checksumFile"
    }
    $actualHash = (Get-FileHash -LiteralPath $MsiPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $matchingLine = Get-Content -LiteralPath $checksumFile | Where-Object { $_ -match ([regex]::Escape($msiInfo.Name) + '$') } | Select-Object -First 1
    if (-not $matchingLine) {
        throw "SHA256SUMS.txt does not contain an entry for $($msiInfo.Name)"
    }
    $recordedHash = ($matchingLine.Trim() -split '\s+')[0].ToLowerInvariant()
    if ($recordedHash -ne $actualHash) {
        throw "SHA-256 mismatch for $($msiInfo.Name): expected $recordedHash, got $actualHash"
    }
    Write-Host "[OK] SHA256SUMS.txt verified: $actualHash  $($msiInfo.Name)" -ForegroundColor Green
}

# 3. Inspect MSI ProductCode & ProductVersion via WindowsInstaller COM
$installer = New-Object -ComObject WindowsInstaller.Installer
$db = $null
try {
    $db = $installer.OpenDatabase($MsiPath, 0)

    $getMsiProp = {
        param([string]$PropName)
        $view = $db.OpenView("SELECT Value FROM Property WHERE Property = '$PropName'")
        [void]$view.Execute()
        $record = $view.Fetch()
        $val = if ($record) { [string]$record.StringData(1) } else { "" }
        [void]$view.Close()
        return $val.Trim()
    }

    $productCode = [string](& $getMsiProp "ProductCode")
    $productVersion = [string](& $getMsiProp "ProductVersion")
} finally {
    if ($null -ne $db) {
        [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($db)
    }
    [void][System.Runtime.InteropServices.Marshal]::ReleaseComObject($installer)
}

if ($productCode -notmatch '^\{[0-9A-Fa-f-]{36}\}$') {
    throw "Invalid MSI ProductCode: $productCode"
}
if (-not [string]::IsNullOrWhiteSpace($ExpectedVersion) -and $productVersion -ne "${ExpectedVersion}.0") {
    throw "MSI ProductVersion mismatch: expected '${ExpectedVersion}.0', got '$productVersion'"
}
Write-Host "[OK] MSI metadata valid (ProductCode=$productCode, ProductVersion=$productVersion)" -ForegroundColor Green

if ($SkipInstallTest) {
    Write-Host "[INFO] Skipping silent install/uninstall verification (-SkipInstallTest)." -ForegroundColor Yellow
    exit 0
}

# 4. Run silent install & uninstall smoke test (mirrors WinGet / unattended deployment)
$logDir = if (-not [string]::IsNullOrWhiteSpace($env:RUNNER_TEMP)) { $env:RUNNER_TEMP } else { [System.IO.Path]::GetTempPath() }
$installLog = Join-Path $logDir "rrd-msi-install.log"
$uninstallLog = Join-Path $logDir "rrd-msi-uninstall.log"

$installDir = Join-Path $env:ProgramFiles "RustRAMDisk"
$expectedFiles = @(
    "rust_ram_disk.exe",
    "memfs-x64.exe",
    "winfsp-x64.dll",
    "winfsp-installer.msi"
)

$instProc = Start-Process -FilePath "msiexec.exe" -ArgumentList @("/i", "`"$MsiPath`"", "/qn", "/norestart", "/l*v", "`"$installLog`"") -Wait -PassThru
if ($instProc.ExitCode -ne 0 -and $instProc.ExitCode -ne 3010) {
    if (Test-Path -LiteralPath $installLog) { Get-Content -LiteralPath $installLog -Tail 40 }
    throw "MSI silent install failed with exit code $($instProc.ExitCode)"
}

foreach ($rel in $expectedFiles) {
    $full = Join-Path $installDir $rel
    if (-not (Test-Path -LiteralPath $full)) {
        throw "MSI install succeeded, but expected file was not found at $full"
    }
}

$installedExe = Join-Path $installDir "rust_ram_disk.exe"
$exeInfo = Get-Item -LiteralPath $installedExe
if ($exeInfo.Length -lt 512KB) {
    throw "Installed rust_ram_disk.exe unexpectedly small: $($exeInfo.Length) bytes"
}
$peHeader = [System.IO.File]::ReadAllBytes($installedExe)[0..1]
if ($peHeader[0] -ne 0x4D -or $peHeader[1] -ne 0x5A) {
    throw "Invalid PE MZ header in installed rust_ram_disk.exe"
}
Write-Host "[OK] MSI silent install verified at $installDir ($($exeInfo.Length) bytes)" -ForegroundColor Green

$uninstProc = Start-Process -FilePath "msiexec.exe" -ArgumentList @("/x", "`"$MsiPath`"", "/qn", "/norestart", "/l*v", "`"$uninstallLog`"") -Wait -PassThru
if ($uninstProc.ExitCode -ne 0 -and $uninstProc.ExitCode -ne 3010) {
    if (Test-Path -LiteralPath $uninstallLog) { Get-Content -LiteralPath $uninstallLog -Tail 40 }
    throw "MSI silent uninstall failed with exit code $($uninstProc.ExitCode)"
}

if (Test-Path -LiteralPath $installedExe) {
    throw "MSI uninstall left executable behind at $installedExe"
}
Write-Host "[OK] MSI silent uninstall verified cleanly." -ForegroundColor Green
