# scripts/release.ps1
param([string]$Version)
if (-not $Version) { Write-Error "Uso: .\scripts\release.ps1 1.0.1"; exit 1 }
$root = Split-Path -Parent $PSScriptRoot
$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\.tauri\server-bedrock.key"
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = " "
Set-Location $root
(Get-Content package.json) -replace '"version": ".*"', "`"version`": `"$Version`"" | Set-Content package.json
(Get-Content src-tauri/Cargo.toml) -replace '^version = ".*"', "version = `"$Version`"" | Set-Content src-tauri/Cargo.toml
(Get-Content src-tauri/tauri.conf.json) -replace '"version": ".*"', "`"version`": `"$Version`"" | Set-Content src-tauri/tauri.conf.json
npm run tauri build
Write-Host "Listo. Sube los archivos de src-tauri/target/release/bundle a GitHub Releases con latest.json firmado."
