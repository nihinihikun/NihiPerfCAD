<p align="center">
  <img src="assets/icon.png" alt="NihiPerfCAD Icon" width="112" />
</p>

<h1 align="center">NihiPerfCAD</h1>

<p align="center">
  <strong>Native Rust Cross-Platform Perfboard / Universal PCB Layout &amp; Wiring CAD</strong><br/>
  Windows &middot; macOS &middot; Linux (x64 / ARM64) &middot; KiCad-Style Workflow &middot; Real-Time 3D Viewer &middot; 165 Built-In Libraries &middot; 8 UI Languages
</p>

<p align="center">
  <a href="README.md">日本語</a> &nbsp;|&nbsp;
  <a href="README.en.md"><strong>English</strong></a> &nbsp;|&nbsp;
  <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux%20(x64%2FARM64)-0078D6" alt="Cross-Platform" />
  <img src="https://img.shields.io/badge/Built%20with-Rust-dea584?logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/Libraries-18%20Boards%20%2B%20147%20Parts-16a34a" alt="165 Libraries" />
  <img src="https://img.shields.io/badge/Languages-8%20UI%20Languages-0284c7" alt="8 Languages" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue" alt="MIT License" /></a>
</p>

> **Translation Notice**  
> NihiPerfCAD supports 8 UI languages (**Japanese, English, Simplified Chinese, Traditional Chinese, Korean, German, French, and Spanish**) selectable in Settings.  
> **Please note:** The author only understands **Japanese and English**. Translations in other languages (including manuals and library entries) may contain inaccuracies, unnatural wording, or issues. Contributions and corrections via Issues or Pull Requests are welcome.

---

## Screenshots

| Main Editor (2D Layout, Wiring & Live DRC) | Real-Time 3D Viewer (`Alt+3`) |
| :---: | :---: |
| <img src="assets/screenshots/editor_main.jpg" alt="NihiPerfCAD Main Editor" width="100%" /> | <img src="assets/screenshots/viewer_3d.jpg" alt="NihiPerfCAD 3D Viewer" width="100%" /> |

---

## Quick Start

1. **Download & Launch**: Grab the installer or portable archive for your OS from [GitHub Releases](https://github.com/nihinihikun/NihiPerfCAD/releases) (Windows `.exe`/`.zip`, macOS `.dmg`, Linux `.deb`/`.tar.gz`), install or extract it, and launch `NihiPerfCAD`.
2. **Choose a Perfboard**: Open the left **Boards** tab and click one of the 18 built-in boards (Akizuki Type-A/B/C/D, breadboard pattern, stripboard, etc.).
3. **Place & Adjust Components**: Press `A` (or use the **Parts** tab) to search and click to place components. **Left-drag** to move, `R` to rotate, `F` / `B` for Top / Bottom mounting, and **drag a lead end** to stretch axial resistors/capacitors/diodes (right-click → **Enable Free Placement Mode** when off-hole placement is needed).
4. **Route Wires & Check Live DRC**: Press `X` to enter Wire mode (`Tab` flips side; `1` Tinned / `2` Enamel / `3` Jumper). Press `V` to flip between Top and Bottom Mirrored Solder View, and verify shorts or overlaps live in the right **Net/DRC** tab.
5. **Inspect in 3D & Export**: Press `Alt+3` to open the **Real-Time 3D Viewer**, then use **File → Export Image / 1:1 PDF / 3D / BOM** to export combined Top & Bottom 1:1 scale PDFs, PNG/SVG, BOM CSV, or GLB/OBJ/STL/VRML 3D models.

---

## User Manuals (PDF / Markdown)

| Language | PDF Manual (Print / Offline) | Markdown |
| :--- | :--- | :--- |
| **English** | [NihiPerfCAD_User_Manual_en.pdf](docs/manual/NihiPerfCAD_User_Manual_en.pdf) | [manual_en.md](docs/manual/manual_en.md) |
| **日本語 (Japanese)** | [NihiPerfCAD_User_Manual_ja.pdf](docs/manual/NihiPerfCAD_User_Manual_ja.pdf) | [manual_ja.md](docs/manual/manual_ja.md) |
| **简体中文 (Simplified Chinese)** | [NihiPerfCAD_User_Manual_zh-CN.pdf](docs/manual/NihiPerfCAD_User_Manual_zh-CN.pdf) | [manual_zh-CN.md](docs/manual/manual_zh-CN.md) |

---

## Key Features

- **KiCad-Based Workflow, Game-Style Key Remapping & LTspice-Style Tool Cursors**:
  - Direct left-drag component movement, lead-end drag stretching for axial parts, box selection, and unlimited Undo/Redo.
  - Rebind any shortcut interactively in **Settings → Keybindings** just like a video game.
  - Vector tool cursors (scissors in `F5` delete mode, open/closed hand in Move/Drag, color-coded wire pen) show active mode clearly.
- **Board-Hole Snapping & Individual Free Placement Mode**:
  - By default (`free_placement = false`), all component pins and wire vertices are constrained to valid board holes/pads.
  - **Right-click any component or wire** (or use Properties / toolbar) to enable **Free Placement Mode** individually when off-hole placement is needed.
- **KiCad-Style Real-Time 3D Viewer (`Alt+3`) & 3D Model Export**:
  - Press `Alt+3` or click **🧊 3D Viewer** to orbit, pan, and zoom the full 3D assembly in real time (in 3D, tinned wires render in metallic silver, enamel wires in metallic copper, and jumper wires in their assigned/custom insulation colors).
  - Export to full-color PBR **glTF 2.0 (`.glb`)**, colored **OBJ + MTL (`.obj`)**, **Binary STL (`.stl`)** for MCAD clearance checks, and KiCad-compatible **VRML 2.0 (`.wrl`)** with exact individual wire diameters.
- **Customizable Wire Widths (Default + Individual / Batch Override)**:
  - 6 wire types (Top / Bottom × Tinned, Enamel, Jumper) with customizable colors and uniform default width (`0.60 mm`), plus per-wire / batch overrides (`0.10–3.00 mm`).
- **Parametric Pin Headers & Pin Sockets**:
  - Configure **1-row or 2-row × 1–40 pins** (straight header, socket, and right-angle header) before or after placement.
- **Board Orientation Rotation**:
  - Rotate the board 90° CCW / 90° CW / 180° from the **Boards** tab, choosing whether placed components and wires rotate along with it.
- **Clear Top / Bottom Visualization & Top-Right Theme Toggle**:
  - Toggle Dark / Light themes from the `☀ / 🌙` button at the top-right corner.
  - Background tones gently distinguish Top View (cool) from Bottom Mirrored Solder View (warm), while opposite-side parts render translucent with dashed outlines immediately upon pressing `F` / `B`.
- **Localized 8-Language UI & Built-In Libraries**:
  - Built-in board/component names, categories, and descriptions follow the active UI language (English base + `[name_i18n]`; custom Japanese-only or single-language user libraries also work out of the box).
- **Combined Top & Bottom 2D/PDF Exports, KiCad Interop & AI Headless CLI**:
  - Export **Top**, **Bottom**, or **Top & Bottom together** in one PNG / SVG / 1:1 PDF / clipboard image, choosing which board edge (**Right / Left / Bottom / Top Edge**) acts as the flip hinge (with fold-axis guide, mirrored rulers, and live mini diagram).
  - KiCad `.net` netlist import/export, `.kicad_mod`/`.kicad_sym`/`.wrl` import, BOM CSV export, live DRC, and deterministic JSON CLI (`nihiperfcad-cli`).

---

## Built-In Standard Library (165 Entries Total)

Generic components (transistors, MOSFETs, diodes, DIP ICs, etc.) are **deduplicated by physical package with consistent naming**—assign specific part numbers (e.g. `2SC1815`, `IRLZ44N`, `7805`) in the **Value** field after placement.

### Perfboards (18 Boards — Akizuki Standard & Special Shapes)

| Series | Included Boards |
| :--- | :--- |
| **Type-A (155×114 mm)** | Double-sided PTH (`AE-A-TH`), Single-sided (`AE-A-SS`) |
| **Type-B (95×72 mm)** | Double-sided PTH (`AE-B-TH`), Single-sided (`AE-B-SS`), Breadboard pattern (`AE-B-BB`), 1.27 mm pitch (`AE-B-127`) |
| **Type-C (72×47 mm)** | Double-sided PTH (`AE-C-TH`), Single-sided (`AE-C-SS`), Breadboard pattern (`AE-C-BB`), 1.27 mm (`AE-C-127`), 2.00 mm (`AE-C-200`), Stripboard (`STRIP-C`) |
| **Type-D (47×36 mm)** | Double-sided PTH (`AE-D-TH`), Single-sided (`AE-D-SS`), Breadboard pattern (`AE-D-BB`) |
| **Special Shapes** | Slim strip (`155×25 mm`), Round (`D50.8 mm`), Mini Round (`D27 mm`) |

### Electronic Components (147 Parts — Unified Packages & Akizuki Popular Lineup)

| Category | Count | Highlights |
| :--- | :---: | :--- |
| **Resistors** | 12 | 1/4W, 1/2W, 5W cement (axial stretchable), trimpots (inline, triangle 3362P/GF063P, multiturn 3296W V / 3006P H), 9 mm & dual-gang 6P pots, SIP-8/9 arrays, CdS LDR |
| **Capacitors** | 10 | Stretchable ceramic, 2.54 mm ceramic, 5.08 mm box film, D5 / 6.3 / 8 / 10 mm electrolytics, tantalum, trimmer cap, supercapacitor D11.5 mm |
| **Diodes & LEDs** | 8 | DO-35 & DO-41 (axial stretchable), bridge rectifier (DIP-4), LED 3 mm / 5 mm, RGB LED 5 mm (4P), 7-segment LED 1-digit (10P), photointerrupter (4P) |
| **Inductors & Crystals** | 6 | Axial inductor (stretchable), D8 mm power inductor, HC-49S & cylindrical crystals, ceramic resonator (3P), D12 mm buzzer |
| **Transistors & FETs** | 12 | TO-92, TO-92L, TO-126 (Vertical), TO-251 / IPAK (Vertical), TO-220 (Vertical/Horizontal), TO-247-3 (Vertical/Horizontal), TO-247-4 (Vertical), TO-3, SOT-23 (DIP-3 Adapter), SOT-223 / DPAK (DIP-4 Adapter) |
| **ICs & Sockets** | 14 | DIP-4 / 6 / 8 / 14 / 16 / 18 / 20 / 24 (300/600 mil) / 28 (300/600 mil) / 32 / 40 (600 mil), SIP-9 (2.54 mm) |
| **Connectors & Headers** | 33 | Parametric headers/sockets/right-angle, test pin, jumper, JST XH V/H (2–6P), JST XA V/H (2–4P), terminal blocks 5.08 mm (2–4P) & 2.54 mm (2–3P), DC/audio/RCA/SMA/RJ-45 jacks, USB-B & Micro-USB breakout |
| **Switches & Relays** | 14 | Tactile 6×6 mm / 12×12 mm / 2P, slide SPDT / DPDT, toggle SPDT, rotary encoder w/ switch (5P), 4/8-pos DIP switches, DIP rotary 0-9, G5V-1 / G5V-2 relays, 5×20 mm fuse holder, PPTC polyfuse |
| **Power & DC-DC** | 17 | DC-DC 3-Pin SIP V/H (OKI-78SR / M78AR033 / BP5293 / R-78E), AE-LXDC55 / AE-XCL102 / AE-XC9306 / AE-TPS61230 / AE-TPS63802 / AE-TPS63000 / AE-LMR14050 / AE-NJW4131 / AE-TPS7A4700 / AE-OKL-T/6, MP1584EN, Isolated DC-DC SIP-4 / SIP-7 / SIP-7 Wide / DIP-8 |
| **Modules & Dev Boards** | 21 | Seeed XIAO (14P), Raspberry Pi Pico (40P), Arduino Nano / Pro Mini, ESP32-DevKitC, AE-BME280 / AE-BNO055 / AE-FT234X / AE-AQM0802A / AE-DRV8835 / AE-TB6612 / AE-ADT7410 / AE-PCA9306 / CH340E, HX711, PAM8403, DHT11, OLED 0.96", LCD 16×2 (16P), USB-C breakout, IR receiver |

### Community Library (Third-Party Boards & Components)

A dedicated community repository is available for browsing, downloading, and sharing third-party modules, sensors, special packages, and commercial/custom perfboards:

- **Community Library Repository**: **[NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.en.md)** ([Top / 日本語](https://github.com/nihinihikun/NihiPerfCAD-Community-Library) | [简体中文](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.zh-CN.md))
- **Web Catalog & 1-Click Individual ZIP Downloads**: https://nihinihikun.github.io/NihiPerfCAD-Community-Library/
- **Automated PR Review & Auto-Merge**: Follow [CONTRIBUTING.en.md](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/CONTRIBUTING.en.md) to submit your library via Pull Request — GitHub Actions validates, merges, and publishes individual `.zip` downloads automatically.

---

## Installation (Windows / macOS / Linux — x64 & ARM64)

Download prebuilt installers or portable archives from **GitHub Releases**:

| OS / Architecture | Package Formats | Install Notes |
| :--- | :--- | :--- |
| **Windows (x64 / ARM64)** | `*-setup.exe` (Inno Setup)<br>`*-portable.zip` | Run the GUI installer for Start Menu shortcuts, `.npcad` associations, and CLI PATH. Or extract the portable ZIP (also includes no-admin `install.ps1`). |
| **macOS (Apple Silicon ARM64 / Intel x64)** | `*-macos-arm64.dmg`<br>`*-macos-x64.dmg` | Open the `.dmg` and drag `NihiPerfCAD.app` and `NihiPerfCAD-LibEditor.app` into `Applications`. Built-in libraries seed automatically into `~/Library/Application Support/NihiPerfCAD`. Because this open-source build is not Apple-notarized, if Gatekeeper blocks the first launch (macOS 15+), open **System Settings → Privacy & Security → Open Anyway** (or run `xattr -cr /Applications/NihiPerfCAD.app`). |
| **Linux (x64 / ARM64)** | `nihiperfcad_*_amd64.deb`<br>`nihiperfcad_*_arm64.deb`<br>`*-linux-*.tar.gz` | On Debian / Ubuntu / Raspberry Pi OS, run `sudo apt install ./nihiperfcad_*.deb`. On other distros, extract `.tar.gz` and run `./install.sh` (custom directory: `./install.sh --prefix <dir>`, system-wide: `sudo ./install.sh --system`), or run directly as portable. |

---

## Binaries

| Binary | Description |
| :--- | :--- |
| `NihiPerfCAD` (`.exe`) | Main perfboard editor GUI (`NihiPerfCAD <file.npcad>`) |
| `NihiPerfCAD-LibEditor` (`.exe`) | Dedicated 2D visual component library editor GUI |
| `nihiperfcad-cli` (`.exe`) | Headless JSON CLI for AI & automation (`nihiperfcad-cli --help` / `nihiperfcad-cli schema`) |

---

## Default Controls (KiCad-Based)

- **Left-drag on part**: Direct snap move (`R` rotate & `F`/`B` side work while moving)
- **Left-drag on axial lead end**: Stretch variable-span components
- **Right-click on part / wire**: Context menu (**Enable/Disable Free Placement Mode**, rotate, flip side, duplicate, delete)
- **Middle-drag / Right-drag / `Space` + Left-drag**: Pan; mouse wheel zooms at cursor
- `A`: Component search / `R`・`Shift+R`: Rotate / `F`・`B`: Top / Bottom mounting side
- `V`: Flip Board Top ↔ Bottom Mirrored View / `Alt+3`: Toggle **3D Viewer**
- `X`: Wire mode (`Tab` flips side; `1` Tinned / `2` Enamel / `3` Jumper)
- `M`: Move / `D`: Drag (rubberband wires) / `F5`: Scissors delete / `Delete`: Delete selection
- `Home`・`Space`: Fit view / `G`: Grid snap / `Ctrl+Z`・`Ctrl+Y` (`Cmd` on macOS): Undo / Redo

---

## Building from Source & Packaging

Requires a stable Rust toolchain. On Linux, install `libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libx11-dev libgl1-mesa-dev pkg-config` first.

```bash
cargo build --release --workspace
cargo test --workspace
```

See [packaging/README.md](packaging/README.md) to build native installers (`.exe` / `.dmg` / `.deb` / `.zip` / `.tar.gz`) locally or via GitHub Actions.

---

## Contributing

Please report bugs and propose new features via GitHub Issues.  
Before submitting a Pull Request, please open an Issue first (except for minor fixes) and review [CONTRIBUTING.md](CONTRIBUTING.md).  
To share third-party perfboards or electronic components, please submit them to the dedicated **[NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.en.md)** repository (with automated CI validation and auto-merge).

---

## Documentation & License

- User Manuals (PDF): [English](docs/manual/NihiPerfCAD_User_Manual_en.pdf) / [日本語](docs/manual/NihiPerfCAD_User_Manual_ja.pdf) / [简体中文](docs/manual/NihiPerfCAD_User_Manual_zh-CN.pdf)
- Community Library: [NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.en.md) / [Web Catalog (Individual ZIPs)](https://nihinihikun.github.io/NihiPerfCAD-Community-Library/)
- Packaging & Installer Guide: [packaging/README.md](packaging/README.md)
- Custom Library Guide: [library/HOW_TO_CREATE.md](library/HOW_TO_CREATE.md)
- AI / Automation Headless API: [docs/AI_AGENT_API.md](docs/AI_AGENT_API.md)
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md)
- Changelog: [CHANGELOG.md](CHANGELOG.md)
- License: [MIT License](LICENSE) / Third-Party Licenses: [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)

### Trademarks & Disclaimer

NihiPerfCAD is an independent, unofficial open-source project and is not affiliated with, endorsed by, or sponsored by KiCad, Analog Devices (LTspice), Akizuki Denshi Tsusho, Raspberry Pi, Arduino, Seeed Studio, Espressif, JST, or any other manufacturer or organization. All product names, part numbers, and trademarks mentioned in documentation or built-in libraries are used solely for compatibility and physical-dimension reference and remain the property of their respective owners.
