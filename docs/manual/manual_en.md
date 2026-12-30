# NihiPerfCAD User Manual

**Version**: 0.1.0  
**Platform**: Windows / macOS / Linux (x64 & ARM64)  
**Language**: English

> **Translation Notice**  
> NihiPerfCAD supports 8 UI languages, but the author only understands **Japanese and English**. Translations in other languages may contain inaccuracies or unnatural phrasing. Issues and pull requests to improve translations are always welcome.

---

## 1. Introduction

**NihiPerfCAD** is a native Rust cross-platform desktop CAD editor (Windows, macOS, and Linux on x64 / ARM64) for designing component layouts and wiring diagrams on perfboards (universal PCBs, breadboard-pattern boards, and stripboards). It combines intuitive physical-view perfboard prototyping with KiCad-inspired keyboard controls, real-time DRC, an interactive 3D viewer, and 3D model exports.

### 1.1 Key Features

- **KiCad-Based Workflow & LTspice-Style Tool Cursors**: Direct left-drag component movement, lead-end drag stretching for axial parts, game-style interactive keybinding customization, and custom vector tool cursors (scissors for delete mode, open/closed hand for move/drag, color-coded wire pen).
- **Board-Hole Snapping & Individual Free Placement Mode**: All component pins and wire vertices snap strictly to valid board holes by default; right-click any component or wire to toggle **Free Placement Mode** individually when off-hole placement is required.
- **KiCad-Style Real-Time 3D Viewer (`Alt+3`) & 3D Export**: Inspect your board, pads, components, 3D routed wires, and solder fillets in real time, and export to **GLB (glTF 2.0)**, **OBJ + MTL**, **Binary STL**, or **VRML 2.0 (`.wrl`)** with exact individual wire diameters.
- **Rich Built-In Library**: Includes **18 standard perfboards** (Akizuki Type-A/B/C/D, single/double-sided, breadboard pattern, 1.27 mm, 2.00 mm, stripboard, slim, round) and **147 package-unified KiCad THT & Akizuki popular components** (165 total).
- **Parametric Pin Headers & Sockets**: Configure **1-row or 2-row × 1–40 pins** before or after placement without duplicating library files.
- **Component Library Editor & AI Headless CLI**: Ships with `NihiPerfCAD-LibEditor` (visual 2D component editor) and `nihiperfcad-cli` (JSON-driven automation CLI).

### 1.2 Included Files & Binaries

| File / Folder | Purpose |
| :--- | :--- |
| `NihiPerfCAD` (`.exe` / `.app`) | Main perfboard layout and wiring editor (GUI) |
| `NihiPerfCAD-LibEditor` (`.exe` / `.app`) | Dedicated 2D visual component library editor (GUI) |
| `nihiperfcad-cli` (`.exe`) | Deterministic headless CLI for AI agents and automation |
| `directry.txt` | Root workspace absolute path definition (auto-created on first run) |
| `setting.txt` | Persistent user settings (language, theme, wire colors/widths, keybindings, window layout) |
| `library/` | Board libraries (`board/`), component libraries (`component/`), and registry lists |
| `logs/` | Runtime logs (`nihiperfcad.log`) and crash reports |
| `autosave/` | Periodic automatic backups and crash emergency saves |

---

## 2. Installation, First Launch & Path Management

### 2.1 Native Installers & User Data Directories

- **Windows (x64 / ARM64)**: Run the Inno Setup installer (`*-setup.exe`), or extract the portable `.zip` archive (which also includes no-admin `install.ps1`).
- **macOS (Apple Silicon ARM64 / Intel x64)**: Open the `.dmg` image and drag `NihiPerfCAD.app` and `NihiPerfCAD-LibEditor.app` into `Applications`.
- **Linux (x64 / ARM64)**: On Debian / Ubuntu / Raspberry Pi OS, run `sudo apt install ./nihiperfcad_*.deb`. On other distros, extract `.tar.gz` and run `./install.sh` (or `sudo ./install.sh --system`).

When installed into a read-only system directory, NihiPerfCAD automatically seeds the bundled `library/` into the standard per-user data directory on first launch (`%APPDATA%\NihiPerfCAD` on Windows, `~/Library/Application Support/NihiPerfCAD` on macOS, `~/.local/share/nihiperfcad` on Linux) so settings, logs, and custom libraries remain writable.

### 2.2 Portable Mode (`directry.txt`) & Upgrades

In portable or source-checkout folders, NihiPerfCAD reads the workspace root from `directry.txt` and accesses `setting.txt`, `library/`, `logs/`, and `autosave/` strictly via relative paths (automatically re-initializing if the folder is moved). Because binaries are separated from user data with automatic schema migration, upgrading preserves existing settings, custom libraries, and projects.

---

## 3. User Interface, Theme & Language

### 3.1 Workspace Layout

- **Top Menu Bar**: File, Edit, View, Place/Tools, Netlist, Library, Settings/Help, plus the **Dark / Light Theme toggle button (☀ / 🌙) at the far top-right**.
- **Main Toolbar**: Undo/Redo, editing tools, wire side/type/width (mm), angle & snap modes, Top/Bottom board view switch, **3D Viewer (`Alt+3`)**, 3D export, and Settings.
- **Left Panel**:
  - **Parts Tab**: Search bar, favorites, localized category list, live preview card, and parametric pin count controls when a pin header/socket is selected.
  - **Boards Tab**: Board orientation rotation (**90° CCW / 90° CW / 180°** with **Also rotate components & wires** toggle), all 18 built-in boards, and Custom Board creation.
  - **Unplaced Tab**: Unplaced parts imported from a KiCad `.net` netlist.
- **Center Canvas**: Smooth zoom/pan vector 2D CAD canvas. Background tones subtly distinguish **Top View** (cool tones) from **Bottom Mirrored Solder View** (warm tones) in both Light and Dark themes.
- **Right Panel**: Properties, Layers, Net/DRC, and Logs tabs.

### 3.2 Switching Language (8 Languages)

Open **Settings / Help → Settings** (or toolbar **⚙ Settings**) → **Language / Theme / Colors** tab to choose from `日本語`, `English`, `简体中文`, `繁體中文`, `한국어`, `Deutsch`, `Français`, and `Español`. Both UI strings and built-in board/component names & categories switch immediately, and OS-native multi-script fonts (Windows / macOS / Linux) are loaded automatically.

---

## 4. Core Controls (KiCad-Based)

### 4.1 Mouse Controls

| Action | Behavior |
| :--- | :--- |
| Left-click | Select component, wire, via, or text (`Shift` + click toggles multi-selection) |
| **Left-drag on component** | Direct snap move (`R` rotate and `F`/`B` side selection remain active while dragging) |
| **Left-drag on axial lead end** | Stretch and rotate variable-span components (resistors, capacitors, diodes, inductors) |
| **Left-drag on empty canvas** | Box range selection |
| **Right-click on part / wire** | Context menu (**Enable/Disable Free Placement Mode**, rotate, side, duplicate, delete, select net wires, etc.) |
| Middle-drag / Right-drag / `Space` + Left-drag | Pan canvas |
| Mouse wheel | Zoom centered at cursor |

### 4.2 Default Keyboard Shortcuts

All major shortcuts can be rebound interactively like a video game under **Settings → Keybindings** (click a key button, press your desired key combination, with duplicate detection and reset-to-defaults; on macOS, `Cmd` works alongside `Ctrl`).

| Shortcut | Action |
| :--- | :--- |
| `A` | Focus component search palette |
| `R` / `Shift+R` | Rotate selected or placing component 90° CW / CCW |
| `F` / `B` | Explicitly place selected/active component on **Top (Front)** / **Bottom (Back)** side |
| `V` | Toggle **Board Top View ↔ Bottom Mirrored Solder View** |
| `Alt+3` | Open / close **3D Viewer** |
| `X` | Wire mode (`Tab` or `F`/`B` flips wire side; `1` Tinned / `2` Enamel / `3` Jumper) |
| `M` | Move mode (disconnects attached wires) |
| `D` | Drag mode (rubberbands connected wires) |
| `F5` | Delete (scissors) mode — click items continuously to delete |
| `Delete` / `Backspace` | Delete selected objects |
| `Ctrl+D` | Duplicate selection |
| `Ctrl+E` | Mirror selected component horizontally |
| `G` | Cycle grid snap (`1x Pitch` / `1/2 Pitch` / `Free`) |
| `Home` / `Space` (tap) | Fit board to view |
| `Ctrl+Z` / `Ctrl+Y` | Undo / Redo |
| `Ctrl+C` / `Ctrl+V` / `Ctrl+A` | Copy / Paste / Select All |
| `Ctrl+S` / `Ctrl+Shift+S` / `Ctrl+O` / `Ctrl+N` | Save / Save As / Open / New Project |
| `Esc` | Commit active wire and return to Select mode |

---

## 5. Boards, Board Rotation & Custom Boards

### 5.1 Built-In Perfboards (18 Boards)

- **Type-A (155×114 mm)**: Double-sided PTH (`AE-A-TH`), Single-sided (`AE-A-SS`)
- **Type-B (95×72 mm)**: Double-sided PTH (`AE-B-TH`), Single-sided (`AE-B-SS`), Breadboard pattern (`AE-B-BB`), 1.27 mm half-pitch (`AE-B-127`)
- **Type-C (72×47 mm)**: Double-sided PTH (`AE-C-TH`), Single-sided (`AE-C-SS`), Breadboard pattern (`AE-C-BB`), 1.27 mm half-pitch (`AE-C-127`), 2.00 mm pitch (`AE-C-200`), Stripboard (`STRIP-C`)
- **Type-D (47×36 mm)**: Double-sided PTH (`AE-D-TH`), Single-sided (`AE-D-SS`), Breadboard pattern (`AE-D-BB`)
- **Special Shapes**: Slim strip (`155×25 mm`), Round `Ø50.8 mm`, Mini Round `Ø27 mm`

### 5.2 Rotating the Board

Use **Rotate Current Board** in the left **Boards** tab (`90° CCW` / `90° CW` / `180°`):
- **Also rotate components & wires ON**: Rotates the board along with all placed parts, wires, vias, and texts (preserving electrical connectivity).
- **OFF**: Rotates only the board substrate while keeping existing components and wires at their coordinates.

### 5.3 Creating Custom Boards

Select **File → Create Custom Board / Change Board** to specify columns, rows, pitch (2.54 / 1.27 / 2.0 mm, etc.), and board type, and optionally save directly into `library/board/` and `board_list.txt`.

---

## 6. Components, Stretching, Parametric Pins & Hole Snapping

### 6.1 Built-In Standard Components (147 Parts)

Generic parts (transistors, MOSFETs, diodes, DIP ICs) are deduplicated by physical package with consistent naming; assign specific part numbers in the **Value** field after placement.

| Category | Representative Parts |
| :--- | :--- |
| **Resistors (12)** | 1/4W, 1/2W, 5W cement (axial stretchable), trimpots (inline, triangle 3362P/GF063P, multiturn 3296W V / 3006P H), 9 mm & dual-gang 6P pots, SIP-8/9 arrays, CdS LDR |
| **Capacitors (10)** | Stretchable ceramic, 2.54 mm ceramic, 5.08 mm box film, D5/6.3/8/10 mm electrolytics, tantalum, trimmer cap, supercapacitor D11.5 mm |
| **Diodes & LEDs (8)** | DO-35 & DO-41 (axial stretchable), bridge rectifier (DIP-4), LED 3 mm / 5 mm, RGB LED 5 mm (4P), 7-segment LED 1-digit (10P), photointerrupter (4P) |
| **Inductors / Crystals (6)** | Axial inductor (stretchable), D8 mm power inductor, HC-49S & cylindrical crystals, ceramic resonator (3P), D12 mm buzzer |
| **Transistors & FETs (12)** | TO-92, TO-92L, TO-126 (Vertical), TO-251 / IPAK (Vertical), TO-220 (Vertical/Horizontal), TO-247-3 (Vertical/Horizontal), TO-247-4 (Vertical), TO-3, SOT-23 (DIP-3 Adapter), SOT-223 / DPAK (DIP-4 Adapter) |
| **ICs & Sockets (14)** | DIP-4 / 6 / 8 / 14 / 16 / 18 / 20 / 24 (300/600 mil) / 28 (300/600 mil) / 32 / 40 (600 mil), SIP-9 (2.54 mm) |
| **Connectors (33)** | Parametric headers/sockets/right-angle, test pin, jumper, JST XH V/H (2–6P), JST XA V/H (2–4P), terminal blocks 5.08/2.54 mm, DC/audio/RCA/SMA/RJ-45 jacks, USB-B & Micro-USB breakout |
| **Switches & Relays (14)** | Tactile 6×6 / 12×12 mm / 2P, slide SPDT/DPDT, toggle, rotary encoder (5P), 4/8-pos DIP switches, DIP rotary 0-9, G5V-1/G5V-2 relays, 5×20 mm fuse holder, PPTC polyfuse |
| **Power & DC-DC (17)** | DC-DC 3-Pin SIP V/H (OKI-78SR / M78AR033 / BP5293 / R-78E), AE-LXDC55 / XCL102 / XC9306 / TPS61230 / TPS63802 / TPS63000 / LMR14050 / NJW4131 / TPS7A4700 / OKL-T/6, MP1584EN, Isolated SIP-4 / SIP-7 / SIP-7 Wide / DIP-8 |
| **Modules & Dev Boards (21)** | Seeed XIAO (14P), Raspberry Pi Pico, Arduino Nano / Pro Mini, ESP32-DevKitC, AE-BME280 / BNO055 / FT234X / AQM0802A / DRV8835 / TB6612 / ADT7410 / PCA9306 / CH340E, HX711, PAM8403, DHT11, OLED 0.96", LCD 16×2, USB-C breakout, IR receiver |

### 6.2 Immediate Opposite-Side Transparency

Pressing `F` (Top) or `B` (Bottom) while a component is selected immediately renders opposite-side parts translucent with a dashed selection outline and a `[Top]` / `[Bottom]` badge so you never lose track of mounting side.

### 6.3 Board-Hole Snapping & Free Placement Mode

- **Default (`free_placement = false`)**: Every component pin and wire vertex must land on a valid board hole/pad. Invalid locations display a red outline warning.
- **Per-Item Free Placement**: Right-click a component or wire → **Enable Free Placement Mode** (or toggle it in the Properties panel / toolbar) to allow placing pins or vertices between holes.

### 6.4 Parametric Pin Headers & Sockets

Selecting `Pin Header`, `Pin Socket`, or `Right-Angle Pin Header` reveals **1-Row / 2-Row** and **Pin Count (1–40)** controls in both the palette and top toolbar. Counts can also be modified after placement in the Properties panel and are grouped accurately in BOM exports.

---

## 7. Wiring, Wire Widths, Net Analysis & DRC

### 7.1 Wire Types & Individual Widths

- **6 Wire Types**: Top / Bottom × Tinned (bare), Enamel (insulated), and Jumper (insulated). All 6 colors are customizable in Settings.
- **Wire Widths**: Defaults to a uniform width (`0.60 mm`, configurable in Settings). Override the active wire width from the toolbar (`0.10–3.00 mm` + presets) or adjust individual/multi-selected wires in the Properties panel. Exact wire diameters are used in 3D view and 3D exports.

### 7.2 Live Net Analysis & DRC

The right **Net/DRC** tab continuously computes connectivity:
- Click any net to highlight all connected pins and wires; click **Select Wires** to select all wires in that net.
- **DRC Checks**: Same-side bare wire crossing shorts, pin-on-pin collisions, component body overlaps, out-of-board bounds, and KiCad netlist opens/shorts. Click any issue to focus the canvas on it.
- Use the **Pattern Cut** tool on breadboard/stripboard prewires to break copper traces with immediate DRC feedback.

---

## 8. 3D Viewer (`Alt+3`) & Exports (3D / 2D / BOM)

### 8.1 Interactive 3D Viewer

Press `Alt+3` or click **🧊 3D Viewer** to inspect the full 3D assembly in real time. For physical realism in 3D, **tinned wires render in metallic silver, enamel wires in metallic copper, and jumper wires in their assigned/custom insulation colors**.
- **Controls**: Left-drag to orbit, Right/Middle/`Shift`+Left-drag to pan, mouse wheel to zoom.
- **Tools**: Camera presets (`Top`, `Bottom`, `Front`, `Iso`, `Reset`), visibility toggles (components, wires, pads, solder fillets, board thickness in mm), XYZ orientation gizmo, and one-click `GLB` / `OBJ` / `STL` / `WRL` export.

### 8.2 3D Export Formats

| Format | Extension | Recommended Use |
| :--- | :--- | :--- |
| **glTF 2.0 Binary** | `.glb` | Full-color PBR single file (Blender, 3D viewers, Web) |
| **Wavefront OBJ + MTL** | `.obj` + `.mtl` | Colored geometry for general 3D CAD & renderers |
| **Binary STL** | `.stl` | Mechanical CAD enclosure clearance checks (Fusion 360 / SolidWorks) & 3D printing |
| **VRML 2.0 / 97** | `.wrl` | KiCad-compatible 3D model |

### 8.3 2D Graphics, Combined Top & Bottom, 1:1 Scale PDF & BOM

Open **File → Export Image / 1:1 PDF / 3D / BOM** to generate **Top**, **Bottom**, or **Top & Bottom** combined outputs in vector **SVG**, high-DPI **PNG** (96–600 DPI), clipboard snapshots, exact **1:1 scale PDF** (auto A4 portrait/landscape centering), and UTF-8 **BOM CSV**. In **Top & Bottom** mode, choose which edge (**Right / Left / Bottom / Top Edge**) acts as the flip hinge with a live mini preview, dashed fold-axis line, and mirrored rulers.

---

## 9. KiCad Interoperability

- **Netlist (`.net`) Import**: Go to **Netlist → Import KiCad Netlist** to auto-map schematic components against the NihiPerfCAD library, place unplaced parts from the **Unplaced** tab, and route with live ratsnest guides.
- **Netlist Export**: Export your perfboard connectivity as a KiCad-compatible `.net` file.
- **Footprint / Symbol / 3D Import**: Under **Library → Import KiCad Footprint**, combine `.kicad_mod` (required), `.kicad_sym` (optional pin names), and `.wrl` (optional orthographic top-view PNG renderer) to register custom KiCad parts directly into `library/component/`.

---

## 10. Component Library Editor (`NihiPerfCAD-LibEditor`)

Launch from **Library → Launch Component Library Editor** or run `NihiPerfCAD-LibEditor` directly.

- **Capabilities**: Place pins (`P`), draw rectangles (`1`), circles (`2`), lines (`3`), silkscreen text (`T`), scissors delete (`F5`), generate DIP / header / variable-span templates, edit existing parts, import KiCad `.kicad_mod`/`.kicad_sym`/`.wrl`, normalize Pin 1 to `(0, 0)`, and save (`Ctrl+S`) with automatic registration in `library/component_list.txt`.
- **Localization Policy**: English base metadata (`Name (Base)` and standard English `Category`) with optional `[name_i18n]` entries is recommended for shared libraries, while local/personal parts written solely in Japanese or another language also work seamlessly.
- **Fail-Soft Loading**: Malformed `.toml` files never crash the editor; faulty entries are safely skipped and reported in the **Logs** tab.

---

## 11. Headless CLI for AI & Troubleshooting

### 11.1 Headless CLI (`nihiperfcad-cli`)

Design, inspect, verify DRC, and export perfboards from scripts or AI agents without GUI clicks:

```bash
nihiperfcad-cli schema
nihiperfcad-cli list-boards
nihiperfcad-cli exec --script build_circuit.json --out my_board.npcad
nihiperfcad-cli drc my_board.npcad
```

You can also run the exact same JSON commands inside the GUI via **Place / Tools → AI / JSON Command Console** (with Undo support), or sync CLI edits using **File → Reload from Disk**. See `docs/AI_AGENT_API.md` for full details.

### 11.2 Error Reporting & Crash Recovery

- Operational errors display a structured dialog with error code, path, hint, and a **Copy** button.
- Runtime logs are stored in `logs/nihiperfcad.log`. In the rare event of a panic, NihiPerfCAD writes `logs/crash_*.log`, saves an emergency copy to `autosave/emergency_*.npcad`, and notifies you via a native OS dialog.
