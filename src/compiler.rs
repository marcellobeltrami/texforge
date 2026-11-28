use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

use regex::Regex;

use crate::annotations::PdfAnnotation;
use crate::latex::{analyze_document, DiagSeverity, Diagnostic};
use crate::pdf_compiler::compile_latex_to_pdf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompilerKind {
    BundledPdfLatex,
    PdfLatex,
    XeLatex,
    LuaLatex,
    LatexMk,
}

impl CompilerKind {
    pub const ALL: &'static [CompilerKind] = &[
        CompilerKind::BundledPdfLatex,
        CompilerKind::PdfLatex,
        CompilerKind::XeLatex,
        CompilerKind::LuaLatex,
        CompilerKind::LatexMk,
    ];

    pub fn label(self) -> &'static str {
        match self {
            CompilerKind::BundledPdfLatex => "Built-in pdfLaTeX",
            CompilerKind::PdfLatex => "pdflatex (ext)",
            CompilerKind::XeLatex => "xelatex (ext)",
            CompilerKind::LuaLatex => "lualatex (ext)",
            CompilerKind::LatexMk => "latexmk (ext)",
        }
    }

    pub fn executable(self) -> &'static str {
        match self {
            CompilerKind::BundledPdfLatex => "texforge-pdflatex",
            CompilerKind::PdfLatex => "pdflatex",
            CompilerKind::XeLatex => "xelatex",
            CompilerKind::LuaLatex => "lualatex",
            CompilerKind::LatexMk => "latexmk",
        }
    }

    pub fn args(self, tex_filename: &str) -> Vec<String> {
        match self {
            CompilerKind::BundledPdfLatex => vec![
                "--builtin".to_string(),
                "-interaction=nonstopmode".to_string(),
                tex_filename.to_string(),
            ],
            CompilerKind::PdfLatex | CompilerKind::XeLatex | CompilerKind::LuaLatex => vec![
                "-synctex=1".to_string(),
                "-interaction=nonstopmode".to_string(),
                tex_filename.to_string(),
            ],
            CompilerKind::LatexMk => vec![
                "-pdf".to_string(),
                "-synctex=1".to_string(),
                "-interaction=nonstopmode".to_string(),
                tex_filename.to_string(),
            ],
        }
    }
}

#[derive(Clone, Debug)]
pub struct BuildResult {
    pub success: bool,
    pub engine_missing: bool,
    pub command_display: String,
    pub elapsed_ms: u128,
    pub stdout_log: String,
    pub parsed_entries: Vec<Diagnostic>,
    pub output_pdf: Option<PathBuf>,
    pub page_count: usize,
}

pub fn spawn_compile(
    compiler: CompilerKind,
    tex_path: PathBuf,
    source_snapshot: String,
    annotations: Vec<PdfAnnotation>,
) -> mpsc::Receiver<BuildResult> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let start = Instant::now();
        let file_name = tex_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("document.tex")
            .to_string();

        if compiler == CompilerKind::BundledPdfLatex {
            let analysis = analyze_document(&source_snapshot, &file_name);
            let out = compile_latex_to_pdf(&source_snapshot, &file_name, &annotations);
            let pdf_path = tex_path.with_extension("pdf");
            let write_res = std::fs::write(&pdf_path, &out.pdf_bytes);
            let has_errors = analysis
                .diagnostics
                .iter()
                .any(|d| d.severity == DiagSeverity::Error);

            let (success, log, output_pdf) = match write_res {
                Ok(()) => (
                    !has_errors,
                    format!("{}\nPDF saved to: {}", out.log_output, pdf_path.display()),
                    Some(pdf_path),
                ),
                Err(e) => (
                    false,
                    format!("{}\nError writing PDF: {}", out.log_output, e),
                    None,
                ),
            };

            let _ = tx.send(BuildResult {
                success,
                engine_missing: false,
                command_display: format!("texforge-pdflatex --builtin {}", file_name),
                elapsed_ms: start.elapsed().as_millis(),
                stdout_log: log,
                parsed_entries: analysis.diagnostics,
                output_pdf,
                page_count: out.page_count,
            });
            return;
        }

        let dir = tex_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let exe = compiler.executable();
        let args = compiler.args(&file_name);
        let command_display = format!("{} {}", exe, args.join(" "));

        match Command::new(exe).args(&args).current_dir(&dir).output() {
            Ok(out) => {
                let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
                let err_s = String::from_utf8_lossy(&out.stderr);
                if !err_s.is_empty() {
                    combined.push('\n');
                    combined.push_str(&err_s);
                }

                // Prefer parsing .log file if present (skipping >16 MB per LogView/WarnIfFileSizeLargerMB @ 0x1400efea3)
                const LOG_WARN_BYTES: u64 = 16 * 1024 * 1024;
                let log_path = tex_path.with_extension("log");
                let log_source = match std::fs::metadata(&log_path) {
                    Ok(meta) if meta.len() <= LOG_WARN_BYTES => {
                        std::fs::read_to_string(&log_path).unwrap_or_else(|_| combined.clone())
                    }
                    _ => combined.clone(),
                };
                let parsed_entries = parse_tex_log(&log_source, &file_name);
                let pdf_path = tex_path.with_extension("pdf");
                let output_pdf = if pdf_path.exists() {
                    Some(pdf_path)
                } else {
                    None
                };

                let _ = tx.send(BuildResult {
                    success: out.status.success(),
                    engine_missing: false,
                    command_display,
                    elapsed_ms: start.elapsed().as_millis(),
                    stdout_log: combined,
                    parsed_entries,
                    output_pdf,
                    page_count: 1,
                });
            }
            Err(e) => {
                let missing = e.kind() == std::io::ErrorKind::NotFound;
                let msg = if missing {
                    format!(
                        "External TeX engine '{}' was not found on PATH.\nSwitch compiler to 'Built-in pdfLaTeX' in the toolbar to compile PDFs with zero external dependencies!",
                        exe
                    )
                } else {
                    format!("Failed to launch '{}': {}", exe, e)
                };
                let _ = tx.send(BuildResult {
                    success: false,
                    engine_missing: missing,
                    command_display,
                    elapsed_ms: start.elapsed().as_millis(),
                    stdout_log: msg,
                    parsed_entries: Vec::new(),
                    output_pdf: None,
                    page_count: 1,
                });
            }
        }
    });
    rx
}

pub fn spawn_bibliography(tex_path: PathBuf) -> mpsc::Receiver<BuildResult> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let start = Instant::now();
        let dir = tex_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        let stem = tex_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("document")
            .to_string();
        let exe = if tex_path.with_extension("bcf").exists() {
            "biber"
        } else {
            "bibtex"
        };
        let command_display = format!("{} {}", exe, stem);
        match Command::new(exe).arg(&stem).current_dir(&dir).output() {
            Ok(out) => {
                let mut combined = String::from_utf8_lossy(&out.stdout).to_string();
                combined.push_str(&String::from_utf8_lossy(&out.stderr));
                let _ = tx.send(BuildResult {
                    success: out.status.success(),
                    engine_missing: false,
                    command_display,
                    elapsed_ms: start.elapsed().as_millis(),
                    stdout_log: combined,
                    parsed_entries: Vec::new(),
                    output_pdf: None,
                    page_count: 1,
                });
            }
            Err(e) => {
                let _ = tx.send(BuildResult {
                    success: false,
                    engine_missing: e.kind() == std::io::ErrorKind::NotFound,
                    command_display,
                    elapsed_ms: start.elapsed().as_millis(),
                    stdout_log: format!("Could not run '{}': {}", exe, e),
                    parsed_entries: Vec::new(),
                    output_pdf: None,
                    page_count: 1,
                });
            }
        }
    });
    rx
}

/// Parses TeX log output using TeXstudio's LatexLogModel patterns.
pub fn parse_tex_log(log_text: &str, default_file: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let lines: Vec<&str> = log_text.lines().collect();
    let line_num_re = Regex::new(r"^l\.(\d+)\b").ok();
    let box_line_re = Regex::new(r"at lines? (\d+)").ok();
    let warn_line_re = Regex::new(r"on input line (\d+)").ok();

    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];

        // TeX error line starting with "! "
        if let Some(err_msg) = l.strip_prefix("! ") {
            let mut found_line = None;
            for j in (i + 1)..(i + 8).min(lines.len()) {
                if let Some(re) = &line_num_re {
                    if let Some(cap) = re.captures(lines[j]) {
                        found_line = cap.get(1).and_then(|m| m.as_str().parse::<usize>().ok());
                        break;
                    }
                }
            }
            out.push(Diagnostic {
                file: default_file.to_string(),
                severity: DiagSeverity::Error,
                line: found_line,
                message: err_msg.trim().to_string(),
            });
            i += 1;
            continue;
        }

        // Warnings
        if l.contains("LaTeX Warning:") || (l.starts_with("Package ") && l.contains("Warning:")) {
            let line_no = warn_line_re
                .as_ref()
                .and_then(|re| re.captures(l))
                .and_then(|c| c.get(1))
                .and_then(|m| m.as_str().parse::<usize>().ok());
            out.push(Diagnostic {
                file: default_file.to_string(),
                severity: DiagSeverity::Warning,
                line: line_no,
                message: l.trim().to_string(),
            });
            i += 1;
            continue;
        }

        // Overfull / Underfull hbox & vbox
        if l.starts_with("Overfull \\hbox")
            || l.starts_with("Underfull \\hbox")
            || l.starts_with("Overfull \\vbox")
            || l.starts_with("Underfull \\vbox")
        {
            let line_no = box_line_re
                .as_ref()
                .and_then(|re| re.captures(l))
                .and_then(|c| c.get(1))
                .and_then(|m| m.as_str().parse::<usize>().ok());
            out.push(Diagnostic {
                file: default_file.to_string(),
                severity: DiagSeverity::BadBox,
                line: line_no,
                message: l.trim().to_string(),
            });
        }

        i += 1;
    }

    out
}

pub const AUX_EXTENSIONS: &[&str] = &[
    "aux", "log", "toc", "lof", "lot", "out", "bbl", "blg", "bcf", "fls", "fdb_latexmk",
    "nav", "snm", "vrb", "dvi", "idx", "ilg", "ind",
];

pub fn clean_aux_files(tex_path: &Path) -> Vec<String> {
    let mut removed = Vec::new();
    for ext in AUX_EXTENSIONS {
        let candidate = tex_path.with_extension(ext);
        if candidate.exists() && std::fs::remove_file(&candidate).is_ok() {
            if let Some(name) = candidate.file_name().and_then(|n| n.to_str()) {
                removed.push(name.to_string());
            }
        }
    }
    if let Some(stem) = tex_path.file_stem().and_then(|s| s.to_str()) {
        if let Some(parent) = tex_path.parent() {
            for suffix in ["synctex.gz", "run.xml"] {
                let p = parent.join(format!("{}.{}", stem, suffix));
                if p.exists() && std::fs::remove_file(&p).is_ok() {
                    removed.push(format!("{}.{}", stem, suffix));
                }
            }
        }
    }
    removed
}
