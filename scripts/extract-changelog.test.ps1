<#
.SYNOPSIS
    Unit tests for scripts/extract-changelog.ps1 (cross-platform PowerShell 7).
#>

[CmdletBinding()]
param()

$ErrorActionPreference = "Stop"

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$extractorPath = Join-Path $scriptDir "extract-changelog.ps1"
. $extractorPath

$script:passed = 0

function Assert-True {
    param([bool]$Condition, [string]$Message)
    if (-not $Condition) {
        throw "Assertion failed: $Message"
    }
    $script:passed++
}

$sampleChangelog = @"
# Changelog

## [Unreleased]

- Pending work

## [0.4.0] - 2026-12-01

### Added
- Auto directory creation on mount

## [0.3.1] - 2026-11-30

### Fixed
- Custom icon loading
"@

# 1. Extract with leading 'v' prefix
$secV = Get-ChangelogSection -ChangelogText $sampleChangelog -RawVersion "v0.4.0"
Assert-True ($null -ne $secV) "Expected section for v0.4.0"
Assert-True ($secV -match "Auto directory creation on mount") "Expected v0.4.0 body text"
Assert-True ($secV -notmatch "Custom icon loading") "Expected v0.4.0 section to stop before 0.3.1"
Assert-True ($secV -notmatch "Pending work") "Expected v0.4.0 section to exclude Unreleased"

# 2. Extract without leading 'v' prefix and with CRLF line endings
$crlfChangelog = ($sampleChangelog -replace "`r`n", "`n") -replace "`n", "`r`n"
$secCrlf = Get-ChangelogSection -ChangelogText $crlfChangelog -RawVersion "0.3.1"
Assert-True ($null -ne $secCrlf) "Expected section for 0.3.1 under CRLF"
Assert-True ($secCrlf -match "Custom icon loading") "Expected 0.3.1 body text"

# 3. Missing version returns null and Build-ReleaseBody falls back cleanly
$missing = Get-ChangelogSection -ChangelogText $sampleChangelog -RawVersion "v9.9.9"
Assert-True ($null -eq $missing) "Expected null for missing version"

$fallbackBody = Build-ReleaseBody -ChangelogText $sampleChangelog -RawVersion "v9.9.9"
Assert-True ($fallbackBody -match "RustRAMDisk-v9\.9\.9-x64\.msi") "Expected fallback summary with version"
Assert-True ($fallbackBody -match "SHA256SUMS\.txt") "Expected fallback summary with checksums reference"

# 4. Full release body appends horizontal rule and summary
$fullBody = Build-ReleaseBody -ChangelogText $sampleChangelog -RawVersion "v0.4.0"
Assert-True ($fullBody -match "Auto directory creation on mount") "Expected changelog content in full body"
Assert-True ($fullBody -match "---") "Expected separator in full body"
Assert-True ($fullBody -match "RustRAMDisk-v0\.4\.0-x64\.msi") "Expected installer reference in full body"

# 5. CLI mode writes expected file output against repository CHANGELOG.md
$repoRoot = Split-Path -Parent $scriptDir
$repoChangelog = Join-Path $repoRoot "CHANGELOG.md"
$tempOut = Join-Path ([System.IO.Path]::GetTempPath()) ("rrd-changelog-test-" + [guid]::NewGuid().ToString("N") + ".md")
try {
    & $extractorPath -Version "v0.4.0" -ChangelogPath $repoChangelog -OutputPath $tempOut
    Assert-True (Test-Path -LiteralPath $tempOut) "Expected CLI output file to be created"
    $written = Get-Content -LiteralPath $tempOut -Raw -Encoding utf8
    Assert-True ($written -match "RustRAMDisk-v0\.4\.0-x64\.msi") "Expected versioned summary in written release notes"
    Assert-True ($written -match "Auto Directory Initialization") "Expected 0.4.0 entry from repository CHANGELOG.md"
} finally {
    if (Test-Path -LiteralPath $tempOut) {
        Remove-Item -LiteralPath $tempOut -Force -ErrorAction SilentlyContinue
    }
}

Write-Host "[OK] extract-changelog.test.ps1: all $($script:passed) assertions passed." -ForegroundColor Green
