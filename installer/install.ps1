param(
    [switch]$Silent
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms

$AppName = "TexForge"
$AppVersion = "0.1.0"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
$StartMenuDir = Join-Path ([Environment]::GetFolderPath("Programs")) $AppName
$DesktopDir = [Environment]::GetFolderPath("Desktop")
$SourceDir = Split-Path -Parent $MyInvocation.MyCommand.Path

if (-not $Silent) {
    $confirm = [System.Windows.Forms.MessageBox]::Show(
        "Install $AppName $AppVersion to:`n$InstallDir`n`nThis will also add Start Menu and Desktop shortcuts.",
        "$AppName $AppVersion Setup",
        [System.Windows.Forms.MessageBoxButtons]::OKCancel,
        [System.Windows.Forms.MessageBoxIcon]::Information
    )
    if ($confirm -ne [System.Windows.Forms.DialogResult]::OK) {
        exit 0
    }
}

# Close running TexForge if open
Get-Process -Name "texforge" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 250

New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
New-Item -ItemType Directory -Force -Path $StartMenuDir | Out-Null

Copy-Item -Force (Join-Path $SourceDir "texforge.exe") (Join-Path $InstallDir "texforge.exe")
Copy-Item -Force (Join-Path $SourceDir "icon.ico") (Join-Path $InstallDir "icon.ico")
Copy-Item -Force (Join-Path $SourceDir "README.md") (Join-Path $InstallDir "README.md")
Copy-Item -Force (Join-Path $SourceDir "uninstall.ps1") (Join-Path $InstallDir "uninstall.ps1")

$ExePath = Join-Path $InstallDir "texforge.exe"
$IconPath = Join-Path $InstallDir "icon.ico"
$UninstScript = Join-Path $InstallDir "uninstall.ps1"

$WshShell = New-Object -ComObject WScript.Shell

# Start Menu shortcut
$smShortcut = $WshShell.CreateShortcut((Join-Path $StartMenuDir "$AppName.lnk"))
$smShortcut.TargetPath = $ExePath
$smShortcut.WorkingDirectory = $InstallDir
$smShortcut.IconLocation = $IconPath
$smShortcut.Description = "TexForge - Modern Rust LaTeX Studio"
$smShortcut.Save()

# Start Menu Uninstall shortcut
$unShortcut = $WshShell.CreateShortcut((Join-Path $StartMenuDir "Uninstall $AppName.lnk"))
$unShortcut.TargetPath = "powershell.exe"
$unShortcut.Arguments = "-ExecutionPolicy Bypass -WindowStyle Hidden -File `"$UninstScript`""
$unShortcut.IconLocation = $IconPath
$unShortcut.Description = "Uninstall $AppName"
$unShortcut.Save()

# Desktop shortcut
$dkShortcut = $WshShell.CreateShortcut((Join-Path $DesktopDir "$AppName.lnk"))
$dkShortcut.TargetPath = $ExePath
$dkShortcut.WorkingDirectory = $InstallDir
$dkShortcut.IconLocation = $IconPath
$dkShortcut.Description = "TexForge - Modern Rust LaTeX Studio"
$dkShortcut.Save()

# Register in Windows Apps & Features (per-user, no admin required)
$RegPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"
New-Item -Path $RegPath -Force | Out-Null
Set-ItemProperty -Path $RegPath -Name "DisplayName" -Value "$AppName — Modern Rust LaTeX Studio"
Set-ItemProperty -Path $RegPath -Name "DisplayVersion" -Value $AppVersion
Set-ItemProperty -Path $RegPath -Name "Publisher" -Value "TexForge"
Set-ItemProperty -Path $RegPath -Name "DisplayIcon" -Value $IconPath
Set-ItemProperty -Path $RegPath -Name "InstallLocation" -Value $InstallDir
Set-ItemProperty -Path $RegPath -Name "UninstallString" -Value "powershell.exe -ExecutionPolicy Bypass -WindowStyle Hidden -File `"$UninstScript`""
Set-ItemProperty -Path $RegPath -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $RegPath -Name "NoRepair" -Value 1 -Type DWord

if (-not $Silent) {
    $launch = [System.Windows.Forms.MessageBox]::Show(
        "$AppName $AppVersion has been installed successfully!`n`nLaunch $AppName now?",
        "$AppName Setup Complete",
        [System.Windows.Forms.MessageBoxButtons]::YesNo,
        [System.Windows.Forms.MessageBoxIcon]::Question
    )
    if ($launch -eq [System.Windows.Forms.DialogResult]::Yes) {
        Start-Process $ExePath
    }
}
