param(
    [string]$InstallerPath = "$PSScriptRoot\..\target\release\bundle\nsis\Vantage Client_0.1.0_x64-setup.exe",
    [int]$LaunchSeconds = 12
)

$ErrorActionPreference = "Stop"

if (-not (Test-Path -LiteralPath $InstallerPath)) {
    throw "Installer not found: $InstallerPath. Build it with: pnpm --filter @vantage/desktop tauri build"
}

$existing = Get-Process -Name "vantage-desktop" -ErrorAction SilentlyContinue
if ($existing) {
    throw "Close the running Vantage Client before running the installed-build smoke test."
}

$installDir = Join-Path $env:TEMP ("vantage-installed-smoke-" + [Guid]::NewGuid().ToString("N"))
$installed = $false

try {
    Write-Host "Installing $InstallerPath to $installDir"
    $install = Start-Process -FilePath $InstallerPath -ArgumentList @("/S", "/D=$installDir") -PassThru -Wait
    if ($install.ExitCode -ne 0) {
        throw "Installer exited with code $($install.ExitCode)"
    }
    $installed = $true

    $exe = Join-Path $installDir "vantage-desktop.exe"
    if (-not (Test-Path -LiteralPath $exe)) {
        throw "Installed executable missing at $exe"
    }
    $required = @(
        "resources\vantage-agent.jar",
        "resources\vantage-agent-boot.jar",
        "resources\vantage-hud-core.dll",
        "resources\vantage-config.jar",
        "resources\benchmark-worlds\village.zip",
        "resources\preset-configs\options.txt"
    )
    foreach ($relative in $required) {
        $path = Join-Path $installDir $relative
        if (-not (Test-Path -LiteralPath $path)) {
            throw "Installed payload missing $path"
        }
    }
    Write-Host "Installed payload verified"

    Write-Host "Launching installed app for $LaunchSeconds seconds"
    $app = Start-Process -FilePath $exe -PassThru
    $deadline = (Get-Date).AddSeconds($LaunchSeconds)
    $windowSeen = $false
    while ((Get-Date) -lt $deadline) {
        Start-Sleep -Milliseconds 500
        $app.Refresh()
        if ($app.HasExited) {
            throw "Installed app exited early with code $($app.ExitCode)"
        }
        if ($app.MainWindowHandle -ne 0 -and $app.MainWindowTitle -like "*Vantage*") {
            $windowSeen = $true
            break
        }
    }
    if (-not $windowSeen) {
        throw "Installed app did not open its main window within $LaunchSeconds seconds"
    }
    Start-Sleep -Seconds 2
    $app.Refresh()
    if ($app.HasExited) {
        throw "Installed app exited during startup with code $($app.ExitCode)"
    }
    if (-not $app.Responding) {
        throw "Installed app window is not responding"
    }
    Write-Host "Installed app window opened and is responding"

    $null = $app.CloseMainWindow()
    if (-not $app.WaitForExit(5000)) {
        $app.Kill()
        $app.WaitForExit(5000) | Out-Null
        throw "Installed app ignored the close request"
    }
    if ($app.ExitCode -ne 0) {
        throw "Installed app exited with code $($app.ExitCode)"
    }
    Write-Host "Installed app closed cleanly"
}
finally {
    if ($installed) {
        $uninstaller = Join-Path $installDir "uninstall.exe"
        if (Test-Path -LiteralPath $uninstaller) {
            $uninstall = Start-Process -FilePath $uninstaller -ArgumentList @("/S") -PassThru -Wait
            if ($uninstall.ExitCode -ne 0) {
                Write-Warning "Uninstaller exited with code $($uninstall.ExitCode)"
            }
            Start-Sleep -Seconds 2
        }
        if (Test-Path -LiteralPath $installDir) {
            Remove-Item -LiteralPath $installDir -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}

Write-Host "Installed-build smoke test passed"
