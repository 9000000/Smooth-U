param(
    [Parameter(Mandatory = $true)][string]$Repo,
    [Parameter(Mandatory = $true)][string]$Tag,
    [Parameter(Mandatory = $true)][string]$Version,
    [switch]$Prerelease,
    [string]$OutDir = (Join-Path $PSScriptRoot '..\out')
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

function Get-GitHubToken {
    foreach ($name in @('SMOOTH_GH_TOKEN', 'GITHUB_TOKEN')) {
        $val = [Environment]::GetEnvironmentVariable($name, 'Process')
        if (-not [string]::IsNullOrWhiteSpace($val)) { return $val.Trim() }
        $val = [Environment]::GetEnvironmentVariable($name, 'User')
        if (-not [string]::IsNullOrWhiteSpace($val)) { return $val.Trim() }
    }
    return $null
}

function Get-ChangelogNotes([string]$Root, [string]$Ver) {
    $path = Join-Path $Root 'CHANGELOG.md'
    if (-not (Test-Path -LiteralPath $path)) { return '' }
    $lines = [IO.File]::ReadAllLines($path, [Text.Encoding]::UTF8)
    $on = $false
    $buf = New-Object System.Collections.Generic.List[string]
    foreach ($line in $lines) {
        if ($line -match '^##\s+(\S+)') {
            if ($on) { break }
            if ($Matches[1] -eq $Ver) { $on = $true }
            continue
        }
        if ($on) { $buf.Add($line) }
    }
    return ($buf -join "`n").Trim()
}

function Get-HttpStatus($Err) {
    if ($Err.Exception -and $Err.Exception.Response) {
        try { return [int]$Err.Exception.Response.StatusCode } catch {}
    }
    return 0
}

$token = Get-GitHubToken
if ([string]::IsNullOrWhiteSpace($token)) {
    Write-Error 'Khong tim thay GitHub token (bien moi truong SMOOTH_GH_TOKEN hoac GITHUB_TOKEN).'
    exit 1
}

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$outPath = (Resolve-Path $OutDir).Path

$exePath = Join-Path $outPath 'Smooth-U.exe'
$zipPath = Join-Path $outPath 'Smooth-U-x64.zip'
if (-not (Test-Path -LiteralPath $exePath)) { throw "Khong tim thay file: $exePath" }
if (-not (Test-Path -LiteralPath $zipPath)) { throw "Khong tim thay file: $zipPath" }

$licenseSrc = Join-Path $repoRoot 'LICENSE'
$licenseOut = Join-Path $outPath 'LICENSE'
$hasLicense = Test-Path -LiteralPath $licenseSrc
if ($hasLicense) {
    Copy-Item -LiteralPath $licenseSrc -Destination $licenseOut -Force
}

$apiHeaders = @{
    Authorization          = "Bearer $token"
    Accept                 = 'application/vnd.github+json'
    'X-GitHub-Api-Version' = '2022-11-28'
    'User-Agent'           = 'Smooth-U-Release'
}

$releaseUri = "https://api.github.com/repos/$Repo/releases/tags/$Tag"
$release = $null
try {
    $release = Invoke-RestMethod -Method Get -Uri $releaseUri -Headers $apiHeaders -TimeoutSec 60
    Write-Host "[GitHub] Da tim thay Release san co cho tag $Tag (ID: $($release.id))."
} catch {
    $code = Get-HttpStatus $_
    if ($code -ne 404) {
        throw "Kiem tra Release that bai (HTTP $code): $($_.Exception.Message)"
    }
}

if (-not $release) {
    $notes = Get-ChangelogNotes -Root $repoRoot -Ver $Version
    $payload = @{
        tag_name   = $Tag
        name       = "Smooth U $Version"
        draft      = $false
        prerelease = [bool]$Prerelease
    }
    if (-not [string]::IsNullOrWhiteSpace($notes)) {
        $payload.body = $notes
    } else {
        $payload.generate_release_notes = $true
    }
    $jsonBytes = [Text.Encoding]::UTF8.GetBytes(($payload | ConvertTo-Json -Depth 5))
    Write-Host "[GitHub] Dang tao Release '$($payload.name)' (prerelease=$($payload.prerelease))..."
    $release = Invoke-RestMethod -Method Post -Uri "https://api.github.com/repos/$Repo/releases" -Headers $apiHeaders -Body $jsonBytes -ContentType 'application/json; charset=utf-8' -TimeoutSec 60
}

# Build SHA256SUMS.txt, preserving any existing non-x64 entries (e.g. arm64) if re-uploading.
$localNames = New-Object System.Collections.Generic.List[string]
$localNames.Add('Smooth-U.exe')
$localNames.Add('Smooth-U-x64.zip')
if ($hasLicense) { $localNames.Add('LICENSE') }

$sumLines = New-Object System.Collections.Generic.List[string]
foreach ($fname in $localNames) {
    $fpath = Join-Path $outPath $fname
    $hash = (Get-FileHash -LiteralPath $fpath -Algorithm SHA256).Hash.ToLowerInvariant()
    $sumLines.Add("$hash  $fname")
}

$existingSumAsset = $release.assets | Where-Object { $_.name -eq 'SHA256SUMS.txt' } | Select-Object -First 1
if ($existingSumAsset) {
    try {
        $dlHeaders = @{
            Authorization          = "Bearer $token"
            Accept                 = 'application/octet-stream'
            'X-GitHub-Api-Version' = '2022-11-28'
            'User-Agent'           = 'Smooth-U-Release'
        }
        $raw = Invoke-RestMethod -Method Get -Uri $existingSumAsset.url -Headers $dlHeaders -TimeoutSec 60
        $text = if ($raw -is [byte[]]) { [Text.Encoding]::UTF8.GetString($raw) } else { [string]$raw }
        foreach ($line in ($text -split "`r?`n")) {
            $t = $line.Trim()
            if ([string]::IsNullOrWhiteSpace($t)) { continue }
            $keep = $true
            foreach ($fname in $localNames) {
                if ($t -match ("\s+" + [regex]::Escape($fname) + '$')) {
                    $keep = $false
                    break
                }
            }
            if ($keep) { $sumLines.Add($t) }
        }
    } catch {
        Write-Host "[Canh bao] Khong doc duoc SHA256SUMS.txt cu, se ghi moi."
    }
}

$sumPath = Join-Path $outPath 'SHA256SUMS.txt'
$utf8NoBom = New-Object Text.UTF8Encoding($false)
[IO.File]::WriteAllText($sumPath, (($sumLines -join "`n") + "`n"), $utf8NoBom)

$uploadBase = ($release.upload_url -replace '\{.*\}$', '')
$assetsToUpload = @(
    @{ Name = 'Smooth-U.exe'; Path = $exePath; Mime = 'application/octet-stream' }
    @{ Name = 'Smooth-U-x64.zip'; Path = $zipPath; Mime = 'application/zip' }
)
if ($hasLicense) {
    $assetsToUpload += @{ Name = 'LICENSE'; Path = $licenseOut; Mime = 'text/plain; charset=utf-8' }
}
$assetsToUpload += @{ Name = 'SHA256SUMS.txt'; Path = $sumPath; Mime = 'text/plain; charset=utf-8' }

foreach ($item in $assetsToUpload) {
    $existing = $release.assets | Where-Object { $_.name -eq $item.Name } | Select-Object -First 1
    if ($existing) {
        Write-Host "[GitHub] Xoa asset cu '$($item.Name)' truoc khi upload lai..."
        Invoke-RestMethod -Method Delete -Uri "https://api.github.com/repos/$Repo/releases/assets/$($existing.id)" -Headers $apiHeaders -TimeoutSec 60 | Out-Null
    }
    $sizeMb = [Math]::Round(((Get-Item -LiteralPath $item.Path).Length / 1MB), 2)
    Write-Host "[GitHub] Dang upload $($item.Name) ($sizeMb MB)..."
    $uploadUri = $uploadBase + '?name=' + [Uri]::EscapeDataString($item.Name)
    $null = Invoke-RestMethod -Method Post -Uri $uploadUri -Headers $apiHeaders -InFile $item.Path -ContentType $item.Mime -TimeoutSec 600
    Write-Host "[OK] Da upload $($item.Name)"
}

Write-Host "[GitHub] Release san sang: $($release.html_url)"
