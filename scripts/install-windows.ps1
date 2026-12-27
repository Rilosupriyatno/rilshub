# Install the ghm CLI and a RilsHub shortcut in the Start menu.
# Needs: Rust (rustup), Git for Windows, gh (GitHub CLI).
# Run from PowerShell:  powershell -ExecutionPolicy Bypass -File scripts\install-windows.ps1
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
cargo install --path . --quiet --force
$exe = Join-Path $env:USERPROFILE ".cargo\bin\ghm.exe"
$data = Join-Path $env:LOCALAPPDATA "RilsHub"
New-Item -ItemType Directory -Force -Path $data | Out-Null
Copy-Item "assets\icon.ico" (Join-Path $data "rilshub.ico") -Force
$lnk = Join-Path ([Environment]::GetFolderPath("Programs")) "RilsHub.lnk"
$sh = (New-Object -ComObject WScript.Shell).CreateShortcut($lnk)
$sh.TargetPath = $exe
$sh.Arguments = "gui"
$sh.IconLocation = Join-Path $data "rilshub.ico"
$sh.WindowStyle = 7  # minimized: the console closes as soon as the window opens
$sh.Description = "GitHub ringan dengan banyak akun"
$sh.Save()
Write-Host "RilsHub terpasang di Start menu. Jalankan sekali: ghm setup"
