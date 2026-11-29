<p align="center">
  <img src="assets/icon.png" alt="TexForge Icon" width="108" height="108" />
</p>

<h1 align="center">TexForge</h1>

<p align="center">
  <strong>A fast, modernized, native Rust LaTeX Studio with a built-in pdfLaTeX compiler, non-destructive PDF highlights &amp; pop-up notes, and bidirectional Live Preview editing.</strong>
</p>

---

## Overview

**TexForge** is a lightweight desktop LaTeX editor built from the ground up in Rust using `eframe`/`egui`. Inspired by TeXstudio's classic four-pane productivity layout, TexForge modernizes the experience with instant startup, zero-lag syntax highlighting, an embedded pure-Rust PDF 1.4 compiler (no external TeX Live or MiKTeX installation required), non-destructive PDF review annotations, and a WYSIWYG Live Edit mode that synchronizes and tracks changes simultaneously in both views.

---

## Key Features

- **Bundled Rust pdfLaTeX Compiler**: Compile directly to multi-page A4 PDF files with `F5` (**Build & View**) or **Export PDF**, with optional support for external `pdflatex`, `xelatex`, `lualatex`, and `latexmk`.
- **Non-Destructive PDF Highlights & Pop-up Notes**: Pick a highlight color (`Yellow`, `Mint`, `Sky`, `Rose`), activate the **Highlighter**, drag across any exact portion of text on the PDF preview, and attach a pop-up comment card. Notes are stored separately in a `.notes.json` sidecar file and embedded directly into exported PDFs—your `.tex` source code stays 100% untouched.
- **Bidirectional Live Preview Editing**: Switch the preview pane to **Live Edit** to edit titles, authors, headings, abstracts, paragraphs, equations, and lists—or insert new sections, equations, and lists—directly on the light paper sheet without writing raw LaTeX.
- **Simultaneous Change Tracking**: Additions (`+ ADDED`, green) and edits (`~ EDITED`, blue) are tracked in real time across both the LaTeX editor gutter and the PDF preview sheet, whether you type in code or in Live Edit mode.
- **Modern Four-Pane Workspace**:
  - **Left Sidepanel**: Live Document Structure outline (sections, labels with one-click `\ref` insert, `% TODO` markers), interactive **Files & Folders Explorer** (browse folders, filter LaTeX files, create new `.tex` files, and open files/PDFs with a click), searchable Math Symbol Palette (Greek, Operators, Relations, Arrows, Logic & Sets, Delimiters) with Favorites & Most Used, PDF Notes manager, Bookmarks, and live Document Statistics.
  - **Center Editor**: Multi-tab LaTeX editor with syntax highlighting, pixel-aligned line numbers, inline diagnostic & bookmark indicators, LaTeX & `\ref{...}` autocomplete (`Ctrl+Space`), Find & Replace (`Ctrl+F` with regex/case/whole-word), and a central quick-format toolbar.
  - **Bottom Dock**: Compiler Messages, parsed Log table (Errors / Warnings / Bad Boxes with click-to-jump), live Diagnostics checker, and Search Results.
  - **Right Preview & Smooth Split Handle**: Zoomable A4 paper preview (`50%`–`200%` using TeXstudio's $\sqrt{2}$ step factor), click-to-sync inverse search, and a smooth rounded-edge grab handle for flicker-free split resizing.
- **Interactive Wizards & Themes**: Quick Start Document Wizard, Tabular Wizard, Matrix/Array Wizard, plus **Modern Light** and **Modern Dark** themes (with the PDF paper sheet always kept crisp and light).

---

## Example Screenshots

### Main Workspace (Light Mode, Structure Outline & Inline PDF Note)
![TexForge Main Workspace](docs/screenshot-main.png)

### Modern Dark Mode & Live Preview Editing (Simultaneous Change Tracking)
![TexForge Dark Mode and Live Edit](docs/screenshot-dark-live-edit.png)

### Text-Selection Highlighter Mode & Math Symbol Palette
![TexForge Highlighter and Symbols](docs/screenshot-highlighter-symbols.png)

---

## Prebuilt Releases & Installers

Ready-to-use release packages are located in the `dist/` folder:

### Windows (64-bit)
- **Windows Installer**: `dist/TexForge-Setup-0.1.0-win64.exe`
  - Double-click to install TexForge to `%LOCALAPPDATA%\Programs\TexForge` (no administrator prompt required), create Start Menu and Desktop shortcuts with the TexForge icon, and register TexForge in Windows **Apps & Features** for clean uninstallation.
  - Supports silent installation via `TexForge-Setup-0.1.0-win64.exe --silent`.
  - An optional Inno Setup script is also included at `installer/texforge.iss`.
- **Portable Executable**: `dist/texforge-0.1.0-win64.exe` (run directly with no installation).

### Ubuntu / Debian Linux (`amd64` / `x86_64`, glibc 2.31+)
- **Debian / Ubuntu Package**: `dist/texforge_0.1.0_amd64.deb`
  ```bash
  sudo apt install ./dist/texforge_0.1.0_amd64.deb
  ```
  Installs `/usr/bin/texforge`, the desktop launcher entry, and the 256×256 application icon.
- **Standalone Release Binary**: `dist/texforge-0.1.0-linux-x86_64`
  ```bash
  chmod +x dist/texforge-0.1.0-linux-x86_64
  ./dist/texforge-0.1.0-linux-x86_64
  ```

---

## Building & Running

### Prerequisites
- [Rust toolchain](https://rustup.rs/) (`cargo` and `rustc` 1.84 or newer)

### Run from Source
```bash
cargo run --release
```

### Build Executable
```bash
cargo build --release
```
The compiled executable is placed in `target/release/texforge.exe` (Windows) or `target/release/texforge` (macOS/Linux).

### Headless Screenshot Capture
```bash
cargo run -- --screenshot path/to/output.png
```

---

## Quick Usage Guide

### 1. Compiling a PDF
- Click **Build & View** (`F5`) in the top toolbar to compile with the **Built-in pdfLaTeX** engine—no external LaTeX distribution is needed.
- Click **PDF** (or **File → Export Compiled PDF…**) to save a standalone `.pdf` file containing all rendered pages and your embedded highlight notes.
- To use a local TeX installation instead, select `pdflatex (ext)`, `xelatex (ext)`, `lualatex (ext)`, or `latexmk (ext)` from the compiler dropdown.

### 2. Adding Highlights & Pop-up Notes on the PDF
1. Choose a color chip (**Yellow**, **Mint**, **Sky**, or **Rose**) in the preview toolbar.
2. Click **Activate Highlighter**.
3. Drag your mouse across any specific word or phrase on the PDF page.
4. Click **+ Attach Note** to highlight that exact portion and open its pop-up comment card.
5. Click any `Note #N` badge at any time to view, edit, recolor, close (`×`), or **Delete** the note. Your LaTeX source file is never modified.

### 3. Editing in Live Preview Mode
1. Click **Live Edit** in the top toolbar or preview header.
2. Click directly into any title, heading, abstract, paragraph, equation, or list item on the paper sheet to edit it, or use the **Insert on page** buttons at the bottom of the sheet to add new blocks.
3. Watch your changes appear and highlight simultaneously in both the LaTeX editor and the preview. Click **Accept** in the top-right toolbar when you want to reset the tracked-changes baseline.

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `F5` | Build & View PDF |
| `F6` | Compile PDF |
| `F7` | Toggle Preview Pane |
| `F8` | Run Bibliography (BibTeX / Biber) |
| `Ctrl + N` / `Ctrl + O` | New / Open Document |
| `Ctrl + S` | Save Document (and PDF notes sidecar) |
| `Ctrl + F` / `Ctrl + R` | Find & Replace |
| `Ctrl + G` | Go to Line |
| `Ctrl + T` / `Ctrl + U` | Comment / Uncomment Current Line |
| `Ctrl + Space` | Trigger LaTeX / Label Autocomplete |
| `Ctrl + +` / `Ctrl + -` / `Ctrl + Wheel` | Zoom Editor Font Size |

---

## Project Assets

- `assets/icon.png` — 256×256 transparent PNG application icon (embedded at compile time for the window titlebar and taskbar).
- `assets/icon.ico` — Multi-resolution Windows ICO icon (`16×16` through `256×256`).
- `docs/screenshot-*.png` — Example application screenshots.
