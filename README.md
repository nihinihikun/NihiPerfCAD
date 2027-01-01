<p align="center">
  <img src="assets/icon.png" alt="NihiPerfCAD Icon" width="112" />
</p>

<h1 align="center">NihiPerfCAD</h1>

<p align="center">
  <strong>Rust製 クロスプラットフォーム ユニバーサル基板配置・配線 CAD エディタ</strong><br/>
  Windows ・ macOS ・ Linux (x64 / ARM64) ・ KiCad ベース操作 ・ リアルタイム 3D ビューワ ・ 165 種標準ライブラリ ・ 8 言語対応
</p>

<p align="center">
  <a href="README.md"><strong>日本語</strong></a> &nbsp;|&nbsp;
  <a href="README.en.md">English</a> &nbsp;|&nbsp;
  <a href="README.zh-CN.md">简体中文</a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux%20(x64%2FARM64)-0078D6" alt="Cross-Platform" />
  <img src="https://img.shields.io/badge/Built%20with-Rust-dea584?logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/Libraries-18%20Boards%20%2B%20147%20Parts-16a34a" alt="165 Libraries" />
  <img src="https://img.shields.io/badge/Languages-8%20UI%20Languages-0284c7" alt="8 Languages" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue" alt="MIT License" /></a>
</p>

> **多言語翻訳に関するご注意**  
> 本アプリは設定画面から **日本語・English・简体中文・繁體中文・한국어・Deutsch・Français・Español** の 8 言語を切り替えられます．  
> ただし，作者が理解できる言語は **日本語と英語のみ** のため，それ以外の言語の UI 翻訳・ライブラリ翻訳・ドキュメント（中国語マニュアル含む）には不自然な表現・誤訳・問題が含まれている可能性があります．誤りを見つけた場合は Issue や Pull Request でお知らせいただけると助かります．

---

## スクリーンショット

| メインエディタ（2D 配置・配線・リアルタイム DRC） | リアルタイム 3D ビューワ（`Alt+3`） |
| :---: | :---: |
| <img src="assets/screenshots/editor_main.jpg" alt="NihiPerfCAD メインエディタ画面" width="100%" /> | <img src="assets/screenshots/viewer_3d.jpg" alt="NihiPerfCAD 3D ビューワ画面" width="100%" /> |

---

## クイックスタート

1. **ダウンロード＆起動**: [GitHub Releases](https://github.com/nihinihikun/NihiPerfCAD/releases) からお使いの OS 向けパッケージ（Windows `.exe` / `.zip`，macOS `.dmg`，Linux `.deb` / `.tar.gz`）を入手してインストール（または展開）し，`NihiPerfCAD` を起動します．
2. **基板を選ぶ**: 左パネル **「基板」タブ** から使用するユニバーサル基板（秋月 A/B/C/D タイプなど 18 種）を選択します．
3. **部品を配置・調整する**: 左パネル **「部品」タブ**（`A` キーで検索）から部品を選んでクリック配置します．配置後は **左ドラッグで移動**，`R` で回転，`F` / `B` で表裏実装切替，抵抗等の **リード部品は端ピンをドラッグして伸縮** できます（穴の間に置きたい時だけ右クリック →「自由配置モード」を有効化）．
4. **配線して表裏・DRC を確認する**: `X` キーで配線モードに入り，`Tab` で配線面，`1` スズメッキ / `2` エナメル / `3` ジャンパを切り替えて配線します．`V` キーで表裏ビューを切り替え，右パネル **「ネット/DRC」** でショートや干渉をリアルタイム確認できます．
5. **3D 確認＆図面出力**: `Alt+3` で **3D ビューワ** を開いて立体確認できます．**「ファイル → 画像・実寸PDF・3D・BOM出力」** から，表裏同時出力の実寸 1:1 PDF や GLB / OBJ / STL / VRML・BOM（CSV）を書き出せます．

---

## ユーザーマニュアル（PDF / Markdown）

| 言語 | PDF マニュアル（印刷・オフライン閲覧向け） | Markdown 版 |
| :--- | :--- | :--- |
| **日本語** | [NihiPerfCAD_User_Manual_ja.pdf](docs/manual/NihiPerfCAD_User_Manual_ja.pdf) | [manual_ja.md](docs/manual/manual_ja.md) |
| **English** | [NihiPerfCAD_User_Manual_en.pdf](docs/manual/NihiPerfCAD_User_Manual_en.pdf) | [manual_en.md](docs/manual/manual_en.md) |
| **简体中文** | [NihiPerfCAD_User_Manual_zh-CN.pdf](docs/manual/NihiPerfCAD_User_Manual_zh-CN.pdf) | [manual_zh-CN.md](docs/manual/manual_zh-CN.md) |

---

## 主な特徴

- **KiCad 準拠の操作体系＋ゲーム風キー変更＋LTspice 風ツールカーソル**:
  - 部品の直接左ドラッグ移動，リード部品の端ドラッグ伸縮，ボックス選択，無制限 Undo/Redo に対応しています．
  - 環境設定の「キーボード操作」タブから，ゲームのようにボタンをクリックして実際のキーを押すだけで割り当てを変更できます．
  - 削除モード（`F5`）のハサミマークや移動・ドラッグ・配線ペンなど，ツールごとのカスタムカーソルを表示します．
- **基板穴スナップ制約＋個別「自由配置モード」**:
  - デフォルトでは部品の全ピンおよび配線の全頂点が **基板の穴（ランド）に入る位置にのみ配置・移動** できます．
  - 穴と穴の間など特殊な位置へ配置したい場合は，対象の部品や配線を **右クリック →「自由配置モードを有効にする」**（または属性パネル／ツールバー）で個別に切り替えられます（初期値は無効）．
- **KiCad 風 3D ビューワ（`Alt+3`）＆ 3D モデル出力（GLB / OBJ+MTL / STL / VRML）**:
  - `Alt+3` またはツールバー「🧊 3Dビューワ」から，基板・銅箔ランド・電子部品・立体配線・半田フィレットをリアルタイムに回転・パン・ズーム確認できます（3D 上では実体感を優先し，スズメッキ線＝銀色，エナメル線＝銅色，ジャンパ線＝それぞれの設定・個別色で表現されます）．
  - フルカラー PBR の **glTF 2.0 (`.glb`)**，色付き **OBJ+MTL (`.obj`)**，機械 CAD・筐体干渉チェック用 **Binary STL (`.stl`)**，KiCad 互換 **VRML 2.0 (`.wrl`)** の 4 形式で出力でき，各配線の個別太さを実寸反映します．
- **配線の太さ設定（統一デフォルト＋個別／一括変更）**:
  - 表面・裏面 × スズメッキ線・エナメル線・ジャンパ線の計 6 種を色カスタマイズ付きでサポート．
  - 既定は統一線幅（初期値 `0.60 mm`）としつつ，ツールバーや右パネル「属性」タブから `0.10〜3.00 mm` で個別・一括変更できます．
- **任意ピン数のピンヘッダ・ピンソケット（パラメトリック部品）**:
  - 1 列 / 2 列 × 1〜40 ピンを配置時・配置後に自由指定できます（ストレート・ソケット・L字対応）．
- **基板自体の回転機能**:
  - 左パネル「基板」タブから左 90° / 右 90° / 180° 回転でき，「部品・配線も一緒に回転する」ON/OFF を選べます．
- **表裏ビューの視認性向上＆右上テーマ切替**:
  - 上部メニューバー右上の `☀ / 🌙` ボタンでダーク／ライトテーマを即座に切り替えられます．
  - 表面ビュー（クール系）と裏面ミラービュー（暖色系）で背景色が調和して切り替わり，非アクティブ面の部品は選択中でも即座に透過＋破線枠＋面タグで識別できます．
- **多言語対応（8 言語・ライブラリも多言語連動）**:
  - 標準基板・標準部品の名称・カテゴリ・説明も選択言語へ連動します（標準ライブラリは英語ベース＋`[name_i18n]`，ユーザーが日本語単独で自作登録した部品もそのまま利用可能）．
- **KiCad 連携・表裏同時 2D/実寸 PDF 出力・BOM・AI 向けヘッドレス CLI**:
  - 2D 出力（PNG / SVG / 実寸 1:1 PDF / クリップボード）では「表面」「裏面」に加え **「表面と裏面」の 1 枚同時出力** に対応し，**右辺・左辺・下辺・上辺の 4 種類の裏返し軸**（折り返しガイド線・鏡像対称ルーラー・ダイアログ内ミニ図解付き）を選択できます．
  - KiCad ネットリスト（`.net`）入出力，フットプリント（`.kicad_mod`）／シンボル（`.kicad_sym`）／3D（`.wrl`）取込，BOM（CSV）出力，リアルタイム接続解析・DRC，および AI 自動化向け CLI（`nihiperfcad-cli`）を備えています．

---

## 標準収録ライブラリ（合計 165 種）

汎用部品（トランジスタ・MOSFET・ダイオード・IC 等）は**物理パッケージ単位で重複を整理し，統一された命名規則**を採用しています（具体的な型番や定数は配置後の `定数 (Value)` 欄で自由に設定できます）．

### ユニバーサル基板（18 種 — 秋月電子定番＋特殊形状）

| シリーズ | 収録基板 |
| :--- | :--- |
| **Aタイプ (155×114mm)** | 両面スルーホール (`AE-A-TH`)，片面 (`AE-A-SS`) |
| **Bタイプ (95×72mm)** | 両面スルーホール (`AE-B-TH`)，片面 (`AE-B-SS`)，ブレッドボード型 (`AE-B-BB`)，1.27mmピッチ (`AE-B-127`) |
| **Cタイプ (72×47mm)** | 両面スルーホール (`AE-C-TH`)，片面 (`AE-C-SS`)，ブレッドボード型 (`AE-C-BB`)，1.27mm (`AE-C-127`)，2.00mm (`AE-C-200`)，ストリップボード (`STRIP-C`) |
| **Dタイプ (47×36mm)** | 両面スルーホール (`AE-D-TH`)，片面 (`AE-D-SS`)，ブレッドボード型 (`AE-D-BB`) |
| **特殊形状** | 細長短冊 (`155×25mm`)，丸型 (`φ50.8mm`)，超小型丸型 (`φ27mm`) |

### 電子部品（147 種 — パッケージ統一整理済み KiCad THT ＆ 秋月人気定番）

| カテゴリ | 数 | 主な収録部品 |
| :--- | :---: | :--- |
| **抵抗** | 12 | 1/4W・1/2W・5Wセメント（各伸縮），半固定抵抗（一列・三角配置 3362P/GF063P・多回転 3296W 縦 / 3006P 横），ボリューム 9mm / 2連 6P，集合抵抗 SIP-8/9，CdS 光センサ |
| **コンデンサ** | 10 | セラミック（伸縮），積層セラミック (2.54mm)，フィルム (5.08mm)，電解 φ5 / 6.3 / 8 / 10mm，タンタル，トリマコンデンサ，電気二重層コンデンサ φ11.5mm |
| **ダイオード・LED** | 8 | DO-35・DO-41（各伸縮），ブリッジダイオード (DIP-4)，LED φ3mm / φ5mm，RGB LED φ5mm (4P)，7セグメント LED 1桁 (10P)，フォトインタラプタ (4P) |
| **コイル・水晶・ブザー** | 6 | インダクタ（伸縮），パワーインダクタ φ8mm，水晶 HC-49S / 円筒型，セラミック発振子 (3P)，ブザー φ12mm |
| **トランジスタ・FET** | 12 | TO-92，TO-92L，TO-126 (縦型)，TO-251 / IPAK (縦型)，TO-220 (縦型/横型)，TO-247-3 (縦型/横型)，TO-247-4 (縦型)，TO-3，SOT-23 (DIP-3変換)，SOT-223 / DPAK (DIP-4変換) |
| **IC・ソケット** | 14 | DIP-4 / 6 / 8 / 14 / 16 / 18 / 20 / 24 (300/600mil) / 28 (300/600mil) / 32 / 40 (600mil)，SIP-9 (2.54mm) |
| **コネクタ・端子** | 33 | 任意ピン数ピンヘッダ・ソケット・L字ヘッダ，チェックピン，ジャンパピン，JST XH 縦/横 (2〜6P)，JST XA 縦/横 (2〜4P)，ターミナルブロック 5.08mm (2〜4P) / 2.54mm (2〜3P)，DC/オーディオ/RCA/SMA/RJ-45 ジャック，USB-B / Micro-USB 変換 |
| **スイッチ・リレー** | 14 | タクトスイッチ 6x6mm / 12x12mm / 2P，スライド SPDT / DPDT，トグル SPDT，ロータリーエンコーダ (5P)，DIPスイッチ 4連/8連，DIPロータリー 0-9，リレー G5V-1 / G5V-2，ヒューズホルダ 5x20mm，リセッタブルヒューズ |
| **電源・DC/DC** | 17 | 3端子DC/DC 縦/横（OKI-78SR・M78AR033・BP5293・R-78E互換），秋月 AE-LXDC55 / AE-XCL102 / AE-XC9306 / AE-TPS61230 / AE-TPS63802 / AE-TPS63000 / AE-LMR14050 / AE-NJW4131 / AE-TPS7A4700 / AE-OKL-T/6，MP1584EN，絶縁型DC/DC SIP-4 / SIP-7 / SIP-7高絶縁 / DIP-8 |
| **モジュール・開発ボード** | 21 | Seeed XIAO (14P)，Raspberry Pi Pico (40P)，Arduino Nano / Pro Mini，ESP32-DevKitC，秋月 AE-BME280 / AE-BNO055 / AE-FT234X / AE-AQM0802A / AE-DRV8835 / AE-TB6612 / AE-ADT7410 / AE-PCA9306 / CH340E，HX711，PAM8403，DHT11，OLED 0.96"，キャラクタLCD 16x2，USB-C変換，赤外線受信 |

### コミュニティライブラリ（サードパーティ製・拡張ライブラリ）

標準収録外のモジュール・センサー・特殊パッケージ・市販／カスタム基板を探したり，自作ライブラリを共有したりするための専用リポジトリを用意しています：

- **コミュニティライブラリリポジトリ**: **[NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library)**（[English](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.en.md) / [简体中文](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.zh-CN.md)）
- **Web カタログ＆1 クリック個別 ZIP ダウンロード**: https://nihinihikun.github.io/NihiPerfCAD-Community-Library/
- **自動審査・自動マージ対応**: [投稿ガイドライン](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/CONTRIBUTING.md) に沿って PR を送ると，GitHub Actions による自動検証後に自動でマージ・個別 ZIP 公開されます．

---

## インストール方法（Windows / macOS / Linux — x64 & ARM64）

**GitHub Releases** から各 OS 向けのインストーラーまたはポータブル版を入手できます．

| OS / アーキテクチャ | 配布パッケージ | インストール手順 |
| :--- | :--- | :--- |
| **Windows (x64 / ARM64)** | `*-setup.exe` (Inno Setup)<br>`*-portable.zip` | インストーラーを実行するとスタートメニュー登録・`.npcad` 関連付け・CLI の PATH 追加まで自動設定されます．ポータブル ZIP を展開してそのまま実行することも可能です（管理者権限不要の `install.ps1` も同梱）． |
| **macOS (Apple Silicon ARM64 / Intel x64)** | `*-macos-arm64.dmg`<br>`*-macos-x64.dmg` | `.dmg` を開き，`NihiPerfCAD.app` と `NihiPerfCAD-LibEditor.app` を `Applications` へドラッグします．初回起動時に標準ライブラリが `~/Library/Application Support/NihiPerfCAD` へ自動展開されます．未公証アプリのため初回に Gatekeeper 警告が出た場合は **「システム設定 → プライバシーとセキュリティ → このまま開く」**（またはターミナルで `xattr -cr /Applications/NihiPerfCAD.app`）を実行してください． |
| **Linux (x64 / ARM64)** | `nihiperfcad_*_amd64.deb`<br>`nihiperfcad_*_arm64.deb`<br>`*-linux-*.tar.gz` | Debian / Ubuntu / Raspberry Pi OS では `sudo apt install ./nihiperfcad_*.deb` で導入できます．その他のディストリビューションでは `.tar.gz` を展開し `./install.sh`（任意ディレクトリ指定は `./install.sh --prefix <dir>`，システム導入は `sudo ./install.sh --system`）を実行するか，展開先からそのままポータブル起動できます． |

---

## 構成バイナリ

| バイナリ | 説明 |
| :--- | :--- |
| `NihiPerfCAD` (`.exe`) | メインエディタ GUI（`NihiPerfCAD <file.npcad>` で直接起動可） |
| `NihiPerfCAD-LibEditor` (`.exe`) | 部品ライブラリ作成ソフト GUI（ピン配置・図形描画・テンプレート・KiCad 取込・自動登録） |
| `nihiperfcad-cli` (`.exe`) | AI・自動化向けヘッドレス CLI（`nihiperfcad-cli --help` / `nihiperfcad-cli schema`） |

ポータブル運用時は実行ファイル隣に，システム領域インストール時は各 OS の標準ユーザーデータ領域（Windows `%APPDATA%\NihiPerfCAD`・macOS `~/Library/Application Support/NihiPerfCAD`・Linux `~/.local/share/nihiperfcad`）へ初回起動時に `directry.txt`・`setting.txt`・`library/` が自動生成されます．

---

## 主なショートカット（KiCad ベース）

- **左ドラッグ（部品上）**: スナップ移動（移動中も `R` 回転・`F`/`B` 表裏実装可）
- **左ドラッグ（リード部品の端ピン上）**: リード長・角度を自在に伸縮
- **右クリック（部品・配線上）**: コンテキストメニュー（**自由配置モード 有効/無効**，回転，表裏実装，複製，削除など）
- **中ドラッグ / 右ドラッグ / `Space`+左ドラッグ**: キャンバスパン，ホイールでカーソル中心ズーム
- `A`: 部品検索 / `R`・`Shift+R`: 回転 / `F`・`B`: 表面実装・裏面実装
- `V`: 基板表裏ビュー切替 / `Alt+3`: **3D ビューワ** 開閉
- `X`: 配線モード（`Tab` で面切替，`1` スズメッキ / `2` エナメル / `3` ジャンパ）
- `M`: 移動 / `D`: ドラッグ移動（配線追従） / `F5`: ハサミ削除 / `Delete`: 選択削除
- `Home`・`Space`: 全体フィット / `G`: スナップ切替 / `Ctrl+Z`・`Ctrl+Y`（macOS は `Cmd`）: Undo / Redo

---

## ビルド方法・パッケージ作成

安定版 Rust ツールチェインが必要です．Linux の場合は事前に `libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libx11-dev libgl1-mesa-dev pkg-config` を導入してください．

```bash
cargo build --release --workspace
cargo test --workspace
```

各 OS 向けインストーラー（`.exe` / `.dmg` / `.deb` / `.zip` / `.tar.gz`）の作成手順および GitHub Actions 自動リリース構成については [packaging/README.md](packaging/README.md) を参照してください．

---

## Contributing

バグ報告や機能提案は Issues からお願いします．  
Pull Request を送る際は，原則として事前に Issue を作成のうえ [CONTRIBUTING.md](CONTRIBUTING.md) をご確認ください．  
サードパーティ製の基板・部品ライブラリを投稿・共有する場合は，専用の **[NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library)** リポジトリ（自動審査・自動マージ対応）をご利用ください．

---

## ドキュメント・ライセンス

- ユーザーマニュアル (PDF): [日本語](docs/manual/NihiPerfCAD_User_Manual_ja.pdf) / [English](docs/manual/NihiPerfCAD_User_Manual_en.pdf) / [简体中文](docs/manual/NihiPerfCAD_User_Manual_zh-CN.pdf)
- コミュニティライブラリ: [NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library) / [Web カタログ（個別 ZIP DL）](https://nihinihikun.github.io/NihiPerfCAD-Community-Library/)
- パッケージング・インストーラー作成ガイド: [packaging/README.md](packaging/README.md)
- ライブラリ自作・追加ガイド: [library/HOW_TO_CREATE.md](library/HOW_TO_CREATE.md)
- AI・自動化向けヘッドレス API 仕様: [docs/AI_AGENT_API.md](docs/AI_AGENT_API.md)
- 貢献ガイド: [CONTRIBUTING.md](CONTRIBUTING.md)
- 変更履歴: [CHANGELOG.md](CHANGELOG.md)
- ライセンス: [MIT License](LICENSE) / サードパーティライセンス一覧: [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)

### 商標・免責について

本ソフトウェアは個人による独立したオープンソースプロジェクトであり，KiCad・LTspice・秋月電子通商・Raspberry Pi・Arduino・Seeed Studio・Espressif・日本圧着端子製造（JST）その他の企業・団体とは一切関係なく，公認・提携を受けたものではありません．本文書およびライブラリ内に記載されている製品名・型番・社名等は互換性や物理寸法の説明のために引用しており，それぞれ各社の商標または登録商標です．
