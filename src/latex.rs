use std::collections::{HashMap, HashSet};

use egui::text::LayoutJob;
use egui::{FontId, TextFormat};

use crate::theme::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagSeverity {
    Error,
    Warning,
    BadBox,
}

impl DiagSeverity {
    pub fn label(self) -> &'static str {
        match self {
            DiagSeverity::Error => "error",
            DiagSeverity::Warning => "warning",
            DiagSeverity::BadBox => "bad box",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub file: String,
    pub severity: DiagSeverity,
    pub line: Option<usize>, // 1-based
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct SectionItem {
    pub level: u8, // 0=part, 1=chapter, 2=section, 3=subsection, 4=subsubsection, 5=paragraph
    pub number: String,
    pub title: String,
    pub line: usize, // 1-based
    pub is_appendix: bool,
}

#[derive(Clone, Debug)]
pub struct LabelItem {
    pub name: String,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct TodoItem {
    pub text: String,
    pub line: usize,
}

#[derive(Clone, Debug)]
pub struct IncludeItem {
    pub path: String,
    pub line: usize,
}

#[derive(Clone, Debug, Default)]
pub struct DocumentStats {
    pub words: usize,
    pub chars: usize,
    pub lines: usize,
    pub sections: usize,
    pub equations: usize,
    pub labels: usize,
    pub citations: usize,
    pub unmatched_braces: i32,
}

#[derive(Clone, Debug, Default)]
pub struct DocumentAnalysis {
    pub sections: Vec<SectionItem>,
    pub labels: Vec<LabelItem>,
    pub todos: Vec<TodoItem>,
    pub includes: Vec<IncludeItem>,
    pub diagnostics: Vec<Diagnostic>,
    pub stats: DocumentStats,
}

#[derive(Clone, Debug)]
pub struct CompletionItem {
    pub insert: String,
    pub display: String,
    pub detail: String,
}

pub const BUILTIN_COMPLETIONS: &[(&str, &str)] = &[
    (r"\documentclass[10pt,a4paper]{article}", "Document class declaration"),
    (r"\usepackage{amsmath}", "AMS math environments & commands"),
    (r"\usepackage{amssymb}", "AMS math symbols"),
    (r"\usepackage{graphicx}", "Include graphics & figures"),
    (r"\usepackage{hyperref}", "Clickable cross-references & URLs"),
    (r"\usepackage{geometry}", "Page margin & geometry setup"),
    (r"\usepackage{booktabs}", "Publication-quality table rules"),
    (r"\begin{document}", "Start document body"),
    (r"\end{document}", "End document body"),
    (r"\begin{abstract}", "Abstract environment"),
    (r"\begin{equation}", "Numbered display equation"),
    (r"\begin{align}", "Multi-line aligned equations"),
    (r"\begin{itemize}", "Bulleted list"),
    (r"\begin{enumerate}", "Numbered list"),
    (r"\begin{figure}[htbp]", "Floating figure environment"),
    (r"\begin{table}[htbp]", "Floating table environment"),
    (r"\begin{tabular}{lcc}", "Tabular grid"),
    (r"\begin{pmatrix}", "Parenthesized matrix"),
    (r"\begin{bmatrix}", "Bracketed matrix"),
    (r"\begin{theorem}", "Theorem environment"),
    (r"\begin{proof}", "Proof environment"),
    (r"\begin{frame}", "Beamer presentation slide"),
    (r"\section{}", "Top-level numbered section"),
    (r"\subsection{}", "Subsection heading"),
    (r"\subsubsection{}", "Sub-subsection heading"),
    (r"\chapter{}", "Chapter heading"),
    (r"\paragraph{}", "Run-in paragraph heading"),
    (r"\title{}", "Document title"),
    (r"\author{}", "Document author"),
    (r"\date{\today}", "Document date"),
    (r"\maketitle", "Render title block"),
    (r"\tableofcontents", "Insert table of contents"),
    (r"\label{}", "Define cross-reference label"),
    (r"\ref{}", "Reference a label"),
    (r"\eqref{}", "Reference an equation label in parentheses"),
    (r"\cite{}", "Cite a bibliography entry"),
    (r"\textbf{}", "Bold text"),
    (r"\textit{}", "Italic text"),
    (r"\underline{}", "Underlined text"),
    (r"\texttt{}", "Monospace text"),
    (r"\emph{}", "Emphasized text"),
    (r"\footnote{}", "Insert footnote"),
    (r"\includegraphics[width=0.8\linewidth]{}", "Insert image"),
    (r"\caption{}", "Figure or table caption"),
    (r"\centering", "Center contents"),
    (r"\item ", "List item"),
    (r"\frac{}{}", "Fraction numerator/denominator"),
    (r"\sqrt{}", "Square root"),
    (r"\sum_{i=1}^{n}", "Summation"),
    (r"\int_{a}^{b}", "Definite integral"),
    (r"\lim_{x \to \infty}", "Limit expression"),
    (r"\left(  \right)", "Auto-sized parentheses"),
    (r"\left[  \right]", "Auto-sized brackets"),
    (r"\bibliography{}", "Bibliography file"),
    (r"\bibliographystyle{plain}", "Bibliography style"),
    (r"\include{}", "Include external .tex file"),
    (r"\input{}", "Input external .tex fragment"),
    (r"\newcommand{}{}", "Define custom macro"),
    (r"\appendix", "Begin appendix sectioning"),
    (r"\newpage", "Start a new page"),
    (r"\hline", "Horizontal table rule"),
    (r"\toprule", "Booktabs top rule"),
    (r"\midrule", "Booktabs middle rule"),
    (r"\bottomrule", "Booktabs bottom rule"),
];

pub fn strip_comment(line: &str) -> (&str, Option<&str>) {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' {
            i += 2;
            continue;
        }
        if bytes[i] == b'%' {
            return (&line[..i], Some(&line[i + 1..]));
        }
        i += 1;
    }
    (line, None)
}

pub fn extract_braced_arg(s: &str) -> Option<&str> {
    let s = s.trim_start();
    // Skip optional [..]
    let s = if s.starts_with('[') {
        if let Some(end) = s.find(']') {
            s[end + 1..].trim_start()
        } else {
            s
        }
    } else {
        s
    };
    if !s.starts_with('{') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, ch) in s.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&s[1..idx]);
                }
            }
            _ => {}
        }
    }
    None
}

pub fn analyze_document(source: &str, filename: &str) -> DocumentAnalysis {
    let mut analysis = DocumentAnalysis::default();
    analysis.stats.chars = source.chars().count();
    analysis.stats.lines = source.lines().count().max(1);

    let mut sec_num = 0usize;
    let mut subsec_num = 0usize;
    let mut subsub_num = 0usize;
    let mut chap_num = 0usize;
    let mut in_appendix = false;
    let mut in_document = false;
    let mut saw_begin_doc = false;
    let mut saw_end_doc = false;

    let mut env_stack: Vec<(String, usize)> = Vec::new();
    let mut label_counts: HashMap<String, usize> = HashMap::new();
    let mut ref_usages: Vec<(String, usize)> = Vec::new();
    let mut brace_balance: i32 = 0;

    for (idx, raw_line) in source.lines().enumerate() {
        let line_no = idx + 1;
        let (code, comment) = strip_comment(raw_line);

        if let Some(cmt) = comment {
            let trimmed = cmt.trim();
            let upper = trimmed.to_ascii_uppercase();
            if upper.starts_with("TODO") || upper.starts_with("FIXME") || upper.contains("TODO:") {
                analysis.todos.push(TodoItem {
                    text: trimmed.to_string(),
                    line: line_no,
                });
            }
        }

        // Brace balance (ignoring escaped \{ and \})
        let chars: Vec<char> = code.chars().collect();
        let mut ci = 0;
        while ci < chars.len() {
            if chars[ci] == '\\' {
                ci += 2;
                continue;
            }
            match chars[ci] {
                '{' => brace_balance += 1,
                '}' => {
                    brace_balance -= 1;
                    if brace_balance < 0 {
                        analysis.diagnostics.push(Diagnostic {
                            file: filename.to_string(),
                            severity: DiagSeverity::Error,
                            line: Some(line_no),
                            message: "Unexpected closing brace '}' without matching '{'".to_string(),
                        });
                        brace_balance = 0;
                    }
                }
                _ => {}
            }
            ci += 1;
        }

        // Appendix detection
        if code.contains(r"\appendix") {
            in_appendix = true;
            sec_num = 0;
            subsec_num = 0;
            subsub_num = 0;
        }

        // Scan commands on this line
        let mut search_from = 0;
        while let Some(rel) = code[search_from..].find('\\') {
            let start = search_from + rel;
            let rest = &code[start + 1..];
            let cmd_len = rest
                .chars()
                .take_while(|c| c.is_ascii_alphabetic() || *c == '*')
                .map(|c| c.len_utf8())
                .sum::<usize>();
            if cmd_len == 0 {
                search_from = start + 1;
                continue;
            }
            let cmd = &rest[..cmd_len];
            let after = &rest[cmd_len..];
            search_from = start + 1 + cmd_len;

            match cmd {
                "part" | "part*" | "chapter" | "chapter*" | "section" | "section*"
                | "subsection" | "subsection*" | "subsubsection" | "subsubsection*"
                | "paragraph" | "paragraph*" => {
                    if let Some(title) = extract_braced_arg(after) {
                        let starred = cmd.ends_with('*');
                        let base = cmd.trim_end_matches('*');
                        let (level, number) = match base {
                            "part" => (0, String::new()),
                            "chapter" => {
                                if !starred {
                                    chap_num += 1;
                                    sec_num = 0;
                                    subsec_num = 0;
                                    (1, format!("{}", chap_num))
                                } else {
                                    (1, String::new())
                                }
                            }
                            "section" => {
                                if !starred {
                                    sec_num += 1;
                                    subsec_num = 0;
                                    subsub_num = 0;
                                    let num = if in_appendix {
                                        let ch = (b'A' + ((sec_num - 1) % 26) as u8) as char;
                                        ch.to_string()
                                    } else {
                                        format!("{}", sec_num)
                                    };
                                    (2, num)
                                } else {
                                    (2, String::new())
                                }
                            }
                            "subsection" => {
                                if !starred {
                                    subsec_num += 1;
                                    subsub_num = 0;
                                    let prefix = if in_appendix {
                                        let ch = (b'A' + (sec_num.saturating_sub(1) % 26) as u8) as char;
                                        ch.to_string()
                                    } else {
                                        format!("{}", sec_num)
                                    };
                                    (3, format!("{}.{}", prefix, subsec_num))
                                } else {
                                    (3, String::new())
                                }
                            }
                            "subsubsection" => {
                                if !starred {
                                    subsub_num += 1;
                                    (4, format!("{}.{}.{}", sec_num, subsec_num, subsub_num))
                                } else {
                                    (4, String::new())
                                }
                            }
                            _ => (5, String::new()),
                        };
                        analysis.sections.push(SectionItem {
                            level,
                            number,
                            title: title.trim().to_string(),
                            line: line_no,
                            is_appendix: in_appendix,
                        });
                    }
                }
                "label" => {
                    if let Some(lbl) = extract_braced_arg(after) {
                        let name = lbl.trim().to_string();
                        if !name.is_empty() {
                            let cnt = label_counts.entry(name.clone()).or_insert(0);
                            *cnt += 1;
                            if *cnt > 1 {
                                analysis.diagnostics.push(Diagnostic {
                                    file: filename.to_string(),
                                    severity: DiagSeverity::Warning,
                                    line: Some(line_no),
                                    message: format!("Duplicate label '{}'", name),
                                });
                            }
                            analysis.labels.push(LabelItem { name, line: line_no });
                        }
                    }
                }
                "ref" | "eqref" | "pageref" | "autoref" => {
                    if let Some(target) = extract_braced_arg(after) {
                        let name = target.trim().to_string();
                        if !name.is_empty() {
                            ref_usages.push((name, line_no));
                        }
                    }
                }
                "cite" | "citep" | "citet" | "autocite" => {
                    if let Some(keys) = extract_braced_arg(after) {
                        analysis.stats.citations += keys.split(',').filter(|k| !k.trim().is_empty()).count();
                    }
                }
                "include" | "input" | "bibliography" => {
                    if let Some(path) = extract_braced_arg(after) {
                        analysis.includes.push(IncludeItem {
                            path: path.trim().to_string(),
                            line: line_no,
                        });
                    }
                }
                "begin" => {
                    if let Some(env) = extract_braced_arg(after) {
                        let env = env.trim().to_string();
                        if env == "document" {
                            saw_begin_doc = true;
                            in_document = true;
                        }
                        if matches!(
                            env.as_str(),
                            "equation" | "equation*" | "align" | "align*" | "gather" | "gather*"
                        ) {
                            analysis.stats.equations += 1;
                        }
                        env_stack.push((env, line_no));
                    }
                }
                "end" => {
                    if let Some(env) = extract_braced_arg(after) {
                        let env = env.trim().to_string();
                        if env == "document" {
                            saw_end_doc = true;
                            in_document = false;
                        }
                        if let Some((open_env, open_line)) = env_stack.pop() {
                            if open_env != env {
                                analysis.diagnostics.push(Diagnostic {
                                    file: filename.to_string(),
                                    severity: DiagSeverity::Error,
                                    line: Some(line_no),
                                    message: format!(
                                        "Environment mismatch: \\begin{{{}}} (line {}) closed by \\end{{{}}}",
                                        open_env, open_line, env
                                    ),
                                });
                            }
                        } else {
                            analysis.diagnostics.push(Diagnostic {
                                file: filename.to_string(),
                                severity: DiagSeverity::Error,
                                line: Some(line_no),
                                message: format!("Unexpected \\end{{{}}} without matching \\begin", env),
                            });
                        }
                    }
                }
                _ => {}
            }
        }

        // Count prose words inside document (or all lines if no \begin{document})
        if in_document || !saw_begin_doc {
            let mut in_cmd = false;
            let mut in_word = false;
            for ch in code.chars() {
                if ch == '\\' {
                    in_cmd = true;
                    in_word = false;
                    continue;
                }
                if in_cmd {
                    if !ch.is_ascii_alphabetic() {
                        in_cmd = false;
                    } else {
                        continue;
                    }
                }
                if ch.is_alphanumeric() {
                    if !in_word {
                        analysis.stats.words += 1;
                        in_word = true;
                    }
                } else {
                    in_word = false;
                }
            }
        }
    }

    // Check unclosed environments
    for (env, open_line) in env_stack {
        analysis.diagnostics.push(Diagnostic {
            file: filename.to_string(),
            severity: DiagSeverity::Error,
            line: Some(open_line),
            message: format!("Unclosed environment \\begin{{{}}}", env),
        });
    }

    if brace_balance > 0 {
        analysis.diagnostics.push(Diagnostic {
            file: filename.to_string(),
            severity: DiagSeverity::Error,
            line: Some(analysis.stats.lines),
            message: format!("{} unclosed opening brace(s) '{{'", brace_balance),
        });
    }

    if saw_begin_doc && !saw_end_doc {
        analysis.diagnostics.push(Diagnostic {
            file: filename.to_string(),
            severity: DiagSeverity::Warning,
            line: Some(analysis.stats.lines),
            message: "Missing \\end{document}".to_string(),
        });
    }

    // Check undefined \ref targets
    let defined_labels: HashSet<&str> = analysis.labels.iter().map(|l| l.name.as_str()).collect();
    for (target, line_no) in ref_usages {
        if !defined_labels.contains(target.as_str()) {
            analysis.diagnostics.push(Diagnostic {
                file: filename.to_string(),
                severity: DiagSeverity::Warning,
                line: Some(line_no),
                message: format!("Reference '{}' is undefined in this document", target),
            });
        }
    }

    analysis.stats.sections = analysis.sections.len();
    analysis.stats.labels = analysis.labels.len();
    analysis.stats.unmatched_braces = brace_balance;

    analysis
}

/// Fast single-pass LaTeX syntax highlighter producing an egui LayoutJob.
pub fn highlight_latex(text: &str, font_size: f32, wrap_width: f32, p: Palette) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;

    let mono = FontId::monospace(font_size);
    let fmt = |color: egui::Color32| TextFormat {
        font_id: mono.clone(),
        color,
        ..Default::default()
    };

    let mut in_math = false;
    let mut in_display_math = false;
    let mut in_math_env = false;

    for (line_idx, line) in text.split('\n').enumerate() {
        if line_idx > 0 {
            job.append("\n", 0.0, fmt(p.syn_text));
        }

        let bytes = line.as_bytes();
        let len = bytes.len();
        let mut i = 0;

        while i < len {
            let b = bytes[i];

            // Comment
            if b == b'%' {
                let rest = &line[i..];
                let upper = rest.to_ascii_uppercase();
                if upper.contains("TODO") || upper.contains("FIXME") {
                    job.append(
                        rest,
                        0.0,
                        TextFormat {
                            font_id: mono.clone(),
                            color: p.syn_todo_fg,
                            background: p.syn_todo_bg,
                            ..Default::default()
                        },
                    );
                } else {
                    job.append(
                        rest,
                        0.0,
                        TextFormat {
                            font_id: mono.clone(),
                            color: p.syn_comment,
                            italics: true,
                            ..Default::default()
                        },
                    );
                }
                break;
            }

            // Dollar math delimiters
            if b == b'$' {
                if i + 1 < len && bytes[i + 1] == b'$' {
                    in_display_math = !in_display_math;
                    job.append("$$", 0.0, fmt(p.syn_math));
                    i += 2;
                    continue;
                } else {
                    in_math = !in_math;
                    job.append("$", 0.0, fmt(p.syn_math));
                    i += 1;
                    continue;
                }
            }

            // LaTeX command
            if b == b'\\' {
                if i + 1 < len {
                    let next = bytes[i + 1];
                    if next == b'[' {
                        in_display_math = true;
                        job.append(r"\[", 0.0, fmt(p.syn_math));
                        i += 2;
                        continue;
                    }
                    if next == b']' {
                        in_display_math = false;
                        job.append(r"\]", 0.0, fmt(p.syn_math));
                        i += 2;
                        continue;
                    }
                    if !next.is_ascii_alphabetic() {
                        // Single-char escaped sequence like \\, \%, \{, \$
                        let end = (i + 2).min(len);
                        let color = if in_math || in_display_math || in_math_env {
                            p.syn_math
                        } else {
                            p.syn_keyword
                        };
                        job.append(&line[i..end], 0.0, fmt(color));
                        i = end;
                        continue;
                    }
                }

                let start = i;
                i += 1;
                while i < len && (bytes[i].is_ascii_alphabetic() || bytes[i] == b'*') {
                    i += 1;
                }
                let cmd = &line[start..i];
                let is_structure = matches!(
                    cmd,
                    r"\part"
                        | r"\part*"
                        | r"\chapter"
                        | r"\chapter*"
                        | r"\section"
                        | r"\section*"
                        | r"\subsection"
                        | r"\subsection*"
                        | r"\subsubsection"
                        | r"\subsubsection*"
                        | r"\paragraph"
                        | r"\title"
                        | r"\author"
                        | r"\date"
                        | r"\maketitle"
                );
                let is_env_cmd = matches!(
                    cmd,
                    r"\begin" | r"\end" | r"\documentclass" | r"\usepackage"
                );

                if cmd == r"\begin" || cmd == r"\end" {
                    if let Some(arg) = extract_braced_arg(&line[i..]) {
                        if matches!(
                            arg.trim(),
                            "equation" | "equation*" | "align" | "align*" | "gather" | "gather*"
                        ) {
                            in_math_env = cmd == r"\begin";
                        }
                    }
                }

                let color = if is_structure {
                    p.syn_structure
                } else if is_env_cmd {
                    p.syn_env
                } else if in_math || in_display_math || in_math_env {
                    p.syn_math
                } else {
                    p.syn_keyword
                };
                job.append(cmd, 0.0, fmt(color));
                continue;
            }

            // Braces / Brackets / Ampersand
            if matches!(b, b'{' | b'}' | b'[' | b']') {
                job.append(&line[i..i + 1], 0.0, fmt(p.syn_brace));
                i += 1;
                continue;
            }
            if b == b'&' {
                job.append("&", 0.0, fmt(p.syn_ampersand));
                i += 1;
                continue;
            }

            // Numbers
            if b.is_ascii_digit() {
                let start = i;
                while i < len && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
                    i += 1;
                }
                let color = if in_math || in_display_math || in_math_env {
                    p.syn_math
                } else {
                    p.syn_number
                };
                job.append(&line[start..i], 0.0, fmt(color));
                continue;
            }

            // Plain text run (UTF-8 safe)
            let start = i;
            let ch_len = line[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
            i += ch_len;
            while i < len {
                let nb = bytes[i];
                if matches!(nb, b'\\' | b'%' | b'$' | b'{' | b'}' | b'[' | b']' | b'&')
                    || nb.is_ascii_digit()
                {
                    break;
                }
                let cl = line[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
                i += cl;
            }
            let color = if in_math || in_display_math || in_math_env {
                p.syn_math
            } else {
                p.syn_text
            };
            job.append(&line[start..i], 0.0, fmt(color));
        }

        // Single-line inline $ shouldn't bleed forever on unclosed typos across blank lines
        if line.trim().is_empty() {
            in_math = false;
        }
    }

    job
}

/// Computes autocomplete suggestions given text up to cursor byte offset.
pub fn compute_completions(
    text: &str,
    cursor_char_idx: usize,
    labels: &[LabelItem],
) -> Option<(usize, String, Vec<CompletionItem>)> {
    // Convert char index to byte index
    let byte_pos = text
        .char_indices()
        .nth(cursor_char_idx)
        .map(|(b, _)| b)
        .unwrap_or(text.len());
    let prefix_slice = &text[..byte_pos];

    // Check if inside \ref{... or \eqref{...
    for trigger in [r"\ref{", r"\eqref{", r"\pageref{", r"\autoref{"] {
        if let Some(pos) = prefix_slice.rfind(trigger) {
            let inside = &prefix_slice[pos + trigger.len()..];
            if !inside.contains('}') && !inside.contains('\n') {
                let query = inside.to_ascii_lowercase();
                let mut items: Vec<CompletionItem> = labels
                    .iter()
                    .filter(|l| l.name.to_ascii_lowercase().contains(&query))
                    .map(|l| CompletionItem {
                        insert: format!("{}}}", l.name),
                        display: l.name.clone(),
                        detail: format!("Label (line {})", l.line),
                    })
                    .collect();
                items.truncate(12);
                if !items.is_empty() {
                    let start_char = prefix_slice[..pos + trigger.len()].chars().count();
                    return Some((start_char, inside.to_string(), items));
                }
            }
        }
    }

    // Check for \command prefix
    let line_start = prefix_slice.rfind('\n').map(|p| p + 1).unwrap_or(0);
    let current_line = &prefix_slice[line_start..];
    if let Some(bs_rel) = current_line.rfind('\\') {
        let token = &current_line[bs_rel..];
        if token.len() >= 2
            && token[1..]
                .chars()
                .all(|c| c.is_ascii_alphabetic() || c == '{' || c == '*')
        {
            let lower = token.to_ascii_lowercase();
            let mut items: Vec<CompletionItem> = BUILTIN_COMPLETIONS
                .iter()
                .filter(|(cmd, _)| cmd.to_ascii_lowercase().starts_with(&lower))
                .map(|(cmd, desc)| CompletionItem {
                    insert: (*cmd).to_string(),
                    display: (*cmd).to_string(),
                    detail: (*desc).to_string(),
                })
                .collect();
            items.truncate(10);
            if !items.is_empty() {
                let start_char = prefix_slice[..line_start + bs_rel].chars().count();
                return Some((start_char, token.to_string(), items));
            }
        }
    }

    None
}
