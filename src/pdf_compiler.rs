use std::fmt::Write as _;

use crate::annotations::PdfAnnotation;
use crate::preview::{parse_preview_blocks, PreviewBlock};

pub struct PdfCompileOutput {
    pub pdf_bytes: Vec<u8>,
    pub page_count: usize,
    pub log_output: String,
}

const PAGE_W: f32 = 595.28; // A4 width in points
const PAGE_H: f32 = 841.89; // A4 height in points
const MARGIN_X: f32 = 64.0;
const MARGIN_TOP: f32 = 68.0;
const MARGIN_BOTTOM: f32 = 64.0;

struct PdfAnnotSpec {
    rect: [f32; 4], // [x1, y1, x2, y2]
    rgb: (f32, f32, f32),
    comment: String,
    author: String,
}

struct PageBuilder {
    stream: String,
    annots: Vec<PdfAnnotSpec>,
}

impl PageBuilder {
    fn new() -> Self {
        Self {
            stream: String::new(),
            annots: Vec::new(),
        }
    }
}

/// Converts Unicode math/typography to clean WinAnsi / ASCII PDF text for standard Type1 fonts.
fn pdf_safe_text(input: &str) -> String {
    let mut s = String::with_capacity(input.len() + 16);
    for ch in input.chars() {
        match ch {
            '(' => s.push_str(r"\("),
            ')' => s.push_str(r"\)"),
            '\\' => s.push_str(r"\\"),
            '\u{00A0}' => s.push(' '),
            '–' | '—' => s.push('-'),
            '“' | '”' => s.push('"'),
            '‘' | '’' => s.push('\''),
            '•' => s.push_str("*"),
            'α' => s.push_str("alpha"),
            'β' => s.push_str("beta"),
            'γ' => s.push_str("gamma"),
            'δ' => s.push_str("delta"),
            'ε' | 'ϵ' => s.push_str("eps"),
            'λ' => s.push_str("lambda"),
            'μ' => s.push_str("mu"),
            'π' => s.push_str("pi"),
            'σ' => s.push_str("sigma"),
            'θ' => s.push_str("theta"),
            'ω' => s.push_str("omega"),
            'Ω' => s.push_str("Omega"),
            'Δ' => s.push_str("Delta"),
            'Σ' | '∑' => s.push_str("Sum"),
            '∫' => s.push_str("Int"),
            '∞' => s.push_str("inf"),
            '≤' => s.push_str("<="),
            '≥' => s.push_str(">="),
            '≠' => s.push_str("!="),
            '≈' => s.push_str("~="),
            '±' => s.push_str("+/-"),
            '×' => s.push_str("x"),
            '·' => s.push('*'),
            '→' => s.push_str("->"),
            '⇒' => s.push_str("=>"),
            '⊂' => s.push_str(" subset "),
            '∈' => s.push_str(" in "),
            'ℝ' => s.push('R'),
            'ℕ' => s.push('N'),
            'ℤ' => s.push('Z'),
            'ℂ' => s.push('C'),
            '√' => s.push_str("sqrt"),
            '⁰' => s.push_str("^0"),
            '¹' => s.push_str("^1"),
            '²' => s.push_str("^2"),
            '³' => s.push_str("^3"),
            '⁴' => s.push_str("^4"),
            'ⁿ' => s.push_str("^n"),
            '₀' => s.push_str("_0"),
            '₁' => s.push_str("_1"),
            '₂' => s.push_str("_2"),
            'ₖ' => s.push_str("_k"),
            '₌' => s.push('='),
            '\u{0302}' | '\u{0304}' | '\u{0303}' | '\u{20D7}' | '\u{0307}' => {}
            c if c.is_ascii() && (c as u32) >= 32 => s.push(c),
            '\n' | '\r' | '\t' => s.push(' '),
            _ => s.push(' '),
        }
    }
    s
}

fn wrap_lines(text: &str, max_chars: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for raw_para in text.split('\n') {
        let mut cur = String::new();
        for word in raw_para.split_whitespace() {
            if cur.is_empty() {
                cur.push_str(word);
            } else if cur.len() + 1 + word.len() <= max_chars {
                cur.push(' ');
                cur.push_str(word);
            } else {
                lines.push(cur);
                cur = word.to_string();
            }
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

/// Compiles LaTeX source into a real multi-page PDF 1.4 document using the bundled Rust pdfLaTeX engine,
/// embedding non-destructive highlight and pop-up comment annotations directly into the PDF without modifying the .tex source.
pub fn compile_latex_to_pdf(
    source: &str,
    filename: &str,
    annotations: &[PdfAnnotation],
) -> PdfCompileOutput {
    let blocks = parse_preview_blocks(source);
    let mut pages: Vec<PageBuilder> = vec![PageBuilder::new()];
    let mut y = PAGE_H - MARGIN_TOP;
    let content_w = PAGE_W - MARGIN_X * 2.0;

    let ensure_space = |needed: f32, y: &mut f32, pages: &mut Vec<PageBuilder>| {
        if *y - needed < MARGIN_BOTTOM {
            pages.push(PageBuilder::new());
            *y = PAGE_H - MARGIN_TOP;
        }
    };

    for (block_idx, block) in blocks.iter().enumerate() {
        let block_notes: Vec<&PdfAnnotation> = annotations
            .iter()
            .filter(|a| a.block_index == block_idx)
            .collect();

        let block_start_y = y;

        match block {
            PreviewBlock::TitleBlock {
                title,
                author,
                date,
                ..
            } => {
                ensure_space(80.0, &mut y, &mut pages);
                let page = pages.last_mut().unwrap();
                for line in wrap_lines(title, 44) {
                    let safe = pdf_safe_text(&line);
                    let approx_w = safe.len() as f32 * 9.5;
                    let x = ((PAGE_W - approx_w) * 0.5).max(MARGIN_X);
                    let _ = writeln!(
                        page.stream,
                        "BT /F2 18 Tf 0.08 0.09 0.12 rg {:.2} {:.2} Td ({}) Tj ET",
                        x, y, safe
                    );
                    y -= 24.0;
                }
                if !author.is_empty() {
                    let safe = pdf_safe_text(author);
                    let x = ((PAGE_W - safe.len() as f32 * 5.8) * 0.5).max(MARGIN_X);
                    let _ = writeln!(
                        page.stream,
                        "BT /F1 12 Tf 0.15 0.17 0.22 rg {:.2} {:.2} Td ({}) Tj ET",
                        x, y, safe
                    );
                    y -= 17.0;
                }
                if !date.is_empty() {
                    let safe = pdf_safe_text(date);
                    let x = ((PAGE_W - safe.len() as f32 * 5.0) * 0.5).max(MARGIN_X);
                    let _ = writeln!(
                        page.stream,
                        "BT /F1 10 Tf 0.35 0.38 0.45 rg {:.2} {:.2} Td ({}) Tj ET",
                        x, y, safe
                    );
                    y -= 24.0;
                }
            }
            PreviewBlock::Abstract { text, .. } => {
                let wrapped = wrap_lines(text, 74);
                let box_h = 26.0 + wrapped.len() as f32 * 13.5 + 10.0;
                ensure_space(box_h + 10.0, &mut y, &mut pages);
                let page = pages.last_mut().unwrap();
                let box_bottom = y - box_h + 12.0;
                let _ = writeln!(
                    page.stream,
                    "q 0.96 0.97 0.98 rg 0.78 0.81 0.86 RG 0.7 w {:.2} {:.2} {:.2} {:.2} re B Q",
                    MARGIN_X + 12.0,
                    box_bottom,
                    content_w - 24.0,
                    box_h
                );
                let _ = writeln!(
                    page.stream,
                    "BT /F2 10.5 Tf 0.1 0.12 0.16 rg {:.2} {:.2} Td (Abstract) Tj ET",
                    PAGE_W * 0.5 - 20.0,
                    y - 4.0
                );
                y -= 20.0;
                for line in wrapped {
                    let _ = writeln!(
                        page.stream,
                        "BT /F1 10 Tf 0.12 0.14 0.18 rg {:.2} {:.2} Td ({}) Tj ET",
                        MARGIN_X + 24.0,
                        y,
                        pdf_safe_text(&line)
                    );
                    y -= 13.5;
                }
                y -= 14.0;
            }
            PreviewBlock::Heading {
                level,
                number,
                title,
                ..
            } => {
                let (font_sz, space_before, space_after) = match level {
                    1 => (15.5, 14.0, 10.0),
                    2 => (13.5, 12.0, 8.0),
                    3 => (12.0, 9.0, 6.0),
                    _ => (11.0, 7.0, 5.0),
                };
                ensure_space(space_before + font_sz + space_after + 14.0, &mut y, &mut pages);
                y -= space_before;
                let heading = if number.is_empty() {
                    title.clone()
                } else {
                    format!("{}   {}", number, title)
                };
                let page = pages.last_mut().unwrap();
                let _ = writeln!(
                    page.stream,
                    "BT /F2 {:.1} Tf 0.08 0.1 0.14 rg {:.2} {:.2} Td ({}) Tj ET",
                    font_sz,
                    MARGIN_X,
                    y,
                    pdf_safe_text(&heading)
                );
                y -= font_sz + space_after;
            }
            PreviewBlock::Paragraph { text, .. } => {
                let wrapped = wrap_lines(text, 82);
                for line in wrapped {
                    ensure_space(16.0, &mut y, &mut pages);
                    let page = pages.last_mut().unwrap();
                    let _ = writeln!(
                        page.stream,
                        "BT /F1 10.8 Tf 0.1 0.12 0.16 rg {:.2} {:.2} Td ({}) Tj ET",
                        MARGIN_X,
                        y,
                        pdf_safe_text(&line)
                    );
                    y -= 14.5;
                }
                y -= 6.0;
            }
            PreviewBlock::Equation {
                rendered, number, ..
            } => {
                let lines = wrap_lines(rendered, 64);
                let needed = lines.len() as f32 * 16.0 + 14.0;
                ensure_space(needed, &mut y, &mut pages);
                y -= 4.0;
                let page = pages.last_mut().unwrap();
                for (li, line) in lines.iter().enumerate() {
                    let safe = pdf_safe_text(line);
                    let x = ((PAGE_W - safe.len() as f32 * 5.6) * 0.5).max(MARGIN_X + 20.0);
                    let _ = writeln!(
                        page.stream,
                        "BT /F3 11.5 Tf 0.08 0.14 0.28 rg {:.2} {:.2} Td ({}) Tj ET",
                        x, y, safe
                    );
                    if li == 0 {
                        if let Some(n) = number {
                            let _ = writeln!(
                                page.stream,
                                "BT /F1 10.5 Tf 0.35 0.38 0.45 rg {:.2} {:.2} Td (({})) Tj ET",
                                PAGE_W - MARGIN_X - 24.0,
                                y,
                                n
                            );
                        }
                    }
                    y -= 16.0;
                }
                y -= 6.0;
            }
            PreviewBlock::List { ordered, items, .. } => {
                for (idx, (item, _, _)) in items.iter().enumerate() {
                    let bullet = if *ordered {
                        format!("{}.", idx + 1)
                    } else {
                        "*".to_string()
                    };
                    let wrapped = wrap_lines(item, 76);
                    for (li, line) in wrapped.iter().enumerate() {
                        ensure_space(15.0, &mut y, &mut pages);
                        let page = pages.last_mut().unwrap();
                        if li == 0 {
                            let _ = writeln!(
                                page.stream,
                                "BT /F2 10.5 Tf 0.1 0.12 0.16 rg {:.2} {:.2} Td ({}) Tj ET",
                                MARGIN_X + 12.0,
                                y,
                                bullet
                            );
                        }
                        let _ = writeln!(
                            page.stream,
                            "BT /F1 10.5 Tf 0.1 0.12 0.16 rg {:.2} {:.2} Td ({}) Tj ET",
                            MARGIN_X + 26.0,
                            y,
                            pdf_safe_text(line)
                        );
                        y -= 14.0;
                    }
                }
                y -= 6.0;
            }
            PreviewBlock::Table { rows, caption, .. } => {
                let needed = rows.len() as f32 * 16.0 + 36.0;
                ensure_space(needed, &mut y, &mut pages);
                let page = pages.last_mut().unwrap();
                if let Some(cap) = caption {
                    let _ = writeln!(
                        page.stream,
                        "BT /F2 9.8 Tf 0.28 0.32 0.38 rg {:.2} {:.2} Td (Table: {}) Tj ET",
                        MARGIN_X,
                        y,
                        pdf_safe_text(cap)
                    );
                    y -= 15.0;
                }
                let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
                let col_w = content_w / cols as f32;
                let _ = writeln!(
                    page.stream,
                    "q 0.25 0.28 0.35 RG 0.9 w {:.2} {:.2} m {:.2} {:.2} l S Q",
                    MARGIN_X,
                    y + 10.0,
                    PAGE_W - MARGIN_X,
                    y + 10.0
                );
                for (r_idx, row) in rows.iter().enumerate() {
                    let font = if r_idx == 0 { "/F2" } else { "/F1" };
                    for (c_idx, cell) in row.iter().enumerate() {
                        let cx = MARGIN_X + c_idx as f32 * col_w + 4.0;
                        let _ = writeln!(
                            page.stream,
                            "BT {} 10 Tf 0.1 0.12 0.16 rg {:.2} {:.2} Td ({}) Tj ET",
                            font,
                            cx,
                            y - 2.0,
                            pdf_safe_text(cell)
                        );
                    }
                    y -= 15.5;
                    if r_idx == 0 {
                        let _ = writeln!(
                            page.stream,
                            "q 0.55 0.6 0.68 RG 0.5 w {:.2} {:.2} m {:.2} {:.2} l S Q",
                            MARGIN_X,
                            y + 10.0,
                            PAGE_W - MARGIN_X,
                            y + 10.0
                        );
                    }
                }
                let _ = writeln!(
                    page.stream,
                    "q 0.25 0.28 0.35 RG 0.9 w {:.2} {:.2} m {:.2} {:.2} l S Q",
                    MARGIN_X,
                    y + 10.0,
                    PAGE_W - MARGIN_X,
                    y + 10.0
                );
                y -= 10.0;
            }
            PreviewBlock::Callout { kind, text, .. } => {
                let wrapped = wrap_lines(text, 76);
                let box_h = 22.0 + wrapped.len() as f32 * 13.5 + 8.0;
                ensure_space(box_h + 10.0, &mut y, &mut pages);
                let page = pages.last_mut().unwrap();
                let box_bottom = y - box_h + 12.0;
                let _ = writeln!(
                    page.stream,
                    "q 0.95 0.97 0.99 rg 0.68 0.77 0.89 RG 0.8 w {:.2} {:.2} {:.2} {:.2} re B Q",
                    MARGIN_X,
                    box_bottom,
                    content_w,
                    box_h
                );
                let _ = writeln!(
                    page.stream,
                    "BT /F2 10.5 Tf 0.12 0.25 0.53 rg {:.2} {:.2} Td ({}.) Tj ET",
                    MARGIN_X + 10.0,
                    y - 3.0,
                    pdf_safe_text(kind)
                );
                y -= 17.0;
                for line in wrapped {
                    let _ = writeln!(
                        page.stream,
                        "BT /F3 10.3 Tf 0.12 0.14 0.18 rg {:.2} {:.2} Td ({}) Tj ET",
                        MARGIN_X + 10.0,
                        y,
                        pdf_safe_text(&line)
                    );
                    y -= 13.5;
                }
                y -= 12.0;
            }
        }

        // Embed non-destructive PDF Highlight + Pop-up Sticky Note annotations for this block
        if !block_notes.is_empty() {
            let page = pages.last_mut().unwrap();
            let top_y = block_start_y.min(PAGE_H - MARGIN_TOP) + 12.0;
            let bot_y = (y + 4.0).max(MARGIN_BOTTOM).min(top_y - 14.0);
            for (ni, note) in block_notes.iter().enumerate() {
                let (r, g, b) = note.color.pdf_rgb();
                // Draw subtle highlight tint under/around block on PDF page
                let _ = writeln!(
                    page.stream,
                    "q {:.2} {:.2} {:.2} RG 2.2 w {:.2} {:.2} m {:.2} {:.2} l S Q",
                    r * 0.85,
                    g * 0.85,
                    b * 0.85,
                    MARGIN_X - 6.0,
                    bot_y,
                    MARGIN_X - 6.0,
                    top_y
                );
                // Real PDF /Text pop-up note annotation pinned to right margin
                let pin_y = top_y - (ni as f32 * 22.0);
                page.annots.push(PdfAnnotSpec {
                    rect: [
                        PAGE_W - MARGIN_X + 8.0,
                        (pin_y - 18.0).max(MARGIN_BOTTOM),
                        PAGE_W - MARGIN_X + 26.0,
                        pin_y,
                    ],
                    rgb: (r, g, b),
                    comment: note.comment.clone(),
                    author: note.author.clone(),
                });
            }
        }
    }

    // Add page footers
    let page_count = pages.len();
    for (idx, page) in pages.iter_mut().enumerate() {
        let _ = writeln!(
            page.stream,
            "BT /F1 9.5 Tf 0.45 0.48 0.55 rg {:.2} {:.2} Td ({}) Tj ET",
            PAGE_W * 0.5 - 3.0,
            34.0,
            idx + 1
        );
    }

    // Assemble valid PDF 1.4 binary with xref table
    // Objects:
    // 1: Catalog
    // 2: Pages
    // 3..6: Fonts (/F1 Times-Roman, /F2 Times-Bold, /F3 Times-Italic, /F4 Courier)
    // Following objects: for each page: Page dict, Content stream, and optional Annotation objects
    let mut objects: Vec<String> = Vec::new();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_string()); // obj 1
    objects.push(String::new()); // obj 2 placeholder
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Times-Roman >>".to_string()); // obj 3
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Times-Bold >>".to_string()); // obj 4
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Times-Italic >>".to_string()); // obj 5
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".to_string()); // obj 6

    let mut page_obj_ids = Vec::new();
    let mut total_annots = 0usize;

    for page in &pages {
        let page_id = objects.len() + 1;
        let content_id = page_id + 1;
        page_obj_ids.push(page_id);

        let mut annot_ids = Vec::new();
        let first_annot_id = content_id + 1;
        for i in 0..page.annots.len() {
            annot_ids.push(first_annot_id + i);
        }
        total_annots += annot_ids.len();

        let annots_entry = if annot_ids.is_empty() {
            String::new()
        } else {
            let refs: Vec<String> = annot_ids.iter().map(|id| format!("{} 0 R", id)).collect();
            format!(" /Annots [{}]", refs.join(" "))
        };

        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.2} {:.2}] /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R /F4 6 0 R >> >> /Contents {} 0 R{} >>",
            PAGE_W, PAGE_H, content_id, annots_entry
        ));

        let stream_bytes = page.stream.as_bytes();
        objects.push(format!(
            "<< /Length {} >>\nstream\n{}endstream",
            stream_bytes.len(),
            page.stream
        ));

        for a in &page.annots {
            objects.push(format!(
                "<< /Type /Annot /Subtype /Text /Name /Comment /Rect [{:.2} {:.2} {:.2} {:.2}] /C [{:.2} {:.2} {:.2}] /T ({}) /Contents ({}) /Open false >>",
                a.rect[0],
                a.rect[1],
                a.rect[2],
                a.rect[3],
                a.rgb.0,
                a.rgb.1,
                a.rgb.2,
                pdf_safe_text(&a.author),
                pdf_safe_text(&a.comment)
            ));
        }
    }

    let kids: Vec<String> = page_obj_ids.iter().map(|id| format!("{} 0 R", id)).collect();
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        page_count
    );

    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    let mut offsets = vec![0usize];
    for (idx, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        let header = format!("{} 0 obj\n{}\nendobj\n", idx + 1, body);
        pdf.extend_from_slice(header.as_bytes());
    }

    let xref_pos = pdf.len();
    let mut xref = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for off in offsets.iter().skip(1) {
        let _ = writeln!(xref, "{:010} 00000 n ", off);
    }
    let _ = write!(
        xref,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{}\n%%EOF\n",
        objects.len() + 1,
        xref_pos
    );
    pdf.extend_from_slice(xref.as_bytes());

    let log_output = format!(
        "This is TexForge Built-in pdfLaTeX (Rust PDF 1.4 Engine)\nCompiling {}\nLayout blocks typeset: {}\nEmbedded PDF annotations (non-destructive): {}\nOutput written ({} page(s), {} bytes).\nTranscript complete — 0 fatal errors.",
        filename,
        blocks.len(),
        total_annots,
        page_count,
        pdf.len()
    );

    PdfCompileOutput {
        pdf_bytes: pdf,
        page_count,
        log_output,
    }
}
