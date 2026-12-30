# NihiPerfCAD AI & Automation Headless API (`nihiperfcad-cli` / `agent_api`)

NihiPerfCAD provides a deterministic, GUI-independent JSON command engine (`nihiperfcad_core::agent_api`) and console CLI (`nihiperfcad-cli`) so AI agents and automation scripts can design, verify (DRC), and export perfboard layouts reliably.

---

## 1. CLI Commands (`nihiperfcad-cli`)

| Command | Description |
| :--- | :--- |
| `nihiperfcad-cli schema` | Output complete JSON command schema and example batch |
| `nihiperfcad-cli list-boards` | List all registered board libraries (holes, pitch, primary grid) as JSON |
| `nihiperfcad-cli list-components [category]` | List registered components (pin numbers, names, local coords) as JSON |
| `nihiperfcad-cli inspect <file.npcad>` | Dump full project state, resolved world pin coordinates, wires, nets, and DRC as JSON |
| `nihiperfcad-cli drc <file.npcad>` | Run DRC and output JSON report (exit code `2` when DRC errors exist) |
| `nihiperfcad-cli exec [--project <in.npcad>] [--out <out.npcad>] [--script <cmd.json> \| --json <str> \| stdin]` | Execute a JSON command or command array and print structured JSON results |

By default, the workspace root is resolved from `directry.txt` (override via `--root <dir>`).

---

## 2. Flexible Coordinate Specification (`PointSpec`)

Any coordinate argument supports 5 interchangeable formats:

1. **Board grid cell**: `{ "grid": "G5" }`
2. **Placed component pin**: `{ "pin": "U1.3" }` (by pin number or pin name such as `"U1.GND"`)
3. **Relative offset from another point**:
   ```json
   { "offset": { "from": { "pin": "U1.1" }, "dx_pitch": -2, "dy_pitch": 0 } }
   ```
4. **Millimeters**: `{ "mm": [14.41, 12.07] }`
5. **Micrometers (integer)**: `[14410, 12070]` or `{ "um": [14410, 12070] }`

---

## 3. Example Batch Script

```json
[
  { "op": "new_project", "name": "led_circuit", "board_id": "akizuki_ae_c_th" },
  { "op": "place_component", "component_id": "ic/dip8_300mil", "pos": { "grid": "G5" }, "ref_des": "U1", "value": "NE555" },
  { "op": "place_component", "component_id": "resistor/axial_1_4w", "pos": { "grid": "C5" }, "span_end": { "grid": "F5" }, "ref_des": "R1", "value": "10k" },
  { "op": "place_component", "component_id": "connector/pin_header", "pos": { "grid": "C2" }, "ref_des": "J1", "rows": 1, "cols": 6 },
  { "op": "add_wire", "side": "bottom", "kind": "tinned", "width_um": 800, "points": [{ "pin": "R1.2" }, { "pin": "U1.1" }], "net_name": "NET_1" },
  { "op": "rotate_board", "cw": true, "rotate_contents": true },
  { "op": "analyze" },
  { "op": "save_project", "path": "led_circuit.npcad" },
  { "op": "export_pdf", "path": "led_circuit_bottom.pdf", "view_side": "bottom", "mirror_horizontal": true },
  { "op": "export_3d", "path": "led_circuit.glb", "format": "glb", "board_thickness_mm": 1.6 }
]
```

- Parametric parts (`connector/pin_header`, `connector/pin_socket`, `connector/pin_header_right_angle`) accept `rows` (`1..=2`) and `cols` (`1..=40`).
- `place_component`, `update_component`, `add_wire`, and `update_wire` support `free_placement` (`true`/`false`) and per-wire width `width_um` (`100..=3000`).
- `rotate_board` accepts `cw` (`true` = 90° CW / `false` = 90° CCW) and `rotate_contents` (`true`/`false`).
- `export_svg`, `export_png`, and `export_pdf` accept `side_mode` (`"top_only"`, `"bottom_only"`, `"top_and_bottom"`), `flip_edge` (`"right_edge"`, `"left_edge"`, `"bottom_edge"`, `"top_edge"`), `mirror_horizontal`, and `mirror_vertical`.
- `export_3d` supports `format`: `"glb"`, `"obj"`, `"stl"`, or `"wrl"`.

---

## 4. GUI Integration

- Launch directly with a project file: `NihiPerfCAD <file.npcad>` (legacy `.npass` files are also supported).
- Sync external CLI edits into an open GUI session via **File → Reload from Disk**.
- Execute the same JSON commands interactively with Undo/Redo support via **Place / Tools → AI / JSON Command Console**.
