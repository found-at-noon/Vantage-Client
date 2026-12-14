#Requires -Version 5.1
<#
.SYNOPSIS
    Grades a Minecraft screenshot into the hero image set.

.DESCRIPTION
    Applies one fixed colour/vignette chain so every image in the rotation looks
    like part of a set, then exports three widths plus a blurred wash.

    Does not bake the scrim: that lives in CSS tokens so it can tint toward the
    active profile accent.

.EXAMPLE
    pwsh -File scripts\hero.ps1 -Latest

.EXAMPLE
    pwsh -File scripts\hero.ps1 -Input assets\hero\raw\dawn-valley.png -Id dawn-valley
#>
[CmdletBinding()]
param(
    [Alias("Input", "Path")]
    [string] $Source,
    [string] $Id,
    [int] $CropBottomPx = 0,
    [switch] $Latest,
    [string] $OutDir = "",
    [string] $Ffmpeg = ""
)

$ErrorActionPreference = 'Stop'

# --- ffmpeg -----------------------------------------------------------------
function Resolve-Ffmpeg {
    param([string] $Explicit)

    if ($Explicit) {
        if (-not (Test-Path $Explicit)) { throw "FFmpeg not found at '$Explicit'." }
        return (Resolve-Path $Explicit).Path
    }
    if ($env:FFMPEG -and (Test-Path $env:FFMPEG)) { return $env:FFMPEG }

    $known = @(
        "C:\Program Files\Virtual Desktop Streamer\ffmpeg.exe",
        "$env:LOCALAPPDATA\Microsoft\WinGet\Links\ffmpeg.exe",
        "C:\ffmpeg\bin\ffmpeg.exe"
    )
    foreach ($candidate in $known) {
        if (Test-Path $candidate) { return $candidate }
    }

    $cmd = Get-Command ffmpeg -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }

    throw "ffmpeg not found. Install it, or pass -Ffmpeg <path>, or set `$env:FFMPEG."
}

# --- input ------------------------------------------------------------------
function Resolve-Input {
    param([string] $Explicit, [switch] $Newest)

    if ($Newest) {
        $roots = @(
            (Join-Path $env:APPDATA "Vantage\instances"),
            (Join-Path $env:APPDATA ".minecraft\screenshots")
        )
        $files = @()
        foreach ($root in $roots) {
            if (Test-Path $root) {
                $files += Get-ChildItem -Path $root -Recurse -Include *.png, *.jpg -File -ErrorAction SilentlyContinue |
                    Where-Object { $_.FullName -match "screenshots" }
            }
        }
        if (-not $files -or $files.Count -eq 0) {
            throw "No screenshots found under instances\*\screenshots or .minecraft\screenshots."
        }
        $newest = $files | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
        Write-Host ("Using newest screenshot: " + $newest.FullName)
        return $newest.FullName
    }

    if (-not $Explicit) {
        throw "Pass -Input <file> or -Latest."
    }
    if (-not (Test-Path $Explicit)) { throw "Input not found: $Explicit" }
    return (Resolve-Path $Explicit).Path
}

# --- main -------------------------------------------------------------------
$ffmpegPath = Resolve-Ffmpeg -Explicit $Ffmpeg
$sourcePath = Resolve-Input -Explicit $Source -Newest:$Latest

if (-not $OutDir) {
    $OutDir = Join-Path (Get-Location) "apps\desktop\public\hero"
}
if (-not (Test-Path $OutDir)) {
    New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
}

if (-not $Id) {
    $Id = [System.IO.Path]::GetFileNameWithoutExtension($sourcePath).ToLowerInvariant() -replace "[^a-z0-9]+", "-"
    $Id = $Id.Trim('-')
}
if (-not $Id) { throw "Could not derive an id; pass -Id." }

# One chain for everything. Change this only on purpose.
# Uses curves/hue/vignette rather than eq: several Windows ffmpeg builds (the
# Virtual Desktop one, for instance) ship without eq.
$grade = "curves=preset=medium_contrast,hue=s=1.10,vignette=angle=PI/4.4,unsharp=3:3:0.5"
$washFilter = "gblur=sigma=24,hue=s=1.15,colorlevels=romax=0.92:gomax=0.92:bomax=0.92"

if ($CropBottomPx -gt 0) {
    # 1.8.9 draws the first-person hand and has no spectator mode; crop it off.
    $crop = "crop=iw:ih-{0}:0:0," -f $CropBottomPx
    $grade = $crop + $grade
    $washFilter = $crop + $washFilter
}
$widths = @(2560, 1600, 800)
$results = @()

function Invoke-Grade {
    param([string] $Filter, [string] $Target)

    & $ffmpegPath -y -loglevel error -i $sourcePath -frames:v 1 -vf $Filter `
        -c:v libwebp -quality 82 -compression_level 6 $Target
    if ($LASTEXITCODE -ne 0) { throw "ffmpeg failed for $Target" }

    $sizeKb = [math]::Round((Get-Item $Target).Length / 1KB)
    $script:results += [pscustomobject]@{ File = (Split-Path $Target -Leaf); KB = $sizeKb }
}

foreach ($w in $widths) {
    $target = Join-Path $OutDir ("{0}-{1}.webp" -f $Id, $w)
    Invoke-Grade -Filter ("scale={0}:-1:flags=lanczos,{1}" -f $w, $grade) -Target $target
}

# Blurred wash for the strip behind profile cards.
$wash = Join-Path $OutDir ("{0}-wash.webp" -f $Id)
Invoke-Grade -Filter ("scale=1600:-1:flags=lanczos,{0}" -f $washFilter) -Target $wash

Write-Host ""
$results | Format-Table -AutoSize
$totalKb = ($results | Measure-Object -Property KB -Sum).Sum
Write-Host ("Total: {0} KB  ->  {1}" -f $totalKb, $OutDir)
