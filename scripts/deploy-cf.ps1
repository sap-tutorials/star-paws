[CmdletBinding()]
param(
    [ValidateSet("prod", "dev")]
    [string]$Space = "prod",

    [string]$Org = "tutorial-system",

    [string]$Api = "https://api.cf.eu10-005.hana.ondemand.com",

    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot

try {
    Write-Host "==> Checking Cloud Foundry authentication & targeting $Org / $Space ($Api)..." -ForegroundColor Cyan
    $null = cf oauth-token 2>$null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "CF OAuth token expired or missing — launching interactive SSO login..." -ForegroundColor Yellow
        cf login -a $Api -o $Org -s $Space --sso
        if ($LASTEXITCODE -ne 0) {
            throw "Cloud Foundry login failed."
        }
    } else {
        cf target -a $Api -o $Org -s $Space
        if ($LASTEXITCODE -ne 0) {
            throw "Failed to target org '$Org' / space '$Space' on $Api."
        }
    }

    $MtarPath = Join-Path $RepoRoot "mta_archives\star-paws_0.1.0.mtar"
    if (-not $SkipBuild -or -not (Test-Path $MtarPath)) {
        Write-Host "==> Building MTA archive ($MtarPath)..." -ForegroundColor Cyan
        mbt build -t mta_archives
        if ($LASTEXITCODE -ne 0) {
            throw "mbt build failed."
        }
    }

    $ExtFile = Join-Path $RepoRoot "mta-$Space.mtaext"
    Write-Host "==> Deploying Star Paws to $Org / $Space (blue-green)..." -ForegroundColor Cyan
    cf deploy $MtarPath -e $ExtFile --strategy blue-green --skip-testing-phase -f
    if ($LASTEXITCODE -ne 0) {
        throw "cf deploy failed."
    }

    $ExpectedHost = if ($Space -eq "prod") {
        "https://star-paws.cfapps.eu10-005.hana.ondemand.com"
    } else {
        "https://star-paws-dev.cfapps.eu10-005.hana.ondemand.com"
    }

    Write-Host "==> Running readiness smoke check against $ExpectedHost/health/ready ..." -ForegroundColor Cyan
    $Ready = Invoke-RestMethod -Uri "$ExpectedHost/health/ready" -TimeoutSec 15
    if ($Ready.status -ne "ready") {
        throw "Smoke check returned unexpected status: $($Ready | ConvertTo-Json -Compress)"
    }

    Write-Host "SUCCESS! Star Paws is live at: $ExpectedHost" -ForegroundColor Green
} finally {
    Pop-Location
}
