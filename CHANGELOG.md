# Changelog

All notable changes to **NihiPerfCAD** will be documented in this file.

## [0.1.0] - 2026-12-31 (Initial Public Release)

### Highlights
- **KiCad-Based Workflow & Perfboard CAD Engine**:
  - High-precision integer micrometer (`i32` µm) coordinate engine supporting 2.54 mm, 1.27 mm, 2.00 mm, and custom pitches.
  - Direct left-drag component movement, lead-end drag stretching for axial parts, box selection, unlimited Undo/Redo (`Ctrl+Z` / `Ctrl+Y`), and game-style interactive key remapping.
  - LTspice-inspired vector tool cursors (scissors for `F5` delete mode, open/closed hand for Move/Drag, color-coded wire pen, etc.).
- **Board-Hole Snapping & Individual Free Placement Mode**:
  - Pins and wire vertices snap strictly to valid board holes by default, with per-component / per-wire right-click toggle for Free Placement Mode.
- **6-Type Wiring & Custom Wire Widths**:
  - Top/Bottom × Tinned, Enamel, and Jumper wires with customizable colors, default width, and individual/batch mm-scale width overrides (`0.10–3.00 mm`).
- **KiCad-Style Real-Time 3D Viewer (`Alt+3`) & 3D Model Export**:
  - Interactive in-app 3D viewer (orbit, pan, zoom, Top/Bottom/Front/Iso presets, visibility toggles, XYZ axis gizmo).
  - Full 3D assembly export (board, copper pads, components, exact-diameter 3D wires, solder fillets) in **GLB (glTF 2.0)**, **OBJ + MTL**, **Binary STL**, and **VRML 2.0 (`.wrl`)**.
- **Parametric Parts & Board Rotation**:
  - Configurable 1-row / 2-row × 1–40 pin headers, pin sockets, and right-angle headers without duplicating library entries.
  - Board rotation (90° CCW / 90° CW / 180°) with option to rotate placed components & wires together or rotate the board alone.
- **Extensive Built-In Standard Library (18 Boards + 147 Components = 165 Total)**:
  - Akizuki Type-A / B / C / D (double-sided PTH, single-sided, breadboard pattern, 1.27 mm, 2.00 mm, stripboard, slim, round D50.8 / D27 mm).
  - 147 unified, package-deduplicated KiCad THT & Akizuki popular components: resistors & trimpots (inline, triangle 3362P/GF063P, multiturn 3296W/3006P, dual-gang pot), capacitors (ceramic, film, electrolytic, tantalum, trimmer, supercap), diodes (DO-35/DO-41/DIP-4 bridge/LEDs/7-seg/photointerrupter), inductors/crystals/buzzer, package-clean transistor/MOSFET lineup (TO-92, TO-92L, TO-126, TO-251/IPAK, TO-220 V/H, TO-247-3 V/H, TO-247-4, TO-3, SOT-23/SOT-223 DIP adapters), DIP-4..40 & SIP-9 ICs, JST XH/XA V/H, 5.08 mm & 2.54 mm terminal blocks, DC/audio/RCA/SMA/RJ-45/USB-B/Micro-USB jacks, switches/rotary encoder/DIP rotary/relays/fuses/PPTC, 17 DC-DC & low-noise power modules, and 21 Akizuki & dev modules (Seeed XIAO, Pico, Arduino, ESP32, DRV8835, TB6612, ADT7410, PCA9306, HX711, PAM8403, CH340E, DHT11, LCD 16x2, OLED).
  - Dedicated visual **Component Library Editor** (`NihiPerfCAD-LibEditor.exe`).
- **KiCad Interop, Outputs & AI Headless CLI**:
  - KiCad `.net` netlist import/export, live net extraction, ratsnest, and DRC (bare wire shorts, pin collisions, courtyard overlaps, board bounds).
  - KiCad `.kicad_mod` / `.kicad_sym` / `.wrl` import with automatic 3D top-view PNG rendering.
  - 1:1 exact-scale PDF, SVG, PNG, clipboard copy (supporting Top, Bottom, and combined **Top & Bottom** layout with selectable Right/Left/Bottom/Top flip hinge axis), and BOM (CSV) exports.
  - Deterministic JSON-driven headless CLI (`nihiperfcad-cli.exe`) and GUI AI Console.
- **Multi-Language Support, Cross-Platform Installers & Documentation**:
  - Cross-platform support for **Windows (x64 / ARM64)**, **macOS (Apple Silicon ARM64 / Intel x64)**, and **Linux (x64 / ARM64)** with native system font fallback, read-only install directory user-data seeding, and OS-native file/dialog integration.
  - Native installers & automated CI/CD release pipeline (`.github/workflows/ci.yml`, `release.yml`, `packaging/`): Inno Setup `.exe` + portable `.zip` with `install.ps1` for Windows, `.app` + `.dmg` for macOS, `.deb` + universal `install.sh` `.tar.gz` for Linux.
  - 8 UI languages (`ja`, `en`, `zh-CN`, `zh-TW`, `ko`, `de`, `fr`, `es`) with localized built-in libraries.
  - User manuals in Japanese, English, and Simplified Chinese (Markdown & PDF under `docs/manual/`).
