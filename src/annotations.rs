use std::path::{Path, PathBuf};

use egui::Color32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightColor {
    Yellow,
    Mint,
    Sky,
    Rose,
}

impl HighlightColor {
    pub const ALL: &'static [HighlightColor] = &[
        HighlightColor::Yellow,
        HighlightColor::Mint,
        HighlightColor::Sky,
        HighlightColor::Rose,
    ];

    pub fn name(self) -> &'static str {
        match self {
            HighlightColor::Yellow => "Yellow",
            HighlightColor::Mint => "Mint",
            HighlightColor::Sky => "Sky",
            HighlightColor::Rose => "Rose",
        }
    }

    pub fn from_name(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "mint" | "green" => HighlightColor::Mint,
            "sky" | "blue" => HighlightColor::Sky,
            "rose" | "pink" => HighlightColor::Rose,
            _ => HighlightColor::Yellow,
        }
    }

    /// Translucent highlight wash over white PDF paper.
    pub fn ui_fill(self) -> Color32 {
        match self {
            HighlightColor::Yellow => Color32::from_rgba_unmultiplied(254, 240, 138, 135),
            HighlightColor::Mint => Color32::from_rgba_unmultiplied(167, 243, 208, 125),
            HighlightColor::Sky => Color32::from_rgba_unmultiplied(186, 230, 253, 135),
            HighlightColor::Rose => Color32::from_rgba_unmultiplied(254, 205, 211, 135),
        }
    }

    /// Strong badge/pin accent color.
    pub fn ui_accent(self) -> Color32 {
        match self {
            HighlightColor::Yellow => Color32::from_rgb(202, 138, 4),
            HighlightColor::Mint => Color32::from_rgb(5, 150, 105),
            HighlightColor::Sky => Color32::from_rgb(2, 132, 199),
            HighlightColor::Rose => Color32::from_rgb(225, 29, 72),
        }
    }

    /// PDF RGB color tuple [0.0..1.0] for /C [r g b] annotation dictionaries.
    pub fn pdf_rgb(self) -> (f32, f32, f32) {
        match self {
            HighlightColor::Yellow => (1.0, 0.92, 0.35),
            HighlightColor::Mint => (0.55, 0.93, 0.75),
            HighlightColor::Sky => (0.60, 0.85, 1.0),
            HighlightColor::Rose => (1.0, 0.72, 0.78),
        }
    }
}

/// Non-destructive PDF annotation attached to a highlighted portion of text (never modifies .tex code).
#[derive(Clone, Debug)]
pub struct PdfAnnotation {
    pub id: u64,
    pub block_index: usize,
    pub anchor_line: usize,
    pub char_start: usize,
    pub char_end: usize,
    pub excerpt: String,
    pub color: HighlightColor,
    pub comment: String,
    pub author: String,
}

pub fn sidecar_path_for(tex_path: &Path) -> PathBuf {
    let mut os = tex_path.as_os_str().to_os_string();
    os.push(".notes.json");
    PathBuf::from(os)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str(r#"\""#),
            '\\' => out.push_str(r"\\"),
            '\n' => out.push_str(r"\n"),
            '\r' => out.push_str(r"\r"),
            '\t' => out.push_str(r"\t"),
            c if (c as u32) < 0x20 => {}
            c => out.push(c),
        }
    }
    out
}

pub fn save_sidecar_notes(tex_path: &Path, notes: &[PdfAnnotation]) {
    let path = sidecar_path_for(tex_path);
    if notes.is_empty() {
        let _ = std::fs::remove_file(&path);
        return;
    }
    let mut out = String::from("{\n  \"version\": 1,\n  \"notes\": [\n");
    for (i, n) in notes.iter().enumerate() {
        out.push_str(&format!(
            "    {{\"id\": {}, \"block_index\": {}, \"anchor_line\": {}, \"char_start\": {}, \"char_end\": {}, \"color\": \"{}\", \"author\": \"{}\", \"excerpt\": \"{}\", \"comment\": \"{}\"}}{}\n",
            n.id,
            n.block_index,
            n.anchor_line,
            n.char_start,
            n.char_end,
            n.color.name(),
            json_escape(&n.author),
            json_escape(&n.excerpt),
            json_escape(&n.comment),
            if i + 1 < notes.len() { "," } else { "" }
        ));
    }
    out.push_str("  ]\n}\n");
    let _ = std::fs::write(path, out);
}

pub fn load_sidecar_notes(tex_path: &Path) -> Vec<PdfAnnotation> {
    let path = sidecar_path_for(tex_path);
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut notes = Vec::new();
    for line in raw.lines() {
        let t = line.trim();
        if !t.starts_with('{') || !t.contains("\"comment\"") {
            continue;
        }
        let id = extract_json_u64(t, "id").unwrap_or((notes.len() + 1) as u64);
        let block_index = extract_json_u64(t, "block_index").unwrap_or(0) as usize;
        let anchor_line = extract_json_u64(t, "anchor_line").unwrap_or(1) as usize;
        let char_start = extract_json_u64(t, "char_start").unwrap_or(0) as usize;
        let char_end = extract_json_u64(t, "char_end").unwrap_or(u64::MAX) as usize;
        let color = HighlightColor::from_name(&extract_json_str(t, "color").unwrap_or_default());
        let author = extract_json_str(t, "author").unwrap_or_else(|| "Reviewer".to_string());
        let excerpt = extract_json_str(t, "excerpt").unwrap_or_default();
        let comment = extract_json_str(t, "comment").unwrap_or_default();
        notes.push(PdfAnnotation {
            id,
            block_index,
            anchor_line,
            char_start,
            char_end,
            excerpt,
            color,
            comment,
            author,
        });
    }
    notes
}

fn extract_json_u64(line: &str, key: &str) -> Option<u64> {
    let pat = format!("\"{}\":", key);
    let pos = line.find(&pat)?;
    let rest = line[pos + pat.len()..].trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn extract_json_str(line: &str, key: &str) -> Option<String> {
    let pat = format!("\"{}\":", key);
    let pos = line.find(&pat)?;
    let rest = line[pos + pat.len()..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = rest[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(esc) = chars.next() {
                    match esc {
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        other => out.push(other),
                    }
                }
            }
            '"' => return Some(out),
            other => out.push(other),
        }
    }
    None
}
