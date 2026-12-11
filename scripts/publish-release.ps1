# Publishes a GitHub release for MemGuard.
# Usage:
#   .\scripts\publish-release.ps1 -Version 0.2.0          # full publish
#   .\scripts\publish-release.ps1 -Version 0.2.0 -DryRun  # show what it would do
# Requires: cargo, Compress-Archive (ships with Windows), gh (GitHub CLI, authed).
# The release notes are extracted from CHANGELOG.md's "## [<Version>]" section,
# so write the notes there first (under [Unreleased], then rename the header).
param(
    [Parameter(Mandatory = $true)][string]$Version,
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

function Fail($msg) { Write-Host "ERROR: $msg" -ForegroundColor Red; exit 1 }

if ($Version -notmatch '^\d+\.\d+\.\d+$') { Fail "Version must look like 1.2.3 (got '$Version')." }

$changelog = Join-Path $root 'CHANGELOG.md'
if (-not (Test-Path $changelog)) { Fail 'CHANGELOG.md not found.' }
$text = [IO.File]::ReadAllText($changelog)
$header = "## [$Version]"
$start = $text.IndexOf($header, [StringComparison]::Ordinal)
if ($start -lt 0) { Fail "CHANGELOG.md has no '$header' section yet - add it first." }
$rest = $text.Substring($start + $header.Length)
$next = $rest.IndexOf("`n## [", [StringComparison]::Ordinal)
if ($next -ge 0) { $rest = $rest.Substring(0, $next) }
# Drop a same-line date suffix ("## [0.1.0] - 2026-12-11") from the notes.
$rest = $rest -replace '^\s*-\s*\d{4}-\d{2}-\d{2}\s*\r?\n', ''
if ([string]::IsNullOrWhiteSpace($rest)) { Fail "Notes for $Version are empty." }

$missing = @()
foreach ($cmd in @('cargo', 'gh')) {
    if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) { $missing += $cmd }
}

$tag = "v$Version"
$zipName = "MemGuard-$Version-win64.zip"
$dist = Join-Path $root 'dist'
$zip = Join-Path $dist $zipName

Write-Host "Version : $Version ($tag)"
Write-Host "Notes   : CHANGELOG.md '$header'"
Write-Host "Artifact: $zip"
if ($DryRun) {
    if ($missing.Count -gt 0) { Write-Host "Missing tools (needed for real publish): $($missing -join ', ')" -ForegroundColor Yellow }
    else { Write-Host 'All tools present.' }
    Write-Host '(Dry run - stopping before build.)'
    exit 0
}
if ($missing.Count -gt 0) { Fail "Missing tools: $($missing -join ', ')." }

Push-Location $root
try {
    Write-Host 'Building release...'
    cargo build --release
    if ($LASTEXITCODE -ne 0) { Fail 'cargo build --release failed.' }

    New-Item -ItemType Directory -Force $dist | Out-Null
    $stage = Join-Path $dist "stage-$Version"
    if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
    New-Item -ItemType Directory -Force $stage | Out-Null
    Copy-Item (Join-Path $root 'target\release\MemGuard.exe') $stage
    Copy-Item (Join-Path $root 'README.md') $stage
    Copy-Item $changelog $stage
    if (Test-Path $zip) { Remove-Item $zip -Force }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
    Remove-Item $stage -Recurse -Force
    Write-Host "Zipped   : $zip"
} finally {
    Pop-Location
}

$notesFile = [IO.Path]::GetTempFileName()
[IO.File]::WriteAllText($notesFile, $rest.Trim() + "`n")
Write-Host "Creating GitHub release $tag ..."
& gh release create $tag --title "MemGuard $Version" --notes-file $notesFile $zip
if ($LASTEXITCODE -ne 0) { Fail 'gh release create failed.' }
Remove-Item $notesFile -Force -ErrorAction SilentlyContinue
Write-Host "Done: release $tag published."
