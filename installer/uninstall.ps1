param(
    [switch]$Silent
)

Add-Type -AssemblyName System.Windows.Forms

$AppName = "TexForge"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\$AppName"
$StartMenuDir = Join-Path ([Environment]::GetFolderPath("Programs")) $AppName
$DesktopLink = Join-Path ([Environment]::GetFolderPath("Desktop")) "$AppName.lnk"
$RegPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$AppName"

if (-not $Silent) {
    $confirm = [System.Windows.Forms.MessageBox]::Show(
        "Are you sure you want to uninstall $AppName?",
        "Uninstall $AppName",
        [System.Windows.Forms.MessageBoxButtons]::YesNo,
        [System.Windows.Forms.MessageBoxIcon]::Question
    )
    if ($confirm -ne [System.Windows.Forms.DialogResult]::Yes) {
        exit 0
    }
}

Get-Process -Name "texforge" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 250

Remove-Item -Force -ErrorAction SilentlyContinue $DesktopLink
Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $StartMenuDir
Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $RegPath
Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $InstallDir

if (-not $Silent) {
    [System.Windows.Forms.MessageBox]::Show(
        "$AppName has been uninstalled.",
        "Uninstall Complete",
        [System.Windows.Forms.MessageBoxButtons]::OK,
        [System.Windows.Forms.MessageBoxIcon]::Information
    ) | Out-Null
}
