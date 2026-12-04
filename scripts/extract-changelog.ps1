<#
.SYNOPSIS
    Extract a version's release notes from a Keep-a-Changelog Markdown file.

.DESCRIPTION
    Cross-platform PowerShell 7 script used by GitHub Actions release workflows
    to extract release notes from CHANGELOG.md with a clean fallback when a
    matching version heading is absent.

.PARAMETER Version
    Semantic version or Git tag (e.g. "v0.4.0" or "0.4.0").

.PARAMETER ChangelogPath
    Path to the CHANGELOG.md file. Defaults to "./CHANGELOG.md".

.PARAMETER OutputPath
    Optional file path to write the rendered release notes (UTF-8 without BOM).
    When omitted, writes to stdout.
#>

[CmdletBinding()]
param(
    [string]$Version = "",
    [string]$ChangelogPath = "CHANGELOG.md",
    [string]$OutputPath = ""
)

$ErrorActionPreference = "Stop"

function Get-DefaultReleaseSummary {
    param([string]$RawVersion = "")

    $cleanVersion = if ([string]::IsNullOrWhiteSpace($RawVersion)) { "" } else { $RawVersion.Trim() -replace '^[vV]', '' }
    if ([string]::IsNullOrWhiteSpace($cleanVersion)) {
        return "Official Windows x64 MSI installer and SHA-256 checksum manifest (`SHA256SUMS.txt`)."
    }
    return "Official Windows x64 MSI installer (``RustRAMDisk-v${cleanVersion}-x64.msi``) and SHA-256 checksum manifest (``SHA256SUMS.txt``)."
}

function Get-ChangelogSection {
    [CmdletBinding()]
    param(
        [AllowEmptyString()]
        [string]$ChangelogText,
        [AllowEmptyString()]
        [string]$RawVersion
    )

    if ([string]::IsNullOrWhiteSpace($ChangelogText) -or [string]::IsNullOrWhiteSpace($RawVersion)) {
        return $null
    }

    $cleanVersion = $RawVersion.Trim() -replace '^[vV]', ''
    if ([string]::IsNullOrWhiteSpace($cleanVersion)) {
        return $null
    }

    $escaped = [regex]::Escape($cleanVersion)
    $headerPattern = "^##\s+\[$escaped\](?:\s+-\s+.*)?\s*$"
    $lines = ($ChangelogText -replace "`r`n", "`n") -split "`n"

    $startIndex = -1
    for ($i = 0; $i -lt $lines.Length; $i++) {
        if ($lines[$i] -imatch $headerPattern) {
            $startIndex = $i
            break
        }
    }

    if ($startIndex -lt 0) {
        return $null
    }

    $sectionLines = [System.Collections.Generic.List[string]]::new()
    for ($i = $startIndex + 1; $i -lt $lines.Length; $i++) {
        if ($lines[$i] -match '^##\s+\[') {
            break
        }
        $sectionLines.Add($lines[$i])
    }

    $body = ($sectionLines -join "`n").Trim()
    if ([string]::IsNullOrWhiteSpace($body)) {
        return $null
    }
    return $body
}

function Build-ReleaseBody {
    [CmdletBinding()]
    param(
        [AllowEmptyString()]
        [string]$ChangelogText,
        [AllowEmptyString()]
        [string]$RawVersion
    )

    $summary = Get-DefaultReleaseSummary -RawVersion $RawVersion
    $section = Get-ChangelogSection -ChangelogText $ChangelogText -RawVersion $RawVersion
    if ([string]::IsNullOrWhiteSpace($section)) {
        return $summary
    }
    return "$section`n`n---`n`n$summary"
}

if ($MyInvocation.InvocationName -ne '.') {
    if ([string]::IsNullOrWhiteSpace($Version)) {
        Write-Error "Usage: pwsh -File scripts/extract-changelog.ps1 -Version <tag-or-version> [-ChangelogPath path] [-OutputPath path]"
        exit 1
    }

    $changelogText = ""
    if (Test-Path -LiteralPath $ChangelogPath) {
        $changelogText = Get-Content -LiteralPath $ChangelogPath -Raw -Encoding utf8
    }

    $body = Build-ReleaseBody -ChangelogText $changelogText -RawVersion $Version
    if (-not [string]::IsNullOrWhiteSpace($OutputPath)) {
        $utf8NoBom = [System.Text.UTF8Encoding]::new($false)
        [System.IO.File]::WriteAllText($OutputPath, "$body`n", $utf8NoBom)
    } else {
        Write-Output $body
    }
}
