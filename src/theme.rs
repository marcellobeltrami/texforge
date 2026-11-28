use egui::{Color32, Stroke, Visuals};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppTheme {
    ModernLight,
    ModernDark,
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub bg_window: Color32,
    pub bg_panel: Color32,
    pub bg_editor: Color32,
    pub bg_gutter: Color32,
    pub bg_toolbar: Color32,
    pub bg_active_line: Color32,
    pub bg_tab_active: Color32,
    pub bg_tab_inactive: Color32,
    pub bg_preview_desk: Color32,
    pub border: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub success: Color32,
    pub error: Color32,
    pub warning: Color32,
    pub badbox: Color32,
    // Syntax highlighting
    pub syn_text: Color32,
    pub syn_keyword: Color32,
    pub syn_structure: Color32,
    pub syn_env: Color32,
    pub syn_math: Color32,
    pub syn_comment: Color32,
    pub syn_todo_bg: Color32,
    pub syn_todo_fg: Color32,
    pub syn_brace: Color32,
    pub syn_number: Color32,
    pub syn_ampersand: Color32,
}

impl AppTheme {
    pub fn palette(self) -> Palette {
        match self {
            AppTheme::ModernLight => Palette {
                bg_window: Color32::from_rgb(245, 247, 250),
                bg_panel: Color32::from_rgb(248, 249, 252),
                bg_editor: Color32::from_rgb(255, 255, 255),
                bg_gutter: Color32::from_rgb(244, 246, 249),
                bg_toolbar: Color32::from_rgb(240, 243, 247),
                bg_active_line: Color32::from_rgb(236, 244, 255),
                bg_tab_active: Color32::from_rgb(255, 255, 255),
                bg_tab_inactive: Color32::from_rgb(234, 238, 244),
                bg_preview_desk: Color32::from_rgb(225, 229, 236),
                border: Color32::from_rgb(212, 218, 228),
                text_primary: Color32::from_rgb(26, 32, 44),
                text_muted: Color32::from_rgb(104, 115, 133),
                accent: Color32::from_rgb(37, 99, 235),
                accent_soft: Color32::from_rgb(219, 234, 254),
                success: Color32::from_rgb(22, 163, 74),
                error: Color32::from_rgb(220, 38, 38),
                warning: Color32::from_rgb(202, 138, 4),
                badbox: Color32::from_rgb(37, 99, 235),
                // Syntax colors modeled after TeXstudio modernized for clarity
                syn_text: Color32::from_rgb(28, 34, 45),
                syn_keyword: Color32::from_rgb(148, 27, 47),
                syn_structure: Color32::from_rgb(14, 108, 186),
                syn_env: Color32::from_rgb(22, 121, 74),
                syn_math: Color32::from_rgb(33, 128, 86),
                syn_comment: Color32::from_rgb(117, 129, 145),
                syn_todo_bg: Color32::from_rgb(206, 236, 186),
                syn_todo_fg: Color32::from_rgb(39, 92, 25),
                syn_brace: Color32::from_rgb(107, 70, 193),
                syn_number: Color32::from_rgb(180, 83, 9),
                syn_ampersand: Color32::from_rgb(190, 24, 93),
            },
            AppTheme::ModernDark => Palette {
                bg_window: Color32::from_rgb(22, 25, 32),
                bg_panel: Color32::from_rgb(27, 31, 40),
                bg_editor: Color32::from_rgb(19, 22, 29),
                bg_gutter: Color32::from_rgb(24, 28, 36),
                bg_toolbar: Color32::from_rgb(30, 35, 45),
                bg_active_line: Color32::from_rgb(33, 41, 56),
                bg_tab_active: Color32::from_rgb(19, 22, 29),
                bg_tab_inactive: Color32::from_rgb(32, 37, 47),
                bg_preview_desk: Color32::from_rgb(36, 41, 52),
                border: Color32::from_rgb(52, 60, 76),
                text_primary: Color32::from_rgb(226, 232, 240),
                text_muted: Color32::from_rgb(140, 152, 172),
                accent: Color32::from_rgb(96, 165, 250),
                accent_soft: Color32::from_rgb(37, 58, 92),
                success: Color32::from_rgb(74, 222, 128),
                error: Color32::from_rgb(248, 113, 113),
                warning: Color32::from_rgb(250, 204, 21),
                badbox: Color32::from_rgb(96, 165, 250),
                // Modern Dark LaTeX syntax palette
                syn_text: Color32::from_rgb(224, 230, 240),
                syn_keyword: Color32::from_rgb(244, 138, 154),
                syn_structure: Color32::from_rgb(96, 185, 255),
                syn_env: Color32::from_rgb(110, 231, 183),
                syn_math: Color32::from_rgb(134, 239, 172),
                syn_comment: Color32::from_rgb(122, 134, 154),
                syn_todo_bg: Color32::from_rgb(47, 88, 52),
                syn_todo_fg: Color32::from_rgb(187, 247, 208),
                syn_brace: Color32::from_rgb(196, 167, 255),
                syn_number: Color32::from_rgb(251, 191, 36),
                syn_ampersand: Color32::from_rgb(244, 114, 182),
            },
        }
    }

    pub fn apply_visuals(self, ctx: &egui::Context) {
        let p = self.palette();
        let mut visuals = match self {
            AppTheme::ModernLight => Visuals::light(),
            AppTheme::ModernDark => Visuals::dark(),
        };
        visuals.window_fill = p.bg_window;
        visuals.panel_fill = p.bg_panel;
        visuals.extreme_bg_color = p.bg_editor;
        visuals.faint_bg_color = p.bg_toolbar;
        visuals.code_bg_color = p.bg_toolbar;
        visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_primary);
        visuals.widgets.inactive.bg_fill = p.bg_toolbar;
        visuals.widgets.inactive.weak_bg_fill = p.bg_toolbar;
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
        visuals.widgets.active.bg_fill = p.accent_soft;
        visuals.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
        visuals.selection.bg_fill = p.accent_soft;
        visuals.selection.stroke = Stroke::new(1.0, p.accent);
        visuals.window_rounding = egui::Rounding::same(8.0);
        visuals.menu_rounding = egui::Rounding::same(6.0);
        ctx.set_visuals(visuals);

        // Increase default UI typography by +2 pt across all text styles
        ctx.style_mut(|style| {
            use egui::{FontFamily, FontId, TextStyle};
            style.text_styles.insert(
                TextStyle::Small,
                FontId::new(11.5, FontFamily::Proportional),
            );
            style.text_styles.insert(
                TextStyle::Body,
                FontId::new(14.5, FontFamily::Proportional),
            );
            style.text_styles.insert(
                TextStyle::Button,
                FontId::new(14.5, FontFamily::Proportional),
            );
            style.text_styles.insert(
                TextStyle::Monospace,
                FontId::new(14.0, FontFamily::Monospace),
            );
            style.text_styles.insert(
                TextStyle::Heading,
                FontId::new(20.0, FontFamily::Proportional),
            );
        });
    }
}
