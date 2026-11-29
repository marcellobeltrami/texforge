#![windows_subsystem = "windows"]

use std::env;
use std::fs;
use std::process::Command;

const PAYLOAD_EXE: &[u8] = include_bytes!("../target/release/texforge.exe");
const PAYLOAD_ICON: &[u8] = include_bytes!("../assets/icon.ico");
const PAYLOAD_README: &[u8] = include_bytes!("../README.md");
const PAYLOAD_INSTALL_PS1: &[u8] = include_bytes!("install.ps1");
const PAYLOAD_UNINSTALL_PS1: &[u8] = include_bytes!("uninstall.ps1");

fn main() {
    let silent = env::args().any(|a| {
        let l = a.to_ascii_lowercase();
        l == "--silent" || l == "/s" || l == "-s" || l == "/quiet"
    });

    let stage = env::temp_dir().join(format!("texforge_setup_{}", std::process::id()));
    let _ = fs::create_dir_all(&stage);

    let _ = fs::write(stage.join("texforge.exe"), PAYLOAD_EXE);
    let _ = fs::write(stage.join("icon.ico"), PAYLOAD_ICON);
    let _ = fs::write(stage.join("README.md"), PAYLOAD_README);
    let _ = fs::write(stage.join("install.ps1"), PAYLOAD_INSTALL_PS1);
    let _ = fs::write(stage.join("uninstall.ps1"), PAYLOAD_UNINSTALL_PS1);

    let install_script = stage.join("install.ps1");
    let mut cmd = Command::new("powershell.exe");
    cmd.args([
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-WindowStyle",
        "Hidden",
        "-File",
        &install_script.to_string_lossy(),
    ]);
    if silent {
        cmd.arg("-Silent");
    }

    let _ = cmd.status();
    let _ = fs::remove_dir_all(&stage);
}
