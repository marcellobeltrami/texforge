use egui::{Context, RichText, Window};

#[derive(Clone, Debug)]
pub struct QuickStartState {
    pub open: bool,
    pub doc_class: String,
    pub font_size: String,
    pub paper_size: String,
    pub input_enc: String,
    pub font_enc: String,
    pub babel: String,
    pub ams_packages: bool,
    pub graphicx: bool,
    pub hyperref: bool,
    pub geometry: bool,
    pub booktabs: bool,
    pub makeidx: bool,
    pub title: String,
    pub author: String,
    pub twocolumn: bool,
    pub draft: bool,
}

impl Default for QuickStartState {
    fn default() -> Self {
        Self {
            open: false,
            doc_class: "article".to_string(),
            font_size: "10pt".to_string(),
            paper_size: "a4paper".to_string(),
            input_enc: "utf8".to_string(),
            font_enc: "T1".to_string(),
            babel: "NONE".to_string(),
            ams_packages: true,
            graphicx: true,
            hyperref: true,
            geometry: false,
            booktabs: false,
            makeidx: false,
            title: "Untitled Document".to_string(),
            author: "Author Name".to_string(),
            twocolumn: false,
            draft: false,
        }
    }
}

impl QuickStartState {
    pub fn generate(&self) -> String {
        let mut opts = vec![self.font_size.clone(), self.paper_size.clone()];
        if self.twocolumn {
            opts.push("twocolumn".to_string());
        }
        if self.draft {
            opts.push("draft".to_string());
        }

        let mut out = format!(
            "\\documentclass[{}]{{{}}}\n",
            opts.join(","),
            self.doc_class
        );
        if self.input_enc != "NONE" {
            out.push_str(&format!("\\usepackage[{}]{{inputenc}}\n", self.input_enc));
        }
        if self.font_enc != "NONE" {
            out.push_str(&format!("\\usepackage[{}]{{fontenc}}\n", self.font_enc));
        }
        if self.babel != "NONE" {
            out.push_str(&format!("\\usepackage[{}]{{babel}}\n", self.babel));
        }
        if self.ams_packages {
            out.push_str("\\usepackage{amsmath,amssymb}\n");
        }
        if self.graphicx {
            out.push_str("\\usepackage{graphicx}\n");
        }
        if self.booktabs {
            out.push_str("\\usepackage{booktabs}\n");
        }
        if self.geometry {
            out.push_str("\\usepackage[margin=2.5cm]{geometry}\n");
        }
        if self.makeidx {
            out.push_str("\\usepackage{makeidx}\n\\makeindex\n");
        }
        if self.hyperref {
            out.push_str("\\usepackage{hyperref}\n");
        }

        out.push('\n');
        out.push_str(&format!("\\title{{{}}}\n", self.title));
        out.push_str(&format!("\\author{{{}}}\n", self.author));
        out.push_str("\\date{\\today}\n\n");
        out.push_str("\\begin{document}\n\\maketitle\n\n");
        out.push_str("\\begin{abstract}\nSummary of the document.\n\\end{abstract}\n\n");
        out.push_str("\\section{Introduction}\nWrite your content here.\n\n");
        out.push_str("\\end{document}\n");
        out
    }

    pub fn show(&mut self, ctx: &Context) -> Option<String> {
        if !self.open {
            return None;
        }
        let mut result = None;
        let mut keep_open = self.open;
        Window::new("Quick Start Wizard")
            .open(&mut keep_open)
            .resizable(false)
            .collapsible(false)
            .default_width(430.0)
            .show(ctx, |ui| {
                egui::Grid::new("quickstart_grid")
                    .num_columns(2)
                    .spacing([14.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Document Class:");
                        egui::ComboBox::from_id_salt("qs_class")
                            .selected_text(&self.doc_class)
                            .show_ui(ui, |ui| {
                                for c in ["article", "report", "book", "letter", "beamer", "scrartcl"] {
                                    ui.selectable_value(&mut self.doc_class, c.to_string(), c);
                                }
                            });
                        ui.end_row();

                        ui.label("Typeface Size:");
                        egui::ComboBox::from_id_salt("qs_size")
                            .selected_text(&self.font_size)
                            .show_ui(ui, |ui| {
                                for s in ["10pt", "11pt", "12pt"] {
                                    ui.selectable_value(&mut self.font_size, s.to_string(), s);
                                }
                            });
                        ui.end_row();

                        ui.label("Paper Size:");
                        egui::ComboBox::from_id_salt("qs_paper")
                            .selected_text(&self.paper_size)
                            .show_ui(ui, |ui| {
                                for p in ["a4paper", "letterpaper", "a5paper", "b5paper"] {
                                    ui.selectable_value(&mut self.paper_size, p.to_string(), p);
                                }
                            });
                        ui.end_row();

                        ui.label("Input Encoding:");
                        egui::ComboBox::from_id_salt("qs_enc")
                            .selected_text(&self.input_enc)
                            .show_ui(ui, |ui| {
                                for e in ["utf8", "latin1", "NONE"] {
                                    ui.selectable_value(&mut self.input_enc, e.to_string(), e);
                                }
                            });
                        ui.end_row();

                        ui.label("Babel Language:");
                        egui::ComboBox::from_id_salt("qs_babel")
                            .selected_text(&self.babel)
                            .show_ui(ui, |ui| {
                                for b in ["NONE", "english", "ngerman", "french", "spanish"] {
                                    ui.selectable_value(&mut self.babel, b.to_string(), b);
                                }
                            });
                        ui.end_row();

                        ui.label("Title:");
                        ui.text_edit_singleline(&mut self.title);
                        ui.end_row();

                        ui.label("Author:");
                        ui.text_edit_singleline(&mut self.author);
                        ui.end_row();
                    });

                ui.add_space(8.0);
                ui.label(RichText::new("Packages & Class Options").strong());
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut self.ams_packages, "AMS Math");
                    ui.checkbox(&mut self.graphicx, "graphicx");
                    ui.checkbox(&mut self.hyperref, "hyperref");
                    ui.checkbox(&mut self.booktabs, "booktabs");
                    ui.checkbox(&mut self.geometry, "geometry");
                    ui.checkbox(&mut self.makeidx, "makeidx");
                    ui.checkbox(&mut self.twocolumn, "twocolumn");
                    ui.checkbox(&mut self.draft, "draft");
                });

                ui.add_space(10.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Create Document").clicked() {
                        result = Some(self.generate());
                    }
                    if ui.button("Cancel").clicked() {
                        self.open = false;
                    }
                });
            });
        self.open = keep_open && result.is_none();
        result
    }
}

#[derive(Clone, Debug)]
pub struct TableWizardState {
    pub open: bool,
    pub rows: usize,
    pub cols: usize,
    pub alignment: String,
    pub booktabs: bool,
    pub caption: String,
    pub label: String,
}

impl Default for TableWizardState {
    fn default() -> Self {
        Self {
            open: false,
            rows: 3,
            cols: 3,
            alignment: "c".to_string(),
            booktabs: true,
            caption: "Summary of results".to_string(),
            label: "tab:results".to_string(),
        }
    }
}

impl TableWizardState {
    pub fn show(&mut self, ctx: &Context) -> Option<String> {
        if !self.open {
            return None;
        }
        let mut snippet = None;
        let mut keep_open = self.open;
        Window::new("Tabular Wizard")
            .open(&mut keep_open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::Grid::new("tbl_wiz_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Rows:");
                        ui.add(egui::DragValue::new(&mut self.rows).range(1..=20));
                        ui.end_row();

                        ui.label("Columns:");
                        ui.add(egui::DragValue::new(&mut self.cols).range(1..=12));
                        ui.end_row();

                        ui.label("Alignment:");
                        egui::ComboBox::from_id_salt("tbl_align")
                            .selected_text(&self.alignment)
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.alignment, "l".to_string(), "Left (l)");
                                ui.selectable_value(&mut self.alignment, "c".to_string(), "Center (c)");
                                ui.selectable_value(&mut self.alignment, "r".to_string(), "Right (r)");
                            });
                        ui.end_row();

                        ui.label("Caption:");
                        ui.text_edit_singleline(&mut self.caption);
                        ui.end_row();

                        ui.label("Label:");
                        ui.text_edit_singleline(&mut self.label);
                        ui.end_row();
                    });
                ui.checkbox(&mut self.booktabs, "Use booktabs rules (\\toprule / \\midrule / \\bottomrule)");
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Insert Table").clicked() {
                        let col_spec: String = (0..self.cols)
                            .map(|_| self.alignment.as_str())
                            .collect::<Vec<_>>()
                            .join(if self.booktabs { "" } else { "|" });
                        let col_spec = if self.booktabs {
                            col_spec
                        } else {
                            format!("|{}|", col_spec)
                        };
                        let mut out = format!(
                            "\\begin{{table}}[htbp]\n\\centering\n\\caption{{{}}}\n\\label{{{}}}\n\\begin{{tabular}}{{{}}}\n",
                            self.caption, self.label, col_spec
                        );
                        out.push_str(if self.booktabs { "\\toprule\n" } else { "\\hline\n" });
                        let headers: Vec<String> =
                            (1..=self.cols).map(|c| format!("Header {}", c)).collect();
                        out.push_str(&format!("{} \\\\\n", headers.join(" & ")));
                        out.push_str(if self.booktabs { "\\midrule\n" } else { "\\hline\n" });
                        for r in 1..self.rows {
                            let cells: Vec<String> = (1..=self.cols)
                                .map(|c| format!("Cell {},{}", r, c))
                                .collect();
                            out.push_str(&format!("{} \\\\\n", cells.join(" & ")));
                        }
                        out.push_str(if self.booktabs { "\\bottomrule\n" } else { "\\hline\n" });
                        out.push_str("\\end{tabular}\n\\end{table}\n");
                        snippet = Some(out);
                    }
                    if ui.button("Cancel").clicked() {
                        self.open = false;
                    }
                });
            });
        self.open = keep_open && snippet.is_none();
        snippet
    }
}

#[derive(Clone, Debug)]
pub struct MatrixWizardState {
    pub open: bool,
    pub rows: usize,
    pub cols: usize,
    pub env: String,
}

impl Default for MatrixWizardState {
    fn default() -> Self {
        Self {
            open: false,
            rows: 3,
            cols: 3,
            env: "pmatrix".to_string(),
        }
    }
}

impl MatrixWizardState {
    pub fn show(&mut self, ctx: &Context) -> Option<String> {
        if !self.open {
            return None;
        }
        let mut snippet = None;
        let mut keep_open = self.open;
        Window::new("Matrix / Array Wizard")
            .open(&mut keep_open)
            .resizable(false)
            .collapsible(false)
            .show(ctx, |ui| {
                egui::Grid::new("mat_wiz_grid")
                    .num_columns(2)
                    .spacing([12.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Environment:");
                        egui::ComboBox::from_id_salt("mat_env")
                            .selected_text(&self.env)
                            .show_ui(ui, |ui| {
                                for e in ["pmatrix", "bmatrix", "vmatrix", "Bmatrix", "matrix"] {
                                    ui.selectable_value(&mut self.env, e.to_string(), e);
                                }
                            });
                        ui.end_row();
                        ui.label("Rows:");
                        ui.add(egui::DragValue::new(&mut self.rows).range(1..=10));
                        ui.end_row();
                        ui.label("Columns:");
                        ui.add(egui::DragValue::new(&mut self.cols).range(1..=10));
                        ui.end_row();
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Insert Matrix").clicked() {
                        let mut out = format!("\\begin{{{}}}\n", self.env);
                        for r in 1..=self.rows {
                            let cells: Vec<String> = (1..=self.cols)
                                .map(|c| format!("a_{{{}{}}}", r, c))
                                .collect();
                            let ending = if r < self.rows { " \\\\" } else { "" };
                            out.push_str(&format!("  {}{}\n", cells.join(" & "), ending));
                        }
                        out.push_str(&format!("\\end{{{}}}\n", self.env));
                        snippet = Some(out);
                    }
                    if ui.button("Cancel").clicked() {
                        self.open = false;
                    }
                });
            });
        self.open = keep_open && snippet.is_none();
        snippet
    }
}

pub fn sample_welcome_document() -> String {
    r#"\documentclass[10pt,a4paper]{article}
\usepackage[utf8]{inputenc}
\usepackage[T1]{fontenc}
\usepackage{amsmath,amssymb}
\usepackage{graphicx}
\usepackage{booktabs}

\title{Spectral Methods for Coupled Wave Equations}
\author{M. Rivera \and A. Chen}
\date{\today}

\begin{document}
\maketitle

\begin{abstract}
We present a fast spectral discretization for coupled hyperbolic systems with adaptive time stepping. Our Rust-native typesetting workflow combines instant outline navigation, real-time syntax diagnostics, and side-by-side preview.
\end{abstract}

\section{Introduction}\label{sec:intro}
Modern numerical analysis relies on high-order schemes that preserve energy invariants across long integration horizons. In this paper we study a model wave operator on a bounded domain $\Omega \subset \mathbb{R}^2$ and demonstrate second-order convergence in the energy norm.

% TODO: Add literature comparison table for Runge-Kutta methods

\subsection{Governing Equations}\label{sec:model}
Consider the harmonic identity and energy functional defined over smooth solutions $u(x,t)$:
\begin{equation}\label{eq:identity}
  \sin^2 \alpha + \cos^2 \alpha = 1
\end{equation}

The discrete Hamiltonian over $N$ spatial modes is given by
\begin{equation}\label{eq:energy}
  E(t) = \frac{1}{2} \sum_{k=1}^{N} \left( \left| \hat{u}_k(t) \right|^2 + \lambda_k \left| \hat{v}_k(t) \right|^2 \right)
\end{equation}

\begin{theorem}
For every time step $\Delta t \le \frac{1}{\sqrt{\lambda_N}}$, the discrete energy $E(t)$ in \eqref{eq:energy} remains bounded uniformly in $N$.
\end{theorem}

\section{Experimental Results}\label{sec:results}
We benchmarked three grid resolutions and recorded wall-clock runtime and $L^2$ error norms:

\begin{table}[htbp]
\centering
\caption{Convergence benchmark across spatial grid resolutions}
\label{tab:bench}
\begin{tabular}{lcc}
\toprule
Grid Resolution & L2 Error & Runtime (ms) \\
\midrule
64 x 64 & 1.42e-3 & 4.1 \\
128 x 128 & 3.55e-4 & 12.8 \\
256 x 256 & 8.87e-5 & 46.2 \\
\bottomrule
\end{tabular}
\end{table}

Key takeaways from the benchmark suite:
\begin{itemize}
  \item Spectral differentiation achieves machine-precision spatial accuracy for smooth initial data.
  \item Memory usage scales linearly with the mode count $N$, avoiding dense matrix assembly.
  \item Cross-references such as Section \ref{sec:model} and \eqref{eq:identity} are verified live.
\end{itemize}

\end{document}
"#
    .to_string()
}

pub fn template_beamer() -> String {
    r#"\documentclass{beamer}
\usetheme{default}

\title{Project Overview}
\author{Presenter Name}
\date{\today}

\begin{document}

\begin{frame}[plain]
  \maketitle
\end{frame}

\section{Motivation}
\begin{frame}{Key Objectives}
  \begin{itemize}
    \item Fast, native editing workflow
    \item Clean mathematical typesetting with $\alpha, \beta, \gamma$
    \item Automated error diagnostics and structure outline
  \end{itemize}
\end{frame}

\end{document}
"#
    .to_string()
}

pub fn template_letter() -> String {
    r#"\documentclass[11pt,a4paper]{letter}
\usepackage[utf8]{inputenc}

\signature{Your Name}
\address{123 Main Street \\ City, Country}

\begin{document}

\begin{letter}{Recipient Name \\ Organization \\ City}
\opening{Dear Colleague,}

Thank you for your recent correspondence. Please find enclosed the requested draft and summary notes.

\closing{Sincerely,}
\end{letter}

\end{document}
"#
    .to_string()
}
