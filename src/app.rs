use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Instant;

use egui::{
    Align, Color32, FontId, Frame, Key, Layout, Margin, Modifiers, RichText, Rounding,
    ScrollArea, Stroke, TextEdit, Ui,
};
use regex::Regex;

use crate::annotations::{
    load_sidecar_notes, save_sidecar_notes, HighlightColor, PdfAnnotation,
};
use crate::compiler::{
    clean_aux_files, spawn_bibliography, spawn_compile, BuildResult, CompilerKind,
};
use crate::file_dialog::{
    pick_folder, pick_open_latex_file, pick_save_latex_file, pick_save_pdf_file,
};
use crate::latex::{
    analyze_document, compute_completions, highlight_latex, CompletionItem, DiagSeverity,
    Diagnostic, DocumentAnalysis,
};
use crate::pdf_compiler::compile_latex_to_pdf;
use crate::preview::{
    parse_preview_blocks, render_preview_sheet, LiveEditAction, PendingHighlightSelection,
    PreviewBlock, PreviewMode,
};
use crate::symbols::{SymbolCategory, SYMBOLS};
use crate::theme::{AppTheme, Palette};
use crate::wizards::{
    sample_welcome_document, template_beamer, template_letter, MatrixWizardState, QuickStartState,
    TableWizardState,
};

// Constants extracted from texstudio.exe ConfigManager::ConfigManager (0x1400e9130) & BuildManager (0x1400754f0)
const MAX_RECENT_FILES: usize = 5; // 0x1400eb34e
const EDITOR_TAB_STOP: usize = 4; // 0x1400ec9ad
const GUI_SYMBOL_SIZE: f32 = 32.0; // 0x1400ef1d8
const PREVIEW_DEFAULT_SCALE: f32 = 100.0; // 0x1400ef9e9
const PREVIEW_ZOOM_STEP_FACTOR: f32 = 1.4142135; // 0x1400efa89 / f64 0x140752740 (sqrt(2))
const PREVIEW_HIGHLIGHT_DURATION_MS: u128 = 2000; // 0x1400efd3b

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SideTab {
    Structure,
    Files,
    Symbols,
    Notes,
    Bookmarks,
    Stats,
}

#[derive(Clone, Debug)]
struct FolderEntry {
    name: String,
    path: PathBuf,
    is_dir: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BottomTab {
    Messages,
    Log,
    Diagnostics,
    SearchResults,
}

#[derive(Clone, Debug)]
struct SearchHit {
    doc_idx: usize,
    file: String,
    line: usize,
    preview: String,
    char_start: usize,
}

/// Computes 1-based added & edited line sets between baseline and current text using LCS diff.
fn compute_tracked_changes(
    baseline: &[String],
    current_text: &str,
) -> (BTreeSet<usize>, BTreeSet<usize>) {
    let curr: Vec<&str> = current_text.lines().collect();
    let n = baseline.len();
    let m = curr.len();
    let mut added = BTreeSet::new();
    let mut edited = BTreeSet::new();

    if n == 0 {
        for idx in 1..=m {
            added.insert(idx);
        }
        return (added, edited);
    }

    // Fast fallback if document is huge
    if n.saturating_mul(m) > 250_000 {
        for (i, line) in curr.iter().enumerate() {
            if let Some(base) = baseline.get(i) {
                if base != line {
                    edited.insert(i + 1);
                }
            } else {
                added.insert(i + 1);
            }
        }
        return (added, edited);
    }

    // LCS DP table
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            if baseline[i] == curr[j] {
                dp[i][j] = dp[i + 1][j + 1] + 1;
            } else {
                dp[i][j] = dp[i + 1][j].max(dp[i][j + 1]);
            }
        }
    }

    // Backtrack to classify insertions vs in-place replacements
    let mut i = 0;
    let mut j = 0;
    while i < n || j < m {
        if i < n && j < m && baseline[i] == curr[j] {
            i += 1;
            j += 1;
        } else {
            // Collect unmatched run in baseline and curr until next sync point
            let mut del_cnt = 0usize;
            let mut ins_indices = Vec::new();
            while (i < n || j < m) && !(i < n && j < m && baseline[i] == curr[j]) {
                if i < n && (j == m || dp[i + 1][j] >= dp[i][j + 1]) {
                    i += 1;
                    del_cnt += 1;
                } else if j < m {
                    ins_indices.push(j + 1);
                    j += 1;
                }
            }
            for (k, line_no) in ins_indices.into_iter().enumerate() {
                if k < del_cnt {
                    edited.insert(line_no);
                } else {
                    added.insert(line_no);
                }
            }
        }
    }

    (added, edited)
}

struct DocumentTab {
    title: String,
    path: Option<PathBuf>,
    content: String,
    baseline_lines: Vec<String>,
    tracked_added_lines: BTreeSet<usize>,
    tracked_edited_lines: BTreeSet<usize>,
    dirty: bool,
    analysis: DocumentAnalysis,
    preview_blocks: Vec<PreviewBlock>,
    analysis_revision: u64,
    content_revision: u64,
    cursor_char: usize,
    cursor_line: usize,
    cursor_col: usize,
    bookmarks: BTreeSet<usize>, // 1-based line numbers
    undo_stack: Vec<String>,
    redo_stack: Vec<String>,
    last_pdf: Option<PathBuf>,
    pdf_page_count: usize,
    // Non-destructive PDF highlights & pop-up notes (never written into .tex)
    annotations: Vec<PdfAnnotation>,
    next_annotation_id: u64,
    open_popup_note_id: Option<u64>,
}

impl DocumentTab {
    fn new(title: String, path: Option<PathBuf>, content: String) -> Self {
        let analysis = analyze_document(&content, &title);
        let preview_blocks = parse_preview_blocks(&content);
        let baseline_lines: Vec<String> = content.lines().map(|s| s.to_string()).collect();
        let annotations = path
            .as_deref()
            .map(load_sidecar_notes)
            .unwrap_or_default();
        let next_annotation_id = annotations
            .iter()
            .map(|a| a.id)
            .max()
            .unwrap_or(0)
            + 1;

        Self {
            title,
            path,
            content,
            baseline_lines,
            tracked_added_lines: BTreeSet::new(),
            tracked_edited_lines: BTreeSet::new(),
            dirty: false,
            analysis,
            preview_blocks,
            analysis_revision: 1,
            content_revision: 1,
            cursor_char: 0,
            cursor_line: 1,
            cursor_col: 1,
            bookmarks: BTreeSet::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_pdf: None,
            pdf_page_count: 1,
            annotations,
            next_annotation_id,
            open_popup_note_id: None,
        }
    }

    fn mark_edited(&mut self, previous: Option<String>) {
        if let Some(prev) = previous {
            if self.undo_stack.last().map(String::as_str) != Some(prev.as_str()) {
                self.undo_stack.push(prev);
                if self.undo_stack.len() > 80 {
                    self.undo_stack.remove(0);
                }
                self.redo_stack.clear();
            }
        }
        self.dirty = true;
        self.content_revision += 1;
    }

    fn ensure_analyzed(&mut self) {
        if self.analysis_revision != self.content_revision {
            self.analysis = analyze_document(&self.content, &self.title);
            self.preview_blocks = parse_preview_blocks(&self.content);
            let (added, edited) = compute_tracked_changes(&self.baseline_lines, &self.content);
            self.tracked_added_lines = added;
            self.tracked_edited_lines = edited;
            self.analysis_revision = self.content_revision;
        }
    }

    fn accept_all_tracked_changes(&mut self) {
        self.baseline_lines = self.content.lines().map(|s| s.to_string()).collect();
        self.tracked_added_lines.clear();
        self.tracked_edited_lines.clear();
    }

    fn line_start_char(&self, target_line: usize) -> usize {
        if target_line <= 1 {
            return 0;
        }
        let mut line = 1usize;
        let mut char_idx = 0usize;
        for ch in self.content.chars() {
            if line == target_line {
                return char_idx;
            }
            if ch == '\n' {
                line += 1;
            }
            char_idx += 1;
        }
        char_idx
    }

    fn update_cursor_pos_from_char(&mut self, char_idx: usize) {
        self.cursor_char = char_idx;
        let mut line = 1usize;
        let mut col = 1usize;
        for (i, ch) in self.content.chars().enumerate() {
            if i >= char_idx {
                break;
            }
            if ch == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
            }
        }
        self.cursor_line = line;
        self.cursor_col = col;
    }
}

pub struct TexForgeApp {
    docs: Vec<DocumentTab>,
    active_doc: usize,
    theme: AppTheme,
    font_size: f32,
    word_wrap: bool,

    // Layout toggles
    show_sidepanel: bool,
    show_bottom_panel: bool,
    show_preview: bool,
    side_tab: SideTab,
    bottom_tab: BottomTab,

    // Symbols panel state
    symbol_category: SymbolCategory,
    symbol_search: String,
    symbol_favorites: Vec<String>,
    symbol_recent: Vec<String>,

    // File / Folder Explorer panel state
    explorer_root: PathBuf,
    explorer_filter: String,
    explorer_latex_only: bool,
    explorer_cache: HashMap<PathBuf, Vec<FolderEntry>>,
    explorer_new_file_name: String,
    show_new_file_input: bool,

    // Preview, PDF Annotations & Live Edit state
    preview_zoom: f32,
    preview_panel_width: f32,
    preview_mode: PreviewMode,
    active_highlight_color: HighlightColor,
    pending_highlight_selection: Option<PendingHighlightSelection>,
    show_pdf_notes: bool,
    track_changes_enabled: bool,
    sync_highlight_until: Option<Instant>,
    recent_files: Vec<PathBuf>,

    // Find & Replace
    show_find: bool,
    find_query: String,
    replace_query: String,
    find_case_sensitive: bool,
    find_whole_word: bool,
    find_regex: bool,
    search_hits: Vec<SearchHit>,
    current_hit_idx: usize,

    // Go to line modal
    show_goto_line: bool,
    goto_line_input: String,

    // Autocomplete
    show_completer: bool,
    completer_selected: usize,
    pending_jump_char: Option<usize>,

    // Compiler & logs
    compiler: CompilerKind,
    build_rx: Option<mpsc::Receiver<BuildResult>>,
    build_in_progress: bool,
    messages_log: String,
    compiler_log_entries: Vec<Diagnostic>,
    filter_errors: bool,
    filter_warnings: bool,
    filter_badbox: bool,
    status_message: String,

    // Wizards & Help
    quick_start: QuickStartState,
    table_wizard: TableWizardState,
    matrix_wizard: MatrixWizardState,
    show_shortcuts_modal: bool,
    show_about_modal: bool,

    // Screenshot automation mode (--screenshot <path>)
    screenshot_path: Option<PathBuf>,
    frame_count: u64,
    screenshot_requested: bool,
    screenshot_saved: bool,
}

impl TexForgeApp {
    pub fn new(screenshot_path: Option<PathBuf>) -> Self {
        let mut primary = DocumentTab::new(
            "wave_methods.tex".to_string(),
            None,
            sample_welcome_document(),
        );
        primary.bookmarks.insert(19);
        primary.bookmarks.insert(40);
        primary.update_cursor_pos_from_char(primary.line_start_char(23));

        // Pre-seed one clean non-destructive inline PDF highlight + pop-up note on a specific phrase
        // inside the Theorem block (stored purely in primary.annotations — zero changes to .tex!)
        if let Some((thm_idx, thm_block)) = primary
            .preview_blocks
            .iter()
            .enumerate()
            .find(|(_, b)| matches!(b, PreviewBlock::Callout { .. }))
        {
            let (thm_line, _) = thm_block.line_range();
            let (c_start, c_end, phrase) = if let PreviewBlock::Callout { text, .. } = thm_block {
                let target = "remains bounded uniformly in N";
                if let Some(byte_pos) = text.find(target) {
                    let s = text[..byte_pos].chars().count();
                    let e = s + target.chars().count();
                    (s, e, target.to_string())
                } else {
                    (0, text.chars().count().min(32), text.chars().take(32).collect())
                }
            } else {
                (0, 20, "Theorem".to_string())
            };
            primary.annotations.push(PdfAnnotation {
                id: 1,
                block_index: thm_idx,
                anchor_line: thm_line,
                char_start: c_start,
                char_end: c_end,
                excerpt: phrase,
                color: HighlightColor::Yellow,
                comment: "Verify stability constant for N > 256 before final PDF export.".to_string(),
                author: "Reviewer".to_string(),
            });
            primary.next_annotation_id = 2;
            primary.open_popup_note_id = Some(1);
        }

        let secondary = DocumentTab::new(
            "slides_draft.tex".to_string(),
            None,
            template_beamer(),
        );

        let initial_messages = "TexForge (Rust + egui) ready.\nBundled compiler: Built-in pdfLaTeX (Rust PDF 1.4 Engine — no external TeX required).\nPress F5 (Build & View PDF), F6 (Compile PDF), or switch Preview to Highlight & Notes / Live Edit.\n".to_string();

        Self {
            docs: vec![primary, secondary],
            active_doc: 0,
            theme: AppTheme::ModernLight,
            font_size: 16.0,
            word_wrap: true,
            show_sidepanel: true,
            show_bottom_panel: true,
            show_preview: true,
            side_tab: SideTab::Structure,
            bottom_tab: BottomTab::Diagnostics,
            symbol_category: SymbolCategory::Greek,
            symbol_search: String::new(),
            symbol_favorites: vec![
                r"\alpha".to_string(),
                r"\beta".to_string(),
                r"\sum".to_string(),
                r"\int".to_string(),
                r"\infty".to_string(),
            ],
            symbol_recent: vec![
                r"\alpha".to_string(),
                r"\lambda".to_string(),
                r"\sum".to_string(),
                r"\mathbb{R}".to_string(),
            ],
            explorer_root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            explorer_filter: String::new(),
            explorer_latex_only: false,
            explorer_cache: HashMap::new(),
            explorer_new_file_name: String::new(),
            show_new_file_input: false,
            preview_zoom: PREVIEW_DEFAULT_SCALE,
            preview_panel_width: 480.0,
            preview_mode: PreviewMode::View,
            active_highlight_color: HighlightColor::Yellow,
            pending_highlight_selection: None,
            show_pdf_notes: true,
            track_changes_enabled: true,
            sync_highlight_until: None,
            recent_files: Vec::new(),
            show_find: false,
            find_query: String::new(),
            replace_query: String::new(),
            find_case_sensitive: false,
            find_whole_word: false,
            find_regex: false,
            search_hits: Vec::new(),
            current_hit_idx: 0,
            show_goto_line: false,
            goto_line_input: String::new(),
            show_completer: false,
            completer_selected: 0,
            pending_jump_char: None,
            compiler: CompilerKind::BundledPdfLatex,
            build_rx: None,
            build_in_progress: false,
            messages_log: initial_messages,
            compiler_log_entries: Vec::new(),
            filter_errors: true,
            filter_warnings: true,
            filter_badbox: true,
            status_message: "Ready (Built-in pdfLaTeX)".to_string(),
            quick_start: QuickStartState::default(),
            table_wizard: TableWizardState::default(),
            matrix_wizard: MatrixWizardState::default(),
            show_shortcuts_modal: false,
            show_about_modal: false,
            screenshot_path,
            frame_count: 0,
            screenshot_requested: false,
            screenshot_saved: false,
        }
    }

    pub fn apply_demo_preset(&mut self, preset: &str) {
        match preset {
            "dark-live" => {
                self.theme = AppTheme::ModernDark;
                self.preview_mode = PreviewMode::LiveEdit;
                self.current_doc_mut().open_popup_note_id = None;
                // Add a tracked live-edit paragraph so change tracking is visible in both views
                self.apply_live_edit(LiveEditAction::InsertBlockBeforeEndDoc(
                    "\n\\section{Live Preview Summary}\nThis section was added directly in Live Edit Mode and is tracked simultaneously in both the LaTeX editor and PDF preview.\n".to_string(),
                ));
                self.current_doc_mut().ensure_analyzed();
            }
            "highlighter" => {
                self.theme = AppTheme::ModernLight;
                self.side_tab = SideTab::Symbols;
                self.preview_mode = PreviewMode::Annotate;
                self.active_highlight_color = HighlightColor::Mint;
                // Show an active highlighted phrase ready to attach a note
                if let Some((p_idx, block)) = self
                    .current_doc()
                    .preview_blocks
                    .iter()
                    .enumerate()
                    .find(|(_, b)| matches!(b, PreviewBlock::Paragraph { .. }))
                {
                    let (line, _) = block.line_range();
                    if let PreviewBlock::Paragraph { text, .. } = block {
                        let target = "high-order schemes that preserve energy invariants";
                        if let Some(bp) = text.find(target) {
                            let s = text[..bp].chars().count();
                            let e = s + target.chars().count();
                            self.pending_highlight_selection = Some(PendingHighlightSelection {
                                block_index: p_idx,
                                anchor_line: line,
                                char_start: s,
                                char_end: e,
                                excerpt: target.to_string(),
                            });
                        }
                    }
                }
            }
            "files" => {
                self.theme = AppTheme::ModernLight;
                self.side_tab = SideTab::Files;
            }
            _ => {}
        }
    }

    fn current_doc(&self) -> &DocumentTab {
        &self.docs[self.active_doc]
    }

    fn current_doc_mut(&mut self) -> &mut DocumentTab {
        &mut self.docs[self.active_doc]
    }

    fn new_tab(&mut self, title: String, content: String) {
        self.docs.push(DocumentTab::new(title, None, content));
        self.active_doc = self.docs.len() - 1;
        self.status_message = "Created new document".to_string();
    }

    fn open_file_dialog(&mut self) {
        if let Some(path) = pick_open_latex_file() {
            if let Some(parent) = path.parent() {
                self.explorer_root = parent.to_path_buf();
                self.explorer_cache.clear();
            }
            self.open_path_in_tab(path);
        }
    }

    fn open_folder_dialog(&mut self) {
        if let Some(dir) = pick_folder() {
            let name = dir
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("folder")
                .to_string();
            self.explorer_root = dir;
            self.explorer_cache.clear();
            self.show_sidepanel = true;
            self.side_tab = SideTab::Files;
            self.status_message = format!("Opened folder {}", name);
        }
    }

    fn open_path_in_tab(&mut self, path: PathBuf) {
        // If already open in a tab, just switch to it
        if let Some(existing_idx) = self
            .docs
            .iter()
            .position(|d| d.path.as_ref() == Some(&path))
        {
            self.active_doc = existing_idx;
            self.status_message = format!("Switched to {}", self.docs[existing_idx].title);
            return;
        }

        // Open PDFs with system viewer
        if path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("pdf"))
            .unwrap_or(false)
        {
            #[cfg(target_os = "windows")]
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", "", &path.to_string_lossy()])
                .spawn();
            #[cfg(target_os = "linux")]
            let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg(&path).spawn();
            self.status_message = format!(
                "Opened PDF {}",
                path.file_name().and_then(|n| n.to_str()).unwrap_or("")
            );
            return;
        }

        match std::fs::read_to_string(&path) {
            Ok(content) => {
                let title = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("untitled.tex")
                    .to_string();
                self.recent_files.retain(|p| p != &path);
                self.recent_files.insert(0, path.clone());
                self.recent_files.truncate(MAX_RECENT_FILES);
                self.docs
                    .push(DocumentTab::new(title.clone(), Some(path), content));
                self.active_doc = self.docs.len() - 1;
                self.status_message = format!("Opened {}", title);
            }
            Err(e) => {
                self.messages_log
                    .push_str(&format!("\nError opening {}: {}\n", path.display(), e));
                self.status_message = "Could not open file as text".to_string();
            }
        }
    }

    fn read_dir_cached(&mut self, dir: &PathBuf) -> Vec<FolderEntry> {
        if let Some(cached) = self.explorer_cache.get(dir) {
            return cached.clone();
        }
        let mut entries = Vec::new();
        if let Ok(read_dir) = std::fs::read_dir(dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                let is_dir = path.is_dir();
                // Skip noisy internal build/vcs folders
                if is_dir
                    && matches!(
                        name.as_str(),
                        ".git" | "target" | "node_modules" | ".idea" | ".vscode"
                    )
                {
                    continue;
                }
                entries.push(FolderEntry { name, path, is_dir });
            }
        }
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
        });
        self.explorer_cache.insert(dir.clone(), entries.clone());
        entries
    }

    fn save_current(&mut self, save_as: bool) -> bool {
        let target_path = if save_as || self.current_doc().path.is_none() {
            let default_name = self.current_doc().title.clone();
            pick_save_latex_file(&default_name)
        } else {
            self.current_doc().path.clone()
        };

        if let Some(path) = target_path {
            let content = self.current_doc().content.clone();
            match std::fs::write(&path, &content) {
                Ok(()) => {
                    // Save non-destructive PDF highlights/notes into sidecar JSON (never touches .tex)
                    let notes = self.current_doc().annotations.clone();
                    save_sidecar_notes(&path, &notes);

                    let title = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("document.tex")
                        .to_string();
                    let doc = self.current_doc_mut();
                    doc.title = title.clone();
                    doc.path = Some(path);
                    doc.dirty = false;
                    self.status_message = format!("Saved {}", title);
                    return true;
                }
                Err(e) => {
                    self.messages_log.push_str(&format!("\nSave error: {}\n", e));
                    self.status_message = "Save failed".to_string();
                }
            }
        }
        false
    }

    fn export_pdf_dialog(&mut self) {
        let default_pdf = self
            .current_doc()
            .title
            .trim_end_matches(".tex")
            .to_string()
            + ".pdf";
        if let Some(pdf_path) = pick_save_pdf_file(&default_pdf) {
            let doc = self.current_doc();
            let out = compile_latex_to_pdf(&doc.content, &doc.title, &doc.annotations);
            match std::fs::write(&pdf_path, &out.pdf_bytes) {
                Ok(()) => {
                    self.current_doc_mut().last_pdf = Some(pdf_path.clone());
                    self.current_doc_mut().pdf_page_count = out.page_count;
                    self.messages_log.push_str(&format!(
                        "\n{}\nExported PDF to: {}\n",
                        out.log_output,
                        pdf_path.display()
                    ));
                    self.status_message = format!(
                        "Exported PDF ({} page(s), {} notes embedded)",
                        out.page_count,
                        self.current_doc().annotations.len()
                    );
                }
                Err(e) => {
                    self.messages_log
                        .push_str(&format!("\nPDF export error: {}\n", e));
                    self.status_message = "PDF export failed".to_string();
                }
            }
        }
    }

    fn trigger_compile(&mut self, open_preview: bool) {
        if open_preview {
            self.show_preview = true;
        }
        if self.build_in_progress {
            return;
        }

        let source_snapshot = self.current_doc().content.clone();
        let annotations = self.current_doc().annotations.clone();

        let tex_path = if let Some(p) = self.current_doc().path.clone() {
            let _ = std::fs::write(&p, &source_snapshot);
            save_sidecar_notes(&p, &annotations);
            self.current_doc_mut().dirty = false;
            p
        } else {
            let tmp_dir = std::env::temp_dir().join("texforge_build");
            let _ = std::fs::create_dir_all(&tmp_dir);
            let p = tmp_dir.join(&self.current_doc().title);
            let _ = std::fs::write(&p, &source_snapshot);
            p
        };

        self.show_bottom_panel = true;
        self.bottom_tab = BottomTab::Messages;
        self.messages_log.push_str(&format!(
            "\n--- Starting {} on {} ---\n",
            self.compiler.label(),
            tex_path.display()
        ));
        self.status_message = format!("Compiling ({})...", self.compiler.label());
        self.build_in_progress = true;
        self.build_rx = Some(spawn_compile(
            self.compiler,
            tex_path,
            source_snapshot,
            annotations,
        ));
    }

    fn trigger_bibliography(&mut self) {
        if self.build_in_progress {
            return;
        }
        if let Some(p) = self.current_doc().path.clone() {
            self.show_bottom_panel = true;
            self.bottom_tab = BottomTab::Messages;
            self.messages_log
                .push_str(&format!("\n--- Running bibliography for {} ---\n", p.display()));
            self.status_message = "Running bibliography...".to_string();
            self.build_in_progress = true;
            self.build_rx = Some(spawn_bibliography(p));
        } else {
            self.show_bottom_panel = true;
            self.bottom_tab = BottomTab::Messages;
            self.messages_log
                .push_str("\nSave the document first before running BibTeX/Biber.\n");
            self.status_message = "Save file first".to_string();
        }
    }

    fn trigger_clean(&mut self) {
        let target = self.current_doc().path.clone().unwrap_or_else(|| {
            std::env::temp_dir()
                .join("texforge_build")
                .join(&self.current_doc().title)
        });
        let removed = clean_aux_files(&target);
        self.show_bottom_panel = true;
        self.bottom_tab = BottomTab::Messages;
        if removed.is_empty() {
            self.messages_log
                .push_str("\nClean: no auxiliary files found.\n");
            self.status_message = "Nothing to clean".to_string();
        } else {
            self.messages_log.push_str(&format!(
                "\nCleaned {} auxiliary file(s): {}\n",
                removed.len(),
                removed.join(", ")
            ));
            self.status_message = format!("Cleaned {} files", removed.len());
        }
    }

    fn poll_build(&mut self) {
        if let Some(rx) = &self.build_rx {
            if let Ok(res) = rx.try_recv() {
                self.build_in_progress = false;
                self.build_rx = None;
                self.messages_log.push_str(&format!(
                    "$ {}\n{}\nFinished in {} ms ({})\n",
                    res.command_display,
                    res.stdout_log.trim(),
                    res.elapsed_ms,
                    if res.success { "SUCCESS" } else { "FAILED" }
                ));
                self.compiler_log_entries = res.parsed_entries;
                if let Some(pdf) = res.output_pdf {
                    self.current_doc_mut().last_pdf = Some(pdf);
                    self.current_doc_mut().pdf_page_count = res.page_count;
                }
                if res.engine_missing {
                    self.status_message =
                        "External TeX not found — switch to Built-in pdfLaTeX".to_string();
                } else if res.success {
                    self.status_message = format!(
                        "PDF compiled ({} page(s), {} ms)",
                        res.page_count, res.elapsed_ms
                    );
                } else {
                    self.status_message = "Build finished with errors".to_string();
                    self.bottom_tab = BottomTab::Log;
                }
            }
        }
    }

    /// Applies an edit performed directly in Live Preview Mode back onto the LaTeX document,
    /// immediately triggering synchronized change tracking in both views.
    fn apply_live_edit(&mut self, action: LiveEditAction) {
        let prev = self.current_doc().content.clone();
        let mut lines: Vec<String> = prev.split('\n').map(|s| s.to_string()).collect();

        match action {
            LiveEditAction::UpdateTitle { line, new_title } => {
                if let Some(l) = lines.get_mut(line.saturating_sub(1)) {
                    *l = replace_first_braced_arg(l, r"\title", &new_title);
                }
            }
            LiveEditAction::UpdateAuthor { line, new_author } => {
                if let Some(l) = lines.get_mut(line.saturating_sub(1)) {
                    *l = replace_first_braced_arg(l, r"\author", &new_author);
                }
            }
            LiveEditAction::UpdateHeading { line, new_title } => {
                if let Some(l) = lines.get_mut(line.saturating_sub(1)) {
                    for cmd in [
                        r"\chapter*",
                        r"\chapter",
                        r"\section*",
                        r"\section",
                        r"\subsection*",
                        r"\subsection",
                        r"\subsubsection*",
                        r"\subsubsection",
                    ] {
                        if l.trim_start().starts_with(cmd) {
                            *l = replace_first_braced_arg(l, cmd, &new_title);
                            break;
                        }
                    }
                }
            }
            LiveEditAction::ReplaceLineRange {
                start_line,
                end_line,
                new_text,
            } => {
                let s = start_line.saturating_sub(1).min(lines.len());
                let e = end_line.min(lines.len());
                if s < e {
                    let replacement: Vec<String> =
                        new_text.split('\n').map(|x| x.to_string()).collect();
                    lines.splice(s..e, replacement);
                }
            }
            LiveEditAction::UpdateAbstract {
                start_line,
                end_line,
                new_text,
            } => {
                let inner_start = start_line.min(lines.len());
                let inner_end = end_line.saturating_sub(1).min(lines.len());
                if inner_start <= inner_end {
                    let replacement: Vec<String> =
                        new_text.split('\n').map(|x| x.to_string()).collect();
                    lines.splice(inner_start..inner_end, replacement);
                }
            }
            LiveEditAction::UpdateEquation {
                start_line,
                end_line,
                new_body,
            } => {
                let inner_start = start_line.min(lines.len());
                let inner_end = end_line.saturating_sub(1).min(lines.len());
                if inner_start <= inner_end {
                    let replacement: Vec<String> = new_body
                        .split('\n')
                        .map(|x| format!("  {}", x))
                        .collect();
                    lines.splice(inner_start..inner_end, replacement);
                }
            }
            LiveEditAction::UpdateListItem { line, new_text } => {
                if let Some(l) = lines.get_mut(line.saturating_sub(1)) {
                    let indent: String = l.chars().take_while(|c| c.is_whitespace()).collect();
                    *l = format!("{}\\item {}", indent, new_text);
                }
            }
            LiveEditAction::InsertBlockBeforeEndDoc(snippet) => {
                let insert_at = lines
                    .iter()
                    .rposition(|l| l.contains(r"\end{document}"))
                    .unwrap_or(lines.len());
                let new_lines: Vec<String> =
                    snippet.split('\n').map(|x| x.to_string()).collect();
                lines.splice(insert_at..insert_at, new_lines);
                self.status_message =
                    "Inserted block from Live Preview (tracked in both views)".to_string();
            }
        }

        let updated = lines.join("\n");
        if updated != prev {
            self.current_doc_mut().content = updated;
            self.current_doc_mut().mark_edited(Some(prev));
        }
    }

    fn insert_at_cursor(&mut self, snippet: &str) {
        let prev = self.current_doc().content.clone();
        let cursor = self.current_doc().cursor_char;
        let byte_pos = self
            .current_doc()
            .content
            .char_indices()
            .nth(cursor)
            .map(|(b, _)| b)
            .unwrap_or(self.current_doc().content.len());
        self.current_doc_mut().content.insert_str(byte_pos, snippet);
        let new_cursor = cursor + snippet.chars().count();
        self.current_doc_mut().update_cursor_pos_from_char(new_cursor);
        self.current_doc_mut().mark_edited(Some(prev));
        self.pending_jump_char = Some(new_cursor);
    }

    fn toggle_comment_current_line(&mut self, comment: bool) {
        let line_no = self.current_doc().cursor_line;
        let prev = self.current_doc().content.clone();
        let mut lines: Vec<String> = self
            .current_doc()
            .content
            .split('\n')
            .map(|s| s.to_string())
            .collect();
        if let Some(line) = lines.get_mut(line_no.saturating_sub(1)) {
            if comment {
                if !line.trim_start().starts_with('%') {
                    line.insert_str(0, "% ");
                }
            } else if let Some(stripped) = line.strip_prefix("% ") {
                *line = stripped.to_string();
            } else if let Some(stripped) = line.strip_prefix('%') {
                *line = stripped.to_string();
            }
        }
        self.current_doc_mut().content = lines.join("\n");
        self.current_doc_mut().mark_edited(Some(prev));
    }

    fn jump_to_line(&mut self, line: usize) {
        let char_pos = self.current_doc().line_start_char(line);
        self.current_doc_mut().update_cursor_pos_from_char(char_pos);
        self.pending_jump_char = Some(char_pos);
    }

    fn recompute_search_hits(&mut self) {
        self.search_hits.clear();
        if self.find_query.is_empty() {
            return;
        }
        let pattern = if self.find_regex {
            if self.find_case_sensitive {
                self.find_query.clone()
            } else {
                format!("(?i){}", self.find_query)
            }
        } else {
            let escaped = regex::escape(&self.find_query);
            let wrapped = if self.find_whole_word {
                format!(r"\b{}\b", escaped)
            } else {
                escaped
            };
            if self.find_case_sensitive {
                wrapped
            } else {
                format!("(?i){}", wrapped)
            }
        };

        if let Ok(re) = Regex::new(&pattern) {
            for (doc_idx, doc) in self.docs.iter().enumerate() {
                let mut line_char_offset = 0usize;
                for (l_idx, line) in doc.content.split('\n').enumerate() {
                    for m in re.find_iter(line) {
                        let start_c = line_char_offset + line[..m.start()].chars().count();
                        self.search_hits.push(SearchHit {
                            doc_idx,
                            file: doc.title.clone(),
                            line: l_idx + 1,
                            preview: line.trim().to_string(),
                            char_start: start_c,
                        });
                    }
                    line_char_offset += line.chars().count() + 1;
                }
            }
        }
        if self.current_hit_idx >= self.search_hits.len() {
            self.current_hit_idx = 0;
        }
    }

    fn jump_to_search_hit(&mut self, idx: usize) {
        if let Some(hit) = self.search_hits.get(idx).cloned() {
            self.active_doc = hit.doc_idx;
            self.current_doc_mut()
                .update_cursor_pos_from_char(hit.char_start);
            self.pending_jump_char = Some(hit.char_start);
            self.current_hit_idx = idx;
        }
    }

    fn replace_all_in_current(&mut self) {
        if self.find_query.is_empty() {
            return;
        }
        let prev = self.current_doc().content.clone();
        let pattern = if self.find_regex {
            if self.find_case_sensitive {
                self.find_query.clone()
            } else {
                format!("(?i){}", self.find_query)
            }
        } else {
            let escaped = regex::escape(&self.find_query);
            let wrapped = if self.find_whole_word {
                format!(r"\b{}\b", escaped)
            } else {
                escaped
            };
            if self.find_case_sensitive {
                wrapped
            } else {
                format!("(?i){}", wrapped)
            }
        };
        if let Ok(re) = Regex::new(&pattern) {
            let replaced = re
                .replace_all(&self.current_doc().content, self.replace_query.as_str())
                .into_owned();
            if replaced != prev {
                self.current_doc_mut().content = replaced;
                self.current_doc_mut().mark_edited(Some(prev));
                self.status_message = "Replaced all occurrences".to_string();
                self.recompute_search_hits();
            }
        }
    }

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let mut actions = Vec::new();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::NONE, Key::F5) {
                actions.push("build_view");
            }
            if i.consume_key(Modifiers::NONE, Key::F6) {
                actions.push("compile");
            }
            if i.consume_key(Modifiers::NONE, Key::F7) {
                actions.push("toggle_preview");
            }
            if i.consume_key(Modifiers::NONE, Key::F8) {
                actions.push("bib");
            }
            if i.consume_key(Modifiers::COMMAND, Key::S) {
                actions.push("save");
            }
            if i.consume_key(Modifiers::COMMAND, Key::O) {
                actions.push("open");
            }
            if i.consume_key(Modifiers::COMMAND, Key::N) {
                actions.push("new");
            }
            if i.consume_key(Modifiers::COMMAND, Key::F)
                || i.consume_key(Modifiers::COMMAND, Key::R)
            {
                actions.push("find");
            }
            if i.consume_key(Modifiers::COMMAND, Key::G) {
                actions.push("goto");
            }
            if i.consume_key(Modifiers::COMMAND, Key::T) {
                actions.push("comment");
            }
            if i.consume_key(Modifiers::COMMAND, Key::U) {
                actions.push("uncomment");
            }
            if i.consume_key(Modifiers::COMMAND, Key::Space) {
                actions.push("complete");
            }
            if i.consume_key(Modifiers::COMMAND, Key::Plus)
                || i.consume_key(Modifiers::COMMAND, Key::Equals)
            {
                actions.push("zoom_in");
            }
            if i.consume_key(Modifiers::COMMAND, Key::Minus) {
                actions.push("zoom_out");
            }
            if i.modifiers.command && i.raw_scroll_delta.y.abs() > 0.1 {
                if i.raw_scroll_delta.y > 0.0 {
                    actions.push("zoom_in");
                } else {
                    actions.push("zoom_out");
                }
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                actions.push("escape");
            }
        });

        for a in actions {
            match a {
                "build_view" => self.trigger_compile(true),
                "compile" => self.trigger_compile(false),
                "toggle_preview" => self.show_preview = !self.show_preview,
                "bib" => self.trigger_bibliography(),
                "save" => {
                    self.save_current(false);
                }
                "open" => self.open_file_dialog(),
                "new" => {
                    let n = self.docs.len() + 1;
                    self.new_tab(format!("untitled_{}.tex", n), String::new());
                }
                "find" => {
                    self.show_find = true;
                    self.recompute_search_hits();
                }
                "goto" => {
                    self.show_goto_line = true;
                    self.goto_line_input = self.current_doc().cursor_line.to_string();
                }
                "comment" => self.toggle_comment_current_line(true),
                "uncomment" => self.toggle_comment_current_line(false),
                "complete" => {
                    self.show_completer = !self.show_completer;
                    self.completer_selected = 0;
                }
                "zoom_in" => self.font_size = (self.font_size + 1.0).min(26.0),
                "zoom_out" => self.font_size = (self.font_size - 1.0).max(10.0),
                "escape" => {
                    self.show_completer = false;
                    self.show_find = false;
                }
                _ => {}
            }
        }
    }

    fn handle_screenshot_mode(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot_path.clone() else {
            return;
        };

        self.frame_count += 1;
        ctx.request_repaint();

        let captured = ctx.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });

        if let Some(img) = captured {
            if let Some(parent) = path.parent() {
                if !parent.as_os_str().is_empty() {
                    let _ = std::fs::create_dir_all(parent);
                }
            }
            let width = img.width() as u32;
            let height = img.height() as u32;
            let raw: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
            if image::save_buffer(&path, &raw, width, height, image::ColorType::Rgba8).is_ok() {
                self.screenshot_saved = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }

        if (!self.screenshot_requested && self.frame_count >= 115)
            || (self.screenshot_requested && self.frame_count % 30 == 0 && self.frame_count < 300)
        {
            self.screenshot_requested = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                egui::UserData::default(),
            ));
        }

        if self.frame_count >= 360 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn ui_menu_bar(&mut self, ui: &mut Ui) {
        egui::menu::bar(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("New Document  (Ctrl+N)").clicked() {
                    let n = self.docs.len() + 1;
                    self.new_tab(format!("untitled_{}.tex", n), String::new());
                    ui.close_menu();
                }
                ui.menu_button("New from Template", |ui| {
                    if ui.button("Article (Sample Paper)").clicked() {
                        self.new_tab("article.tex".to_string(), sample_welcome_document());
                        ui.close_menu();
                    }
                    if ui.button("Beamer Presentation").clicked() {
                        self.new_tab("presentation.tex".to_string(), template_beamer());
                        ui.close_menu();
                    }
                    if ui.button("Formal Letter").clicked() {
                        self.new_tab("letter.tex".to_string(), template_letter());
                        ui.close_menu();
                    }
                });
                if ui.button("Open...  (Ctrl+O)").clicked() {
                    self.open_file_dialog();
                    ui.close_menu();
                }
                if ui.button("Open Folder...").clicked() {
                    self.open_folder_dialog();
                    ui.close_menu();
                }
                if !self.recent_files.is_empty() {
                    let recents = self.recent_files.clone();
                    ui.menu_button("Recent Files", |ui| {
                        for p in recents {
                            let label = p
                                .file_name()
                                .and_then(|n| n.to_str())
                                .unwrap_or("file.tex")
                                .to_string();
                            if ui.button(&label).clicked() {
                                if let Ok(content) = std::fs::read_to_string(&p) {
                                    self.docs.push(DocumentTab::new(label, Some(p), content));
                                    self.active_doc = self.docs.len() - 1;
                                }
                                ui.close_menu();
                            }
                        }
                    });
                }
                ui.separator();
                if ui.button("Save  (Ctrl+S)").clicked() {
                    self.save_current(false);
                    ui.close_menu();
                }
                if ui.button("Save As...").clicked() {
                    self.save_current(true);
                    ui.close_menu();
                }
                if ui.button("Export Compiled PDF...").clicked() {
                    self.export_pdf_dialog();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Close Tab").clicked() {
                    if self.docs.len() > 1 {
                        self.docs.remove(self.active_doc);
                        self.active_doc = self.active_doc.min(self.docs.len() - 1);
                    }
                    ui.close_menu();
                }
            });

            ui.menu_button("Edit", |ui| {
                if ui.button("Undo").clicked() {
                    if let Some(prev) = self.current_doc_mut().undo_stack.pop() {
                        let cur = self.current_doc().content.clone();
                        self.current_doc_mut().redo_stack.push(cur);
                        self.current_doc_mut().content = prev;
                        self.current_doc_mut().content_revision += 1;
                    }
                    ui.close_menu();
                }
                if ui.button("Redo").clicked() {
                    if let Some(next) = self.current_doc_mut().redo_stack.pop() {
                        let cur = self.current_doc().content.clone();
                        self.current_doc_mut().undo_stack.push(cur);
                        self.current_doc_mut().content = next;
                        self.current_doc_mut().content_revision += 1;
                    }
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Find & Replace  (Ctrl+F)").clicked() {
                    self.show_find = true;
                    ui.close_menu();
                }
                if ui.button("Go to Line...  (Ctrl+G)").clicked() {
                    self.show_goto_line = true;
                    self.goto_line_input = self.current_doc().cursor_line.to_string();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Comment Line  (Ctrl+T)").clicked() {
                    self.toggle_comment_current_line(true);
                    ui.close_menu();
                }
                if ui.button("Uncomment Line  (Ctrl+U)").clicked() {
                    self.toggle_comment_current_line(false);
                    ui.close_menu();
                }
                if ui.button("Indent Line (4 spaces)").clicked() {
                    let spaces = " ".repeat(EDITOR_TAB_STOP);
                    self.insert_at_cursor(&spaces);
                    ui.close_menu();
                }
                if ui.button("Toggle Bookmark on Line").clicked() {
                    let l = self.current_doc().cursor_line;
                    let doc = self.current_doc_mut();
                    if !doc.bookmarks.remove(&l) {
                        doc.bookmarks.insert(l);
                    }
                    ui.close_menu();
                }
                ui.separator();
                ui.checkbox(&mut self.track_changes_enabled, "Track Changes in Both Views");
                if ui.button("Accept All Tracked Changes").clicked() {
                    self.current_doc_mut().accept_all_tracked_changes();
                    self.status_message = "Accepted all tracked changes".to_string();
                    ui.close_menu();
                }
            });

            ui.menu_button("Tools", |ui| {
                if ui.button("Build & View PDF  (F5)").clicked() {
                    self.trigger_compile(true);
                    ui.close_menu();
                }
                if ui.button("Compile PDF  (F6)").clicked() {
                    self.trigger_compile(false);
                    ui.close_menu();
                }
                if ui.button("Toggle Preview  (F7)").clicked() {
                    self.show_preview = !self.show_preview;
                    ui.close_menu();
                }
                if ui.button("Bibliography (BibTeX / Biber)  (F8)").clicked() {
                    self.trigger_bibliography();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button("Clean Auxiliary Files").clicked() {
                    self.trigger_clean();
                    ui.close_menu();
                }
                ui.separator();
                ui.menu_button(format!("Compiler: {}", self.compiler.label()), |ui| {
                    for c in CompilerKind::ALL {
                        if ui.selectable_label(self.compiler == *c, c.label()).clicked() {
                            self.compiler = *c;
                            ui.close_menu();
                        }
                    }
                });
            });

            ui.menu_button("LaTeX", |ui| {
                for (label, snippet) in [
                    ("Section", "\\section{}\n"),
                    ("Subsection", "\\subsection{}\n"),
                    ("Subsubsection", "\\subsubsection{}\n"),
                    ("Label", "\\label{}"),
                    ("Reference", "\\ref{}"),
                    ("Citation", "\\cite{}"),
                    ("Itemize List", "\\begin{itemize}\n  \\item \n\\end{itemize}\n"),
                    ("Enumerate List", "\\begin{enumerate}\n  \\item \n\\end{enumerate}\n"),
                    ("Figure Environment", "\\begin{figure}[htbp]\n  \\centering\n  \\includegraphics[width=0.8\\linewidth]{image}\n  \\caption{Caption}\n  \\label{fig:label}\n\\end{figure}\n"),
                ] {
                    if ui.button(label).clicked() {
                        self.insert_at_cursor(snippet);
                        ui.close_menu();
                    }
                }
            });

            ui.menu_button("Math", |ui| {
                for (label, snippet) in [
                    ("Inline Math  $...$", "$ $"),
                    ("Display Math  \\[...\\]", "\\[\n  \n\\]\n"),
                    ("Numbered Equation", "\\begin{equation}\n  \n\\end{equation}\n"),
                    ("Aligned Equations", "\\begin{align}\n  a &= b \\\\\n  c &= d\n\\end{align}\n"),
                    ("Fraction  \\frac{}{}", "\\frac{}{}"),
                    ("Square Root  \\sqrt{}", "\\sqrt{}"),
                    ("Summation  \\sum", "\\sum_{i=1}^{n} "),
                    ("Integral  \\int", "\\int_{a}^{b} "),
                ] {
                    if ui.button(label).clicked() {
                        self.insert_at_cursor(snippet);
                        ui.close_menu();
                    }
                }
            });

            ui.menu_button("Wizards", |ui| {
                if ui.button("Quick Start Document...").clicked() {
                    self.quick_start.open = true;
                    ui.close_menu();
                }
                if ui.button("Tabular / Table Wizard...").clicked() {
                    self.table_wizard.open = true;
                    ui.close_menu();
                }
                if ui.button("Matrix / Array Wizard...").clicked() {
                    self.matrix_wizard.open = true;
                    ui.close_menu();
                }
            });

            ui.menu_button("View", |ui| {
                ui.checkbox(&mut self.show_sidepanel, "Left Sidepanel");
                ui.checkbox(&mut self.show_bottom_panel, "Bottom Log / Diagnostics");
                ui.checkbox(&mut self.show_preview, "Right PDF / Live Preview");
                ui.separator();
                ui.checkbox(&mut self.show_pdf_notes, "Show PDF Highlights & Pop-up Notes");
                ui.checkbox(&mut self.track_changes_enabled, "Show Sync Change Tracking");
                ui.checkbox(&mut self.word_wrap, "Word Wrap");
                if ui.button("Increase Font Size  (Ctrl++)").clicked() {
                    self.font_size = (self.font_size + 1.0).min(26.0);
                    ui.close_menu();
                }
                if ui.button("Decrease Font Size  (Ctrl+-)").clicked() {
                    self.font_size = (self.font_size - 1.0).max(10.0);
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .selectable_label(self.theme == AppTheme::ModernLight, "Modern Light Theme")
                    .clicked()
                {
                    self.theme = AppTheme::ModernLight;
                    ui.close_menu();
                }
                if ui
                    .selectable_label(self.theme == AppTheme::ModernDark, "Modern Dark Theme")
                    .clicked()
                {
                    self.theme = AppTheme::ModernDark;
                    ui.close_menu();
                }
            });

            ui.menu_button("Help", |ui| {
                if ui.button("Keyboard Shortcuts").clicked() {
                    self.show_shortcuts_modal = true;
                    ui.close_menu();
                }
                if ui.button("About TexForge").clicked() {
                    self.show_about_modal = true;
                    ui.close_menu();
                }
            });
        });
    }

    fn ui_main_toolbar(&mut self, ui: &mut Ui, p: Palette) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;

            if ui.button("New").on_hover_text("New Document (Ctrl+N)").clicked() {
                let n = self.docs.len() + 1;
                self.new_tab(format!("untitled_{}.tex", n), String::new());
            }
            if ui.button("Open").on_hover_text("Open File (Ctrl+O)").clicked() {
                self.open_file_dialog();
            }
            if ui.button("Save").on_hover_text("Save (Ctrl+S)").clicked() {
                self.save_current(false);
            }

            ui.separator();

            // Build & View PDF (uses Built-in Rust pdfLaTeX by default!)
            let build_btn = egui::Button::new(
                RichText::new("▶▶ Build & View")
                    .strong()
                    .color(Color32::WHITE),
            )
            .fill(p.success)
            .rounding(Rounding::same(5.0));
            if ui
                .add_enabled(!self.build_in_progress, build_btn)
                .on_hover_text("Compile PDF with Built-in pdfLaTeX & View (F5)")
                .clicked()
            {
                self.trigger_compile(true);
            }

            if ui
                .add_enabled(
                    !self.build_in_progress,
                    egui::Button::new(RichText::new("▶ PDF").color(p.success)),
                )
                .on_hover_text("Export / Save Compiled PDF with embedded annotations")
                .clicked()
            {
                self.export_pdf_dialog();
            }

            egui::ComboBox::from_id_salt("toolbar_compiler")
                .width(126.0)
                .selected_text(self.compiler.label())
                .show_ui(ui, |ui| {
                    for c in CompilerKind::ALL {
                        ui.selectable_value(&mut self.compiler, *c, c.label());
                    }
                });

            ui.separator();

            // Prominent Live Preview Edit / PDF Annotate shortcuts right on top toolbar
            let is_live_edit = self.preview_mode == PreviewMode::LiveEdit;
            let live_btn = egui::Button::new(
                RichText::new("✏ Live Edit")
                    .strong()
                    .color(if is_live_edit { Color32::WHITE } else { p.text_primary }),
            )
            .fill(if is_live_edit { p.accent } else { p.bg_toolbar })
            .rounding(Rounding::same(5.0));
            if ui
                .add(live_btn)
                .on_hover_text("Edit directly on the Live Preview page instead of raw LaTeX — tracked simultaneously in both views")
                .clicked()
            {
                self.show_preview = true;
                self.preview_mode = if is_live_edit {
                    PreviewMode::View
                } else {
                    PreviewMode::LiveEdit
                };
            }

            let is_annot = self.preview_mode == PreviewMode::Annotate;
            let annot_btn = egui::Button::new(
                RichText::new("🖍 PDF Notes")
                    .strong()
                    .color(if is_annot {
                        Color32::from_rgb(113, 63, 18)
                    } else {
                        p.text_primary
                    }),
            )
            .fill(if is_annot {
                Color32::from_rgb(254, 240, 138)
            } else {
                p.bg_toolbar
            })
            .rounding(Rounding::same(5.0));
            if ui
                .add(annot_btn)
                .on_hover_text("Highlight & add pop-up comments on the PDF without modifying LaTeX code")
                .clicked()
            {
                self.show_preview = true;
                self.show_pdf_notes = true;
                self.preview_mode = if is_annot {
                    PreviewMode::View
                } else {
                    PreviewMode::Annotate
                };
            }

            ui.separator();

            if ui.button("Wizard").on_hover_text("Quick Start Document Wizard").clicked() {
                self.quick_start.open = true;
            }
            if ui.button("Table").on_hover_text("Tabular Wizard").clicked() {
                self.table_wizard.open = true;
            }
            if ui.button("Find").on_hover_text("Find & Replace (Ctrl+F)").clicked() {
                self.show_find = !self.show_find;
            }

            // Right-aligned Change Tracking counter, Diagnostics & Theme toggle
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let theme_lbl = match self.theme {
                    AppTheme::ModernLight => "🌙 Dark",
                    AppTheme::ModernDark => "☀ Light",
                };
                if ui.button(theme_lbl).clicked() {
                    self.theme = match self.theme {
                        AppTheme::ModernLight => AppTheme::ModernDark,
                        AppTheme::ModernDark => AppTheme::ModernLight,
                    };
                }

                let added_n = self.current_doc().tracked_added_lines.len();
                let edited_n = self.current_doc().tracked_edited_lines.len();
                if added_n > 0 || edited_n > 0 {
                    if ui
                        .button(
                            RichText::new(format!("+{} ~{} Accept", added_n, edited_n))
                                .small()
                                .strong()
                                .color(p.success),
                        )
                        .on_hover_text("Simultaneous tracked changes in both views — click to accept baseline")
                        .clicked()
                    {
                        self.current_doc_mut().accept_all_tracked_changes();
                        self.status_message = "Accepted tracked changes".to_string();
                    }
                }

                let (err_cnt, warn_cnt) = self.diagnostic_counts();
                let badge_color = if err_cnt > 0 {
                    p.error
                } else if warn_cnt > 0 {
                    p.warning
                } else {
                    p.success
                };
                let badge_text = if err_cnt == 0 && warn_cnt == 0 {
                    "✓ Clean".to_string()
                } else {
                    format!("● {} err  ▲ {} warn", err_cnt, warn_cnt)
                };
                if ui
                    .button(RichText::new(badge_text).small().color(badge_color))
                    .on_hover_text("Open Diagnostics panel")
                    .clicked()
                {
                    self.show_bottom_panel = true;
                    self.bottom_tab = BottomTab::Diagnostics;
                }
            });
        });
    }

    fn diagnostic_counts(&self) -> (usize, usize) {
        let mut errs = 0;
        let mut warns = 0;
        for d in self
            .current_doc()
            .analysis
            .diagnostics
            .iter()
            .chain(self.compiler_log_entries.iter())
        {
            match d.severity {
                DiagSeverity::Error => errs += 1,
                DiagSeverity::Warning => warns += 1,
                DiagSeverity::BadBox => {}
            }
        }
        (errs, warns)
    }

    fn ui_sidepanel(&mut self, ui: &mut Ui, p: Palette) {
        ui.horizontal_top(|ui| {
            Frame::none()
                .fill(p.bg_toolbar)
                .inner_margin(Margin::symmetric(3.0, 6.0))
                .show(ui, |ui| {
                    ui.set_width(30.0);
                    ui.set_min_height(ui.available_height());
                    ui.vertical_centered(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        for (tab, icon, tip) in [
                            (SideTab::Structure, "≡", "Document Structure"),
                            (SideTab::Files, "📁", "Files & Folders Explorer"),
                            (SideTab::Symbols, "α", "Math & LaTeX Symbols"),
                            (SideTab::Notes, "✎", "PDF Highlights & Pop-up Notes"),
                            (SideTab::Bookmarks, "⚑", "Line Bookmarks"),
                            (SideTab::Stats, "Σ", "Document Statistics"),
                        ] {
                            let selected = self.side_tab == tab;
                            let btn = egui::Button::new(
                                RichText::new(icon)
                                    .size(15.0)
                                    .strong()
                                    .color(if selected { p.accent } else { p.text_muted }),
                            )
                            .fill(if selected { p.accent_soft } else { Color32::TRANSPARENT })
                            .frame(selected)
                            .min_size(egui::vec2(26.0, 26.0));
                            if ui.add(btn).on_hover_text(tip).clicked() {
                                self.side_tab = tab;
                            }
                        }
                    });
                });

            ui.separator();

            ui.vertical(|ui| {
                ui.set_min_width(180.0);
                let header_title = match self.side_tab {
                    SideTab::Structure => "Structure",
                    SideTab::Files => "Files",
                    SideTab::Symbols => "Symbols",
                    SideTab::Notes => "PDF Notes",
                    SideTab::Bookmarks => "Bookmarks",
                    SideTab::Stats => "Statistics",
                };
                ui.horizontal(|ui| {
                    ui.label(RichText::new(header_title).strong().size(15.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Hide Sidepanel").clicked() {
                            self.show_sidepanel = false;
                        }
                    });
                });
                ui.separator();

                match self.side_tab {
                    SideTab::Structure => self.ui_structure_tree(ui, p),
                    SideTab::Files => self.ui_files_panel(ui, p),
                    SideTab::Symbols => self.ui_symbols_panel(ui, p),
                    SideTab::Notes => self.ui_notes_panel(ui, p),
                    SideTab::Bookmarks => self.ui_bookmarks_panel(ui, p),
                    SideTab::Stats => self.ui_stats_panel(ui, p),
                }
            });
        });
    }

    fn ui_files_panel(&mut self, ui: &mut Ui, p: Palette) {
        // Folder toolbar: Open Folder, Up, Refresh, New File
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui
                .small_button("Open Folder")
                .on_hover_text("Choose a project folder to browse")
                .clicked()
            {
                self.open_folder_dialog();
            }
            if ui
                .small_button("↑")
                .on_hover_text("Go to parent folder")
                .clicked()
            {
                if let Some(parent) = self.explorer_root.parent().map(|x| x.to_path_buf()) {
                    self.explorer_root = parent;
                    self.explorer_cache.clear();
                }
            }
            if ui
                .small_button("↻")
                .on_hover_text("Refresh folder listing")
                .clicked()
            {
                self.explorer_cache.clear();
            }
            if ui
                .small_button("+ File")
                .on_hover_text("Create a new .tex file in this folder")
                .clicked()
            {
                self.show_new_file_input = !self.show_new_file_input;
                if self.show_new_file_input && self.explorer_new_file_name.is_empty() {
                    self.explorer_new_file_name = "chapter.tex".to_string();
                }
            }
        });

        if self.show_new_file_input {
            ui.add_space(3.0);
            ui.horizontal(|ui| {
                let r = ui.add(
                    TextEdit::singleline(&mut self.explorer_new_file_name)
                        .desired_width(120.0)
                        .hint_text("filename.tex"),
                );
                if ui.small_button("Create").clicked()
                    || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                {
                    let raw = self.explorer_new_file_name.trim();
                    if !raw.is_empty() {
                        let fname = if raw.contains('.') {
                            raw.to_string()
                        } else {
                            format!("{}.tex", raw)
                        };
                        let full = self.explorer_root.join(&fname);
                        if !full.exists() {
                            let _ = std::fs::write(&full, "");
                        }
                        self.explorer_cache.clear();
                        self.show_new_file_input = false;
                        self.explorer_new_file_name.clear();
                        self.open_path_in_tab(full);
                    }
                }
            });
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.explorer_filter)
                    .hint_text("Filter files...")
                    .desired_width(105.0),
            );
            ui.checkbox(&mut self.explorer_latex_only, RichText::new("TeX").small())
                .on_hover_text("Show only LaTeX / document files (.tex, .bib, .sty, .cls, .pdf, .md)");
        });

        ui.add_space(4.0);
        let root_path = self.explorer_root.clone();
        let root_name = root_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|s| s.to_string())
            .unwrap_or_else(|| root_path.to_string_lossy().to_string());
        ui.label(RichText::new(format!("📂 {}", root_name)).strong().color(p.accent))
            .on_hover_text(root_path.to_string_lossy().to_string());
        ui.separator();

        let active_path = self.current_doc().path.clone();
        let mut clicked_file: Option<PathBuf> = None;

        ScrollArea::vertical()
            .id_salt("files_explorer_scroll")
            .show(ui, |ui| {
                self.ui_folder_children(ui, &root_path, 0, active_path.as_ref(), p, &mut clicked_file);
            });

        if let Some(path) = clicked_file {
            self.open_path_in_tab(path);
        }
    }

    fn ui_folder_children(
        &mut self,
        ui: &mut Ui,
        dir: &PathBuf,
        depth: usize,
        active_path: Option<&PathBuf>,
        p: Palette,
        clicked_file: &mut Option<PathBuf>,
    ) {
        if depth > 6 {
            return;
        }
        let entries = self.read_dir_cached(dir);
        let query = self.explorer_filter.trim().to_ascii_lowercase();
        let latex_only = self.explorer_latex_only;

        if entries.is_empty() && depth == 0 {
            ui.label(RichText::new("(Empty folder)").small().color(p.text_muted));
            return;
        }

        for entry in entries {
            if entry.is_dir {
                let id = ui.make_persistent_id(&entry.path);
                egui::collapsing_header::CollapsingState::load_with_default_open(
                    ui.ctx(),
                    id,
                    false,
                )
                .show_header(ui, |ui| {
                    ui.label(
                        RichText::new(format!("📁 {}", entry.name))
                            .size(13.5)
                            .color(p.text_primary),
                    );
                })
                .body(|ui| {
                    self.ui_folder_children(
                        ui,
                        &entry.path,
                        depth + 1,
                        active_path,
                        p,
                        clicked_file,
                    );
                });
            } else {
                if !query.is_empty() && !entry.name.to_ascii_lowercase().contains(&query) {
                    continue;
                }
                let ext = entry
                    .path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if latex_only
                    && !matches!(
                        ext.as_str(),
                        "tex" | "bib" | "sty" | "cls" | "pdf" | "md" | "txt"
                    )
                {
                    continue;
                }

                let is_open = active_path == Some(&entry.path);
                let (icon, color) = match ext.as_str() {
                    "tex" => ("📄", if is_open { p.accent } else { p.syn_structure }),
                    "bib" | "sty" | "cls" => ("📚", p.syn_env),
                    "pdf" => ("📕", p.error),
                    "png" | "jpg" | "jpeg" | "svg" | "webp" => ("🖼", p.warning),
                    _ => ("📃", p.text_primary),
                };

                let resp = ui.selectable_label(
                    is_open,
                    RichText::new(format!("{} {}", icon, entry.name))
                        .size(13.5)
                        .color(color),
                );
                if resp.clicked() {
                    *clicked_file = Some(entry.path.clone());
                }
                resp.on_hover_text(entry.path.to_string_lossy().to_string());
            }
        }
    }

    fn ui_notes_panel(&mut self, ui: &mut Ui, p: Palette) {
        ui.label(
            RichText::new("Stored separately from LaTeX — source code is never modified.")
                .small()
                .color(p.text_muted),
        );
        ui.add_space(4.0);
        if ui
            .button("+ Highlight on PDF")
            .on_hover_text("Switch Preview to Highlight & Notes mode")
            .clicked()
        {
            self.show_preview = true;
            self.show_pdf_notes = true;
            self.preview_mode = PreviewMode::Annotate;
        }
        ui.add_space(6.0);

        let notes = self.current_doc().annotations.clone();
        let open_id = self.current_doc().open_popup_note_id;
        let mut focus_note: Option<(u64, usize)> = None;
        let mut delete_note: Option<u64> = None;

        if notes.is_empty() {
            ui.label(
                RichText::new("No PDF notes yet.\nSwitch Preview to 'Highlight & Notes' and click any block on the PDF page.")
                    .small()
                    .color(p.text_muted),
            );
        } else {
            ScrollArea::vertical().id_salt("pdf_notes_scroll").show(ui, |ui| {
                for note in &notes {
                    let is_open = open_id == Some(note.id);
                    Frame::none()
                        .fill(if is_open { note.color.ui_fill() } else { p.bg_toolbar })
                        .stroke(Stroke::new(1.0, note.color.ui_accent()))
                        .rounding(Rounding::same(5.0))
                        .inner_margin(Margin::symmetric(7.0, 5.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("Note #{}", note.id))
                                        .small()
                                        .strong()
                                        .color(note.color.ui_accent()),
                                );
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("×").on_hover_text("Delete note").clicked() {
                                        delete_note = Some(note.id);
                                    }
                                });
                            });
                            ui.label(RichText::new(&note.excerpt).small().color(p.text_muted));
                            if ui
                                .selectable_label(
                                    is_open,
                                    RichText::new(if note.comment.is_empty() {
                                        "(click to edit note)"
                                    } else {
                                        &note.comment
                                    })
                                    .size(12.0),
                                )
                                .clicked()
                            {
                                focus_note = Some((note.id, note.anchor_line));
                            }
                        });
                    ui.add_space(5.0);
                }
            });
        }

        if let Some((nid, line)) = focus_note {
            self.show_preview = true;
            self.show_pdf_notes = true;
            self.current_doc_mut().open_popup_note_id = Some(nid);
            self.jump_to_line(line);
        }
        if let Some(nid) = delete_note {
            self.current_doc_mut().annotations.retain(|a| a.id != nid);
            if self.current_doc().open_popup_note_id == Some(nid) {
                self.current_doc_mut().open_popup_note_id = None;
            }
            if let Some(path) = self.current_doc().path.clone() {
                let notes = self.current_doc().annotations.clone();
                save_sidecar_notes(&path, &notes);
            }
        }
    }

    fn ui_structure_tree(&mut self, ui: &mut Ui, p: Palette) {
        let doc_title = self.current_doc().title.clone();
        let sections = self.current_doc().analysis.sections.clone();
        let labels = self.current_doc().analysis.labels.clone();
        let todos = self.current_doc().analysis.todos.clone();
        let includes = self.current_doc().analysis.includes.clone();
        let active_line = self.current_doc().cursor_line;

        let mut jump_line: Option<usize> = None;
        let mut insert_ref: Option<String> = None;

        ScrollArea::vertical().id_salt("structure_scroll").show(ui, |ui| {
            ui.label(RichText::new(format!("📄 {}", doc_title)).strong().color(p.text_primary));
            ui.add_space(4.0);

            for (idx, sec) in sections.iter().enumerate() {
                let next_line = sections.get(idx + 1).map(|s| s.line).unwrap_or(usize::MAX);
                let is_current = active_line >= sec.line && active_line < next_line;
                let indent = match sec.level {
                    0 | 1 => 4.0,
                    2 => 8.0,
                    3 => 20.0,
                    4 => 32.0,
                    _ => 42.0,
                };
                ui.horizontal(|ui| {
                    ui.add_space(indent);
                    let badge = if sec.is_appendix { "A" } else { "S" };
                    let label_txt = if sec.number.is_empty() {
                        format!("[{}] {}", badge, sec.title)
                    } else {
                        format!("{} {}", sec.number, sec.title)
                    };
                    let rt = RichText::new(label_txt)
                        .size(14.5)
                        .color(if is_current { p.accent } else { p.text_primary });
                    let resp = ui.selectable_label(is_current, rt);
                    if resp.clicked() {
                        jump_line = Some(sec.line);
                    }
                    resp.on_hover_text(format!("Line {}", sec.line));
                });
            }

            if !labels.is_empty() {
                ui.add_space(6.0);
                egui::CollapsingHeader::new(
                    RichText::new(format!("LABELS ({})", labels.len()))
                        .small()
                        .strong()
                        .color(p.text_muted),
                )
                .default_open(true)
                .show(ui, |ui| {
                    for lbl in &labels {
                        ui.horizontal(|ui| {
                            if ui
                                .selectable_label(
                                    false,
                                    RichText::new(&lbl.name).size(14.0).color(p.syn_env),
                                )
                                .on_hover_text(format!("Jump to line {}", lbl.line))
                                .clicked()
                            {
                                jump_line = Some(lbl.line);
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .small_button("ref")
                                    .on_hover_text(format!("Insert \\ref{{{}}}", lbl.name))
                                    .clicked()
                                {
                                    insert_ref = Some(format!("\\ref{{{}}}", lbl.name));
                                }
                            });
                        });
                    }
                });
            }

            if !todos.is_empty() {
                ui.add_space(4.0);
                egui::CollapsingHeader::new(
                    RichText::new(format!("TODO ({})", todos.len()))
                        .small()
                        .strong()
                        .color(p.warning),
                )
                .default_open(true)
                .show(ui, |ui| {
                    for todo in &todos {
                        if ui
                            .selectable_label(
                                false,
                                RichText::new(&todo.text).size(13.5).color(p.syn_todo_fg),
                            )
                            .on_hover_text(format!("Line {}", todo.line))
                            .clicked()
                        {
                            jump_line = Some(todo.line);
                        }
                    }
                });
            }

            if !includes.is_empty() {
                ui.add_space(4.0);
                egui::CollapsingHeader::new(
                    RichText::new(format!("INCLUDES ({})", includes.len()))
                        .small()
                        .strong()
                        .color(p.text_muted),
                )
                .default_open(true)
                .show(ui, |ui| {
                    for inc in &includes {
                        if ui
                            .selectable_label(false, RichText::new(&inc.path).size(12.0))
                            .clicked()
                        {
                            jump_line = Some(inc.line);
                        }
                    }
                });
            }
        });

        if let Some(line) = jump_line {
            self.jump_to_line(line);
        }
        if let Some(snip) = insert_ref {
            self.insert_at_cursor(&snip);
        }
    }

    fn ui_symbols_panel(&mut self, ui: &mut Ui, p: Palette) {
        let mut insert_cmd: Option<String> = None;

        ui.label(RichText::new("Favorites").small().strong().color(p.text_muted));
        ui.horizontal_wrapped(|ui| {
            for cmd in &self.symbol_favorites {
                let glyph = SYMBOLS
                    .iter()
                    .find(|s| s.command == cmd)
                    .map(|s| s.glyph)
                    .unwrap_or(cmd.as_str());
                if ui
                    .add(
                        egui::Button::new(RichText::new(glyph).size(15.0))
                            .min_size(egui::vec2(28.0, 26.0)),
                    )
                    .on_hover_text(cmd)
                    .clicked()
                {
                    insert_cmd = Some(cmd.clone());
                }
            }
        });

        ui.add_space(4.0);
        ui.label(RichText::new("Most Used").small().strong().color(p.text_muted));
        ui.horizontal_wrapped(|ui| {
            for cmd in self.symbol_recent.iter().take(6) {
                let glyph = SYMBOLS
                    .iter()
                    .find(|s| s.command == cmd)
                    .map(|s| s.glyph)
                    .unwrap_or(cmd.as_str());
                if ui
                    .add(
                        egui::Button::new(RichText::new(glyph).size(15.0))
                            .min_size(egui::vec2(28.0, 26.0)),
                    )
                    .on_hover_text(cmd)
                    .clicked()
                {
                    insert_cmd = Some(cmd.clone());
                }
            }
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(
                TextEdit::singleline(&mut self.symbol_search)
                    .hint_text("Search symbol...")
                    .desired_width(108.0),
            );
            egui::ComboBox::from_id_salt("sym_cat")
                .width(86.0)
                .selected_text(self.symbol_category.label())
                .show_ui(ui, |ui| {
                    for cat in SymbolCategory::ALL {
                        ui.selectable_value(&mut self.symbol_category, *cat, cat.label());
                    }
                });
        });

        ui.add_space(6.0);
        let q = self.symbol_search.trim().to_ascii_lowercase();
        let filtered: Vec<_> = SYMBOLS
            .iter()
            .filter(|s| {
                if q.is_empty() {
                    s.category == self.symbol_category
                } else {
                    s.name.to_ascii_lowercase().contains(&q)
                        || s.command.to_ascii_lowercase().contains(&q)
                        || s.glyph.contains(&q)
                }
            })
            .collect();

        ScrollArea::vertical().id_salt("sym_grid_scroll").show(ui, |ui| {
            egui::Grid::new("symbol_palette_grid")
                .spacing([4.0, 4.0])
                .show(ui, |ui| {
                    for (i, sym) in filtered.iter().enumerate() {
                        let resp = ui
                            .add(
                                egui::Button::new(RichText::new(sym.glyph).size(16.0))
                                    .min_size(egui::vec2(GUI_SYMBOL_SIZE, GUI_SYMBOL_SIZE)),
                            )
                            .on_hover_text(format!(
                                "{}  ({})\nRight-click to pin favorite",
                                sym.command, sym.name
                            ));
                        if resp.clicked() {
                            insert_cmd = Some(sym.command.to_string());
                        }
                        if resp.secondary_clicked() {
                            let cmd_s = sym.command.to_string();
                            if let Some(pos) = self.symbol_favorites.iter().position(|x| x == &cmd_s)
                            {
                                self.symbol_favorites.remove(pos);
                            } else {
                                self.symbol_favorites.push(cmd_s);
                            }
                        }
                        if (i + 1) % 5 == 0 {
                            ui.end_row();
                        }
                    }
                });
        });

        if let Some(cmd) = insert_cmd {
            self.symbol_recent.retain(|x| x != &cmd);
            self.symbol_recent.insert(0, cmd.clone());
            self.symbol_recent.truncate(8);
            self.insert_at_cursor(&cmd);
        }
    }

    fn ui_bookmarks_panel(&mut self, ui: &mut Ui, p: Palette) {
        let mut jump = None;
        let mut remove_bm = None;
        if ui.button("+ Bookmark Current Line").clicked() {
            let l = self.current_doc().cursor_line;
            self.current_doc_mut().bookmarks.insert(l);
        }
        ui.add_space(6.0);
        let bookmarks: Vec<usize> = self.current_doc().bookmarks.iter().copied().collect();
        let lines: Vec<String> = self
            .current_doc()
            .content
            .lines()
            .map(|l| l.trim().to_string())
            .collect();

        if bookmarks.is_empty() {
            ui.label(
                RichText::new("No bookmarks set.\nClick a line number or the button above.")
                    .small()
                    .color(p.text_muted),
            );
        } else {
            for (idx, line_no) in bookmarks.iter().enumerate() {
                let preview = lines
                    .get(line_no.saturating_sub(1))
                    .cloned()
                    .unwrap_or_default();
                let short: String = preview.chars().take(28).collect();
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            false,
                            RichText::new(format!("#{} L{}: {}", idx + 1, line_no, short)).size(12.0),
                        )
                        .clicked()
                    {
                        jump = Some(*line_no);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("×").clicked() {
                            remove_bm = Some(*line_no);
                        }
                    });
                });
            }
        }
        if let Some(l) = jump {
            self.jump_to_line(l);
        }
        if let Some(l) = remove_bm {
            self.current_doc_mut().bookmarks.remove(&l);
        }
    }

    fn ui_stats_panel(&mut self, ui: &mut Ui, p: Palette) {
        let stats = self.current_doc().analysis.stats.clone();
        let note_cnt = self.current_doc().annotations.len();
        let added_cnt = self.current_doc().tracked_added_lines.len();
        let edited_cnt = self.current_doc().tracked_edited_lines.len();
        egui::Grid::new("stats_grid")
            .num_columns(2)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                for (k, v) in [
                    ("Prose Words", stats.words.to_string()),
                    ("Characters", stats.chars.to_string()),
                    ("Lines", stats.lines.to_string()),
                    ("Sections", stats.sections.to_string()),
                    ("Equations", stats.equations.to_string()),
                    ("Labels", stats.labels.to_string()),
                    ("Citations", stats.citations.to_string()),
                    ("PDF Notes", note_cnt.to_string()),
                    ("Tracked + / ~", format!("+{} / ~{}", added_cnt, edited_cnt)),
                    (
                        "Brace Balance",
                        if stats.unmatched_braces == 0 {
                            "Balanced".to_string()
                        } else {
                            format!("+{} open", stats.unmatched_braces)
                        },
                    ),
                ] {
                    ui.label(RichText::new(k).color(p.text_muted));
                    ui.label(RichText::new(v).strong());
                    ui.end_row();
                }
            });
    }

    fn ui_central_format_strip(&mut self, ui: &mut Ui, p: Palette) {
        Frame::none()
            .fill(p.bg_toolbar)
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::symmetric(3.0, 6.0))
            .show(ui, |ui| {
                ui.set_width(30.0);
                ui.set_min_height(ui.available_height());
                ui.vertical_centered(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    for (lbl, tip, snip) in [
                        ("B", "Bold \\textbf{}", r"\textbf{}"),
                        ("I", "Italic \\textit{}", r"\textit{}"),
                        ("U", "Underline \\underline{}", r"\underline{}"),
                        ("tt", "Monospace \\texttt{}", r"\texttt{}"),
                        ("↵", "Line break \\\\", "\\\\\n"),
                    ] {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(lbl).strong().size(12.0))
                                    .min_size(egui::vec2(24.0, 24.0)),
                            )
                            .on_hover_text(tip)
                            .clicked()
                        {
                            self.insert_at_cursor(snip);
                        }
                    }
                    ui.separator();
                    for (lbl, tip, snip) in [
                        ("$$", "Inline Math $...$", "$ $"),
                        ("x₂", "Subscript _{}", "_{}"),
                        ("x²", "Superscript ^{}", "^{}"),
                        ("a/b", "Fraction \\frac{}{}", r"\frac{}{}"),
                        ("√x", "Square root \\sqrt{}", r"\sqrt{}"),
                        ("Σ", "Sum \\sum_{}^{}", r"\sum_{i=1}^{n} "),
                    ] {
                        if ui
                            .add(
                                egui::Button::new(RichText::new(lbl).size(11.5).color(p.syn_math))
                                    .min_size(egui::vec2(24.0, 24.0)),
                            )
                            .on_hover_text(tip)
                            .clicked()
                        {
                            self.insert_at_cursor(snip);
                        }
                    }
                });
            });
    }

    fn ui_find_bar(&mut self, ui: &mut Ui, p: Palette) {
        Frame::none()
            .fill(p.bg_toolbar)
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::symmetric(8.0, 5.0))
            .show(ui, |ui| {
                let mut changed = false;
                ui.horizontal(|ui| {
                    if ui.small_button("×").clicked() {
                        self.show_find = false;
                    }
                    ui.label("Find:");
                    let r = ui.add(
                        TextEdit::singleline(&mut self.find_query)
                            .desired_width(180.0)
                            .hint_text("Search text..."),
                    );
                    if r.changed() {
                        changed = true;
                    }
                    if ui.button("↓").on_hover_text("Next Match").clicked()
                        && !self.search_hits.is_empty()
                    {
                        let next = (self.current_hit_idx + 1) % self.search_hits.len();
                        self.jump_to_search_hit(next);
                    }
                    if ui.button("↑").on_hover_text("Previous Match").clicked()
                        && !self.search_hits.is_empty()
                    {
                        let prev = if self.current_hit_idx == 0 {
                            self.search_hits.len() - 1
                        } else {
                            self.current_hit_idx - 1
                        };
                        self.jump_to_search_hit(prev);
                    }
                    changed |= ui
                        .toggle_value(&mut self.find_case_sensitive, "cC")
                        .on_hover_text("Case sensitive")
                        .changed();
                    changed |= ui
                        .toggle_value(&mut self.find_whole_word, "word")
                        .on_hover_text("Whole word")
                        .changed();
                    changed |= ui
                        .toggle_value(&mut self.find_regex, "Reg")
                        .on_hover_text("Regular expression")
                        .changed();
                    if ui
                        .button("All")
                        .on_hover_text("Show all matches in Search Results")
                        .clicked()
                    {
                        self.recompute_search_hits();
                        self.show_bottom_panel = true;
                        self.bottom_tab = BottomTab::SearchResults;
                    }
                    let count_str = if self.find_query.is_empty() {
                        String::new()
                    } else if self.search_hits.is_empty() {
                        "0 matches".to_string()
                    } else {
                        format!("{} / {}", self.current_hit_idx + 1, self.search_hits.len())
                    };
                    ui.label(RichText::new(count_str).small().color(p.text_muted));
                });

                ui.horizontal(|ui| {
                    ui.add_space(22.0);
                    ui.label("Replace:");
                    ui.add(
                        TextEdit::singleline(&mut self.replace_query)
                            .desired_width(180.0)
                            .hint_text("Replacement..."),
                    );
                    if ui.button("Replace All").clicked() {
                        self.replace_all_in_current();
                    }
                });

                if changed {
                    self.recompute_search_hits();
                }
            });
    }

    fn ui_editor_area(&mut self, ui: &mut Ui, p: Palette) {
        Frame::none()
            .fill(p.bg_toolbar)
            .inner_margin(Margin::symmetric(6.0, 3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let mut close_idx: Option<usize> = None;
                    for idx in 0..self.docs.len() {
                        let is_active = idx == self.active_doc;
                        let title = if self.docs[idx].dirty {
                            format!("{} •", self.docs[idx].title)
                        } else {
                            self.docs[idx].title.clone()
                        };
                        Frame::none()
                            .fill(if is_active {
                                p.bg_tab_active
                            } else {
                                p.bg_tab_inactive
                            })
                            .stroke(Stroke::new(
                                1.0,
                                if is_active { p.accent } else { p.border },
                            ))
                            .rounding(Rounding::same(5.0))
                            .inner_margin(Margin::symmetric(8.0, 3.0))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if ui
                                        .add(
                                            egui::Label::new(
                                                RichText::new(title).size(14.5).strong().color(
                                                    if is_active {
                                                        p.text_primary
                                                    } else {
                                                        p.text_muted
                                                    },
                                                ),
                                            )
                                            .sense(egui::Sense::click()),
                                        )
                                        .clicked()
                                    {
                                        self.active_doc = idx;
                                    }
                                    if self.docs.len() > 1 && ui.small_button("×").clicked() {
                                        close_idx = Some(idx);
                                    }
                                });
                            });
                    }
                    if let Some(c) = close_idx {
                        self.docs.remove(c);
                        self.active_doc = self.active_doc.min(self.docs.len() - 1);
                    }
                    if ui.small_button("+").on_hover_text("New Tab").clicked() {
                        let n = self.docs.len() + 1;
                        self.new_tab(format!("untitled_{}.tex", n), String::new());
                    }
                });
            });

        if self.show_find {
            self.ui_find_bar(ui, p);
        }

        let mut line_diag: HashMap<usize, DiagSeverity> = HashMap::new();
        for d in self
            .current_doc()
            .analysis
            .diagnostics
            .iter()
            .chain(self.compiler_log_entries.iter())
        {
            if let Some(l) = d.line {
                let entry = line_diag.entry(l).or_insert(d.severity);
                if d.severity == DiagSeverity::Error {
                    *entry = DiagSeverity::Error;
                }
            }
        }

        let font_size = self.font_size;
        let word_wrap = self.word_wrap;
        let line_count = self.current_doc().content.lines().count().max(1);
        let active_line = self.current_doc().cursor_line;
        let bookmarks = self.current_doc().bookmarks.clone();
        let added_lines = if self.track_changes_enabled {
            self.current_doc().tracked_added_lines.clone()
        } else {
            BTreeSet::new()
        };
        let edited_lines = if self.track_changes_enabled {
            self.current_doc().tracked_edited_lines.clone()
        } else {
            BTreeSet::new()
        };
        let mut toggle_bm: Option<usize> = None;

        let avail_h = (ui.available_height() - 24.0).max(120.0);
        let editor_id = egui::Id::new("texforge_code_editor");
        let mut completion_candidate: Option<(usize, String, Vec<CompletionItem>)> = None;

        ScrollArea::both()
            .id_salt("editor_main_scroll")
            .max_height(avail_h)
            .show(ui, |ui| {
                let gutter_w = 50.0;
                let total_w = ui.available_width().max(320.0);
                let mut layouter = |ui: &Ui, text: &str, wrap_width: f32| {
                    let w = if word_wrap { wrap_width } else { f32::INFINITY };
                    let job = highlight_latex(text, font_size, w, p);
                    ui.fonts(|f| f.layout_job(job))
                };

                let prev_snapshot = self.current_doc().content.clone();
                let mut output_opt = None;

                Frame::none()
                    .inner_margin(Margin {
                        left: gutter_w + 8.0,
                        right: 6.0,
                        top: 4.0,
                        bottom: 4.0,
                    })
                    .show(ui, |ui| {
                        let min_edit_w = (total_w - gutter_w - 16.0).max(240.0);
                        let out = TextEdit::multiline(&mut self.current_doc_mut().content)
                            .id(editor_id)
                            .code_editor()
                            .frame(false)
                            .lock_focus(true)
                            .desired_width(min_edit_w)
                            .desired_rows(line_count.max(32))
                            .layouter(&mut layouter)
                            .show(ui);
                        output_opt = Some(out);
                    });

                if let Some(output) = output_opt {
                    let galley_pos = output.galley_pos;
                    let gutter_left = galley_pos.x - gutter_w - 8.0;
                    let editor_right = output.response.rect.right();
                    let gutter_rect = egui::Rect::from_min_max(
                        egui::pos2(
                            gutter_left,
                            output.response.rect.top().min(galley_pos.y) - 4.0,
                        ),
                        egui::pos2(
                            gutter_left + gutter_w,
                            output
                                .response
                                .rect
                                .bottom()
                                .max(galley_pos.y + output.galley.size().y)
                                + 8.0,
                        ),
                    );
                    let painter = ui.painter();
                    painter.rect_filled(gutter_rect, 0.0, p.bg_gutter);
                    painter.line_segment(
                        [gutter_rect.right_top(), gutter_rect.right_bottom()],
                        Stroke::new(1.0, p.border),
                    );

                    let added_bar = Color32::from_rgb(16, 185, 129);
                    let added_tint = Color32::from_rgba_unmultiplied(16, 185, 129, 26);
                    let edited_bar = Color32::from_rgb(37, 99, 235);
                    let edited_tint = Color32::from_rgba_unmultiplied(59, 130, 246, 22);

                    let mut logical_line = 1usize;
                    let mut is_first_row_of_line = true;
                    for row in &output.galley.rows {
                        let row_top = galley_pos.y + row.rect.top();
                        let row_bottom = galley_pos.y + row.rect.bottom();

                        // Simultaneous Change Tracking tint & gutter bar across all visual rows of added/edited lines
                        let is_added = added_lines.contains(&logical_line);
                        let is_edited = !is_added && edited_lines.contains(&logical_line);
                        if is_added || is_edited {
                            let tint = if is_added { added_tint } else { edited_tint };
                            let bar = if is_added { added_bar } else { edited_bar };
                            painter.rect_filled(
                                egui::Rect::from_min_max(
                                    egui::pos2(gutter_left + gutter_w + 1.0, row_top),
                                    egui::pos2(editor_right, row_bottom),
                                ),
                                0.0,
                                tint,
                            );
                            painter.rect_filled(
                                egui::Rect::from_min_max(
                                    egui::pos2(gutter_left + gutter_w - 3.5, row_top),
                                    egui::pos2(gutter_left + gutter_w, row_bottom),
                                ),
                                0.0,
                                bar,
                            );
                        }

                        if is_first_row_of_line {
                            let row_rect = egui::Rect::from_min_max(
                                egui::pos2(gutter_left, row_top),
                                egui::pos2(gutter_left + gutter_w - 4.0, row_bottom),
                            );

                            if logical_line == active_line {
                                painter.rect_filled(row_rect, 2.0, p.bg_active_line);
                            }

                            if let Some(sev) = line_diag.get(&logical_line) {
                                let col = match sev {
                                    DiagSeverity::Error => p.error,
                                    DiagSeverity::Warning => p.warning,
                                    DiagSeverity::BadBox => p.badbox,
                                };
                                painter.circle_filled(
                                    egui::pos2(row_rect.left() + 8.0, row_rect.center().y),
                                    3.5,
                                    col,
                                );
                            } else if bookmarks.contains(&logical_line) {
                                painter.rect_filled(
                                    egui::Rect::from_center_size(
                                        egui::pos2(row_rect.left() + 8.0, row_rect.center().y),
                                        egui::vec2(6.0, 9.0),
                                    ),
                                    1.5,
                                    p.accent,
                                );
                            }

                            let num_color = if is_added {
                                added_bar
                            } else if is_edited {
                                edited_bar
                            } else if logical_line == active_line {
                                p.text_primary
                            } else {
                                p.text_muted
                            };
                            painter.text(
                                egui::pos2(row_rect.right() - 4.0, row_rect.center().y),
                                egui::Align2::RIGHT_CENTER,
                                format!("{}", logical_line),
                                FontId::monospace(font_size * 0.86),
                                num_color,
                            );

                            if ui.input(|i| i.pointer.primary_clicked()) {
                                if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                                    if row_rect.contains(pos) {
                                        toggle_bm = Some(logical_line);
                                    }
                                }
                            }
                        }

                        if row.ends_with_newline {
                            logical_line += 1;
                            is_first_row_of_line = true;
                        } else {
                            is_first_row_of_line = false;
                        }
                    }

                    if let Some(target_char) = self.pending_jump_char.take() {
                        let mut state = output.state.clone();
                        let ccursor = egui::text::CCursor::new(target_char);
                        state
                            .cursor
                            .set_char_range(Some(egui::text::CCursorRange::one(ccursor)));
                        state.store(ui.ctx(), output.response.id);
                        output.response.request_focus();
                    } else if let Some(range) = output.cursor_range {
                        let idx = range.primary.ccursor.index;
                        if idx != self.current_doc().cursor_char {
                            self.current_doc_mut().update_cursor_pos_from_char(idx);
                        }
                    }

                    if output.response.changed() {
                        self.current_doc_mut().mark_edited(Some(prev_snapshot));
                        let cur = self.current_doc().cursor_char;
                        let labels = self.current_doc().analysis.labels.clone();
                        if compute_completions(&self.current_doc().content, cur, &labels).is_some()
                        {
                            self.show_completer = true;
                            self.completer_selected = 0;
                        } else {
                            self.show_completer = false;
                        }
                    }

                    if self.show_completer {
                        let cur = self.current_doc().cursor_char;
                        let labels = self.current_doc().analysis.labels.clone();
                        completion_candidate =
                            compute_completions(&self.current_doc().content, cur, &labels);
                    }
                }
            });

        if let Some(ln) = toggle_bm {
            let doc = self.current_doc_mut();
            if !doc.bookmarks.remove(&ln) {
                doc.bookmarks.insert(ln);
            }
        }

        if self.show_completer {
            if let Some((replace_start, _query, items)) = completion_candidate {
                let mut accepted: Option<String> = None;
                egui::Area::new(egui::Id::new("latex_completer_popup"))
                    .order(egui::Order::Foreground)
                    .fixed_pos(ui.min_rect().left_top() + egui::vec2(72.0, 96.0))
                    .show(ui.ctx(), |ui| {
                        Frame::popup(ui.style())
                            .fill(p.bg_panel)
                            .stroke(Stroke::new(1.0, p.accent))
                            .show(ui, |ui| {
                                ui.set_min_width(300.0);
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("LaTeX Completion")
                                            .small()
                                            .strong()
                                            .color(p.accent),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui.small_button("×").clicked() {
                                            self.show_completer = false;
                                        }
                                    });
                                });
                                ui.separator();
                                for (idx, item) in items.iter().enumerate() {
                                    let selected = idx == self.completer_selected;
                                    let resp = ui.selectable_label(
                                        selected,
                                        format!("{}   —   {}", item.display, item.detail),
                                    );
                                    if resp.clicked() {
                                        accepted = Some(item.insert.clone());
                                    }
                                }
                            });
                    });

                if let Some(insert_str) = accepted {
                    let prev = self.current_doc().content.clone();
                    let end_char = self.current_doc().cursor_char;
                    let start_byte = self
                        .current_doc()
                        .content
                        .char_indices()
                        .nth(replace_start)
                        .map(|(b, _)| b)
                        .unwrap_or(0);
                    let end_byte = self
                        .current_doc()
                        .content
                        .char_indices()
                        .nth(end_char)
                        .map(|(b, _)| b)
                        .unwrap_or(self.current_doc().content.len());
                    if start_byte <= end_byte {
                        self.current_doc_mut()
                            .content
                            .replace_range(start_byte..end_byte, &insert_str);
                        let new_cur = replace_start + insert_str.chars().count();
                        self.current_doc_mut().update_cursor_pos_from_char(new_cur);
                        self.current_doc_mut().mark_edited(Some(prev));
                        self.pending_jump_char = Some(new_cur);
                    }
                    self.show_completer = false;
                }
            }
        }

        Frame::none()
            .fill(p.bg_toolbar)
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::symmetric(10.0, 3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let doc = self.current_doc();
                    ui.label(
                        RichText::new(format!(
                            "Line: {}   Column: {}   |   INSERT   |   {} words",
                            doc.cursor_line, doc.cursor_col, doc.analysis.stats.words
                        ))
                        .small()
                        .color(p.text_muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let braces_ok = doc.analysis.stats.unmatched_braces == 0;
                        ui.label(
                            RichText::new(if braces_ok {
                                "Braces: OK"
                            } else {
                                "Braces: Unbalanced"
                            })
                            .small()
                            .color(if braces_ok { p.success } else { p.error }),
                        );
                    });
                });
            });
    }

    fn ui_bottom_panel(&mut self, ui: &mut Ui, p: Palette) {
        ui.horizontal(|ui| {
            for (tab, label) in [
                (BottomTab::Messages, "Messages"),
                (BottomTab::Log, "Log"),
                (BottomTab::Diagnostics, "Diagnostics"),
                (BottomTab::SearchResults, "Search Results"),
            ] {
                ui.selectable_value(&mut self.bottom_tab, tab, RichText::new(label).strong());
            }

            if matches!(self.bottom_tab, BottomTab::Log | BottomTab::Diagnostics) {
                ui.separator();
                ui.toggle_value(
                    &mut self.filter_errors,
                    RichText::new("● Errors").small().color(p.error),
                );
                ui.toggle_value(
                    &mut self.filter_warnings,
                    RichText::new("▲ Warnings").small().color(p.warning),
                );
                ui.toggle_value(
                    &mut self.filter_badbox,
                    RichText::new("■ Bad Boxes").small().color(p.badbox),
                );
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button("×").on_hover_text("Hide Bottom Panel").clicked() {
                    self.show_bottom_panel = false;
                }
                if self.bottom_tab == BottomTab::Messages && ui.small_button("Clear").clicked() {
                    self.messages_log.clear();
                }
            });
        });
        ui.separator();

        let mut jump_target: Option<(Option<usize>, usize)> = None;

        match self.bottom_tab {
            BottomTab::Messages => {
                ScrollArea::vertical()
                    .id_salt("messages_scroll")
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(&mut self.messages_log.as_str())
                                .font(FontId::monospace(14.0))
                                .frame(false)
                                .desired_width(f32::INFINITY),
                        );
                    });
            }
            BottomTab::Log | BottomTab::Diagnostics => {
                let entries: Vec<Diagnostic> = if self.bottom_tab == BottomTab::Log {
                    self.compiler_log_entries.clone()
                } else {
                    self.current_doc().analysis.diagnostics.clone()
                };
                let filtered: Vec<&Diagnostic> = entries
                    .iter()
                    .filter(|d| match d.severity {
                        DiagSeverity::Error => self.filter_errors,
                        DiagSeverity::Warning => self.filter_warnings,
                        DiagSeverity::BadBox => self.filter_badbox,
                    })
                    .collect();

                if filtered.is_empty() {
                    let msg = if self.bottom_tab == BottomTab::Log {
                        "No compiler log issues recorded yet. Press F5 to compile with Built-in pdfLaTeX."
                    } else {
                        "✓ No live LaTeX syntax or cross-reference issues detected in this document."
                    };
                    ui.add_space(6.0);
                    ui.label(RichText::new(msg).color(p.text_muted));
                } else {
                    ScrollArea::vertical().id_salt("log_table_scroll").show(ui, |ui| {
                        egui::Grid::new("diag_log_grid")
                            .num_columns(4)
                            .striped(true)
                            .spacing([14.0, 4.0])
                            .min_col_width(58.0)
                            .show(ui, |ui| {
                                ui.label(RichText::new("File").strong().small());
                                ui.label(RichText::new("Type").strong().small());
                                ui.label(RichText::new("Line").strong().small());
                                ui.label(RichText::new("Message").strong().small());
                                ui.end_row();

                                for d in filtered {
                                    let col = match d.severity {
                                        DiagSeverity::Error => p.error,
                                        DiagSeverity::Warning => p.warning,
                                        DiagSeverity::BadBox => p.badbox,
                                    };
                                    ui.label(RichText::new(&d.file).small().color(col));
                                    ui.label(
                                        RichText::new(d.severity.label()).small().strong().color(col),
                                    );
                                    let line_txt = d
                                        .line
                                        .map(|l| format!("line {}", l))
                                        .unwrap_or_else(|| "—".to_string());
                                    ui.label(RichText::new(line_txt).small().color(col));
                                    let resp = ui.selectable_label(
                                        false,
                                        RichText::new(&d.message).small().color(col),
                                    );
                                    if resp.clicked() {
                                        if let Some(l) = d.line {
                                            jump_target = Some((None, l));
                                        }
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                }
            }
            BottomTab::SearchResults => {
                if self.search_hits.is_empty() {
                    ui.label(
                        RichText::new("No search results. Open Find (Ctrl+F) and click 'All'.")
                            .color(p.text_muted),
                    );
                } else {
                    ScrollArea::vertical().id_salt("search_res_scroll").show(ui, |ui| {
                        for (idx, hit) in self.search_hits.clone().iter().enumerate() {
                            if ui
                                .selectable_label(
                                    idx == self.current_hit_idx,
                                    format!("{}:{}  —  {}", hit.file, hit.line, hit.preview),
                                )
                                .clicked()
                            {
                                jump_target = Some((Some(hit.doc_idx), hit.line));
                            }
                        }
                    });
                }
            }
        }

        if let Some((maybe_doc, line)) = jump_target {
            if let Some(d_idx) = maybe_doc {
                self.active_doc = d_idx;
            }
            self.jump_to_line(line);
        }
    }

    fn ui_preview_panel(&mut self, ui: &mut Ui, p: Palette) {
        // Preview toolbar with Mode Switcher + Select Color -> Activate Highlighter UX + Zoom + PDF Open
        Frame::none()
            .fill(p.bg_toolbar)
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::symmetric(8.0, 4.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for mode in [
                        PreviewMode::View,
                        PreviewMode::Annotate,
                        PreviewMode::LiveEdit,
                    ] {
                        let selected = self.preview_mode == mode;
                        let lbl = RichText::new(mode.label())
                            .small()
                            .strong()
                            .color(if selected { p.accent } else { p.text_primary });
                        if ui.selectable_label(selected, lbl).clicked() {
                            self.preview_mode = mode;
                            if mode != PreviewMode::Annotate {
                                self.pending_highlight_selection = None;
                            }
                        }
                    }

                    ui.separator();
                    if ui.small_button("−").on_hover_text("Zoom Out (÷√2)").clicked() {
                        self.preview_zoom = (self.preview_zoom / PREVIEW_ZOOM_STEP_FACTOR).max(50.0);
                    }
                    ui.label(RichText::new(format!("{:.0}%", self.preview_zoom)).small());
                    if ui.small_button("+").on_hover_text("Zoom In (×√2)").clicked() {
                        self.preview_zoom = (self.preview_zoom * PREVIEW_ZOOM_STEP_FACTOR).min(200.0);
                    }

                    if let Some(pdf_path) = self.current_doc().last_pdf.clone() {
                        ui.separator();
                        if ui
                            .small_button("Open PDF")
                            .on_hover_text(format!("Open {}", pdf_path.display()))
                            .clicked()
                        {
                            #[cfg(target_os = "windows")]
                            let _ = std::process::Command::new("cmd")
                                .args(["/C", "start", "", &pdf_path.to_string_lossy()])
                                .spawn();
                            #[cfg(target_os = "linux")]
                            let _ = std::process::Command::new("xdg-open")
                                .arg(&pdf_path)
                                .spawn();
                            #[cfg(target_os = "macos")]
                            let _ = std::process::Command::new("open")
                                .arg(&pdf_path)
                                .spawn();
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.small_button("×").on_hover_text("Hide Preview").clicked() {
                            self.show_preview = false;
                        }
                        let note_cnt = self.current_doc().annotations.len();
                        ui.toggle_value(
                            &mut self.show_pdf_notes,
                            RichText::new(format!("Notes ({})", note_cnt)).small(),
                        )
                        .on_hover_text("Show/Hide PDF highlights & pop-up notes");
                    });
                });

                // Always-accessible Highlighter bar: 1) Select Color -> 2) Activate Highlighter -> 3) Highlight text -> 4) Attach Note
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new("Color:").small().color(p.text_muted));
                    for hc in HighlightColor::ALL {
                        let selected = self.active_highlight_color == *hc;
                        let btn = egui::Button::new(
                            RichText::new(hc.name()).small().color(if selected {
                                Color32::WHITE
                            } else {
                                Color32::from_rgb(30, 35, 45)
                            }),
                        )
                        .fill(if selected {
                            hc.ui_accent()
                        } else {
                            hc.ui_fill()
                        })
                        .rounding(Rounding::same(4.0));
                        if ui
                            .add(btn)
                            .on_hover_text(format!("Step 1: Select {} highlight color", hc.name()))
                            .clicked()
                        {
                            self.active_highlight_color = *hc;
                        }
                    }

                    ui.separator();
                    let hl_active = self.preview_mode == PreviewMode::Annotate;
                    let hl_btn = egui::Button::new(
                        RichText::new(if hl_active {
                            "🖍 Highlighter: ON"
                        } else {
                            "🖍 Activate Highlighter"
                        })
                        .small()
                        .strong()
                        .color(if hl_active {
                            Color32::WHITE
                        } else {
                            p.text_primary
                        }),
                    )
                    .fill(if hl_active {
                        self.active_highlight_color.ui_accent()
                    } else {
                        p.bg_panel
                    })
                    .rounding(Rounding::same(4.0));
                    if ui
                        .add(hl_btn)
                        .on_hover_text(
                            "Step 2: Activate highlighter, then drag over any text portion on the PDF",
                        )
                        .clicked()
                    {
                        self.preview_mode = if hl_active {
                            self.pending_highlight_selection = None;
                            PreviewMode::View
                        } else {
                            self.show_pdf_notes = true;
                            PreviewMode::Annotate
                        };
                    }

                    if let Some(sel) = self.pending_highlight_selection.clone() {
                        let attach_btn = egui::Button::new(
                            RichText::new(format!(
                                "+ Attach Note (\"{}\")",
                                sel.excerpt.chars().take(18).collect::<String>()
                            ))
                            .small()
                            .strong()
                            .color(Color32::WHITE),
                        )
                        .fill(self.active_highlight_color.ui_accent())
                        .rounding(Rounding::same(4.0));
                        if ui.add(attach_btn).clicked() {
                            self.commit_pending_highlight_note();
                        }
                    }
                });
            });

        // Paper desk area
        let blocks = self.current_doc().preview_blocks.clone();
        let active_line = self.current_doc().cursor_line;
        let zoom = self.preview_zoom;
        let annotations = self.current_doc().annotations.clone();
        let open_popup = self.current_doc().open_popup_note_id;
        let added_lines = if self.track_changes_enabled {
            self.current_doc().tracked_added_lines.clone()
        } else {
            BTreeSet::new()
        };
        let edited_lines = if self.track_changes_enabled {
            self.current_doc().tracked_edited_lines.clone()
        } else {
            BTreeSet::new()
        };

        let mut interaction = crate::preview::PreviewInteraction::default();
        Frame::none().fill(p.bg_preview_desk).show(ui, |ui| {
            let h = (ui.available_height() - 26.0).max(120.0);
            ScrollArea::both()
                .id_salt("preview_paper_scroll")
                .max_height(h)
                .show(ui, |ui| {
                    interaction = render_preview_sheet(
                        ui,
                        &blocks,
                        zoom,
                        active_line,
                        self.preview_mode,
                        self.active_highlight_color,
                        self.pending_highlight_selection.as_ref(),
                        &annotations,
                        open_popup,
                        self.show_pdf_notes,
                        &added_lines,
                        &edited_lines,
                        p,
                    );
                });
        });

        // Preview footer bar
        let page_count = self.current_doc().pdf_page_count;
        Frame::none()
            .fill(p.bg_toolbar)
            .stroke(Stroke::new(1.0, p.border))
            .inner_margin(Margin::symmetric(8.0, 3.0))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let hint = match self.preview_mode {
                        PreviewMode::View => {
                            format!(
                                "Page 1 of {}  •  Click text to Sync  •  Click Note pin for pop-up",
                                page_count
                            )
                        }
                        PreviewMode::Annotate => {
                            "Select color → Drag over text portion → Click '+ Attach Note' (LaTeX untouched)"
                                .to_string()
                        }
                        PreviewMode::LiveEdit => {
                            "Live Preview Editing  •  Changes tracked simultaneously in both views"
                                .to_string()
                        }
                    };
                    ui.label(RichText::new(hint).small().color(p.text_muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add(
                            egui::Slider::new(&mut self.preview_zoom, 50.0..=200.0)
                                .show_value(false)
                                .trailing_fill(true),
                        );
                    });
                });
            });

        // Apply preview interactions
        if let Some(line) = interaction.clicked_sync_line {
            self.jump_to_line(line);
            self.sync_highlight_until = Some(Instant::now());
            self.status_message = format!("Inverse sync → line {}", line);
        }
        if let Some(edit_action) = interaction.live_edit {
            self.apply_live_edit(edit_action);
        }
        if let Some(sel) = interaction.selected_portion {
            self.pending_highlight_selection = Some(sel);
        }
        if interaction.clear_pending_selection {
            self.pending_highlight_selection = None;
        }
        if interaction.commit_pending_note {
            self.commit_pending_highlight_note();
        }
        if let Some(new_open) = interaction.open_popup_note_id {
            self.current_doc_mut().open_popup_note_id = new_open;
        }
        if let Some(del_id) = interaction.delete_note_id {
            let doc = self.current_doc_mut();
            doc.annotations.retain(|a| a.id != del_id);
            if doc.open_popup_note_id == Some(del_id) {
                doc.open_popup_note_id = None;
            }
            if let Some(path) = doc.path.clone() {
                let notes = doc.annotations.clone();
                save_sidecar_notes(&path, &notes);
            }
            self.status_message = format!("Removed PDF note #{}", del_id);
        } else if let Some((nid, comment, color)) = interaction.update_note {
            let doc = self.current_doc_mut();
            if let Some(note) = doc.annotations.iter_mut().find(|a| a.id == nid) {
                note.comment = comment;
                note.color = color;
            }
            if let Some(path) = doc.path.clone() {
                let notes = doc.annotations.clone();
                save_sidecar_notes(&path, &notes);
            }
        }
        if let Some(t) = self.sync_highlight_until {
            if t.elapsed().as_millis() >= PREVIEW_HIGHLIGHT_DURATION_MS {
                self.sync_highlight_until = None;
            }
        }
    }

    fn commit_pending_highlight_note(&mut self) {
        let Some(sel) = self.pending_highlight_selection.take() else {
            return;
        };
        let color = self.active_highlight_color;
        let doc = self.current_doc_mut();
        let id = doc.next_annotation_id;
        doc.next_annotation_id += 1;
        doc.annotations.push(PdfAnnotation {
            id,
            block_index: sel.block_index,
            anchor_line: sel.anchor_line,
            char_start: sel.char_start,
            char_end: sel.char_end,
            excerpt: sel.excerpt.clone(),
            color,
            comment: String::new(),
            author: "You".to_string(),
        });
        doc.open_popup_note_id = Some(id);
        if let Some(path) = doc.path.clone() {
            let notes = doc.annotations.clone();
            save_sidecar_notes(&path, &notes);
        }
        self.status_message = format!(
            "Highlighted \"{}\" & attached PDF Note #{} (LaTeX untouched)",
            sel.excerpt.chars().take(24).collect::<String>(),
            id
        );
    }

    fn ui_status_bar(&mut self, ui: &mut Ui, p: Palette) {
        ui.horizontal(|ui| {
            ui.toggle_value(&mut self.show_sidepanel, RichText::new("Side").small())
                .on_hover_text("Toggle Sidepanel");
            ui.toggle_value(&mut self.show_bottom_panel, RichText::new("Log").small())
                .on_hover_text("Toggle Bottom Panel");
            ui.toggle_value(&mut self.show_preview, RichText::new("Preview").small())
                .on_hover_text("Toggle Preview Panel");
            ui.separator();
            ui.label(RichText::new(&self.status_message).small().color(p.text_primary));

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new("UTF-8").small().color(p.text_muted));
                ui.separator();
                ui.label(RichText::new("en_US").small().color(p.text_muted));
                ui.separator();
                ui.label(
                    RichText::new(format!("Compiler: {}", self.compiler.label()))
                        .small()
                        .color(p.text_muted),
                );
                ui.separator();
                ui.label(
                    RichText::new(format!(
                        "Ln {}, Col {}",
                        self.current_doc().cursor_line,
                        self.current_doc().cursor_col
                    ))
                    .small()
                    .color(p.text_muted),
                );
            });
        });
    }

    fn ui_modals(&mut self, ctx: &egui::Context) {
        if let Some(doc) = self.quick_start.show(ctx) {
            let title = if self.quick_start.title.trim().is_empty() {
                "quickstart.tex".to_string()
            } else {
                let slug: String = self
                    .quick_start
                    .title
                    .chars()
                    .filter(|c| c.is_alphanumeric() || *c == ' ')
                    .collect::<String>()
                    .trim()
                    .replace(' ', "_")
                    .to_lowercase();
                format!(
                    "{}.tex",
                    if slug.is_empty() { "quickstart" } else { &slug }
                )
            };
            self.new_tab(title, doc);
        }

        if let Some(tbl) = self.table_wizard.show(ctx) {
            self.insert_at_cursor(&tbl);
        }

        if let Some(mat) = self.matrix_wizard.show(ctx) {
            self.insert_at_cursor(&mat);
        }

        if self.show_goto_line {
            let mut open = self.show_goto_line;
            egui::Window::new("Go to Line")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Line number:");
                        let r = ui.text_edit_singleline(&mut self.goto_line_input);
                        if ui.button("Jump").clicked()
                            || (r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
                        {
                            if let Ok(n) = self.goto_line_input.trim().parse::<usize>() {
                                self.jump_to_line(n.max(1));
                                self.show_goto_line = false;
                            }
                        }
                    });
                });
            self.show_goto_line = open && self.show_goto_line;
        }

        if self.show_shortcuts_modal {
            let mut open = self.show_shortcuts_modal;
            egui::Window::new("Keyboard Shortcuts")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::Grid::new("sc_grid")
                        .num_columns(2)
                        .spacing([20.0, 6.0])
                        .show(ui, |ui| {
                            for (k, v) in [
                                ("F5", "Build & View PDF (Built-in pdfLaTeX)"),
                                ("F6", "Compile PDF"),
                                ("F7", "Toggle Preview Pane"),
                                ("F8", "Run Bibliography (BibTeX / Biber)"),
                                ("Ctrl + S", "Save Document (+ PDF Notes sidecar)"),
                                ("Ctrl + O / N", "Open / New Document"),
                                ("Ctrl + F / R", "Find & Replace"),
                                ("Ctrl + G", "Go to Line"),
                                ("Ctrl + T / U", "Comment / Uncomment Line"),
                                ("Ctrl + Space", "Trigger LaTeX Autocomplete"),
                                ("Ctrl + + / - / Wheel", "Zoom Editor Font Size"),
                            ] {
                                ui.label(RichText::new(k).strong().monospace());
                                ui.label(v);
                                ui.end_row();
                            }
                        });
                });
            self.show_shortcuts_modal = open;
        }

        if self.show_about_modal {
            let mut open = self.show_about_modal;
            egui::Window::new("About TexForge")
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new("TexForge — Modern Rust LaTeX Studio")
                            .strong()
                            .size(15.0),
                    );
                    ui.add_space(4.0);
                    ui.label("Includes a bundled pure-Rust pdfLaTeX PDF 1.4 compiler, non-destructive PDF highlights & pop-up comments, and Live Preview editing with simultaneous change tracking across both views.");
                });
            self.show_about_modal = open;
        }
    }
}

fn replace_first_braced_arg(line: &str, cmd: &str, new_val: &str) -> String {
    if let Some(pos) = line.find(cmd) {
        let after = &line[pos + cmd.len()..];
        if let Some(open) = after.find('{') {
            let mut depth = 0usize;
            for (idx, ch) in after[open..].char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            let start = pos + cmd.len() + open + 1;
                            let end = pos + cmd.len() + open + idx;
                            return format!("{}{}{}", &line[..start], new_val, &line[end..]);
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    line.to_string()
}

impl eframe::App for TexForgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.theme.apply_visuals(ctx);
        let p = self.theme.palette();

        self.poll_build();
        self.handle_shortcuts(ctx);
        self.current_doc_mut().ensure_analyzed();

        egui::TopBottomPanel::top("top_chrome")
            .frame(
                Frame::none()
                    .fill(p.bg_toolbar)
                    .inner_margin(Margin::symmetric(6.0, 4.0)),
            )
            .show(ctx, |ui| {
                self.ui_menu_bar(ui);
                ui.separator();
                self.ui_main_toolbar(ui, p);
            });

        egui::TopBottomPanel::bottom("global_status_bar")
            .frame(
                Frame::none()
                    .fill(p.bg_toolbar)
                    .stroke(Stroke::new(1.0, p.border))
                    .inner_margin(Margin::symmetric(8.0, 3.0)),
            )
            .show(ctx, |ui| {
                self.ui_status_bar(ui, p);
            });

        if self.show_sidepanel {
            egui::SidePanel::left("left_sidepanel")
                .resizable(true)
                .default_width(235.0)
                .width_range(190.0..=360.0)
                .frame(
                    Frame::none()
                        .fill(p.bg_panel)
                        .stroke(Stroke::new(1.0, p.border))
                        .inner_margin(Margin::same(4.0)),
                )
                .show(ctx, |ui| {
                    self.ui_sidepanel(ui, p);
                });
        }

        if self.show_preview {
            let screen_w = ctx.screen_rect().width().max(900.0);
            let max_preview_w = (screen_w * 0.65).max(360.0);
            self.preview_panel_width = self.preview_panel_width.clamp(300.0, max_preview_w);

            egui::SidePanel::right("right_preview_panel")
                .resizable(false)
                .exact_width(self.preview_panel_width)
                .frame(
                    Frame::none()
                        .fill(p.bg_preview_desk)
                        .stroke(Stroke::new(1.0, p.border)),
                )
                .show(ctx, |ui| {
                    self.ui_preview_panel(ui, p);
                });

            // Flicker-free custom split-view divider with a smooth rounded-edge grab handle rectangle
            egui::SidePanel::right("pdf_tex_split_handle")
                .resizable(false)
                .exact_width(12.0)
                .frame(Frame::none().fill(p.bg_toolbar))
                .show(ctx, |ui| {
                    let strip = ui.max_rect();
                    let resp = ui.interact(
                        strip,
                        egui::Id::new("pdf_tex_split_drag"),
                        egui::Sense::drag(),
                    );
                    if resp.dragged() {
                        self.preview_panel_width =
                            (self.preview_panel_width - resp.drag_delta().x)
                                .clamp(300.0, max_preview_w);
                    }
                    let is_active = resp.hovered() || resp.dragged();
                    if is_active {
                        ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
                    }

                    let painter = ui.painter();
                    // Subtle hairline edges
                    painter.line_segment(
                        [strip.left_top(), strip.left_bottom()],
                        Stroke::new(1.0, p.border),
                    );
                    painter.line_segment(
                        [strip.right_top(), strip.right_bottom()],
                        Stroke::new(1.0, p.border),
                    );

                    // Small centered rounded-edge grab rectangle ("pill")
                    let pill_rect = egui::Rect::from_center_size(
                        strip.center(),
                        egui::vec2(6.0, 48.0),
                    );
                    let pill_fill = if resp.dragged() {
                        p.accent
                    } else if resp.hovered() {
                        p.accent_soft
                    } else {
                        p.border
                    };
                    let pill_stroke = if is_active {
                        Stroke::new(1.0, p.accent)
                    } else {
                        Stroke::new(1.0, p.text_muted.linear_multiply(0.45))
                    };
                    painter.rect(pill_rect, Rounding::same(3.0), pill_fill, pill_stroke);

                    // Three tiny grip dots inside the rounded handle
                    let dot_col = if resp.dragged() {
                        Color32::WHITE
                    } else if resp.hovered() {
                        p.accent
                    } else {
                        p.text_muted
                    };
                    for dy in [-8.0, 0.0, 8.0] {
                        painter.circle_filled(
                            egui::pos2(pill_rect.center().x, pill_rect.center().y + dy),
                            1.1,
                            dot_col,
                        );
                    }
                    resp.on_hover_text("Drag to resize LaTeX / PDF split view");
                });
        }

        if self.show_bottom_panel {
            egui::TopBottomPanel::bottom("bottom_dock_panel")
                .resizable(true)
                .default_height(165.0)
                .height_range(100.0..=360.0)
                .frame(
                    Frame::none()
                        .fill(p.bg_panel)
                        .stroke(Stroke::new(1.0, p.border))
                        .inner_margin(Margin::symmetric(8.0, 5.0)),
                )
                .show(ctx, |ui| {
                    self.ui_bottom_panel(ui, p);
                });
        }

        egui::CentralPanel::default()
            .frame(Frame::none().fill(p.bg_editor))
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    self.ui_central_format_strip(ui, p);
                    ui.vertical(|ui| {
                        self.ui_editor_area(ui, p);
                    });
                });
            });

        self.ui_modals(ctx);
        self.handle_screenshot_mode(ctx);
    }
}
