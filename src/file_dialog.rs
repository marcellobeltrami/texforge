use std::path::PathBuf;

/// Cross-platform native file picker:
/// - Windows/macOS: uses `rfd` native OS dialogs.
/// - Linux (Ubuntu/Debian): uses `zenity` or `kdialog` so the binary has zero GTK3/C link-time dependencies.
pub fn pick_open_latex_file() -> Option<PathBuf> {
    #[cfg(not(target_os = "linux"))]
    {
        rfd::FileDialog::new()
            .add_filter("LaTeX Files", &["tex", "bib", "sty", "cls"])
            .add_filter("All Files", &["*"])
            .pick_file()
    }
    #[cfg(target_os = "linux")]
    {
        linux_dialog_pick(false, None, "*.tex *.bib *.sty *.cls")
    }
}

pub fn pick_save_latex_file(default_name: &str) -> Option<PathBuf> {
    #[cfg(not(target_os = "linux"))]
    {
        rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("LaTeX Files", &["tex"])
            .save_file()
    }
    #[cfg(target_os = "linux")]
    {
        linux_dialog_pick(true, Some(default_name), "*.tex")
    }
}

pub fn pick_folder() -> Option<PathBuf> {
    #[cfg(not(target_os = "linux"))]
    {
        rfd::FileDialog::new().pick_folder()
    }
    #[cfg(target_os = "linux")]
    {
        use std::process::Command;
        if let Ok(out) = Command::new("zenity")
            .args(["--file-selection", "--directory"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(PathBuf::from(s));
                }
            }
            return None;
        }
        if let Ok(out) = Command::new("kdialog")
            .args(["--getexistingdirectory", "."])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(PathBuf::from(s));
                }
            }
        }
        None
    }
}

pub fn pick_save_pdf_file(default_name: &str) -> Option<PathBuf> {
    #[cfg(not(target_os = "linux"))]
    {
        rfd::FileDialog::new()
            .set_file_name(default_name)
            .add_filter("PDF Document", &["pdf"])
            .save_file()
    }
    #[cfg(target_os = "linux")]
    {
        linux_dialog_pick(true, Some(default_name), "*.pdf")
    }
}

#[cfg(target_os = "linux")]
fn linux_dialog_pick(save: bool, default_name: Option<&str>, filter: &str) -> Option<PathBuf> {
    use std::process::Command;

    let mut z = Command::new("zenity");
    z.arg("--file-selection");
    if save {
        z.arg("--save").arg("--confirm-overwrite");
        if let Some(name) = default_name {
            z.arg(format!("--filename={}", name));
        }
    }
    z.arg(format!("--file-filter={}", filter));
    if let Ok(out) = z.output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
        return None;
    }

    // Fallback to kdialog on KDE desktops
    let mut k = Command::new("kdialog");
    if save {
        k.arg("--getsavefilename");
        k.arg(default_name.unwrap_or("document.tex"));
    } else {
        k.arg("--getopenfilename").arg(".");
    }
    k.arg(filter);
    if let Ok(out) = k.output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if !s.is_empty() {
                return Some(PathBuf::from(s));
            }
        }
    }
    None
}
