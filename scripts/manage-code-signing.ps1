<#
.SYNOPSIS
    manage-code-signing.ps1 - 數位簽章管理工具 (委派至 common/scripts/manage-code-signing.ps1)
#>

$commonScript = Join-Path $PSScriptRoot "../common/scripts/manage-code-signing.ps1"
if (Test-Path $commonScript) {
    & $commonScript @args
    exit $LASTEXITCODE
} else {
    Write-Host "[ERR] 找不到共通代碼簽署腳本: $commonScript" -ForegroundColor Red
    exit 1
}
