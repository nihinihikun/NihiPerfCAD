<p align="center">
  <img src="assets/icon.png" alt="NihiPerfCAD Icon" width="112" />
</p>

<h1 align="center">NihiPerfCAD</h1>

<p align="center">
  <strong>基于 Rust 开发的跨平台洞洞板（万能实验板）元件布局与走线 CAD 编辑器</strong><br/>
  Windows &middot; macOS &middot; Linux (x64 / ARM64) &middot; KiCad 风格操作 &middot; 实时 3D 视图器 &middot; 165 种内置标准库 &middot; 8 种界面语言
</p>

<p align="center">
  <a href="README.md">日本語</a> &nbsp;|&nbsp;
  <a href="README.en.md">English</a> &nbsp;|&nbsp;
  <a href="README.zh-CN.md"><strong>简体中文</strong></a>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Platform-Windows%20%7C%20macOS%20%7C%20Linux%20(x64%2FARM64)-0078D6" alt="Cross-Platform" />
  <img src="https://img.shields.io/badge/Built%20with-Rust-dea584?logo=rust" alt="Rust" />
  <img src="https://img.shields.io/badge/Libraries-18%20Boards%20%2B%20147%20Parts-16a34a" alt="165 Libraries" />
  <img src="https://img.shields.io/badge/Languages-8%20UI%20Languages-0284c7" alt="8 Languages" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue" alt="MIT License" /></a>
</p>

> **多语言翻译说明（重要提示）**  
> 本软件支持在设置中切换 8 种界面语言（**日语、英语、简体中文、繁体中文、韩语、德语、法语、西班牙语**）。  
> **请注意**：作者仅懂 **日语和英语**，因此包括中文在内的其他语言界面翻译、元件库翻译与文档（含中文用户手册）可能存在不自然、误译或其他问题。如发现错误，欢迎通过 Issue 或 Pull Request 帮助修正。

---

## 界面截图

| 主编辑器（2D 布局、走线与实时 DRC） | 实时 3D 视图器（`Alt+3`） |
| :---: | :---: |
| <img src="assets/screenshots/editor_main.jpg" alt="NihiPerfCAD 主编辑器界面" width="100%" /> | <img src="assets/screenshots/viewer_3d.jpg" alt="NihiPerfCAD 3D 视图器界面" width="100%" /> |

---

## 快速上手

1. **下载并启动**：从 [GitHub Releases](https://github.com/nihinihikun/NihiPerfCAD/releases) 下载对应系统的安装包或便携包（Windows `.exe`/`.zip`、macOS `.dmg`、Linux `.deb`/`.tar.gz`），安装或解压后启动 `NihiPerfCAD`。
2. **选择电路板**：在左侧 **「电路板」** 标签页中选择所需的万能实验板（内置 18 种秋月经典规格及特殊形状）。
3. **摆放与调整元件**：按 `A` 键（或在左侧 **「元件」** 标签页）搜索并单击放置元件。**左键拖动** 即可移动，按 `R` 旋转、`F` / `B` 切换正反面安装，**拖动电阻等轴向元件引脚端** 可自由伸缩（需要放在孔间时，右键选择「启用自由放置模式」）。
4. **走线并实时检查 DRC**：按 `X` 进入走线模式（`Tab` 切换走线面，`1` 镀锡线 / `2` 漆包线 / `3` 跳线）。按 `V` 切换顶面与底面镜像焊接视图，并在右侧 **「网络/DRC」** 标签页实时检查短路与干涉。
5. **3D 预览与图纸导出**：按 `Alt+3` 打开 **实时 3D 视图器** 检查立体装配；通过 **「文件 → 导出图像 / 1:1 PDF / 3D / BOM」** 一键导出正反面同图 1:1 原尺寸 PDF、PNG/SVG、BOM CSV 或 GLB/OBJ/STL/VRML 3D 模型。

---

## 用户手册（PDF / Markdown）

| 语言 | PDF 用户手册（适合打印与离线阅读） | Markdown 版 |
| :--- | :--- | :--- |
| **简体中文** | [NihiPerfCAD_User_Manual_zh-CN.pdf](docs/manual/NihiPerfCAD_User_Manual_zh-CN.pdf) | [manual_zh-CN.md](docs/manual/manual_zh-CN.md) |
| **日本語 (日语)** | [NihiPerfCAD_User_Manual_ja.pdf](docs/manual/NihiPerfCAD_User_Manual_ja.pdf) | [manual_ja.md](docs/manual/manual_ja.md) |
| **English (英语)** | [NihiPerfCAD_User_Manual_en.pdf](docs/manual/NihiPerfCAD_User_Manual_en.pdf) | [manual_en.md](docs/manual/manual_en.md) |

---

## 主要特性

- **KiCad 风格操作、游戏式快捷键自定义与 LTspice 风格工具光标**：
  - 支持在元件上直接左键拖动移动、轴向元件引脚端拖动伸缩、框选及无限次撤销/重做。
  - 在「偏好设置 → 快捷键设置」中点击按钮并直接按键即可重新绑定快捷键。
  - 删除模式（`F5`）剪刀光标、移动/拖动手形光标、带颜色标识的走线笔光标直观醒目。
- **板孔吸附约束与独立“自由放置模式”**：
  - 默认情况下（`free_placement = false`），所有元件引脚与走线顶点均严格对齐有效板孔。
  - 需要放置在两孔之间时，可对单个元件或走线 **右键点击 → 启用自由放置模式**（或在属性面板/工具栏切换，默认关闭）。
- **KiCad 风格实时 3D 视图器（`Alt+3`）与 3D 模型导出**：
  - 按 `Alt+3` 或点击工具栏「🧊 3D视图」，可实时旋转、平移、缩放预览电路板、焊盘、元件、立体走线和焊点，并支持多视角预设与显示过滤（在 3D 视图与 3D 导出中，镀锡线呈现金属银色，漆包线呈现金属铜色，跳线保留各自设定或单条自定义颜色）。
  - 支持导出全彩 PBR **glTF 2.0 (`.glb`)**、带材质 **OBJ+MTL (`.obj`)**、机械 CAD/结构干涉检查用 **Binary STL (`.stl`)** 及 KiCad 兼容 **VRML 2.0 (`.wrl`)**（按每条走线独立线宽精确建模）。
- **自定义走线宽度（统一默认 + 单条/批量覆盖）**：
  - 支持顶面/底面 × 镀锡线、漆包线、跳线共 6 种走线（颜色均可自定义），默认统一线宽（`0.60 mm`），也可在工具栏或属性面板按 `0.10–3.00 mm` 单独或批量修改。
- **任意引脚数排针与排母（参数化元件）**：
  - 放置前或放置后均可自由输入 **单排/双排 × 1–40 引脚**（涵盖直排针、排母与 L 型弯排针）。
- **电路板整体旋转**：
  - 在左侧「电路板」标签页中支持左转 90° / 右转 90° / 180°，并可勾选是否让已放置的元件与走线一起旋转。
- **正反面清晰区分与右上角主题切换**：
  - 顶部菜单栏最右上角设有 `☀ / 🌙` 按钮一键切换浅色/深色主题。
  - 顶面视图（偏冷色调）与底面镜像焊接视图（偏暖色调）背景自然区分；按 `F` / `B` 切换到反面安装时，元件立即变为半透明并显示虚线选框与安装面标签。
- **8 语言界面与多语言元件库**：
  - 内置电路板、元件名称与标准分类同步随界面语言切换（推荐英文基础定义并附带 `[name_i18n]`，同时也支持直接用中文或日语单独注册自定义元件）。
- **正反面同图 2D/原尺寸 PDF 导出、KiCad 生态与 AI 无头 CLI**：
  - 2D 导出（PNG / SVG / 1:1 原尺寸 PDF / 剪贴板）支持「顶面」「底面」及 **「顶面与底面」同图并排输出**，可自由选择 **右侧边 / 左侧边 / 下侧边 / 上侧边** 作为翻转轴（附折痕虚线、对称标尺与实时示意图预览）。
  - 支持 KiCad 网表（`.net`）导入/导出，封装（`.kicad_mod`）/符号（`.kicad_sym`）/3D（`.wrl`）导入，BOM（CSV）导出，实时网络连接分析与 DRC，以及面向 AI 自动化的 CLI（`nihiperfcad-cli`）。

---

## 内置标准库（合计 165 种）

通用器件（三极管、MOSFET、二极管、DIP IC 等）**按物理封装去重并采用统一命名规范**，放置后可在「参数值 (Value)」栏自由填写具体型号（如 `2SC1815`、`IRLZ44N`、`7805`）。

### 万能实验板（18 种 — 秋月电子经典尺寸与特殊形状）

| 系列 | 包含电路板 |
| :--- | :--- |
| **A 型 (155×114mm)** | 双面通孔 (`AE-A-TH`)、单面 (`AE-A-SS`) |
| **B 型 (95×72mm)** | 双面通孔 (`AE-B-TH`)、单面 (`AE-B-SS`)、面包板走线型 (`AE-B-BB`)、1.27mm 间距 (`AE-B-127`) |
| **C 型 (72×47mm)** | 双面通孔 (`AE-C-TH`)、单面 (`AE-C-SS`)、面包板走线型 (`AE-C-BB`)、1.27mm (`AE-C-127`)、2.00mm (`AE-C-200`)、条形铜箔板 (`STRIP-C`) |
| **D 型 (47×36mm)** | 双面通孔 (`AE-D-TH`)、单面 (`AE-D-SS`)、面包板走线型 (`AE-D-BB`) |
| **特殊形状** | 细长条形 (`155×25mm`)、圆形 (`φ50.8mm`)、迷你圆形 (`φ27mm`) |

### 电子元件（147 种 — 统一封装标准与秋月热门元件/模块）

| 分类 | 数量 | 主要收录元件 |
| :--- | :---: | :--- |
| **电阻** | 12 | 1/4W、1/2W、5W 水泥电阻（均可拉伸），微调电位器（直排、三角排列 3362P/GF063P、多圈 3296W 立式/3006P 卧式），9mm 与双联 6P 电位器，SIP-8/9 排阻，CdS 光敏电阻 |
| **电容** | 10 | 可拉伸陶瓷电容，2.54mm 独石电容，5.08mm 盒式薄膜电容，φ5 / 6.3 / 8 / 10mm 电解电容，钽电容，微调电容，超级电容 φ11.5mm |
| **二极管与 LED** | 8 | DO-35、DO-41（均可拉伸），DIP-4 整流桥，LED φ3mm / φ5mm，RGB LED φ5mm (4P)，七段数码管 1位 (10P)，光电开关 (4P) |
| **电感与晶振** | 6 | 轴向电感（可拉伸），φ8mm 功率电感，HC-49S / 圆柱晶振，陶瓷谐振器 (3P)，φ12mm 蜂鸣器 |
| **晶体管与 FET** | 12 | TO-92，TO-92L，TO-126 (立式)，TO-251 / IPAK (立式)，TO-220 (立式/卧式)，TO-247-3 (立式/卧式)，TO-247-4 (立式)，TO-3，SOT-23 (DIP-3转接)，SOT-223 / DPAK (DIP-4转接) |
| **IC 与插座** | 14 | DIP-4 / 6 / 8 / 14 / 16 / 18 / 20 / 24 (300/600mil) / 28 (300/600mil) / 32 / 40 (600mil)，SIP-9 (2.54mm) |
| **连接器与排针** | 33 | 可变引脚数排针/排母/弯排针，测试点，跳线排针，JST XH 立/卧 (2–6P)，JST XA 立/卧 (2–4P)，螺丝端子 5.08mm (2–4P) / 2.54mm (2–3P)，DC/音频/RCA/SMA/RJ-45 座，USB-B / Micro-USB 转接板 |
| **开关与继电器** | 14 | 轻触开关 6×6mm / 12×12mm / 2P，拨动 SPDT / DPDT，拨杆 SPDT，带按键旋转编码器 (5P)，4/8 位拨码，DIP 旋转开关 0-9，G5V-1 / G5V-2 继电器，5×20mm 保险丝座，自恢复保险丝 |
| **电源与 DC-DC** | 17 | 三端 DC-DC 立/卧（OKI-78SR/M78AR033/BP5293/R-78E 通用），秋月 AE-LXDC55 / AE-XCL102 / AE-XC9306 / AE-TPS61230 / AE-TPS63802 / AE-TPS63000 / AE-LMR14050 / AE-NJW4131 / AE-TPS7A4700 / AE-OKL-T/6，MP1584EN，隔离型 DC-DC SIP-4 / SIP-7 / SIP-7 高隔离 / DIP-8 |
| **模块与开发板** | 21 | Seeed XIAO (14P)，Raspberry Pi Pico (40P)，Arduino Nano / Pro Mini，ESP32-DevKitC，AE-BME280 / AE-BNO055 / AE-FT234X / AE-AQM0802A / AE-DRV8835 / AE-TB6612 / AE-ADT7410 / AE-PCA9306 / CH340E，HX711，PAM8403，DHT11，OLED 0.96"，LCD 16×2 (16P)，USB-C 转接板，红外接收头 |

### 社区扩展库（第三方电路板与元件库）

我们已设立专用的社区仓库，用于浏览、按需下载及分享标准库以外的模块、传感器、特殊封装与市售/自定义洞洞板：

- **社区库仓库**：**[NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.zh-CN.md)**（[日本語](https://github.com/nihinihikun/NihiPerfCAD-Community-Library) | [English](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.en.md)）
- **在线目录与一键单独下载 ZIP**：https://nihinihikun.github.io/NihiPerfCAD-Community-Library/
- **全自动审核与合并**：按照 [贡献指南（简体中文）](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/CONTRIBUTING.zh-CN.md) 提交 PR 后，GitHub Actions 将自动校验、合并并发布独立 ZIP 包。

---

## 安装方法（Windows / macOS / Linux — x64 & ARM64）

可从 **GitHub Releases** 下载各平台安装包或便携压缩包：

| 系统 / 架构 | 安装包格式 | 安装说明 |
| :--- | :--- | :--- |
| **Windows (x64 / ARM64)** | `*-setup.exe` (Inno Setup)<br>`*-portable.zip` | 运行图形化安装程序可自动创建开始菜单快捷方式、关联 `.npcad` 文件并配置 CLI PATH；也可直接解压便携 ZIP 使用（内附免管理员权限的 `install.ps1`）。 |
| **macOS (Apple Silicon ARM64 / Intel x64)** | `*-macos-arm64.dmg`<br>`*-macos-x64.dmg` | 打开 `.dmg` 并将 `NihiPerfCAD.app` 与 `NihiPerfCAD-LibEditor.app` 拖入 `Applications`。首次启动时标准库会自动释放到 `~/Library/Application Support/NihiPerfCAD`。由于开源构建未经 Apple 公证，首次启动若被 Gatekeeper 拦截（macOS 15+），请前往 **“系统设置 → 隐私与安全性 → 仍要打开”**（或在终端执行 `xattr -cr /Applications/NihiPerfCAD.app`）。 |
| **Linux (x64 / ARM64)** | `nihiperfcad_*_amd64.deb`<br>`nihiperfcad_*_arm64.deb`<br>`*-linux-*.tar.gz` | Debian / Ubuntu / Raspberry Pi OS 可执行 `sudo apt install ./nihiperfcad_*.deb`；其他发行版可解压 `.tar.gz` 后运行 `./install.sh`（自定义安装目录：`./install.sh --prefix <dir>`，系统级安装：`sudo ./install.sh --system`），或直接便携运行。 |

---

## 包含的可执行程序

| 程序 | 说明 |
| :--- | :--- |
| `NihiPerfCAD` (`.exe`) | 主编辑器 GUI（支持 `NihiPerfCAD <file.npcad>` 直接打开项目） |
| `NihiPerfCAD-LibEditor` (`.exe`) | 专用 2D 可视化元件库编辑器 GUI |
| `nihiperfcad-cli` (`.exe`) | 面向 AI 与自动化的无头 CLI（`nihiperfcad-cli --help` / `nihiperfcad-cli schema`） |

---

## 默认操作（基于 KiCad）

- **在元件上左键拖动**：直接吸附移动（拖动过程中可按 `R` 旋转、`F`/`B` 切换正反面安装）
- **在轴向元件引脚端左键拖动**：自由伸缩可变跨距元件
- **在元件或走线上右键单击**：打开上下文菜单（**启用/禁用自由放置模式**、旋转、切换安装面、复制、删除等）
- **中键拖动 / 右键拖动 / `Space`+左键拖动**：平移画布；滚轮以光标为中心缩放
- `A`：搜索元件 / `R`・`Shift+R`：旋转 / `F`・`B`：顶面/底面安装
- `V`：切换正反面视图 / `Alt+3`：打开或关闭 **3D 视图器**
- `X`：走线模式（`Tab` 切换走线面，`1` 镀锡线 / `2` 漆包线 / `3` 跳线）
- `M`：移动 / `D`：拖动（连线跟随） / `F5`：剪刀删除 / `Delete`：删除所选
- `Home`・`Space`：适应窗口 / `G`：切换吸附 / `Ctrl+Z`・`Ctrl+Y`（macOS 使用 `Cmd`）：撤销 / 重做

---

## 从源码构建与打包

需要稳定版 Rust 工具链。在 Linux 上请先安装依赖：`libgtk-3-dev libxkbcommon-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libx11-dev libgl1-mesa-dev pkg-config`。

```bash
cargo build --release --workspace
cargo test --workspace
```

各平台安装包（`.exe` / `.dmg` / `.deb` / `.zip` / `.tar.gz`）的本地构建和 GitHub Actions 自动发布说明请参见 [packaging/README.md](packaging/README.md)。

---

## 参与贡献（Contributing）

欢迎通过 Issues 提交 Bug 报告或功能建议。  
提交 Pull Request 前，原则上请先创建 Issue 并阅读 [CONTRIBUTING.md](CONTRIBUTING.md)。  
如需分享第三方洞洞板或电子元件库，请提交至专用的 **[NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.zh-CN.md)** 仓库（支持全自动校验与合并）。

---

## 文档与许可证

- 用户手册 (PDF)：[简体中文](docs/manual/NihiPerfCAD_User_Manual_zh-CN.pdf) / [日本語](docs/manual/NihiPerfCAD_User_Manual_ja.pdf) / [English](docs/manual/NihiPerfCAD_User_Manual_en.pdf)
- 社区扩展库：[NihiPerfCAD-Community-Library](https://github.com/nihinihikun/NihiPerfCAD-Community-Library/blob/main/README.zh-CN.md) / [在线目录（独立 ZIP 下载）](https://nihinihikun.github.io/NihiPerfCAD-Community-Library/)
- 打包与安装程序制作指南：[packaging/README.md](packaging/README.md)
- 自定义库制作指南：[library/HOW_TO_CREATE.md](library/HOW_TO_CREATE.md)
- AI / 自动化无头 API 文档：[docs/AI_AGENT_API.md](docs/AI_AGENT_API.md)
- 贡献指南：[CONTRIBUTING.md](CONTRIBUTING.md)
- 更新日志：[CHANGELOG.md](CHANGELOG.md)
- 开源许可证：[MIT License](LICENSE) / 第三方许可证声明：[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md)

### 商标与免责声明

NihiPerfCAD 为独立非官方开源项目，与 KiCad、Analog Devices (LTspice)、秋月电子通商、Raspberry Pi、Arduino、Seeed Studio、Espressif、JST 及其他任何厂商或组织均无隶属、合作或官方背书关系。文档与内置元件库中提及的产品名称、型号与品牌仅用于说明兼容性及物理封装尺寸，其商标权均归各自所有者所有。
