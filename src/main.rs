#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod annotations;
mod app;
mod compiler;
mod file_dialog;
mod latex;
mod pdf_compiler;
mod preview;
mod symbols;
mod theme;
mod wizards;

use std::path::PathBuf;

use app::TexForgeApp;

const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn load_app_icon() -> Option<egui::IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

fn parse_cli_args() -> (Option<PathBuf>, Option<String>) {
    let mut screenshot_path = None;
    let mut demo_preset = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--screenshot" {
            screenshot_path = args.next().map(PathBuf::from);
        } else if let Some(rest) = arg.strip_prefix("--screenshot=") {
            screenshot_path = Some(PathBuf::from(rest));
        } else if arg == "--demo" {
            demo_preset = args.next();
        } else if let Some(rest) = arg.strip_prefix("--demo=") {
            demo_preset = Some(rest.to_string());
        }
    }
    (screenshot_path, demo_preset)
}

/// Loads OS system symbol/math fallback fonts so Unicode math glyphs (ℝ, ⊂, ∑, ∫, α..Ω, ₖ, ₁, etc.) render crisply.
fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let candidate_paths: &[(&str, &str)] = &[
        #[cfg(target_os = "windows")]
        ("sys_segoe_ui", r"C:\Windows\Fonts\segoeui.ttf"),
        #[cfg(target_os = "windows")]
        ("sys_segoe_sym", r"C:\Windows\Fonts\seguisym.ttf"),
        #[cfg(target_os = "windows")]
        ("sys_cambria_math", r"C:\Windows\Fonts\cambria.ttc"),
        #[cfg(target_os = "macos")]
        ("sys_apple_sym", "/System/Library/Fonts/Apple Symbols.ttf"),
        #[cfg(target_os = "linux")]
        ("sys_dejavu", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
    ];

    for (name, path) in candidate_paths {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert((*name).to_string(), egui::FontData::from_owned(bytes).into());
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .push((*name).to_string());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push((*name).to_string());
        }
    }

    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    let (screenshot_path, demo_preset) = parse_cli_args();
    let is_screenshot = screenshot_path.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("TexForge — Modern LaTeX Studio")
        .with_inner_size([1380.0, 860.0])
        .with_min_inner_size([920.0, 600.0]);

    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(std::sync::Arc::new(icon));
    }

    if is_screenshot {
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    #[cfg(target_os = "macos")]
    if is_screenshot {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "TexForge — Modern LaTeX Studio",
        options,
        Box::new(move |cc| {
            configure_fonts(&cc.egui_ctx);
            let mut app = TexForgeApp::new(screenshot_path);
            if let Some(preset) = demo_preset.as_deref() {
                app.apply_demo_preset(preset);
            }
            Ok(Box::new(app))
        }),
    )
}
