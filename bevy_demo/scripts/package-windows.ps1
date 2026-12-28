param(
    [string]$OutputDir = "dist"
)

$ErrorActionPreference = "Stop"

cargo build --release -p bevy_demo

$workspaceRoot = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$exePath = Join-Path $workspaceRoot "target\release\bevy_demo.exe"

if (-not (Test-Path $exePath)) {
    throw "Windows executable not found: $exePath"
}

$outputPath = Join-Path $workspaceRoot $OutputDir
New-Item -ItemType Directory -Force -Path $outputPath | Out-Null
$zipPath = Join-Path $outputPath "bevy_demo-windows-x64.zip"
Compress-Archive -Path $exePath -DestinationPath $zipPath -Force

Write-Host "Created $zipPath"
