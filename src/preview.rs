use std::collections::BTreeSet;

use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Frame, Margin, RichText, Rounding, Stroke, TextEdit, Ui};

use crate::annotations::{HighlightColor, PdfAnnotation};
use crate::latex::{extract_braced_arg, strip_comment};
use crate::theme::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewMode {
    View,
    Annotate,
    LiveEdit,
}

impl PreviewMode {
    pub fn label(self) -> &'static str {
        match self {
            PreviewMode::View => "View",
            PreviewMode::Annotate => "Highlighter",
            PreviewMode::LiveEdit => "Live Edit",
        }
    }
}

#[derive(Clone, Debug)]
pub struct PendingHighlightSelection {
    pub block_index: usize,
    pub anchor_line: usize,
    pub char_start: usize,
    pub char_end: usize,
    pub excerpt: String,
}

#[derive(Clone, Debug)]
pub enum PreviewBlock {
    TitleBlock {
        title: String,
        author: String,
        raw_author: String,
        date: String,
        line: usize,
        end_line: usize,
        author_line: Option<usize>,
    },
    Abstract {
        text: String,
        raw_latex: String,
        line: usize,
        end_line: usize,
    },
    Heading {
        level: u8,
        number: String,
        title: String,
        raw_title: String,
        line: usize,
        end_line: usize,
    },
    Paragraph {
        text: String,
        raw_latex: String,
        line: usize,
        end_line: usize,
    },
    Equation {
        rendered: String,
        raw_latex: String,
        number: Option<usize>,
        line: usize,
        end_line: usize,
    },
    List {
        ordered: bool,
        items: Vec<(String, String, usize)>, // (rendered, raw_item, line)
        line: usize,
        end_line: usize,
    },
    Table {
        rows: Vec<Vec<String>>,
        caption: Option<String>,
        line: usize,
        end_line: usize,
    },
    Callout {
        kind: String,
        text: String,
        line: usize,
        end_line: usize,
    },
}

impl PreviewBlock {
    pub fn line_range(&self) -> (usize, usize) {
        match self {
            PreviewBlock::TitleBlock { line, end_line, .. }
            | PreviewBlock::Abstract { line, end_line, .. }
            | PreviewBlock::Heading { line, end_line, .. }
            | PreviewBlock::Paragraph { line, end_line, .. }
            | PreviewBlock::Equation { line, end_line, .. }
            | PreviewBlock::List { line, end_line, .. }
            | PreviewBlock::Table { line, end_line, .. }
            | PreviewBlock::Callout { line, end_line, .. } => (*line, *end_line),
        }
    }
}

#[derive(Clone, Debug)]
pub enum LiveEditAction {
    UpdateTitle {
        line: usize,
        new_title: String,
    },
    UpdateAuthor {
        line: usize,
        new_author: String,
    },
    UpdateHeading {
        line: usize,
        new_title: String,
    },
    ReplaceLineRange {
        start_line: usize,
        end_line: usize,
        new_text: String,
    },
    UpdateAbstract {
        start_line: usize,
        end_line: usize,
        new_text: String,
    },
    UpdateEquation {
        start_line: usize,
        end_line: usize,
        new_body: String,
    },
    UpdateListItem {
        line: usize,
        new_text: String,
    },
    InsertBlockBeforeEndDoc(String),
}

#[derive(Default)]
pub struct PreviewInteraction {
    pub clicked_sync_line: Option<usize>,
    pub live_edit: Option<LiveEditAction>,
    pub selected_portion: Option<PendingHighlightSelection>,
    pub commit_pending_note: bool,
    pub clear_pending_selection: bool,
    pub open_popup_note_id: Option<Option<u64>>,
    pub delete_note_id: Option<u64>,
    pub update_note: Option<(u64, String, HighlightColor)>,
}

/// Converts LaTeX math commands into clean Unicode mathematical typography for instant live preview.
pub fn render_math_unicode(raw: &str) -> String {
    let mut s = raw.trim().to_string();

    while let Some(pos) = s.find(r"\frac") {
        let after = &s[pos + 5..];
        if let Some((num, rest)) = take_braced_and_rest(after) {
            if let Some((den, tail)) = take_braced_and_rest(rest) {
                let n = render_math_unicode(num);
                let d = render_math_unicode(den);
                let formatted = format!("({}) / ({})", n, d);
                s = format!("{}{}{}", &s[..pos], formatted, tail);
                continue;
            }
        }
        break;
    }

    while let Some(pos) = s.find(r"\sqrt") {
        let after = &s[pos + 5..];
        if let Some((inner, tail)) = take_braced_and_rest(after) {
            let rendered_inner = render_math_unicode(inner);
            s = format!("{}√({}){}", &s[..pos], rendered_inner, tail);
            continue;
        }
        break;
    }

    for (wrapper, suffix) in [
        (r"\hat", "\u{0302}"),
        (r"\bar", "\u{0304}"),
        (r"\vec", "\u{20D7}"),
        (r"\tilde", "\u{0303}"),
        (r"\dot", "\u{0307}"),
    ] {
        while let Some(pos) = s.find(wrapper) {
            let after = &s[pos + wrapper.len()..];
            if let Some((inner, tail)) = take_braced_and_rest(after) {
                let inner_clean = inner.trim();
                s = format!("{}{}{}{}", &s[..pos], inner_clean, suffix, tail);
                continue;
            }
            break;
        }
    }

    for wrapper in [r"\text", r"\mathrm", r"\mathbf", r"\mathcal", r"\operatorname"] {
        while let Some(pos) = s.find(wrapper) {
            let after = &s[pos + wrapper.len()..];
            if let Some((inner, tail)) = take_braced_and_rest(after) {
                s = format!("{}{}{}", &s[..pos], inner, tail);
                continue;
            }
            break;
        }
    }

    for (cmd, rep) in [
        (r"\mathbb{R}", "ℝ"),
        (r"\mathbb{N}", "ℕ"),
        (r"\mathbb{Z}", "ℤ"),
        (r"\mathbb{Q}", "ℚ"),
        (r"\mathbb{C}", "ℂ"),
        (r"\mathbb{E}", "𝔼"),
        (r"\mathbb{P}", "ℙ"),
    ] {
        s = s.replace(cmd, rep);
    }

    let replacements: &[(&str, &str)] = &[
        (r"\Longleftrightarrow", "⟺"),
        (r"\Longrightarrow", "⟹"),
        (r"\longrightarrow", "⟶"),
        (r"\leftrightarrow", "↔"),
        (r"\Leftrightarrow", "⇔"),
        (r"\varepsilon", "ε"),
        (r"\vartheta", "ϑ"),
        (r"\varphi", "φ"),
        (r"\Rightarrow", "⇒"),
        (r"\Leftarrow", "⇐"),
        (r"\rightarrow", "→"),
        (r"\leftarrow", "←"),
        (r"\subseteq", "⊆"),
        (r"\supseteq", "⊇"),
        (r"\emptyset", "∅"),
        (r"\partial", "∂"),
        (r"\epsilon", "ϵ"),
        (r"\upsilon", "υ"),
        (r"\Upsilon", "Υ"),
        (r"\approx", "≈"),
        (r"\propto", "∝"),
        (r"\forall", "∀"),
        (r"\exists", "∃"),
        (r"\Lambda", "Λ"),
        (r"\lambda", "λ"),
        (r"\mapsto", "↦"),
        (r"\otimes", "⊗"),
        (r"\subset", "⊂"),
        (r"\supset", "⊃"),
        (r"\langle", "⟨"),
        (r"\rangle", "⟩"),
        (r"\lfloor", "⌊"),
        (r"\rfloor", "⌋"),
        (r"\lceil", "⌈"),
        (r"\rceil", "⌉"),
        (r"\infty", "∞"),
        (r"\nabla", "∇"),
        (r"\equiv", "≡"),
        (r"\notin", "∉"),
        (r"\oplus", "⊕"),
        (r"\times", "×"),
        (r"\alpha", "α"),
        (r"\gamma", "γ"),
        (r"\Gamma", "Γ"),
        (r"\delta", "δ"),
        (r"\Delta", "Δ"),
        (r"\theta", "θ"),
        (r"\Theta", "Θ"),
        (r"\kappa", "κ"),
        (r"\sigma", "σ"),
        (r"\Sigma", "Σ"),
        (r"\omega", "ω"),
        (r"\Omega", "Ω"),
        (r"\cdots", "⋯"),
        (r"\ldots", "…"),
        (r"\vdots", "⋮"),
        (r"\ddots", "⋱"),
        (r"\beta", "β"),
        (r"\zeta", "ζ"),
        (r"\iota", "ι"),
        (r"\cdot", "·"),
        (r"\circ", "∘"),
        (r"\prod", "∏"),
        (r"\oint", "∮"),
        (r"\perp", "⊥"),
        (r"\cong", "≅"),
        (r"\dots", "…"),
        (r"\quad", "  "),
        (r"\qquad", "    "),
        (r"\left(", "("),
        (r"\right)", ")"),
        (r"\left[", "["),
        (r"\right]", "]"),
        (r"\left\{", "{"),
        (r"\right\}", "}"),
        (r"\left|", "|"),
        (r"\right|", "|"),
        (r"\sin", "sin"),
        (r"\cos", "cos"),
        (r"\tan", "tan"),
        (r"\log", "log"),
        (r"\exp", "exp"),
        (r"\lim", "lim"),
        (r"\max", "max"),
        (r"\min", "min"),
        (r"\det", "det"),
        (r"\ln", "ln"),
        (r"\neq", "≠"),
        (r"\leq", "≤"),
        (r"\geq", "≥"),
        (r"\sim", "∼"),
        (r"\neg", "¬"),
        (r"\land", "∧"),
        (r"\lor", "∨"),
        (r"\cap", "∩"),
        (r"\cup", "∪"),
        (r"\sum", "∑"),
        (r"\int", "∫"),
        (r"\div", "÷"),
        (r"\eta", "η"),
        (r"\rho", "ρ"),
        (r"\tau", "τ"),
        (r"\phi", "ϕ"),
        (r"\Phi", "Φ"),
        (r"\chi", "χ"),
        (r"\psi", "ψ"),
        (r"\Psi", "Ψ"),
        (r"\mu", "μ"),
        (r"\nu", "ν"),
        (r"\xi", "ξ"),
        (r"\Xi", "Ξ"),
        (r"\pi", "π"),
        (r"\Pi", "Π"),
        (r"\pm", "±"),
        (r"\mp", "∓"),
        (r"\le", "≤"),
        (r"\ge", "≥"),
        (r"\ne", "≠"),
        (r"\to", "→"),
        (r"\in", "∈"),
        (r"\ll", "≪"),
        (r"\gg", "≫"),
        (r"\\&", "&"),
        (r"\\", "  "),
        (r"\,", " "),
        (r"\;", " "),
        (r"\!", ""),
    ];

    for (cmd, rep) in replacements {
        s = s.replace(cmd, rep);
    }

    s = convert_scripts(&s);
    s = s.replace('&', " ").replace('{', "").replace('}', "");
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn take_braced_and_rest(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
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
                    return Some((&s[1..idx], &s[idx + 1..]));
                }
            }
            _ => {}
        }
    }
    None
}

fn to_superscript(c: char) -> Option<char> {
    match c {
        '0' => Some('⁰'),
        '1' => Some('¹'),
        '2' => Some('²'),
        '3' => Some('³'),
        '4' => Some('⁴'),
        '5' => Some('⁵'),
        '6' => Some('⁶'),
        '7' => Some('⁷'),
        '8' => Some('⁸'),
        '9' => Some('⁹'),
        '+' => Some('⁺'),
        '-' => Some('⁻'),
        '=' => Some('⁼'),
        '(' => Some('⁽'),
        ')' => Some('⁾'),
        'n' => Some('ⁿ'),
        'i' => Some('ⁱ'),
        'x' => Some('ˣ'),
        'T' => Some('ᵀ'),
        _ => None,
    }
}

fn to_subscript(c: char) -> Option<char> {
    match c {
        '0' => Some('₀'),
        '1' => Some('₁'),
        '2' => Some('₂'),
        '3' => Some('₃'),
        '4' => Some('₄'),
        '5' => Some('₅'),
        '6' => Some('₆'),
        '7' => Some('₇'),
        '8' => Some('₈'),
        '9' => Some('₉'),
        '+' => Some('₊'),
        '-' => Some('₋'),
        '=' => Some('₌'),
        '(' => Some('₍'),
        ')' => Some('₎'),
        'a' => Some('ₐ'),
        'e' => Some('ₑ'),
        'i' => Some('ᵢ'),
        'j' => Some('ⱼ'),
        'k' => Some('ₖ'),
        'm' => Some('ₘ'),
        'n' => Some('ₙ'),
        'o' => Some('ₒ'),
        'p' => Some('ₚ'),
        'r' => Some('ᵣ'),
        's' => Some('ₛ'),
        't' => Some('ₜ'),
        'u' => Some('ᵤ'),
        'v' => Some('ᵥ'),
        'x' => Some('ₓ'),
        _ => None,
    }
}

fn convert_scripts(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < chars.len() {
        let ch = chars[i];
        if (ch == '^' || ch == '_') && i + 1 < chars.len() {
            let is_sup = ch == '^';
            if chars[i + 1] == '{' {
                if let Some(end) = chars[i + 2..].iter().position(|&c| c == '}') {
                    let group = &chars[i + 2..i + 2 + end];
                    let converted: Option<String> = group
                        .iter()
                        .map(|&c| if is_sup { to_superscript(c) } else { to_subscript(c) })
                        .collect();
                    if let Some(rep) = converted {
                        out.push_str(&rep);
                        i += 3 + end;
                        continue;
                    }
                }
            } else if let Some(rep) = if is_sup {
                to_superscript(chars[i + 1])
            } else {
                to_subscript(chars[i + 1])
            } {
                out.push(rep);
                i += 2;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }
    out
}

fn render_inline_text(input: &str) -> String {
    let mut out = String::new();
    let mut rest = input;
    while let Some(dollar) = rest.find('$') {
        out.push_str(&clean_prose(&rest[..dollar]));
        let after = &rest[dollar + 1..];
        if let Some(close) = after.find('$') {
            out.push_str(&render_math_unicode(&after[..close]));
            rest = &after[close + 1..];
        } else {
            out.push_str(&clean_prose(after));
            rest = "";
            break;
        }
    }
    out.push_str(&clean_prose(rest));
    out
}

fn clean_prose(s: &str) -> String {
    let mut res = s.to_string();
    for cmd in [
        r"\textbf",
        r"\textit",
        r"\emph",
        r"\underline",
        r"\texttt",
        r"\textsc",
        r"\textrm",
    ] {
        while let Some(pos) = res.find(cmd) {
            let after = &res[pos + cmd.len()..];
            if let Some((inner, tail)) = take_braced_and_rest(after) {
                res = format!("{}{}{}", &res[..pos], inner, tail);
            } else {
                break;
            }
        }
    }
    while let Some(pos) = res.find(r"\label") {
        let after = &res[pos + 6..];
        if let Some((_, tail)) = take_braced_and_rest(after) {
            res = format!("{}{}", &res[..pos], tail);
        } else {
            break;
        }
    }
    for (cmd, open, close) in [(r"\eqref", "(", ")"), (r"\ref", "[", "]"), (r"\cite", "[", "]")] {
        while let Some(pos) = res.find(cmd) {
            let after = &res[pos + cmd.len()..];
            if let Some((inner, tail)) = take_braced_and_rest(after) {
                res = format!("{}{}{}{}{}", &res[..pos], open, inner, close, tail);
            } else {
                break;
            }
        }
    }
    res = res
        .replace(r"\LaTeX", "LaTeX")
        .replace(r"\TeX", "TeX")
        .replace(r"\and", "  •  ")
        .replace(r"\%", "%")
        .replace(r"\&", "&")
        .replace(r"\_", "_")
        .replace(r"\\", "\n")
        .replace("~", " ")
        .replace("``", "“")
        .replace("''", "”")
        .replace("---", "—")
        .replace("--", "–");
    res
}

fn clean_equation_line(line: &str) -> String {
    let mut s = line.trim_start().to_string();
    while let Some(pos) = s.find(r"\label") {
        let after = &s[pos + 6..];
        if let Some((_, tail)) = take_braced_and_rest(after) {
            s = format!("{}{}", &s[..pos], tail);
        } else {
            break;
        }
    }
    s
}

/// Parses a LaTeX source document into structured visual blocks with exact 1-based line ranges
/// AND preserves exact raw whitespace so Space works smoothly in Live Edit Mode.
pub fn parse_preview_blocks(source: &str) -> Vec<PreviewBlock> {
    let mut blocks = Vec::new();
    let mut title = String::new();
    let mut raw_title = String::new();
    let mut author = String::new();
    let mut raw_author = String::new();
    let mut date = String::from("Today");
    let mut title_line = 1usize;
    let mut author_line: Option<usize> = None;

    let lines: Vec<&str> = source.lines().collect();
    let mut in_body = !source.contains(r"\begin{document}");

    let mut sec_num = 0usize;
    let mut subsec_num = 0usize;
    let mut subsub_num = 0usize;
    let mut eq_num = 0usize;

    let mut para_raw = Vec::new();
    let mut para_start = 1usize;
    let mut para_end = 1usize;

    let flush_para = |raw_lines: &mut Vec<String>,
                      start: usize,
                      end: usize,
                      blocks: &mut Vec<PreviewBlock>| {
        if !raw_lines.is_empty() {
            let joined = raw_lines.join(" ");
            let rendered = render_inline_text(joined.trim());
            if !rendered.trim().is_empty() || !raw_lines.is_empty() {
                blocks.push(PreviewBlock::Paragraph {
                    text: rendered,
                    raw_latex: raw_lines.join("\n"),
                    line: start,
                    end_line: end,
                });
            }
            raw_lines.clear();
        }
    };

    let mut i = 0;
    while i < lines.len() {
        let line_no = i + 1;
        let (code, _) = strip_comment(lines[i]);
        let trimmed = code.trim();

        if let Some(pos) = code.find(r"\title") {
            if let Some(t) = extract_braced_arg(&code[pos + 6..]) {
                raw_title = t.to_string();
                title = render_inline_text(t);
                title_line = line_no;
            }
        }
        if let Some(pos) = code.find(r"\author") {
            if let Some(a) = extract_braced_arg(&code[pos + 7..]) {
                raw_author = a.to_string();
                author = render_inline_text(a);
                author_line = Some(line_no);
            }
        }
        if let Some(pos) = code.find(r"\date") {
            if let Some(d) = extract_braced_arg(&code[pos + 5..]) {
                date = if d.trim() == r"\today" {
                    "November 28, 2026".to_string()
                } else {
                    render_inline_text(d)
                };
            }
        }

        if trimmed.contains(r"\begin{document}") {
            in_body = true;
            i += 1;
            continue;
        }
        if trimmed.contains(r"\end{document}") {
            flush_para(&mut para_raw, para_start, para_end, &mut blocks);
            break;
        }

        if !in_body {
            i += 1;
            continue;
        }

        if trimmed.is_empty() {
            flush_para(&mut para_raw, para_start, para_end, &mut blocks);
            i += 1;
            continue;
        }

        if trimmed.starts_with(r"\maketitle") {
            flush_para(&mut para_raw, para_start, para_end, &mut blocks);
            if !title.is_empty() || !author.is_empty() || !raw_title.is_empty() {
                blocks.push(PreviewBlock::TitleBlock {
                    title: if raw_title.is_empty() { title.clone() } else { raw_title.clone() },
                    author: author.clone(),
                    raw_author: raw_author.clone(),
                    date: date.clone(),
                    line: title_line,
                    end_line: author_line.unwrap_or(title_line),
                    author_line,
                });
            }
            i += 1;
            continue;
        }

        if trimmed.starts_with(r"\tableofcontents")
            || trimmed.starts_with(r"\newpage")
            || trimmed.starts_with(r"\appendix")
            || trimmed.starts_with(r"\bibliographystyle")
            || trimmed.starts_with(r"\bibliography")
        {
            flush_para(&mut para_raw, para_start, para_end, &mut blocks);
            i += 1;
            continue;
        }

        let mut matched_heading = false;
        for (cmd, lvl, numbered) in [
            (r"\chapter*", 1u8, false),
            (r"\chapter", 1, true),
            (r"\section*", 2, false),
            (r"\section", 2, true),
            (r"\subsection*", 3, false),
            (r"\subsection", 3, true),
            (r"\subsubsection*", 4, false),
            (r"\subsubsection", 4, true),
        ] {
            if let Some(pos) = code.find(cmd) {
                if code[..pos].trim().is_empty() {
                    let after = &code[pos + cmd.len()..];
                    if after.starts_with('{') || after.starts_with('[') {
                        if let Some(arg) = extract_braced_arg(after) {
                            flush_para(&mut para_raw, para_start, para_end, &mut blocks);
                            let number = if numbered {
                                match lvl {
                                    1 | 2 => {
                                        sec_num += 1;
                                        subsec_num = 0;
                                        subsub_num = 0;
                                        format!("{}", sec_num)
                                    }
                                    3 => {
                                        subsec_num += 1;
                                        subsub_num = 0;
                                        format!("{}.{}", sec_num, subsec_num)
                                    }
                                    _ => {
                                        subsub_num += 1;
                                        format!("{}.{}.{}", sec_num, subsec_num, subsub_num)
                                    }
                                }
                            } else {
                                String::new()
                            };
                            blocks.push(PreviewBlock::Heading {
                                level: lvl,
                                number,
                                title: render_inline_text(arg),
                                raw_title: arg.to_string(),
                                line: line_no,
                                end_line: line_no,
                            });
                            matched_heading = true;
                            break;
                        }
                    }
                }
            }
        }
        if matched_heading {
            i += 1;
            continue;
        }

        if trimmed.starts_with(r"\[") {
            flush_para(&mut para_raw, para_start, para_end, &mut blocks);
            let start_line = line_no;
            let mut end_line = line_no;
            let mut math_lines = Vec::new();
            let first = trimmed.trim_start_matches(r"\[");
            if let Some(end_pos) = first.find(r"\]") {
                math_lines.push(first[..end_pos].to_string());
            } else {
                math_lines.push(first.to_string());
                i += 1;
                while i < lines.len() {
                    end_line = i + 1;
                    let (c, _) = strip_comment(lines[i]);
                    if let Some(end_pos) = c.find(r"\]") {
                        math_lines.push(c[..end_pos].to_string());
                        break;
                    }
                    math_lines.push(c.to_string());
                    i += 1;
                }
            }
            let raw_body = math_lines.join("\n");
            blocks.push(PreviewBlock::Equation {
                rendered: render_math_unicode(&raw_body),
                raw_latex: raw_body,
                number: None,
                line: start_line,
                end_line,
            });
            i += 1;
            continue;
        }

        if trimmed.starts_with(r"\begin{") {
            if let Some(env) = extract_braced_arg(&trimmed[6..]) {
                let env_name = env.trim().to_string();
                let end_tag = format!(r"\end{{{}}}", env_name);
                let start_line = line_no;
                let mut end_line = line_no;
                flush_para(&mut para_raw, para_start, para_end, &mut blocks);

                match env_name.as_str() {
                    "abstract" => {
                        let mut raw_content = Vec::new();
                        i += 1;
                        while i < lines.len() {
                            end_line = i + 1;
                            let (c, _) = strip_comment(lines[i]);
                            if c.contains(&end_tag) {
                                break;
                            }
                            raw_content.push(c.to_string());
                            i += 1;
                        }
                        let joined = raw_content.join(" ");
                        blocks.push(PreviewBlock::Abstract {
                            text: render_inline_text(joined.trim()),
                            raw_latex: raw_content.join("\n"),
                            line: start_line,
                            end_line,
                        });
                        i += 1;
                        continue;
                    }
                    "equation" | "equation*" | "align" | "align*" => {
                        let numbered = !env_name.ends_with('*');
                        let mut content = Vec::new();
                        i += 1;
                        while i < lines.len() {
                            end_line = i + 1;
                            let (c, _) = strip_comment(lines[i]);
                            if c.contains(&end_tag) {
                                break;
                            }
                            let cleaned = clean_equation_line(c);
                            if !cleaned.trim().is_empty() || !cleaned.is_empty() {
                                content.push(cleaned);
                            }
                            i += 1;
                        }
                        if numbered {
                            eq_num += 1;
                        }
                        let raw_body = content.join("\n");
                        blocks.push(PreviewBlock::Equation {
                            rendered: content
                                .iter()
                                .map(|l| render_math_unicode(l))
                                .collect::<Vec<_>>()
                                .join("\n"),
                            raw_latex: raw_body,
                            number: if numbered { Some(eq_num) } else { None },
                            line: start_line,
                            end_line,
                        });
                        i += 1;
                        continue;
                    }
                    "itemize" | "enumerate" => {
                        let ordered = env_name == "enumerate";
                        let mut items: Vec<(String, String, usize)> = Vec::new();
                        i += 1;
                        while i < lines.len() {
                            end_line = i + 1;
                            let (c, _) = strip_comment(lines[i]);
                            let ct = c.trim_start();
                            if ct.contains(&end_tag) {
                                break;
                            }
                            if let Some(rest) = ct.strip_prefix(r"\item") {
                                // Strip only one leading separator space after \item, keeping user's trailing spaces!
                                let raw_item = rest.strip_prefix(' ').unwrap_or(rest).to_string();
                                items.push((render_inline_text(&raw_item), raw_item, i + 1));
                            } else if let Some(last) = items.last_mut() {
                                if !ct.trim().is_empty() {
                                    last.0.push(' ');
                                    last.0.push_str(&render_inline_text(ct.trim()));
                                    last.1.push(' ');
                                    last.1.push_str(ct);
                                }
                            }
                            i += 1;
                        }
                        if !items.is_empty() {
                            blocks.push(PreviewBlock::List {
                                ordered,
                                items,
                                line: start_line,
                                end_line,
                            });
                        }
                        i += 1;
                        continue;
                    }
                    "table" | "tabular" => {
                        let mut rows = Vec::new();
                        let mut caption = None;
                        i += 1;
                        while i < lines.len() {
                            end_line = i + 1;
                            let (c, _) = strip_comment(lines[i]);
                            let ct = c.trim();
                            if ct.contains(&end_tag) {
                                break;
                            }
                            if let Some(pos) = ct.find(r"\caption") {
                                if let Some(cap) = extract_braced_arg(&ct[pos + 8..]) {
                                    caption = Some(render_inline_text(cap));
                                }
                            } else if ct.contains('&')
                                && !ct.starts_with(r"\begin")
                                && !ct.starts_with(r"\end")
                            {
                                let row_clean = ct.trim_end_matches(r"\\").trim();
                                let cells: Vec<String> = row_clean
                                    .split('&')
                                    .map(|cell| render_inline_text(cell.trim()))
                                    .collect();
                                rows.push(cells);
                            }
                            i += 1;
                        }
                        if !rows.is_empty() {
                            blocks.push(PreviewBlock::Table {
                                rows,
                                caption,
                                line: start_line,
                                end_line,
                            });
                        }
                        i += 1;
                        continue;
                    }
                    "theorem" | "lemma" | "proposition" | "corollary" | "definition" | "proof" => {
                        let mut content = Vec::new();
                        i += 1;
                        while i < lines.len() {
                            end_line = i + 1;
                            let (c, _) = strip_comment(lines[i]);
                            if c.contains(&end_tag) {
                                break;
                            }
                            content.push(c.trim().to_string());
                            i += 1;
                        }
                        let mut kind_chars = env_name.chars();
                        let kind = match kind_chars.next() {
                            Some(first) => {
                                first.to_uppercase().collect::<String>() + kind_chars.as_str()
                            }
                            None => env_name,
                        };
                        blocks.push(PreviewBlock::Callout {
                            kind,
                            text: render_inline_text(&content.join(" ")),
                            line: start_line,
                            end_line,
                        });
                        i += 1;
                        continue;
                    }
                    _ => {
                        i += 1;
                        continue;
                    }
                }
            }
        }

        if trimmed.starts_with(r"\end{") || trimmed.starts_with(r"\centering") {
            i += 1;
            continue;
        }

        if para_raw.is_empty() {
            para_start = line_no;
        }
        para_end = line_no;
        // Preserve exact line contents (including trailing spaces!) for smooth Live Edit typing!
        para_raw.push(code.to_string());
        i += 1;
    }

    flush_para(&mut para_raw, para_start, para_end, &mut blocks);
    blocks
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockChangeStatus {
    Unchanged,
    Edited,
    Added,
}

fn block_change_status(
    start_line: usize,
    end_line: usize,
    added_lines: &BTreeSet<usize>,
    edited_lines: &BTreeSet<usize>,
) -> BlockChangeStatus {
    let mut has_added = false;
    let mut has_edited = false;
    for l in start_line..=end_line {
        if added_lines.contains(&l) {
            has_added = true;
        }
        if edited_lines.contains(&l) {
            has_edited = true;
        }
    }
    if has_added {
        BlockChangeStatus::Added
    } else if has_edited {
        BlockChangeStatus::Edited
    } else {
        BlockChangeStatus::Unchanged
    }
}

/// Builds an egui LayoutJob with inline character-range highlights ONLY on the exact highlighted portions!
fn build_highlighted_layout_job(
    text: &str,
    font_id: FontId,
    text_color: Color32,
    italics: bool,
    wrap_width: f32,
    notes: &[&PdfAnnotation],
    pending_sel: Option<(usize, usize, HighlightColor)>,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;

    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    if len == 0 {
        return job;
    }

    // Determine background highlight color per character index
    let mut char_bg: Vec<Color32> = vec![Color32::TRANSPARENT; len];
    for note in notes {
        let s = note.char_start.min(len);
        let e = note.char_end.min(len);
        if s < e {
            let fill = note.color.ui_fill();
            for slot in &mut char_bg[s..e] {
                *slot = fill;
            }
        }
    }
    if let Some((ps, pe, pcol)) = pending_sel {
        let s = ps.min(len);
        let e = pe.min(len);
        if s < e {
            let fill = pcol.ui_fill();
            for slot in &mut char_bg[s..e] {
                *slot = fill;
            }
        }
    }

    // Emit contiguous runs of identical background color
    let mut run_start = 0usize;
    while run_start < len {
        let bg = char_bg[run_start];
        let mut run_end = run_start + 1;
        while run_end < len && char_bg[run_end] == bg {
            run_end += 1;
        }
        let slice: String = chars[run_start..run_end].iter().collect();
        job.append(
            &slice,
            0.0,
            TextFormat {
                font_id: font_id.clone(),
                color: text_color,
                background: bg,
                italics,
                ..Default::default()
            },
        );
        run_start = run_end;
    }
    job
}

/// Renders selectable PDF text in Highlighter mode (or inline-highlighted label in View mode),
/// returning a PendingHighlightSelection if the user dragged across any portion of text.
#[allow(clippy::too_many_arguments)]
fn render_highlightable_text(
    ui: &mut Ui,
    id_salt: String,
    text: &str,
    font_id: FontId,
    text_color: Color32,
    italics: bool,
    mode: PreviewMode,
    block_idx: usize,
    anchor_line: usize,
    notes: &[&PdfAnnotation],
    pending: Option<&PendingHighlightSelection>,
    active_color: HighlightColor,
) -> Option<PendingHighlightSelection> {
    let pending_span = pending
        .filter(|p| p.block_index == block_idx)
        .map(|p| (p.char_start, p.char_end, active_color));

    if mode == PreviewMode::Annotate {
        let mut readonly_slice: &str = text;
        let mut layouter = |ui: &Ui, s: &str, wrap_width: f32| {
            let job = build_highlighted_layout_job(
                s,
                font_id.clone(),
                text_color,
                italics,
                wrap_width,
                notes,
                pending_span,
            );
            ui.fonts(|f| f.layout_job(job))
        };
        let output = TextEdit::multiline(&mut readonly_slice)
            .id_salt(id_salt)
            .frame(false)
            .desired_rows(1)
            .desired_width(f32::INFINITY)
            .layouter(&mut layouter)
            .show(ui);

        if let Some(range) = output.cursor_range {
            let a = range.primary.ccursor.index;
            let b = range.secondary.ccursor.index;
            let (s, e) = if a <= b { (a, b) } else { (b, a) };
            if s < e {
                let excerpt: String = text.chars().skip(s).take(e - s).collect();
                if !excerpt.trim().is_empty() {
                    return Some(PendingHighlightSelection {
                        block_index: block_idx,
                        anchor_line,
                        char_start: s,
                        char_end: e,
                        excerpt,
                    });
                }
            }
        }
        None
    } else {
        let wrap_w = ui.available_width().max(120.0);
        let job = build_highlighted_layout_job(
            text,
            font_id,
            text_color,
            italics,
            wrap_w,
            notes,
            None,
        );
        ui.label(job);
        None
    }
}

/// Renders the live publication-style PDF sheet with:
/// - Select Color -> Activate Highlighter -> Drag over portion of text -> Attach Note UX
/// - Non-destructive PDF Highlights & Comment Pop-ups (Delete / Close work cleanly)
/// - Light Paper visuals always enforced (Dark Mode never darkens PDF Live Edit boxes)
/// - Live Preview Editing with full Space-bar preservation and Simultaneous Change Tracking
#[allow(clippy::too_many_arguments)]
pub fn render_preview_sheet(
    ui: &mut Ui,
    blocks: &[PreviewBlock],
    zoom_percent: f32,
    active_line: usize,
    mode: PreviewMode,
    active_highlight_color: HighlightColor,
    pending_selection: Option<&PendingHighlightSelection>,
    annotations: &[PdfAnnotation],
    open_popup_note_id: Option<u64>,
    show_notes: bool,
    added_lines: &BTreeSet<usize>,
    edited_lines: &BTreeSet<usize>,
    _palette: Palette,
) -> PreviewInteraction {
    let mut out = PreviewInteraction::default();
    let scale = (zoom_percent / 100.0).clamp(0.5, 2.0);
    let avail_w = (ui.available_width() - 28.0).max(260.0);
    let paper_w = (550.0 * scale).min(avail_w.max(320.0));
    let pad_x = (34.0 * scale).clamp(16.0, 52.0);
    let pad_y = (30.0 * scale).clamp(16.0, 50.0);

    let paper_bg = Color32::WHITE;
    let ink_primary = Color32::from_rgb(20, 24, 31);
    let ink_muted = Color32::from_rgb(82, 92, 108);
    let rule_color = Color32::from_rgb(200, 206, 216);
    let highlight_sync_bg = Color32::from_rgb(239, 246, 255);
    let added_tint = Color32::from_rgba_unmultiplied(16, 185, 129, 24);
    let added_bar = Color32::from_rgb(16, 185, 129);
    let edited_tint = Color32::from_rgba_unmultiplied(59, 130, 246, 22);
    let edited_bar = Color32::from_rgb(37, 99, 235);

    ui.vertical_centered(|ui| {
        ui.add_space(10.0);
        // Always force Light Paper visuals inside the PDF sheet so Dark Mode NEVER darkens
        // Live Edit text boxes, Highlighter selections, PDF pop-up notes, or insert buttons.
        ui.scope(|ui| {
            let mut paper_visuals = egui::Visuals::light();
            paper_visuals.panel_fill = paper_bg;
            paper_visuals.window_fill = paper_bg;
            paper_visuals.extreme_bg_color = Color32::from_rgb(252, 253, 255);
            paper_visuals.faint_bg_color = Color32::from_rgb(245, 247, 250);
            paper_visuals.code_bg_color = Color32::from_rgb(243, 246, 251);
            paper_visuals.override_text_color = Some(ink_primary);
            paper_visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, ink_primary);
            paper_visuals.widgets.inactive.bg_fill = Color32::from_rgb(242, 245, 250);
            paper_visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(242, 245, 250);
            paper_visuals.widgets.inactive.bg_stroke =
                Stroke::new(1.0, Color32::from_rgb(198, 206, 218));
            paper_visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, ink_primary);
            paper_visuals.widgets.hovered.bg_fill = Color32::from_rgb(229, 237, 248);
            paper_visuals.widgets.hovered.bg_stroke =
                Stroke::new(1.0, Color32::from_rgb(37, 99, 235));
            paper_visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, ink_primary);
            paper_visuals.widgets.active.bg_fill = Color32::from_rgb(219, 234, 254);
            paper_visuals.widgets.active.bg_stroke =
                Stroke::new(1.0, Color32::from_rgb(37, 99, 235));
            paper_visuals.widgets.active.fg_stroke = Stroke::new(1.0, ink_primary);
            paper_visuals.selection.bg_fill = if mode == PreviewMode::Annotate {
                active_highlight_color.ui_fill()
            } else {
                Color32::from_rgb(191, 219, 254)
            };
            paper_visuals.selection.stroke = Stroke::new(
                1.0,
                if mode == PreviewMode::Annotate {
                    active_highlight_color.ui_accent()
                } else {
                    Color32::from_rgb(37, 99, 235)
                },
            );
            ui.style_mut().visuals = paper_visuals;

            Frame::none()
                .fill(paper_bg)
                .stroke(Stroke::new(1.0, Color32::from_rgb(190, 196, 208)))
                .rounding(Rounding::same(3.0))
                .shadow(egui::epaint::Shadow {
                    offset: egui::vec2(0.0, 4.0),
                    blur: 14.0,
                    spread: 1.0,
                    color: Color32::from_black_alpha(38),
                })
                .inner_margin(Margin::symmetric(pad_x, pad_y))
                .show(ui, |ui| {
                    ui.set_width((paper_w - pad_x * 2.0).max(220.0));
                    ui.set_min_height(640.0 * scale);
                    ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
                        // Mode guidance strip inside paper
                        if mode == PreviewMode::Annotate {
                            Frame::none()
                                .fill(active_highlight_color.ui_fill())
                                .stroke(Stroke::new(1.0, active_highlight_color.ui_accent()))
                                .rounding(Rounding::same(4.0))
                                .inner_margin(Margin::symmetric(8.0, 5.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "Highlighter Active ({}): drag across any portion of text below, then click 'Attach Note' (LaTeX code stays untouched).",
                                            active_highlight_color.name()
                                        ))
                                        .size(10.6 * scale)
                                        .color(ink_primary),
                                    );
                                });
                            ui.add_space(8.0);
                        } else if mode == PreviewMode::LiveEdit {
                            Frame::none()
                                .fill(Color32::from_rgb(236, 253, 245))
                                .stroke(Stroke::new(1.0, Color32::from_rgb(16, 185, 129)))
                                .rounding(Rounding::same(4.0))
                                .inner_margin(Margin::symmetric(8.0, 5.0))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new("Live Preview Editing Active: click any box to edit directly on the page — changes sync & track live in both views.")
                                            .size(10.6 * scale)
                                            .color(Color32::from_rgb(6, 95, 70)),
                                    );
                                });
                            ui.add_space(8.0);
                        }

                        if blocks.is_empty() {
                            ui.add_space(32.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("Empty Document")
                                        .size(15.0 * scale)
                                        .color(ink_muted),
                                );
                            });
                        }

                        for (block_idx, block) in blocks.iter().enumerate() {
                            let (b_start, b_end) = block.line_range();
                            let is_active = active_line >= b_start.saturating_sub(1)
                                && active_line <= b_end + 1;
                            let change_status =
                                block_change_status(b_start, b_end, added_lines, edited_lines);

                            let block_notes: Vec<&PdfAnnotation> = if show_notes {
                                annotations
                                    .iter()
                                    .filter(|a| a.block_index == block_idx)
                                    .collect()
                            } else {
                                Vec::new()
                            };

                            // Block background only reflects change tracking or active sync —
                            // actual PDF highlights are now rendered inline on the exact highlighted text portion!
                            let bg_fill = match change_status {
                                BlockChangeStatus::Added => added_tint,
                                BlockChangeStatus::Edited => edited_tint,
                                BlockChangeStatus::Unchanged => {
                                    if is_active && mode == PreviewMode::View {
                                        highlight_sync_bg
                                    } else {
                                        Color32::TRANSPARENT
                                    }
                                }
                            };

                            let block_stroke = match change_status {
                                BlockChangeStatus::Added => Stroke::new(
                                    1.0,
                                    Color32::from_rgba_unmultiplied(16, 185, 129, 90),
                                ),
                                BlockChangeStatus::Edited => Stroke::new(
                                    1.0,
                                    Color32::from_rgba_unmultiplied(37, 99, 235, 80),
                                ),
                                BlockChangeStatus::Unchanged => Stroke::NONE,
                            };

                            let block_frame = Frame::none()
                                .fill(bg_fill)
                                .stroke(block_stroke)
                                .rounding(Rounding::same(4.0))
                                .inner_margin(Margin::symmetric(6.0, 4.0));

                            let mut pin_interacted = false;
                            let mut body_clicked = false;

                            let resp = block_frame.show(ui, |ui| {
                                ui.set_width(ui.available_width());

                                // Top micro-header row for Change Tracking pills and PDF Comment Note pins
                                if change_status != BlockChangeStatus::Unchanged
                                    || !block_notes.is_empty()
                                {
                                    ui.horizontal(|ui| {
                                        match change_status {
                                            BlockChangeStatus::Added => {
                                                Frame::none()
                                                    .fill(added_bar)
                                                    .rounding(Rounding::same(3.0))
                                                    .inner_margin(Margin::symmetric(5.0, 1.0))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new("+ ADDED")
                                                                .size(10.0 * scale)
                                                                .strong()
                                                                .color(Color32::WHITE),
                                                        );
                                                    });
                                            }
                                            BlockChangeStatus::Edited => {
                                                Frame::none()
                                                    .fill(edited_bar)
                                                    .rounding(Rounding::same(3.0))
                                                    .inner_margin(Margin::symmetric(5.0, 1.0))
                                                    .show(ui, |ui| {
                                                        ui.label(
                                                            RichText::new("~ EDITED")
                                                                .size(10.0 * scale)
                                                                .strong()
                                                                .color(Color32::WHITE),
                                                        );
                                                    });
                                            }
                                            BlockChangeStatus::Unchanged => {}
                                        }

                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                for note in &block_notes {
                                                    let is_open =
                                                        open_popup_note_id == Some(note.id);
                                                    let pin_btn = egui::Button::new(
                                                        RichText::new(format!("Note #{}", note.id))
                                                            .size(10.8 * scale)
                                                            .strong()
                                                            .color(Color32::WHITE),
                                                    )
                                                    .fill(note.color.ui_accent())
                                                    .rounding(Rounding::same(10.0));
                                                    let pin_resp = ui.add(pin_btn).on_hover_text(
                                                        format!(
                                                            "Highlighted: \"{}\"\nNote ({}): {}\nClick to open/close pop-up",
                                                            note.excerpt,
                                                            note.author,
                                                            if note.comment.is_empty() {
                                                                "(empty note)"
                                                            } else {
                                                                &note.comment
                                                            }
                                                        ),
                                                    );
                                                    if pin_resp.clicked() {
                                                        pin_interacted = true;
                                                        out.open_popup_note_id = Some(if is_open {
                                                            None
                                                        } else {
                                                            Some(note.id)
                                                        });
                                                    }
                                                }
                                            },
                                        );
                                    });
                                }

                                // Block body in its own vertical container
                                let body_resp = ui.vertical(|ui| {
                                    ui.set_width(ui.available_width());
                                    match block {
                                        PreviewBlock::TitleBlock {
                                            title,
                                            author,
                                            raw_author,
                                            date,
                                            line,
                                            author_line,
                                            ..
                                        } => {
                                            if mode == PreviewMode::LiveEdit {
                                                let mut t_buf = title.clone();
                                                let r = ui.add(
                                                    TextEdit::singleline(&mut t_buf)
                                                        .id_salt(format!("live_title_{}", line))
                                                        .font(FontId::proportional(16.0 * scale))
                                                        .desired_width(f32::INFINITY)
                                                        .hint_text("Document Title"),
                                                );
                                                if r.changed() {
                                                    out.live_edit =
                                                        Some(LiveEditAction::UpdateTitle {
                                                            line: *line,
                                                            new_title: t_buf,
                                                        });
                                                }
                                                if let Some(a_line) = author_line {
                                                    let mut a_buf = raw_author.clone();
                                                    let ar = ui.add(
                                                        TextEdit::singleline(&mut a_buf)
                                                            .id_salt(format!(
                                                                "live_author_{}",
                                                                a_line
                                                            ))
                                                            .font(FontId::proportional(
                                                                12.0 * scale,
                                                            ))
                                                            .desired_width(f32::INFINITY)
                                                            .hint_text("Authors"),
                                                    );
                                                    if ar.changed() {
                                                        out.live_edit =
                                                            Some(LiveEditAction::UpdateAuthor {
                                                                line: *a_line,
                                                                new_author: a_buf,
                                                            });
                                                    }
                                                }
                                            } else {
                                                ui.vertical_centered(|ui| {
                                                    ui.add_space(3.0 * scale);
                                                    if !title.is_empty() {
                                                        if let Some(sel) =
                                                            render_highlightable_text(
                                                                ui,
                                                                format!("hl_title_{}", block_idx),
                                                                title,
                                                                FontId::proportional(18.0 * scale),
                                                                ink_primary,
                                                                false,
                                                                mode,
                                                                block_idx,
                                                                *line,
                                                                &block_notes,
                                                                pending_selection,
                                                                active_highlight_color,
                                                            )
                                                        {
                                                            out.selected_portion = Some(sel);
                                                        }
                                                        ui.add_space(4.0 * scale);
                                                    }
                                                    if !author.is_empty() {
                                                        ui.label(
                                                            RichText::new(author)
                                                                .size(11.8 * scale)
                                                                .color(ink_primary),
                                                        );
                                                    }
                                                    if !date.is_empty() {
                                                        ui.label(
                                                            RichText::new(date)
                                                                .size(10.2 * scale)
                                                                .color(ink_muted),
                                                        );
                                                    }
                                                    ui.add_space(8.0 * scale);
                                                });
                                            }
                                        }
                                        PreviewBlock::Abstract {
                                            text,
                                            raw_latex,
                                            line,
                                            end_line,
                                        } => {
                                            Frame::none()
                                                .fill(Color32::from_rgb(248, 249, 252))
                                                .stroke(Stroke::new(1.0, rule_color))
                                                .rounding(Rounding::same(4.0))
                                                .inner_margin(Margin::symmetric(10.0, 7.0))
                                                .show(ui, |ui| {
                                                    ui.vertical_centered(|ui| {
                                                        ui.label(
                                                            RichText::new("Abstract")
                                                                .size(11.2 * scale)
                                                                .strong()
                                                                .color(ink_primary),
                                                        );
                                                    });
                                                    ui.add_space(3.0 * scale);
                                                    if mode == PreviewMode::LiveEdit {
                                                        let mut buf = raw_latex.clone();
                                                        let r = ui.add(
                                                            TextEdit::multiline(&mut buf)
                                                                .id_salt(format!(
                                                                    "live_abs_{}",
                                                                    line
                                                                ))
                                                                .font(FontId::proportional(
                                                                    11.2 * scale,
                                                                ))
                                                                .desired_rows(3)
                                                                .desired_width(f32::INFINITY),
                                                        );
                                                        if r.changed() {
                                                            out.live_edit = Some(
                                                                LiveEditAction::UpdateAbstract {
                                                                    start_line: *line,
                                                                    end_line: *end_line,
                                                                    new_text: buf,
                                                                },
                                                            );
                                                        }
                                                    } else if let Some(sel) =
                                                        render_highlightable_text(
                                                            ui,
                                                            format!("hl_abs_{}", block_idx),
                                                            text,
                                                            FontId::proportional(11.0 * scale),
                                                            ink_primary,
                                                            false,
                                                            mode,
                                                            block_idx,
                                                            *line,
                                                            &block_notes,
                                                            pending_selection,
                                                            active_highlight_color,
                                                        )
                                                    {
                                                        out.selected_portion = Some(sel);
                                                    }
                                                });
                                        }
                                        PreviewBlock::Heading {
                                            level,
                                            number,
                                            title,
                                            raw_title,
                                            line,
                                            ..
                                        } => {
                                            let size = match level {
                                                1 => 15.8 * scale,
                                                2 => 14.0 * scale,
                                                3 => 12.4 * scale,
                                                _ => 11.4 * scale,
                                            };
                                            if mode == PreviewMode::LiveEdit {
                                                ui.horizontal(|ui| {
                                                    if !number.is_empty() {
                                                        ui.label(
                                                            RichText::new(number)
                                                                .size(size)
                                                                .strong()
                                                                .color(ink_muted),
                                                        );
                                                    }
                                                    let mut buf = raw_title.clone();
                                                    let r = ui.add(
                                                        TextEdit::singleline(&mut buf)
                                                            .id_salt(format!(
                                                                "live_hdg_{}",
                                                                line
                                                            ))
                                                            .font(FontId::proportional(size))
                                                            .desired_width(f32::INFINITY),
                                                    );
                                                    if r.changed() {
                                                        out.live_edit =
                                                            Some(LiveEditAction::UpdateHeading {
                                                                line: *line,
                                                                new_title: buf,
                                                            });
                                                    }
                                                });
                                            } else {
                                                let heading = if number.is_empty() {
                                                    title.clone()
                                                } else {
                                                    format!("{}   {}", number, title)
                                                };
                                                if let Some(sel) = render_highlightable_text(
                                                    ui,
                                                    format!("hl_hdg_{}", block_idx),
                                                    &heading,
                                                    FontId::proportional(size),
                                                    ink_primary,
                                                    false,
                                                    mode,
                                                    block_idx,
                                                    *line,
                                                    &block_notes,
                                                    pending_selection,
                                                    active_highlight_color,
                                                ) {
                                                    out.selected_portion = Some(sel);
                                                }
                                            }
                                        }
                                        PreviewBlock::Paragraph {
                                            text,
                                            raw_latex,
                                            line,
                                            end_line,
                                        } => {
                                            if mode == PreviewMode::LiveEdit {
                                                let mut buf = raw_latex.clone();
                                                let rows = buf.lines().count().clamp(2, 8);
                                                let r = ui.add(
                                                    TextEdit::multiline(&mut buf)
                                                        .id_salt(format!("live_para_{}", line))
                                                        .font(FontId::proportional(11.4 * scale))
                                                        .desired_rows(rows)
                                                        .desired_width(f32::INFINITY),
                                                );
                                                if r.changed() {
                                                    out.live_edit =
                                                        Some(LiveEditAction::ReplaceLineRange {
                                                            start_line: *line,
                                                            end_line: *end_line,
                                                            new_text: buf,
                                                        });
                                                }
                                            } else if let Some(sel) = render_highlightable_text(
                                                ui,
                                                format!("hl_para_{}", block_idx),
                                                text,
                                                FontId::proportional(11.4 * scale),
                                                ink_primary,
                                                false,
                                                mode,
                                                block_idx,
                                                *line,
                                                &block_notes,
                                                pending_selection,
                                                active_highlight_color,
                                            ) {
                                                out.selected_portion = Some(sel);
                                            }
                                        }
                                        PreviewBlock::Equation {
                                            rendered,
                                            raw_latex,
                                            number,
                                            line,
                                            end_line,
                                        } => {
                                            if mode == PreviewMode::LiveEdit {
                                                ui.horizontal(|ui| {
                                                    let mut buf = raw_latex.clone();
                                                    let r = ui.add(
                                                        TextEdit::singleline(&mut buf)
                                                            .id_salt(format!("live_eq_{}", line))
                                                            .font(FontId::monospace(11.5 * scale))
                                                            .desired_width(
                                                                ui.available_width() - 40.0,
                                                            ),
                                                    );
                                                    if r.changed() {
                                                        out.live_edit =
                                                            Some(LiveEditAction::UpdateEquation {
                                                                start_line: *line,
                                                                end_line: *end_line,
                                                                new_body: buf,
                                                            });
                                                    }
                                                    if let Some(n) = number {
                                                        ui.label(
                                                            RichText::new(format!("({})", n))
                                                                .size(10.8 * scale)
                                                                .color(ink_muted),
                                                        );
                                                    }
                                                });
                                                ui.vertical_centered(|ui| {
                                                    ui.label(
                                                        RichText::new(rendered)
                                                            .size(11.5 * scale)
                                                            .italics()
                                                            .color(Color32::from_rgb(18, 35, 68)),
                                                    );
                                                });
                                            } else {
                                                ui.horizontal(|ui| {
                                                    let total_w = ui.available_width();
                                                    let num_w = if number.is_some() {
                                                        36.0 * scale
                                                    } else {
                                                        0.0
                                                    };
                                                    ui.allocate_ui(
                                                        egui::vec2(
                                                            (total_w - num_w).max(80.0),
                                                            24.0 * scale,
                                                        ),
                                                        |ui| {
                                                            if let Some(sel) =
                                                                render_highlightable_text(
                                                                    ui,
                                                                    format!("hl_eq_{}", block_idx),
                                                                    rendered,
                                                                    FontId::proportional(
                                                                        12.2 * scale,
                                                                    ),
                                                                    Color32::from_rgb(18, 35, 68),
                                                                    true,
                                                                    mode,
                                                                    block_idx,
                                                                    *line,
                                                                    &block_notes,
                                                                    pending_selection,
                                                                    active_highlight_color,
                                                                )
                                                            {
                                                                out.selected_portion = Some(sel);
                                                            }
                                                        },
                                                    );
                                                    if let Some(n) = number {
                                                        ui.with_layout(
                                                            egui::Layout::right_to_left(
                                                                egui::Align::Center,
                                                            ),
                                                            |ui| {
                                                                ui.label(
                                                                    RichText::new(format!(
                                                                        "({})",
                                                                        n
                                                                    ))
                                                                    .size(10.8 * scale)
                                                                    .color(ink_muted),
                                                                );
                                                            },
                                                        );
                                                    }
                                                });
                                            }
                                        }
                                        PreviewBlock::List { ordered, items, .. } => {
                                            for (idx, (item, raw_item, item_line)) in
                                                items.iter().enumerate()
                                            {
                                                let bullet = if *ordered {
                                                    format!("{}.", idx + 1)
                                                } else {
                                                    "•".to_string()
                                                };
                                                if mode == PreviewMode::LiveEdit {
                                                    ui.horizontal(|ui| {
                                                        ui.add_space(10.0 * scale);
                                                        ui.label(
                                                            RichText::new(&bullet)
                                                                .size(11.2 * scale)
                                                                .strong()
                                                                .color(ink_primary),
                                                        );
                                                        let mut buf = raw_item.clone();
                                                        let r = ui.add(
                                                            TextEdit::singleline(&mut buf)
                                                                .id_salt(format!(
                                                                    "live_item_{}",
                                                                    item_line
                                                                ))
                                                                .font(FontId::proportional(
                                                                    11.2 * scale,
                                                                ))
                                                                .desired_width(f32::INFINITY),
                                                        );
                                                        if r.changed() {
                                                            out.live_edit = Some(
                                                                LiveEditAction::UpdateListItem {
                                                                    line: *item_line,
                                                                    new_text: buf,
                                                                },
                                                            );
                                                        }
                                                    });
                                                } else {
                                                    ui.horizontal_wrapped(|ui| {
                                                        ui.add_space(10.0 * scale);
                                                        ui.label(
                                                            RichText::new(&bullet)
                                                                .size(11.2 * scale)
                                                                .strong()
                                                                .color(ink_primary),
                                                        );
                                                        ui.label(
                                                            RichText::new(item)
                                                                .size(11.2 * scale)
                                                                .color(ink_primary),
                                                        );
                                                    });
                                                }
                                            }
                                        }
                                        PreviewBlock::Table { rows, caption, .. } => {
                                            if let Some(cap) = caption {
                                                ui.vertical_centered(|ui| {
                                                    ui.label(
                                                        RichText::new(format!("Table: {}", cap))
                                                            .size(10.4 * scale)
                                                            .strong()
                                                            .color(ink_muted),
                                                    );
                                                });
                                            }
                                            let cols =
                                                rows.iter().map(|r| r.len()).max().unwrap_or(1);
                                            Frame::none()
                                                .stroke(Stroke::new(1.0, rule_color))
                                                .inner_margin(Margin::symmetric(6.0, 4.0))
                                                .show(ui, |ui| {
                                                    egui::Grid::new(format!(
                                                        "prev_tbl_{}",
                                                        b_start
                                                    ))
                                                    .num_columns(cols)
                                                    .spacing([12.0 * scale, 4.0 * scale])
                                                    .striped(true)
                                                    .show(ui, |ui| {
                                                        for (r_idx, row) in rows.iter().enumerate()
                                                        {
                                                            for cell in row {
                                                                let mut rt = RichText::new(cell)
                                                                    .size(10.6 * scale)
                                                                    .color(ink_primary);
                                                                if r_idx == 0 {
                                                                    rt = rt.strong();
                                                                }
                                                                ui.label(rt);
                                                            }
                                                            ui.end_row();
                                                        }
                                                    });
                                                });
                                        }
                                        PreviewBlock::Callout { kind, text, line, .. } => {
                                            Frame::none()
                                                .fill(Color32::from_rgb(246, 248, 252))
                                                .stroke(Stroke::new(
                                                    1.0,
                                                    Color32::from_rgb(180, 198, 226),
                                                ))
                                                .rounding(Rounding::same(4.0))
                                                .inner_margin(Margin::symmetric(9.0, 5.0))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(format!("{}.", kind))
                                                            .size(11.2 * scale)
                                                            .strong()
                                                            .color(Color32::from_rgb(30, 64, 135)),
                                                    );
                                                    if let Some(sel) = render_highlightable_text(
                                                        ui,
                                                        format!("hl_callout_{}", block_idx),
                                                        text,
                                                        FontId::proportional(11.0 * scale),
                                                        ink_primary,
                                                        true,
                                                        mode,
                                                        block_idx,
                                                        *line,
                                                        &block_notes,
                                                        pending_selection,
                                                        active_highlight_color,
                                                    ) {
                                                        out.selected_portion = Some(sel);
                                                    }
                                                });
                                        }
                                    }
                                });

                                // Only enable whole-block inverse-sync click in View mode (never in Annotate or LiveEdit!)
                                if mode == PreviewMode::View && !pin_interacted {
                                    let interact =
                                        body_resp.response.interact(egui::Sense::click());
                                    if interact.clicked() {
                                        body_clicked = true;
                                    }
                                }
                            });

                            if change_status != BlockChangeStatus::Unchanged {
                                let r = resp.response.rect;
                                let bar_col = if change_status == BlockChangeStatus::Added {
                                    added_bar
                                } else {
                                    edited_bar
                                };
                                ui.painter().rect_filled(
                                    egui::Rect::from_min_max(
                                        egui::pos2(r.left() - 6.0, r.top() + 2.0),
                                        egui::pos2(r.left() - 2.5, r.bottom() - 2.0),
                                    ),
                                    1.5,
                                    bar_col,
                                );
                            }

                            if body_clicked {
                                out.clicked_sync_line = Some(b_start);
                            }

                            // Pending Text-Selection Action Pill (Step 3 -> Step 4: Attach Note to highlighted portion!)
                            if mode == PreviewMode::Annotate {
                                if let Some(sel) =
                                    pending_selection.filter(|p| p.block_index == block_idx)
                                {
                                    ui.add_space(3.0);
                                    Frame::none()
                                        .fill(active_highlight_color.ui_fill())
                                        .stroke(Stroke::new(
                                            1.2,
                                            active_highlight_color.ui_accent(),
                                        ))
                                        .rounding(Rounding::same(5.0))
                                        .inner_margin(Margin::symmetric(8.0, 5.0))
                                        .show(ui, |ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                let short: String =
                                                    sel.excerpt.chars().take(36).collect();
                                                ui.label(
                                                    RichText::new(format!(
                                                        "Selected: \"{}\"",
                                                        short
                                                    ))
                                                    .size(10.8 * scale)
                                                    .strong()
                                                    .color(ink_primary),
                                                );
                                                let attach_btn = egui::Button::new(
                                                    RichText::new("+ Attach Note")
                                                        .size(10.8 * scale)
                                                        .strong()
                                                        .color(Color32::WHITE),
                                                )
                                                .fill(active_highlight_color.ui_accent())
                                                .rounding(Rounding::same(4.0));
                                                if ui.add(attach_btn).clicked() {
                                                    out.commit_pending_note = true;
                                                }
                                                if ui.small_button("Clear").clicked() {
                                                    out.clear_pending_selection = true;
                                                }
                                            });
                                        });
                                }
                            }

                            // Open Pop-up Comment Card (sibling outside block_frame so Delete & Close work cleanly!)
                            for note in &block_notes {
                                if open_popup_note_id == Some(note.id) {
                                    ui.add_space(4.0);
                                    Frame::none()
                                        .fill(Color32::from_rgb(255, 253, 240))
                                        .stroke(Stroke::new(1.5, note.color.ui_accent()))
                                        .rounding(Rounding::same(6.0))
                                        .shadow(egui::epaint::Shadow {
                                            offset: egui::vec2(0.0, 2.0),
                                            blur: 8.0,
                                            spread: 0.0,
                                            color: Color32::from_black_alpha(40),
                                        })
                                        .inner_margin(Margin::symmetric(9.0, 7.0))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            let mut deleted_here = false;
                                            ui.horizontal(|ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "PDF Note #{}  •  \"{}\"",
                                                        note.id,
                                                        note.excerpt
                                                            .chars()
                                                            .take(28)
                                                            .collect::<String>()
                                                    ))
                                                    .size(11.2 * scale)
                                                    .strong()
                                                    .color(note.color.ui_accent()),
                                                );
                                                ui.with_layout(
                                                    egui::Layout::right_to_left(
                                                        egui::Align::Center,
                                                    ),
                                                    |ui| {
                                                        if ui
                                                            .button(
                                                                RichText::new("×")
                                                                    .strong()
                                                                    .color(ink_primary),
                                                            )
                                                            .on_hover_text("Close note pop-up")
                                                            .clicked()
                                                        {
                                                            out.open_popup_note_id = Some(None);
                                                        }
                                                        if ui
                                                            .button(
                                                                RichText::new("Delete").color(
                                                                    Color32::from_rgb(200, 38, 38),
                                                                ),
                                                            )
                                                            .on_hover_text(
                                                                "Delete highlight and note",
                                                            )
                                                            .clicked()
                                                        {
                                                            out.delete_note_id = Some(note.id);
                                                            out.open_popup_note_id = Some(None);
                                                            deleted_here = true;
                                                        }
                                                    },
                                                );
                                            });
                                            if !deleted_here {
                                                ui.add_space(3.0);
                                                let mut c_buf = note.comment.clone();
                                                let mut col = note.color;
                                                let mut changed = false;
                                                let r = ui.add(
                                                    TextEdit::multiline(&mut c_buf)
                                                        .id_salt(format!(
                                                            "pdf_note_edit_{}",
                                                            note.id
                                                        ))
                                                        .font(FontId::proportional(11.8 * scale))
                                                        .desired_rows(2)
                                                        .desired_width(f32::INFINITY)
                                                        .hint_text(
                                                            "Write comment for highlighted text...",
                                                        ),
                                                );
                                                if r.changed() {
                                                    changed = true;
                                                }
                                                ui.add_space(3.0);
                                                ui.horizontal(|ui| {
                                                    for hc in HighlightColor::ALL {
                                                        let selected = col == *hc;
                                                        let btn = egui::Button::new(
                                                            RichText::new(hc.name())
                                                                .size(10.5 * scale)
                                                                .color(if selected {
                                                                    Color32::WHITE
                                                                } else {
                                                                    ink_primary
                                                                }),
                                                        )
                                                        .fill(if selected {
                                                            hc.ui_accent()
                                                        } else {
                                                            hc.ui_fill()
                                                        })
                                                        .rounding(Rounding::same(3.0));
                                                        if ui.add(btn).clicked() {
                                                            col = *hc;
                                                            changed = true;
                                                        }
                                                    }
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            ui.label(
                                                                RichText::new("LaTeX untouched")
                                                                    .size(10.0 * scale)
                                                                    .italics()
                                                                    .color(ink_muted),
                                                            );
                                                        },
                                                    );
                                                });
                                                if changed {
                                                    out.update_note = Some((note.id, c_buf, col));
                                                }
                                            }
                                        });
                                }
                            }

                            ui.add_space(3.0 * scale);
                        }

                        // Live Edit quick block-insertion bar right on the paper!
                        if mode == PreviewMode::LiveEdit {
                            ui.add_space(10.0 * scale);
                            Frame::none()
                                .fill(Color32::from_rgb(241, 245, 249))
                                .stroke(Stroke::new(1.0, rule_color))
                                .rounding(Rounding::same(6.0))
                                .inner_margin(Margin::symmetric(8.0, 6.0))
                                .show(ui, |ui| {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new("Insert on page:")
                                                .size(10.8 * scale)
                                                .strong()
                                                .color(ink_muted),
                                        );
                                        for (lbl, snip) in [
                                            (
                                                "+ Paragraph",
                                                "\nNew paragraph added directly from Live Preview.\n",
                                            ),
                                            (
                                                "+ Section",
                                                "\n\\section{New Section}\nSection content written in Live Preview.\n",
                                            ),
                                            (
                                                "+ Equation",
                                                "\n\\begin{equation}\n  E = mc^2\n\\end{equation}\n",
                                            ),
                                            (
                                                "+ Bullet List",
                                                "\n\\begin{itemize}\n  \\item First live item\n  \\item Second live item\n\\end{itemize}\n",
                                            ),
                                        ] {
                                            if ui.small_button(lbl).clicked() {
                                                out.live_edit = Some(
                                                    LiveEditAction::InsertBlockBeforeEndDoc(
                                                        snip.to_string(),
                                                    ),
                                                );
                                            }
                                        }
                                    });
                                });
                        }

                        ui.add_space(16.0 * scale);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("1").size(10.0 * scale).color(ink_muted));
                        });
                    });
                });
        });
        ui.add_space(16.0);
    });

    out
}
