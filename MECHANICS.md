# TeXstudio 4.9.10 Reverse-Engineered Mechanics & Binary Constants

Extracted directly from `C:\Users\marce\Downloads\texstudio-4.9.10-win-portable-qt6\texstudio.exe` (PE x86_64, ImageBase `0x140000000`, 108,581 COFF symbols, Qt6) via symbol-table parsing and x86-64 RIP-relative `.text` → `.rdata` instruction analysis.

## 1. Core Function Addresses

| Subsystem | Binary Symbol | Function Address |
|---|---|---|
| Build Manager Options | `BuildManager::registerOptions(ConfigManagerInterface&)` | `0x1400754f0` |
| Config Manager Constructor | `ConfigManager::ConfigManager(QObject*)` | `0x1400e9130` |
| Config Option Registration | `ConfigManager::registerOption(...)` | `0x1400e7fc0` |
| Config Loader | `ConfigManager::readSettings(bool)` | `0x1400fdae0` |
| LaTeX Completer | `LatexCompleter::LatexCompleter(...)` | `0x14017c1c0` |
| LaTeX Editor View | `LatexEditorView::LatexEditorView(...)` | `0x1401d6e30` |
| Log Parser | `LatexLogModel::parseLogDocument(QTextDocument*, QString)` | `0x1401d8b50` |
| Quick Start Wizard | `QuickDocumentDialog::QuickDocumentDialog(...)` | `0x14022a720` |
| Structure Sync | `Texstudio::updateCurrentPosInStructure(...)` | `0x1402b2230` |
| Main Menu Setup | `Texstudio::setupMenus()` | `0x140309120` |
| Toolbar Setup | `Texstudio::setupToolBars()` | `0x14031ed30` |
| LaTeX Parser Init | `LatexParser::init()` | `0x14046ecc0` |
| Internal PDF Viewer | `PDFDocument::PDFDocument(PDFDocumentConfig*, bool)` | `0x140518db0` |

## 2. Exact Constants Extracted from Machine Instructions

### Build & Compiler Rules (`BuildManager::registerOptions` @ `0x1400754f0`, `ConfigManager::ConfigManager` @ `0x1400e9130`)
- **Default build chain**: `txs:///compile | txs:///view` (`F5`), default compiler `txs:///pdflatex` (`F6`), viewer `txs:///view-pdf` (`F7`), bibliography `txs:///bibtex`/`txs:///biber` (`F8`).
- **Default pdfLaTeX flags**: `pdflatex -synctex=1 -interaction=nonstopmode %.tex`
- **`Tools/Automatic Rerun Commands`** (`0x140075700`): `compile|latex|pdflatex|lualatex|xelatex`
- **`Tools/Automatic Rerun Times`** (`0x1400ee53d`): `5`
- **`Tools/Max Expanding Nesting Deep`** (`0x14007557d`): `10`
- **`Tools/Preview Compile Time Out`** (`0x140075920`): `15000` ms
- **`LogView/WarnIfFileSizeLargerMB`** (`0x1400efea3`, `f64` at `0x140752748`): `16.0` MB

### Editor & Files Defaults (`ConfigManager::ConfigManager` @ `0x1400e9130`)
- **`Files/Max Recent Files`** (`0x1400eb34e`): `5`
- **`Files/Max Recent Projects`** (`0x1400eb3a2`): `3`
- **`Files/Max Recent Sessions`** (`0x1400eb3f6`): `5`
- **`Files/AutoDetectEncodingFromChars`** (`0x1400eb18c`): `true` (`1`)
- **`Files/AutoDetectEncodingFromLatex`** (`0x1400eb1dd`): `true` (`1`)
- **`Editor/WordWrapMode`** (`0x1400ec08f`): `1` (enabled)
- **`Editor/WrapLineWidth`** (`0x1400ec0e2`): `80` columns
- **`Editor/Auto Indent`** (`0x1400ec302`): `true` (`1`)
- **`Editor/Show Indent Guides`** (`0x1400ec483`): `true` (`1`)
- **`Editor/TabStop`** (`0x1400ec9ad`): `4` spaces
- **`Editor/MaxImageTooltipWidth`** (`0x1400ecaf9`): `400` px
- **`Editor/Mouse Wheel Zoom`** (`0x1400ed143`): `true` (`1`)
- **`Editor/Completion Tab Relative Font Size Percent`** (`0x1400ed6f4`): `100` %
- **`Editor/Completion Auto Insert Math`** (`0x1400ed747`): `true` (`1`)

### GUI & Preview Formulas (`ConfigManager::ConfigManager` @ `0x1400e9130`, `PDFDocument::PDFDocument` @ `0x140518db0`)
- **`GUI/ToobarIconSize`** (`0x1400ef19c`): `24` px
- **`GUI/SymbolSize`** (`0x1400ef1d8`): `32` px
- **`GUI/SecondaryToobarIconSize`** (`0x1400ef214`): `16` px
- **`GUI/PDFToobarIconSize`** (`0x1400ef250`): `16` px
- **`Preview/Mode`** (`0x1400ef40b`): `4`
- **`Preview/Auto Preview`** (`0x1400ef450`): `true` (`1`)
- **`Preview/Auto Preview Delay`** (`0x1400ef495`): `300` ms
- **`Preview/SegmentPreviewScalePercent`** (`0x1400ef4da`): `150` %
- **`Preview/CacheSize`** (`0x1400ef7f0`): `512` MB
- **`Preview/DPI`** (`0x1400ef951`): `96`
- **`Preview/Scale`** (`0x1400ef9e9`): `100` %
- **`Preview/ZoomStepFactor`** (`0x1400efa89`, `f64` at `0x140752740`): `1.4142135` ($\sqrt{2}$, multiplicative zoom formula: `zoom_in = scale * 1.4142135`, `zoom_out = scale / 1.4142135`)
- **`Preview/Magnifier Size`** (`0x1400efacc`): `300` px
- **`Preview/Laser Pointer Size`** (`0x1400efbf9`): `25` px
- **`Preview/HighlightDuration`** (`0x1400efd3b`): `2000` ms

### Quick Start Wizard Defaults (`QuickDocumentDialog::QuickDocumentDialog` @ `0x14022a720`)
- Typeface size choices (`0x14022a7e9`, `0x14022a8bf`, `0x14022a970`): `10pt`, `11pt`, `12pt`
- Default document class: `article`, paper size: `a4paper`, input encoding: `utf8`, font encoding: `T1`, AMS packages: `true`, `graphicx`: `true`, `makeidx`: `false`

### Estimated Layout Dimensions (not stored as fixed constants in `ConfigManager`)
- Default window size: `1380 x 860` px (estimated)
- Left sidepanel default width: `240` px (estimated)
- Bottom dock default height: `175` px (estimated)
- Right preview pane default width: `450` px (estimated)
- Editor default font size: `14.0` px monospace (estimated)
