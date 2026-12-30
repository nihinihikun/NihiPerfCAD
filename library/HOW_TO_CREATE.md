# NihiPerfCAD ライブラリ作成・追加ガイド（HOW_TO_CREATE.md）

本ドキュメントでは，NihiPerfCAD の基板ライブラリ（`board.toml`）および部品ライブラリ（`component.toml`）を自作・追加・管理する手順を説明します．

---

## 1. 基本ルール

- **座標の単位はすべてマイクロメートル（µm）の整数** です．
  - `2.54 mm`（標準ピッチ）＝ `2540`
  - `1.27 mm`（1/2ピッチ）＝ `1270`
  - `2.00 mm` ピッチ ＝ `2000`
  - `7.62 mm`（300 mil DIP幅）＝ `7620`
  - `15.24 mm`（600 mil DIP幅）＝ `15240`
- **色は RGBA 配列** `[R, G, B, A]`（各 `0..255`）で指定します．
- **多言語対応と命名方針（英語ベース推奨・日本語単独登録も可）**:
  - 配布・共有する標準ライブラリや自作ライブラリは，国際互換性のため `name` / `category` / `description` を **英語ベース** で記述することを推奨します（標準カテゴリ名 `Resistors`, `Capacitors`, `Diodes & LEDs`, `Inductors`, `Transistors & FETs`, `ICs & Sockets`, `Connectors & Headers`, `Switches & Relays`, `Power & DC-DC`, `Modules & Dev Boards`, `Custom`, `Other` はUI言語に合わせて8言語へ自動翻訳されます）．
  - 必要に応じて `[name_i18n]`・`[description_i18n]` テーブルを追加すると，言語切替時に各言語で部品名・基板名が表示されます（対応コード: `ja`, `en`, `zh-CN`, `zh-TW`, `ko`, `de`, `fr`, `es`）．
  - 個人用途などで **日本語だけで `name` や `category` を直接書いて登録することも問題なく動作** します（`[name_i18n]` は任意であり，未設定時は `name` がそのまま表示されます）．
- 各基板・各部品は **1つにつき1フォルダ** を作成し，その中に `board.toml` または `component.toml` を置きます．
- 作成したフォルダの相対パスを `library/board_list.txt` または `library/component_list.txt` に1行追記するだけで読み込まれます．
  - 行頭に `#` を付けると一時的に無効化できます．
  - 万が一構文エラーや必須項目の抜けがあっても，アプリはクラッシュせず **該当ライブラリのみ警告を出してスキップ（Fail-Soft）** します．

---

## 2. 部品ライブラリ（`component.toml`）の作り方

### 2.1 フォルダ配置と登録

1. `library/component/<カテゴリ>/<部品フォルダ名>/` を作成します．
   例: `library/component/ic/dip14_300mil/`
2. フォルダ内に `component.toml` を作成します．
3. `library/component_list.txt` に相対パスを1行追記します．
   ```text
   component/ic/dip14_300mil
   ```
4. NihiPerfCAD 側でメニュー「ライブラリ → 再読み込み」を実行すると即座に反映されます．

### 2.2 固定ピン部品のテンプレート例（DIP-8）

```toml
schema_version = 1
id = "ic/dip8_300mil"
name = "DIP-8 IC (300mil)"
category = "ICs & Sockets"
ref_prefix = "U"
default_value = "NE555"
description = "Standard 8-pin DIP package (2.54mm pitch / 7.62mm row spacing)"
variable_span = false
kicad_footprints = ["DIP-8_W7.62mm"]
kicad_symbols = ["Timer:NE555"]

# 任意: 多言語表示名（省略した場合は上の name が全言語でそのまま表示されます）
[name_i18n]
ja = "DIP-8 IC (300mil)"
"zh-CN" = "DIP-8 芯片 (300mil)"

# ピン座標は1番ピンを (0, 0) に置くとグリッドに合わせやすくなります
[[pins]]
number = "1"
name = "1"
pos = { x = 0, y = 0 }

[[pins]]
number = "2"
name = "2"
pos = { x = 0, y = 2540 }

# ... 必要なピン数だけ [[pins]] を並べる

# 外形グラフィック（Rect / Circle / Line / Polyline / Text）
[[graphics]]
kind = "rect"
min = { x = 600, y = -1100 }
max = { x = 7020, y = 8720 }
fill = [35, 39, 48, 255]
stroke = [210, 215, 225, 255]
stroke_width_um = 220
corner_radius_um = 300
```

### 2.3 可変スパン部品（抵抗・コンデンサ・ダイオード等）

2端子で穴間隔を自由に伸縮させたい部品は `variable_span = true` を指定します．

```toml
schema_version = 1
id = "resistor/axial_1_4w"
name = "1/4W 抵抗 (伸縮対応)"
category = "抵抗"
ref_prefix = "R"
default_value = "10kΩ"
variable_span = true
min_span_um = 2540
default_span_um = 10160
span_body_length_um = 6200
span_body_width_um = 2400
span_body_color = [214, 184, 138, 255]
# ダイオードのように極性帯を付けたい場合は指定:
# polarity_band_color = [235, 235, 240, 255]

[[pins]]
number = "1"
name = "1"
pos = { x = 0, y = 0 }

[[pins]]
number = "2"
name = "2"
pos = { x = 10160, y = 0 }
```

### 2.4 パラメトリック部品（任意ピン数のピンヘッダ・ピンソケット）

ピン数ごとに別フォルダを作らず，`[parametric]` セクションを指定することで配置時・配置後に 1列/2列 × 1〜40ピンを自由に切り替えられる部品を定義できます（`[[pins]]` の手書きは不要です）．

```toml
schema_version = 1
id = "connector/pin_header"
name = "ピンヘッダ (任意ピン数 1xN / 2xN)"
category = "コネクタ・端子"
ref_prefix = "J"
default_value = "PinHeader_1x04"
variable_span = false

[parametric]
kind = "pin_header"     # "pin_header" または "pin_socket"
default_rows = 1        # 既定の列数 (1 or 2)
default_cols = 4        # 既定の1列あたりピン数 (1..=40)
pitch_um = 2540         # ピンピッチ (µm)
allow_dual_row = true   # 2列 (2xN) を許可するか
```

### 2.5 利用できるグラフィック種別 (`[[graphics]]`)

| `kind` | 主なフィールド |
| :--- | :--- |
| `rect` | `min = { x, y }`, `max = { x, y }`, `fill`, `stroke`, `stroke_width_um`, `corner_radius_um` |
| `circle` | `center = { x, y }`, `radius_um`, `fill`, `stroke`, `stroke_width_um` |
| `line` | `start = { x, y }`, `end = { x, y }`, `stroke`, `stroke_width_um` |
| `polyline` | `points = [{ x, y }, ...]`, `stroke`, `stroke_width_um`, `closed`, `fill` |
| `text` | `pos = { x, y }`, `text`, `size_um`, `color` |

---

## 3. 基板ライブラリ（`board.toml`）の作り方

1. `library/board/<基板フォルダ名>/board.toml` を作成します．
2. `library/board_list.txt` に `board/<基板フォルダ名>` を追記します．

```toml
schema_version = 1
id = "my_custom_board"
name = "自作ユニバーサル基板 (20x15)"
manufacturer = "Custom"
part_number = "MY-2015"
description = "2.54mmピッチ 両面スルーホール"
board_type = "double_sided_pth"   # single_sided / double_sided_pth / double_sided_non_pth
pitch_x_um = 2540
pitch_y_um = 2540
board_color = [30, 107, 69, 255]

[outline]
shape = "rect"                    # rect / circle / polygon
width_um = 55000
height_um = 42000
corner_radius_um = 1000

[[hole_grids]]
origin_x_um = 3370
origin_y_um = 3220
cols = 20
rows = 15
pitch_x_um = 2540
pitch_y_um = 2540
hole_diameter_um = 900
pad_diameter_um = 1800
clip_to_outline = true
clip_margin_um = 1000

# 電源バスやブレッドボードパターン等の初期銅箔接続が必要な場合:
# [[prewires]]
# side = "bottom"
# label = "VCC"
# width_um = 800
# points = [{ x = 3370, y = 3220 }, { x = 51630, y = 3220 }]
```

---

## 4. GUI からの作成・KiCad インポート

- **カスタム基板**: メニュー「ファイル → 基板を変更 / カスタム基板作成」から穴数・ピッチを指定してそのままライブラリ保存できます．
- **カスタム部品**: メニュー「ライブラリ → カスタム部品を作成」からGUI上で簡易作成できます．
- **KiCad 連携**: メニュー「ライブラリ → KiCadフットプリント(.kicad_mod)取込」から `.kicad_mod` と任意で `.wrl`（3Dモデル）を読み込むと，トップビュー画像を自動生成したうえで NihiPerfCAD 部品ライブラリへ自動登録されます．
