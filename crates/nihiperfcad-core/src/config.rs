use crate::SETTING_SCHEMA_VERSION;
use crate::error::{AppError, AppResult};
use crate::i18n::Language;
use crate::model::{AngleMode, Side, SnapMode, WireKind};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

/// 基準ルート絶対パスを記録するファイル名（ユーザー指定のスペルを維持）
pub const DIRECTRY_FILE_NAME: &str = "directry.txt";
/// ユーザー設定を記録するファイル名
pub const SETTING_FILE_NAME: &str = "setting.txt";

/// 基準ルートからの相対パス解決を一元管理する構造体
#[derive(Debug, Clone)]
pub struct RootPaths {
    /// 基準ルート（directry.txt から解決された唯一の絶対パス基準）
    root_dir: PathBuf,
    /// directry.txt 自体のパス
    directry_file: PathBuf,
}

impl RootPaths {
    /// 指定された基準ルートで直接構築する（テスト・カスタム起動用）
    pub fn from_root(root_dir: PathBuf) -> Self {
        let directry_file = root_dir.join(DIRECTRY_FILE_NAME);
        Self {
            root_dir,
            directry_file,
        }
    }

    /// 起動時の基準パス解決を行う．
    /// 1. 明示的 `override_dir_file`（`--directry`）があれば最優先で使用する．
    /// 2. システム領域（Windows `Program Files`・macOS `.app` バンドル / `/Applications` / `/Volumes`・Linux `/usr/bin` 等）
    ///    へインストールされている場合は，カレントディレクトリ（例: macOS Finder 起動時の `/`）に左右されず
    ///    OS 標準のユーザーデータディレクトリへ基準ルートを作成し，同梱 `library/` を自動コピーして初期化する．
    /// 3. ポータブル運用・開発実行時は `exe_dir` または有効な `library/` を持つ書き込み可能な `cwd` を使用する．
    pub fn resolve_on_startup(
        exe_dir: &Path,
        cwd: Option<&Path>,
        override_dir_file: Option<&Path>,
    ) -> AppResult<(Self, bool)> {
        let user_dir = default_user_data_dir();
        Self::resolve_on_startup_with_user_dir(exe_dir, cwd, override_dir_file, user_dir.as_deref())
    }

    /// ユーザーデータディレクトリを差し替え可能な基準パス解決（テスト・サンドボックス起動用）
    pub fn resolve_on_startup_with_user_dir(
        exe_dir: &Path,
        cwd: Option<&Path>,
        override_dir_file: Option<&Path>,
        user_data_dir: Option<&Path>,
    ) -> AppResult<(Self, bool)> {
        let bundled_lib = find_bundled_library_dir(exe_dir, cwd);

        let dir_file = if let Some(p) = override_dir_file {
            p.to_path_buf()
        } else if is_system_install_exe_dir(exe_dir) {
            // インストーラー導入済み（macOS .app / Windows Program Files / Linux /usr/bin 等）
            // Finder 起動時の cwd = "/" 等で誤ってシステムディレクトリ（macOS /Library 等）を参照しないよう最優先で分岐する
            let user_root = user_data_dir
                .map(Path::to_path_buf)
                .unwrap_or_else(|| exe_dir.to_path_buf());
            let _ = fs::create_dir_all(&user_root);
            user_root.join(DIRECTRY_FILE_NAME)
        } else {
            let exe_candidate = exe_dir.join(DIRECTRY_FILE_NAME);
            if exe_candidate.exists() && is_dir_writable(exe_dir) {
                exe_candidate
            } else if let Some(cwd_path) = cwd
                && cwd_path.join(DIRECTRY_FILE_NAME).exists()
                && is_dir_writable(cwd_path)
            {
                cwd_path.join(DIRECTRY_FILE_NAME)
            } else if let Some(cwd_path) = cwd
                && !has_valid_library_dir(exe_dir)
                && has_valid_library_dir(cwd_path)
                && is_dir_writable(cwd_path)
            {
                // cargo run 等の開発実行時：カレントに有効な NihiPerfCAD library/ があればそこを基準にする
                // （単なる `library/` の存在確認では macOS 大文字小文字非区別 FS の `/Library` や `~/Library` に誤爆する）
                cwd_path.join(DIRECTRY_FILE_NAME)
            } else if is_dir_writable(exe_dir) {
                exe_candidate
            } else {
                // 読み取り専用メディア・権限なしディレクトリからの起動時はユーザーデータ領域へ安全にフォールバック
                let user_root = user_data_dir
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| exe_dir.to_path_buf());
                let _ = fs::create_dir_all(&user_root);
                user_root.join(DIRECTRY_FILE_NAME)
            }
        };

        if dir_file.exists() {
            let raw = fs::read_to_string(&dir_file).map_err(|e| {
                AppError::io(
                    "CFG_DIR_READ",
                    "directry.txt の読み込みに失敗しました",
                    &dir_file,
                    &e,
                )
            })?;
            if let Some(root_line) = parse_directry_txt(&raw) {
                let resolved = PathBuf::from(&root_line);
                if !resolved.is_absolute() {
                    return Err(AppError::new(
                        "CFG_DIR_INVALID",
                        "directry.txt の基準パスが絶対パスではありません",
                        format!("記載値: {root_line}"),
                    )
                    .with_path(&dir_file)
                    .with_hint(
                        "directry.txt には基準ディレクトリの絶対パス（例: C:\\NihiPerfCAD または /home/user/.local/share/nihiperfcad）を記載してください．",
                    ));
                }
                if resolved.exists() {
                    if let Some(src_lib) = &bundled_lib {
                        let _ = seed_user_library_if_missing(src_lib, &resolved.join("library"));
                    }
                    return Ok((
                        Self {
                            root_dir: resolved,
                            directry_file: dir_file,
                        },
                        false,
                    ));
                }
                // フォルダ名変更・移動等で旧基準ルートが存在しない場合は，現在配置ディレクトリへ自動再初期化する
            }
        }

        // 未存在または空の場合：自動生成・初期化
        let default_root = dir_file
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(exe_dir)
            .to_path_buf();
        let _ = fs::create_dir_all(&default_root);
        let canonical_root = default_root.canonicalize().unwrap_or(default_root);
        // Windowsの \\?\ プレフィックスを除去して人間が読みやすい絶対パスにする
        let clean_root = strip_verbatim_prefix(&canonical_root);

        if let Some(src_lib) = &bundled_lib {
            let _ = seed_user_library_if_missing(src_lib, &clean_root.join("library"));
        }

        let paths = Self {
            root_dir: clean_root,
            directry_file: dir_file,
        };
        paths.save_directry_txt()?;
        Ok((paths, true))
    }

    /// 読み取り専用の同梱ライブラリからユーザーデータディレクトリへ初回ライブラリ展開を行う公開ヘルパー
    pub fn seed_library_from_bundled(
        bundled_library: &Path,
        target_root: &Path,
    ) -> AppResult<bool> {
        seed_user_library_if_missing(bundled_library, &target_root.join("library")).map_err(|e| {
            AppError::io(
                "CFG_LIB_SEED",
                "標準ライブラリのユーザーディレクトリへの初回展開に失敗しました",
                target_root,
                &e,
            )
        })
    }

    pub fn save_directry_txt(&self) -> AppResult<()> {
        let content = format!(
            "# NihiPerfCAD 基準ディレクトリ設定\n\
             # 起動時にこのファイルの絶対パスを読み込み，以降の操作はすべてここからの相対パスで行います．\n\
             {}\n",
            self.root_dir.display()
        );
        atomic_write_text(&self.directry_file, &content)
    }

    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    pub fn directry_file(&self) -> &Path {
        &self.directry_file
    }

    /// 基準ルートからの相対パスを安全に解決する
    pub fn resolve_rel(&self, rel: impl AsRef<Path>) -> AppResult<PathBuf> {
        let rel_path = rel.as_ref();
        if rel_path.is_absolute() {
            return Err(AppError::new(
                "PATH_NOT_RELATIVE",
                "相対パスが必要な箇所に絶対パスが指定されました",
                rel_path.display().to_string(),
            )
            .with_path(rel_path));
        }
        for comp in rel_path.components() {
            if matches!(comp, Component::ParentDir) {
                return Err(AppError::new(
                    "PATH_TRAVERSAL",
                    "基準ルート外を参照する相対パスは許可されていません",
                    rel_path.display().to_string(),
                )
                .with_path(rel_path)
                .with_hint("'..' を含まない相対パスを指定してください．"));
            }
        }
        Ok(self.root_dir.join(rel_path))
    }

    /// 基準ルート配下の絶対パスであれば相対パス文字列（'/'区切り）へ変換する
    pub fn to_relative_string(&self, path: &Path) -> String {
        let clean = strip_verbatim_prefix(path);
        if let Ok(rel) = clean.strip_prefix(&self.root_dir) {
            return normalize_rel_separators(rel);
        }
        clean.display().to_string()
    }

    /// 保存済みパス文字列（相対パス優先）を実ファイルパスへ解決する
    pub fn resolve_user_path(&self, stored: &str) -> PathBuf {
        let p = PathBuf::from(stored);
        if p.is_absolute() {
            p
        } else {
            self.root_dir.join(p)
        }
    }

    pub fn setting_path(&self) -> PathBuf {
        self.root_dir.join(SETTING_FILE_NAME)
    }

    pub fn library_dir(&self) -> PathBuf {
        self.root_dir.join("library")
    }

    pub fn board_list_path(&self) -> PathBuf {
        self.root_dir.join("library").join("board_list.txt")
    }

    pub fn component_list_path(&self) -> PathBuf {
        self.root_dir.join("library").join("component_list.txt")
    }

    pub fn boards_dir(&self) -> PathBuf {
        self.root_dir.join("library").join("board")
    }

    pub fn components_dir(&self) -> PathBuf {
        self.root_dir.join("library").join("component")
    }

    pub fn kicad_dir(&self) -> PathBuf {
        self.root_dir.join("library").join("kicad")
    }

    pub fn logs_dir(&self) -> PathBuf {
        self.root_dir.join("logs")
    }

    pub fn log_file_path(&self) -> PathBuf {
        self.logs_dir().join("nihiperfcad.log")
    }

    pub fn autosave_dir(&self) -> PathBuf {
        self.root_dir.join("autosave")
    }
}

pub fn parse_directry_txt(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // `root = "..."` 形式にも柔軟に対応
        if let Some(rest) = trimmed.strip_prefix("root") {
            let rest = rest.trim();
            if let Some(val) = rest.strip_prefix('=') {
                let val = val.trim().trim_matches('"').trim_matches('\'');
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
        return Some(trimmed.trim_matches('"').to_string());
    }
    None
}

pub fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(stripped) = s.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

pub fn normalize_rel_separators(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// 一時ファイル経由のアトミック書き込み（クラッシュ時の破損防止）
pub fn atomic_write_bytes(path: &Path, bytes: &[u8]) -> AppResult<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| {
            AppError::io("IO_MKDIR", "保存先フォルダの作成に失敗しました", parent, &e)
        })?;
    }
    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("nihiperfcad"),
        std::process::id()
    );
    let tmp_path = path.with_file_name(tmp_name);

    {
        let mut f = fs::File::create(&tmp_path).map_err(|e| {
            AppError::io(
                "IO_TMP_CREATE",
                "一時ファイルの作成に失敗しました",
                &tmp_path,
                &e,
            )
        })?;
        f.write_all(bytes).map_err(|e| {
            AppError::io(
                "IO_TMP_WRITE",
                "一時ファイルへの書き込みに失敗しました",
                &tmp_path,
                &e,
            )
        })?;
        f.sync_all().map_err(|e| {
            AppError::io(
                "IO_TMP_SYNC",
                "ファイルデータのフラッシュに失敗しました",
                &tmp_path,
                &e,
            )
        })?;
    }

    // Windows環境では既存ファイルへの rename が失敗することがあるため，安全に差し替える
    if path.exists() {
        let backup_path = path.with_file_name(format!(
            ".{}.bak.{}",
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("nihiperfcad"),
            std::process::id()
        ));
        let _ = fs::remove_file(&backup_path);
        if fs::rename(path, &backup_path).is_ok() {
            if let Err(e) = fs::rename(&tmp_path, path) {
                let _ = fs::rename(&backup_path, path);
                let _ = fs::remove_file(&tmp_path);
                return Err(AppError::io(
                    "IO_ATOMIC_RENAME",
                    "ファイルの原子的な更新に失敗しました",
                    path,
                    &e,
                ));
            }
            let _ = fs::remove_file(&backup_path);
            return Ok(());
        }
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(AppError::io(
            "IO_RENAME",
            "ファイルの保存（リネーム）に失敗しました",
            path,
            &e,
        ));
    }
    Ok(())
}

pub fn atomic_write_text(path: &Path, content: &str) -> AppResult<()> {
    atomic_write_bytes(path, content.as_bytes())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    Light,
    #[default]
    Dark,
}

/// 配線色（表裏×3種）およびUIハイライト配色設定
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WireColorSettings {
    /// 表面 スズメッキ線
    pub top_tinned: [u8; 4],
    /// 表面 エナメル線
    pub top_enamel: [u8; 4],
    /// 表面 ジャンパ線
    pub top_jumper: [u8; 4],
    /// 裏面 スズメッキ線
    pub bottom_tinned: [u8; 4],
    /// 裏面 エナメル線
    pub bottom_enamel: [u8; 4],
    /// 裏面 ジャンパ線
    pub bottom_jumper: [u8; 4],
    /// 選択オブジェクト強調色
    pub selection: [u8; 4],
    /// ネットハイライト色
    pub net_highlight: [u8; 4],
    /// ラッツネスト（未配線ガイド線）色
    pub ratsnest: [u8; 4],
    /// DRC警告色
    pub drc_warning: [u8; 4],
}

impl Default for WireColorSettings {
    fn default() -> Self {
        Self::default_clean()
    }
}

impl WireColorSettings {
    pub fn default_clean() -> Self {
        Self {
            top_tinned: [0x38, 0xA3, 0xE8, 0xFF],
            top_enamel: [0xF5, 0x9E, 0x0B, 0xFF],
            top_jumper: [0xEF, 0x44, 0x44, 0xFF],
            bottom_tinned: [0x22, 0xC5, 0x5E, 0xFF],
            bottom_enamel: [0xC0, 0x56, 0xF9, 0xFF],
            bottom_jumper: [0x3B, 0x82, 0xF6, 0xFF],
            selection: [0x00, 0xD4, 0xFF, 0xFF],
            net_highlight: [0xFA, 0xCC, 0x15, 0xFF],
            ratsnest: [0xFB, 0x71, 0x85, 0xC8],
            drc_warning: [0xFF, 0x2E, 0x2E, 0xFF],
        }
    }

    pub fn color_for(&self, side: Side, kind: WireKind) -> [u8; 4] {
        match (side, kind) {
            (Side::Top, WireKind::Tinned) => self.top_tinned,
            (Side::Top, WireKind::Enamel) => self.top_enamel,
            (Side::Top, WireKind::Jumper) => self.top_jumper,
            (Side::Bottom, WireKind::Tinned) => self.bottom_tinned,
            (Side::Bottom, WireKind::Enamel) => self.bottom_enamel,
            (Side::Bottom, WireKind::Jumper) => self.bottom_jumper,
        }
    }

    pub fn color_mut_for(&mut self, side: Side, kind: WireKind) -> &mut [u8; 4] {
        match (side, kind) {
            (Side::Top, WireKind::Tinned) => &mut self.top_tinned,
            (Side::Top, WireKind::Enamel) => &mut self.top_enamel,
            (Side::Top, WireKind::Jumper) => &mut self.top_jumper,
            (Side::Bottom, WireKind::Tinned) => &mut self.bottom_tinned,
            (Side::Bottom, WireKind::Enamel) => &mut self.bottom_enamel,
            (Side::Bottom, WireKind::Jumper) => &mut self.bottom_jumper,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    pub width: f32,
    pub height: f32,
    pub pos_x: Option<f32>,
    pub pos_y: Option<f32>,
    pub maximized: bool,
    pub left_panel_open: bool,
    pub left_panel_width: f32,
    pub right_panel_open: bool,
    pub right_panel_width: f32,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            width: 1360.0,
            height: 860.0,
            pos_x: None,
            pos_y: None,
            maximized: false,
            left_panel_open: true,
            left_panel_width: 270.0,
            right_panel_open: true,
            right_panel_width: 300.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyBindings {
    /// 右90°回転 (KiCad標準: R)
    pub rotate_cw: String,
    /// 左90°回転 (KiCad標準: Shift+R)
    pub rotate_ccw: String,
    /// 選択/配置中の部品を表面実装 (Front/Top) に設定 (ユーザー指定: F)
    pub set_side_top: String,
    /// 選択/配置中の部品を裏面実装 (Back/Bottom) に設定 (ユーザー指定: B)
    pub set_side_bottom: String,
    /// 左右ミラー反転
    pub mirror_x: String,
    /// 部品パレット検索 (KiCad標準: A)
    pub component_palette: String,
    /// 配線モード開始 (KiCad標準: X)
    pub wire_mode: String,
    /// 削除・ハサミモード (F5)
    pub delete_mode: String,
    /// 複製 (KiCad標準: Ctrl+D)
    pub duplicate: String,
    /// 移動・配線切離 (KiCad標準: M)
    pub move_mode: String,
    /// ドラッグ移動・配線追従 (KiCad標準: D)
    pub drag_mode: String,
    /// 基板全体の表裏ビュー切替（表面 ↔ 裏面ミラー）(F/Bとは別キー: V)
    pub toggle_board_view: String,
    /// 全体表示・フィット (Home)
    pub fit_view: String,
    /// グリッドスナップ切替 (G)
    pub toggle_grid_snap: String,
    /// ビア配置モード
    pub place_via: String,
    /// パターンカット配置モード
    pub place_pattern_cut: String,
    /// テキスト注釈配置モード
    pub place_text: String,
}

impl Default for KeyBindings {
    fn default() -> Self {
        Self {
            rotate_cw: "R".to_string(),
            rotate_ccw: "Shift+R".to_string(),
            set_side_top: "F".to_string(),
            set_side_bottom: "B".to_string(),
            mirror_x: "Ctrl+E".to_string(),
            component_palette: "A".to_string(),
            wire_mode: "X".to_string(),
            delete_mode: "F5".to_string(),
            duplicate: "Ctrl+D".to_string(),
            move_mode: "M".to_string(),
            drag_mode: "D".to_string(),
            toggle_board_view: "V".to_string(),
            fit_view: "Home".to_string(),
            toggle_grid_snap: "G".to_string(),
            place_via: "Shift+V".to_string(),
            place_pattern_cut: "K".to_string(),
            place_text: "T".to_string(),
        }
    }
}

impl KeyBindings {
    /// 設定画面・競合検出・一覧表示用の全キー割り当てメタデータ
    pub fn entries_mut(&mut self) -> Vec<(&'static str, &'static str, &mut String)> {
        vec![
            (
                "rotate_cw",
                "右90°回転 (配置中・選択中)",
                &mut self.rotate_cw,
            ),
            (
                "rotate_ccw",
                "左90°回転 (配置中・選択中)",
                &mut self.rotate_ccw,
            ),
            (
                "set_side_top",
                "表面実装 (Top) に設定",
                &mut self.set_side_top,
            ),
            (
                "set_side_bottom",
                "裏面実装 (Bottom) に設定",
                &mut self.set_side_bottom,
            ),
            ("mirror_x", "左右ミラー反転", &mut self.mirror_x),
            (
                "component_palette",
                "部品パレット検索を開く",
                &mut self.component_palette,
            ),
            ("wire_mode", "配線モードを開始", &mut self.wire_mode),
            ("delete_mode", "削除（ハサミ）モード", &mut self.delete_mode),
            ("duplicate", "選択オブジェクトを複製", &mut self.duplicate),
            ("move_mode", "移動 (配線を切り離す)", &mut self.move_mode),
            (
                "drag_mode",
                "ドラッグ移動 (接続配線追従)",
                &mut self.drag_mode,
            ),
            (
                "toggle_board_view",
                "基板ビュー表裏切替（ミラー）",
                &mut self.toggle_board_view,
            ),
            ("fit_view", "基板全体を画面にフィット", &mut self.fit_view),
            (
                "toggle_grid_snap",
                "グリッドスナップ切替 (1x/1/2x)",
                &mut self.toggle_grid_snap,
            ),
            ("place_via", "ビア配置モード", &mut self.place_via),
            (
                "place_pattern_cut",
                "パターンカット配置モード",
                &mut self.place_pattern_cut,
            ),
            ("place_text", "テキスト注釈配置モード", &mut self.place_text),
        ]
    }

    pub fn entries(&self) -> Vec<(&'static str, &'static str, &str)> {
        vec![
            (
                "rotate_cw",
                "右90°回転 (配置中・選択中)",
                self.rotate_cw.as_str(),
            ),
            (
                "rotate_ccw",
                "左90°回転 (配置中・選択中)",
                self.rotate_ccw.as_str(),
            ),
            (
                "set_side_top",
                "表面実装 (Top) に設定",
                self.set_side_top.as_str(),
            ),
            (
                "set_side_bottom",
                "裏面実装 (Bottom) に設定",
                self.set_side_bottom.as_str(),
            ),
            ("mirror_x", "左右ミラー反転", self.mirror_x.as_str()),
            (
                "component_palette",
                "部品パレット検索を開く",
                self.component_palette.as_str(),
            ),
            ("wire_mode", "配線モードを開始", self.wire_mode.as_str()),
            (
                "delete_mode",
                "削除（ハサミ）モード",
                self.delete_mode.as_str(),
            ),
            (
                "duplicate",
                "選択オブジェクトを複製",
                self.duplicate.as_str(),
            ),
            (
                "move_mode",
                "移動 (配線を切り離す)",
                self.move_mode.as_str(),
            ),
            (
                "drag_mode",
                "ドラッグ移動 (接続配線追従)",
                self.drag_mode.as_str(),
            ),
            (
                "toggle_board_view",
                "基板ビュー表裏切替（ミラー）",
                self.toggle_board_view.as_str(),
            ),
            (
                "fit_view",
                "基板全体を画面にフィット",
                self.fit_view.as_str(),
            ),
            (
                "toggle_grid_snap",
                "グリッドスナップ切替 (1x/1/2x)",
                self.toggle_grid_snap.as_str(),
            ),
            ("place_via", "ビア配置モード", self.place_via.as_str()),
            (
                "place_pattern_cut",
                "パターンカット配置モード",
                self.place_pattern_cut.as_str(),
            ),
            (
                "place_text",
                "テキスト注釈配置モード",
                self.place_text.as_str(),
            ),
        ]
    }
}

/// setting.txt へ永続化するアプリケーション設定
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub schema_version: u32,
    pub language: Language,
    pub theme: ThemeMode,
    pub wire_colors: WireColorSettings,
    pub default_wire_width_um: i32,
    /// KiCad 風にツールバーや属性画面から素早く切り替えられる配線太さプリセット (µm)
    pub wire_width_presets_um: Vec<i32>,
    pub default_angle_mode: AngleMode,
    pub grid_visible: bool,
    pub snap_mode: SnapMode,
    pub show_ratsnest: bool,
    pub show_drc_markers: bool,
    pub show_rulers: bool,
    pub inactive_side_opacity: f32,
    pub autosave_interval_secs: u64,
    pub recent_files: Vec<String>,
    pub favorite_components: Vec<String>,
    pub window: WindowSettings,
    pub keybindings: KeyBindings,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: SETTING_SCHEMA_VERSION,
            language: Language::Ja,
            theme: ThemeMode::Dark,
            wire_colors: WireColorSettings::default_clean(),
            default_wire_width_um: 600,
            wire_width_presets_um: vec![250, 400, 600, 800, 1000, 1200],
            default_angle_mode: AngleMode::Snap45,
            grid_visible: true,
            snap_mode: SnapMode::Pitch1x,
            show_ratsnest: true,
            show_drc_markers: true,
            show_rulers: true,
            inactive_side_opacity: 0.30,
            autosave_interval_secs: 120,
            recent_files: Vec::new(),
            favorite_components: vec![
                "resistor/axial_1_4w".to_string(),
                "ic/dip8_300mil".to_string(),
            ],
            window: WindowSettings::default(),
            keybindings: KeyBindings::default(),
        }
    }
}

impl AppSettings {
    /// setting.txt を読み込む．未存在ならデフォルトを生成して保存する．
    pub fn load_or_create(path: &Path) -> AppResult<(Self, Option<String>)> {
        if !path.exists() {
            let defaults = Self::default();
            defaults.save(path)?;
            return Ok((defaults, None));
        }

        let raw = fs::read_to_string(path).map_err(|e| {
            AppError::io(
                "CFG_SET_READ",
                "setting.txt の読み込みに失敗しました",
                path,
                &e,
            )
        })?;

        match toml::from_str::<AppSettings>(&raw) {
            Ok(mut settings) => {
                let mut notice = None;
                if settings.schema_version < SETTING_SCHEMA_VERSION {
                    // v1 (LTspice系キー) -> v2 (KiCadベースキー: R回転, F/B表裏実装, V基板ビュー反転) へ自動移行
                    if settings.schema_version < 2 {
                        settings.keybindings = KeyBindings::default();
                    }
                    settings.schema_version = SETTING_SCHEMA_VERSION;
                    let _ = settings.save(path);
                    notice = Some("setting.txt を最新スキーマ (KiCadベース操作) へ自動マイグレーションしました．".to_string());
                } else if settings.schema_version > SETTING_SCHEMA_VERSION {
                    notice = Some(format!(
                        "setting.txt のスキーマバージョン({})がアプリ想定({})より新しいため互換読み込みしました．",
                        settings.schema_version, SETTING_SCHEMA_VERSION
                    ));
                }
                settings.clamp_valid_ranges();
                Ok((settings, notice))
            }
            Err(e) => Err(AppError::new(
                "CFG_SET_PARSE",
                "setting.txt の構文エラーを検出しました",
                e.to_string(),
            )
            .with_path(path)
            .with_hint(
                "setting.txt を修正するか，一時的にリネームして再起動すると初期設定が再生成されます．",
            )),
        }
    }

    pub fn save(&self, path: &Path) -> AppResult<()> {
        let mut copy = self.clone();
        copy.schema_version = SETTING_SCHEMA_VERSION;
        copy.clamp_valid_ranges();
        let body = toml::to_string_pretty(&copy).map_err(|e| {
            AppError::new(
                "CFG_SET_SER",
                "設定データのシリアライズに失敗しました",
                e.to_string(),
            )
            .with_path(path)
        })?;
        let header = "# NihiPerfCAD ユーザー設定ファイル (setting.txt)\n\
                      # アプリ終了時・設定変更時に自動保存されます．\n\n";
        atomic_write_text(path, &format!("{header}{body}"))
    }

    pub fn add_recent_file(&mut self, rel_or_abs: String) {
        self.recent_files.retain(|x| x != &rel_or_abs);
        self.recent_files.insert(0, rel_or_abs);
        self.recent_files.truncate(12);
    }

    pub fn clamp_valid_ranges(&mut self) {
        self.default_wire_width_um = self.default_wire_width_um.clamp(100, 3000);
        if self.wire_width_presets_um.is_empty() {
            self.wire_width_presets_um = vec![250, 400, 600, 800, 1000, 1200];
        } else {
            for w in &mut self.wire_width_presets_um {
                *w = (*w).clamp(100, 3000);
            }
        }
        self.inactive_side_opacity = self.inactive_side_opacity.clamp(0.05, 1.0);
        self.autosave_interval_secs = self.autosave_interval_secs.clamp(15, 3600);
        self.window.width = self.window.width.clamp(640.0, 7680.0);
        self.window.height = self.window.height.clamp(480.0, 4320.0);
        self.window.left_panel_width = self.window.left_panel_width.clamp(180.0, 520.0);
        self.window.right_panel_width = self.window.right_panel_width.clamp(200.0, 560.0);
    }
}

/// 指定ディレクトリ配下に有効な NihiPerfCAD 標準 `library/` があるか厳密判定する
/// （macOS APFS の大文字小文字非区別による `/Library` や `~/Library` の誤認を防ぐ）
fn has_valid_library_dir(base: &Path) -> bool {
    let lib = base.join("library");
    lib.join("board_list.txt").is_file() && lib.join("component_list.txt").is_file()
}

/// インストール先やバンドル内に同梱された標準 `library/` ディレクトリを探索する
fn find_bundled_library_dir(exe_dir: &Path, cwd: Option<&Path>) -> Option<PathBuf> {
    let mut candidates = Vec::new();
    candidates.push(exe_dir.join("library"));
    // macOS .app バンドル内: NihiPerfCAD.app/Contents/MacOS/../Resources/library
    if let Some(contents_dir) = exe_dir.parent() {
        candidates.push(contents_dir.join("Resources").join("library"));
        // Linux FHS インストール (<prefix>/bin -> <prefix>/share/nihiperfcad/bundled_library または library)
        candidates.push(
            contents_dir
                .join("share")
                .join("nihiperfcad")
                .join("bundled_library"),
        );
        candidates.push(
            contents_dir
                .join("share")
                .join("nihiperfcad")
                .join("library"),
        );
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        candidates.push(PathBuf::from("/usr/share/nihiperfcad/bundled_library"));
        candidates.push(PathBuf::from("/usr/share/nihiperfcad/library"));
        candidates.push(PathBuf::from(
            "/usr/local/share/nihiperfcad/bundled_library",
        ));
        candidates.push(PathBuf::from("/usr/local/share/nihiperfcad/library"));
    }
    if let Some(c) = cwd {
        candidates.push(c.join("library"));
    }
    candidates
        .into_iter()
        .find(|p| p.join("board_list.txt").is_file() && p.join("component_list.txt").is_file())
}

/// 実行ファイルがシステムインストール領域（読み取り専用になり得る場所，または FHS `bin/` 構成）に置かれているか判定
fn is_system_install_exe_dir(exe_dir: &Path) -> bool {
    let lower = exe_dir
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    // macOS .app バンドル構造はクロスプラットフォームで共通認識する
    if lower.contains(".app/contents/macos") {
        return true;
    }
    // Linux/Unix の任意 --prefix インストール構造 (<prefix>/bin + <prefix>/share/nihiperfcad/{bundled_library|library})
    if exe_dir
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case("bin"))
        && let Some(prefix) = exe_dir.parent()
    {
        let share = prefix.join("share").join("nihiperfcad");
        if share
            .join("bundled_library")
            .join("board_list.txt")
            .is_file()
            || share.join("library").join("board_list.txt").is_file()
        {
            return true;
        }
    }
    #[cfg(target_os = "windows")]
    {
        lower.contains("/program files/")
            || lower.contains("/program files (x86)/")
            || lower.ends_with("/program files")
    }
    #[cfg(target_os = "macos")]
    {
        lower.starts_with("/applications/")
            || lower.starts_with("/volumes/")
            || lower.contains("/apptranslocation/")
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        lower == "/usr/bin"
            || lower == "/usr/local/bin"
            || lower.starts_with("/usr/")
            || lower.starts_with("/opt/")
            || lower.ends_with("/.local/bin")
    }
}

/// ディレクトリが書き込み可能かどうかを一時プローブで安全に確認する
fn is_dir_writable(dir: &Path) -> bool {
    if !dir.exists() {
        return false;
    }
    let probe = dir.join(format!(".nihiperfcad_write_probe_{}", std::process::id()));
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// OS 標準のユーザーデータディレクトリ（システムインストール時の基準ルート）
pub fn default_user_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .or_else(|| std::env::var_os("LOCALAPPDATA"))
            .map(|p| PathBuf::from(p).join("NihiPerfCAD"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|h| {
            PathBuf::from(h)
                .join("Library")
                .join("Application Support")
                .join("NihiPerfCAD")
        })
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME")
            && !xdg.is_empty()
        {
            return Some(PathBuf::from(xdg).join("nihiperfcad"));
        }
        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share/nihiperfcad"))
    }
}

/// ユーザーデータ側に `library/` が未初期化の場合のみ同梱ライブラリを初回コピーする（既存のユーザー自作ファイルは上書きしない）
fn seed_user_library_if_missing(src_lib: &Path, dst_lib: &Path) -> std::io::Result<bool> {
    if let (Ok(cs), Ok(cd)) = (src_lib.canonicalize(), dst_lib.canonicalize())
        && cs == cd
    {
        return Ok(false);
    }
    if dst_lib.join("board_list.txt").exists() && dst_lib.join("component_list.txt").exists() {
        return Ok(false);
    }
    copy_dir_recursive_no_clobber(src_lib, dst_lib)?;
    Ok(true)
}

fn copy_dir_recursive_no_clobber(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        if ty.is_dir() {
            copy_dir_recursive_no_clobber(&src_path, &dst_path)?;
        } else if ty.is_file() && !dst_path.exists() {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}
