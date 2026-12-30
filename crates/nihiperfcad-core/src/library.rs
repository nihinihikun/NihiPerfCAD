use crate::COMPONENT_SCHEMA_VERSION;
use crate::config::{RootPaths, atomic_write_text};
use crate::error::{AppError, AppLogger, AppResult};
use crate::i18n::Language;
use crate::model::{BoardDef, BoardType, ComponentDef, Coord, GraphicPrimitive, PinDef, RectUm};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// 不具合によりスキップされたライブラリの警告情報（Fail-Soft）
#[derive(Debug, Clone)]
pub struct LibraryIssue {
    pub kind: LibraryKind,
    pub list_line: usize,
    pub rel_path: String,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryKind {
    Board,
    Component,
}

impl LibraryKind {
    pub fn label_ja(self) -> &'static str {
        match self {
            LibraryKind::Board => "基板",
            LibraryKind::Component => "部品",
        }
    }
}

#[derive(Debug, Clone)]
pub struct BoardEntry {
    pub def: BoardDef,
    pub rel_dir: String,
    pub abs_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct ComponentEntry {
    pub def: ComponentDef,
    pub rel_dir: String,
    pub abs_dir: PathBuf,
    pub top_image_abs: Option<PathBuf>,
}

/// library/board_list.txt および library/component_list.txt に基づくライブラリ管理
#[derive(Debug, Clone, Default)]
pub struct LibraryManager {
    boards: Vec<BoardEntry>,
    board_index: HashMap<String, usize>,
    components: Vec<ComponentEntry>,
    component_index: HashMap<String, usize>,
    issues: Vec<LibraryIssue>,
}

impl LibraryManager {
    pub fn load_from_root(roots: &RootPaths, logger: &mut AppLogger) -> Self {
        let mut mgr = Self::default();
        mgr.load_boards(roots, logger);
        mgr.load_components(roots, logger);
        logger.info(
            "Library",
            format!(
                "ライブラリ読込完了: 基板 {} 件，部品 {} 件，スキップ警告 {} 件",
                mgr.boards.len(),
                mgr.components.len(),
                mgr.issues.len()
            ),
        );
        mgr
    }

    pub fn boards(&self) -> &[BoardEntry] {
        &self.boards
    }

    pub fn components(&self) -> &[ComponentEntry] {
        &self.components
    }

    pub fn issues(&self) -> &[LibraryIssue] {
        &self.issues
    }

    pub fn get_board(&self, id: &str) -> Option<&BoardDef> {
        self.board_index.get(id).map(|&i| &self.boards[i].def)
    }

    pub fn get_component(&self, id: &str) -> Option<&ComponentDef> {
        self.component_index
            .get(id)
            .map(|&i| &self.components[i].def)
    }

    pub fn get_component_entry(&self, id: &str) -> Option<&ComponentEntry> {
        self.component_index.get(id).map(|&i| &self.components[i])
    }

    /// カテゴリ別に整理された部品一覧を返す
    pub fn components_by_category(&self) -> BTreeMap<String, Vec<&ComponentEntry>> {
        let mut map: BTreeMap<String, Vec<&ComponentEntry>> = BTreeMap::new();
        for entry in &self.components {
            map.entry(entry.def.category.clone())
                .or_default()
                .push(entry);
        }
        map
    }

    /// 表示言語に合わせて翻訳・統合されたカテゴリ別の部品一覧を返す
    /// （英語カテゴリと日本語カテゴリの自作部品が混在しても同一カテゴリに整理される）
    pub fn components_by_category_for_lang(
        &self,
        lang: Language,
    ) -> BTreeMap<String, Vec<&ComponentEntry>> {
        let mut map: BTreeMap<String, Vec<&ComponentEntry>> = BTreeMap::new();
        for entry in &self.components {
            map.entry(entry.def.display_category(lang))
                .or_default()
                .push(entry);
        }
        map
    }

    /// リファレンスプレフィックス（R/C/L/D等）に対応する代表部品IDを探す（LTspice風ワンキー配置用）
    pub fn find_default_component_for_prefix(&self, prefix: &str) -> Option<String> {
        let upper = prefix.to_ascii_uppercase();
        // 可変スパン部品があれば優先
        if let Some(e) = self
            .components
            .iter()
            .find(|e| e.def.ref_prefix.eq_ignore_ascii_case(&upper) && e.def.variable_span)
        {
            return Some(e.def.id.clone());
        }
        self.components
            .iter()
            .find(|e| e.def.ref_prefix.eq_ignore_ascii_case(&upper))
            .map(|e| e.def.id.clone())
    }

    /// すべての基板ライブラリが欠損・破損していた場合でも動作継続するフォールバック基板
    pub fn default_board(&self) -> BoardDef {
        if let Some(first) = self.boards.first() {
            return first.def.clone();
        }
        BoardDef::create_custom(
            "builtin_default_c".to_string(),
            "内蔵デフォルト基板 (26x16 / 2.54mm)".to_string(),
            26,
            16,
            2540,
            BoardType::DoubleSidedPth,
        )
    }

    /// テスト・メモリ内追加用
    pub fn insert_board_for_test(&mut self, def: BoardDef) {
        let idx = self.boards.len();
        self.board_index.insert(def.id.clone(), idx);
        self.boards.push(BoardEntry {
            def,
            rel_dir: String::new(),
            abs_dir: PathBuf::new(),
        });
    }

    pub fn insert_component_for_test(&mut self, def: ComponentDef) {
        let idx = self.components.len();
        self.component_index.insert(def.id.clone(), idx);
        self.components.push(ComponentEntry {
            def,
            rel_dir: String::new(),
            abs_dir: PathBuf::new(),
            top_image_abs: None,
        });
    }

    fn load_boards(&mut self, roots: &RootPaths, logger: &mut AppLogger) {
        let list_path = roots.board_list_path();
        if !list_path.exists() {
            let msg = format!(
                "基板リストファイルが見つかりません: {}",
                list_path.display()
            );
            logger.warn("Library", &msg, None);
            self.issues.push(LibraryIssue {
                kind: LibraryKind::Board,
                list_line: 0,
                rel_path: "library/board_list.txt".to_string(),
                reason: msg,
            });
            return;
        }

        let content = match fs::read_to_string(&list_path) {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("board_list.txt 読込失敗: {e}");
                logger.warn("Library", &msg, None);
                self.issues.push(LibraryIssue {
                    kind: LibraryKind::Board,
                    list_line: 0,
                    rel_path: "library/board_list.txt".to_string(),
                    reason: msg,
                });
                return;
            }
        };

        for (idx, raw_line) in content.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = raw_line.trim().trim_start_matches('\u{feff}');
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let rel_path = trimmed.replace('\\', "/");
            let abs_dir = match resolve_library_entry_path(roots, &rel_path) {
                Ok(p) => p,
                Err(reason) => {
                    self.record_issue(LibraryKind::Board, line_no, rel_path, reason, logger);
                    continue;
                }
            };
            let toml_path = abs_dir.join("board.toml");
            if !toml_path.exists() {
                self.record_issue(
                    LibraryKind::Board,
                    line_no,
                    rel_path,
                    format!("board.toml が存在しません: {}", toml_path.display()),
                    logger,
                );
                continue;
            }
            let text = match fs::read_to_string(&toml_path) {
                Ok(t) => t,
                Err(e) => {
                    self.record_issue(
                        LibraryKind::Board,
                        line_no,
                        rel_path,
                        format!("board.toml 読込失敗: {e}"),
                        logger,
                    );
                    continue;
                }
            };
            let def: BoardDef = match toml::from_str(&text) {
                Ok(d) => d,
                Err(e) => {
                    self.record_issue(
                        LibraryKind::Board,
                        line_no,
                        rel_path,
                        format!("board.toml 構文エラー: {e}"),
                        logger,
                    );
                    continue;
                }
            };
            if let Err(reason) = validate_board(&def, &self.board_index) {
                self.record_issue(LibraryKind::Board, line_no, rel_path, reason, logger);
                continue;
            }
            let entry_idx = self.boards.len();
            self.board_index.insert(def.id.clone(), entry_idx);
            self.boards.push(BoardEntry {
                def,
                rel_dir: rel_path,
                abs_dir,
            });
        }
    }

    fn load_components(&mut self, roots: &RootPaths, logger: &mut AppLogger) {
        let list_path = roots.component_list_path();
        if !list_path.exists() {
            let msg = format!(
                "部品リストファイルが見つかりません: {}",
                list_path.display()
            );
            logger.warn("Library", &msg, None);
            self.issues.push(LibraryIssue {
                kind: LibraryKind::Component,
                list_line: 0,
                rel_path: "library/component_list.txt".to_string(),
                reason: msg,
            });
            return;
        }

        let content = match fs::read_to_string(&list_path) {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("component_list.txt 読込失敗: {e}");
                logger.warn("Library", &msg, None);
                self.issues.push(LibraryIssue {
                    kind: LibraryKind::Component,
                    list_line: 0,
                    rel_path: "library/component_list.txt".to_string(),
                    reason: msg,
                });
                return;
            }
        };

        for (idx, raw_line) in content.lines().enumerate() {
            let line_no = idx + 1;
            let trimmed = raw_line.trim().trim_start_matches('\u{feff}');
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let rel_path = trimmed.replace('\\', "/");
            let abs_dir = match resolve_library_entry_path(roots, &rel_path) {
                Ok(p) => p,
                Err(reason) => {
                    self.record_issue(LibraryKind::Component, line_no, rel_path, reason, logger);
                    continue;
                }
            };
            let toml_path = abs_dir.join("component.toml");
            if !toml_path.exists() {
                self.record_issue(
                    LibraryKind::Component,
                    line_no,
                    rel_path,
                    format!("component.toml が存在しません: {}", toml_path.display()),
                    logger,
                );
                continue;
            }
            let text = match fs::read_to_string(&toml_path) {
                Ok(t) => t,
                Err(e) => {
                    self.record_issue(
                        LibraryKind::Component,
                        line_no,
                        rel_path,
                        format!("component.toml 読込失敗: {e}"),
                        logger,
                    );
                    continue;
                }
            };
            let def: ComponentDef = match toml::from_str(&text) {
                Ok(d) => d,
                Err(e) => {
                    self.record_issue(
                        LibraryKind::Component,
                        line_no,
                        rel_path,
                        format!("component.toml 構文エラー: {e}"),
                        logger,
                    );
                    continue;
                }
            };
            if let Err(reason) = validate_component(&def, &self.component_index) {
                self.record_issue(LibraryKind::Component, line_no, rel_path, reason, logger);
                continue;
            }

            let top_image_abs = def.top_image_path.as_ref().and_then(|img_rel| {
                if Path::new(img_rel).is_absolute() || img_rel.contains("..") {
                    None
                } else {
                    let candidate = abs_dir.join(img_rel);
                    if candidate.exists() {
                        Some(candidate)
                    } else {
                        None
                    }
                }
            });

            let entry_idx = self.components.len();
            self.component_index.insert(def.id.clone(), entry_idx);
            self.components.push(ComponentEntry {
                def,
                rel_dir: rel_path,
                abs_dir,
                top_image_abs,
            });
        }
    }

    fn record_issue(
        &mut self,
        kind: LibraryKind,
        list_line: usize,
        rel_path: String,
        reason: String,
        logger: &mut AppLogger,
    ) {
        logger.warn(
            "Library",
            format!(
                "{}ライブラリをスキップしました (行 {}): {}",
                kind.label_ja(),
                list_line,
                rel_path
            ),
            Some(reason.clone()),
        );
        self.issues.push(LibraryIssue {
            kind,
            list_line,
            rel_path,
            reason,
        });
    }

    /// カスタム基板を library/board/<folder>/board.toml として保存し board_list.txt へ追記する
    pub fn save_custom_board(
        roots: &RootPaths,
        board: &BoardDef,
        folder_name: &str,
    ) -> AppResult<String> {
        let safe_folder = sanitize_folder_name(folder_name);
        let rel_entry = format!("board/{safe_folder}");
        let abs_dir = roots.library_dir().join("board").join(&safe_folder);
        let toml_path = abs_dir.join("board.toml");
        let serialized = toml::to_string_pretty(board).map_err(|e| {
            AppError::new(
                "LIB_BOARD_SER",
                "基板定義のシリアライズに失敗しました",
                e.to_string(),
            )
        })?;
        atomic_write_text(&toml_path, &serialized)?;
        append_to_list_if_missing(&roots.board_list_path(), &rel_entry)?;
        Ok(rel_entry)
    }

    /// カスタム部品（または KiCad 変換部品）を library/component/<cat>/<folder>/component.toml として保存し component_list.txt へ追記する
    pub fn save_custom_component(
        roots: &RootPaths,
        component: &ComponentDef,
        category_folder: &str,
        folder_name: &str,
    ) -> AppResult<(String, PathBuf)> {
        let safe_cat = sanitize_folder_name(category_folder);
        let safe_folder = sanitize_folder_name(folder_name);
        let rel_entry = format!("component/{safe_cat}/{safe_folder}");
        let abs_dir = roots
            .library_dir()
            .join("component")
            .join(&safe_cat)
            .join(&safe_folder);
        let toml_path = abs_dir.join("component.toml");
        let serialized = toml::to_string_pretty(component).map_err(|e| {
            AppError::new(
                "LIB_COMP_SER",
                "部品定義のシリアライズに失敗しました",
                e.to_string(),
            )
        })?;
        atomic_write_text(&toml_path, &serialized)?;
        append_to_list_if_missing(&roots.component_list_path(), &rel_entry)?;
        Ok((rel_entry, abs_dir))
    }
}

fn resolve_library_entry_path(roots: &RootPaths, rel_entry: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel_entry);
    if p.is_absolute() {
        return Err("絶対パスは指定できません（相対パスで記載してください）".to_string());
    }
    for comp in p.components() {
        if matches!(comp, Component::ParentDir) {
            return Err("'..' を含むパスはセキュリティ上許可されていません".to_string());
        }
    }
    // `library/board/...` でも `board/...` でも受け付けられるよう相対解決
    if rel_entry.starts_with("library/") {
        Ok(roots.root_dir().join(p))
    } else {
        Ok(roots.library_dir().join(p))
    }
}

fn validate_board(def: &BoardDef, existing: &HashMap<String, usize>) -> Result<(), String> {
    if def.id.trim().is_empty() {
        return Err("必須項目 'id' が空です".to_string());
    }
    if existing.contains_key(&def.id) {
        return Err(format!("基板ID '{}' が重複しています", def.id));
    }
    if def.name.trim().is_empty() {
        return Err("必須項目 'name' が空です".to_string());
    }
    if def.pitch_x_um <= 0 || def.pitch_y_um <= 0 {
        return Err("ピッチ (pitch_x_um / pitch_y_um) は正の整数である必要があります".to_string());
    }
    let bounds = def.outline.bounds();
    if bounds.width() <= 0 || bounds.height() <= 0 {
        return Err("基板外形サイズが無効です".to_string());
    }
    if def.resolved_holes().is_empty() {
        return Err("ランド（hole_grids または holes）が1つも定義されていません".to_string());
    }
    Ok(())
}

fn validate_component(def: &ComponentDef, existing: &HashMap<String, usize>) -> Result<(), String> {
    if def.id.trim().is_empty() {
        return Err("必須項目 'id' が空です".to_string());
    }
    if existing.contains_key(&def.id) {
        return Err(format!("部品ID '{}' が重複しています", def.id));
    }
    if def.name.trim().is_empty() {
        return Err("必須項目 'name' が空です".to_string());
    }
    if def.category.trim().is_empty() {
        return Err("必須項目 'category' が空です".to_string());
    }
    if def.parametric.is_none() && def.pins.is_empty() {
        return Err("ピン定義 (pins) が1つもありません".to_string());
    }
    let mut pin_nums = HashSet::new();
    for pin in &def.pins {
        if pin.number.trim().is_empty() {
            return Err("ピン番号 'number' が空のピンがあります".to_string());
        }
        if !pin_nums.insert(pin.number.clone()) {
            return Err(format!("ピン番号 '{}' が重複しています", pin.number));
        }
    }
    if def.variable_span && def.pins.len() != 2 {
        return Err("variable_span = true の部品は2ピンである必要があります".to_string());
    }
    Ok(())
}

fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "custom_item".to_string()
    } else {
        trimmed.to_string()
    }
}

fn append_to_list_if_missing(list_path: &Path, rel_entry: &str) -> AppResult<()> {
    let existing = if list_path.exists() {
        fs::read_to_string(list_path).unwrap_or_default()
    } else {
        String::new()
    };
    let already = existing
        .lines()
        .any(|l| l.trim().replace('\\', "/") == rel_entry);
    if already {
        return Ok(());
    }
    let mut new_content = existing;
    if !new_content.is_empty() && !new_content.ends_with('\n') {
        new_content.push('\n');
    }
    new_content.push_str(rel_entry);
    new_content.push('\n');
    atomic_write_text(list_path, &new_content)
}

// =========================================================================
// KiCad S-expression 共通パーサー & .kicad_mod / .kicad_sym / .wrl 連携
// =========================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum SExpr {
    Atom(String),
    List(Vec<SExpr>),
}

impl SExpr {
    pub fn as_atom(&self) -> Option<&str> {
        match self {
            SExpr::Atom(s) => Some(s.as_str()),
            SExpr::List(_) => None,
        }
    }

    pub fn as_list(&self) -> Option<&[SExpr]> {
        match self {
            SExpr::List(v) => Some(v.as_slice()),
            SExpr::Atom(_) => None,
        }
    }

    pub fn tag(&self) -> Option<&str> {
        self.as_list()?.first()?.as_atom()
    }

    pub fn find_child(&self, tag: &str) -> Option<&SExpr> {
        self.as_list()?.iter().find(|item| item.tag() == Some(tag))
    }

    pub fn children_with_tag<'a>(&'a self, tag: &'a str) -> Vec<&'a SExpr> {
        self.as_list()
            .map(|items| items.iter().filter(|i| i.tag() == Some(tag)).collect())
            .unwrap_or_default()
    }
}

pub fn parse_sexpr(input: &str) -> Result<SExpr, String> {
    let mut chars = input.chars().peekable();
    skip_ws(&mut chars);
    let expr = parse_one(&mut chars)?;
    Ok(expr)
}

fn skip_ws<I: Iterator<Item = char>>(chars: &mut std::iter::Peekable<I>) {
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == ';' {
            for ch in chars.by_ref() {
                if ch == '\n' {
                    break;
                }
            }
        } else {
            break;
        }
    }
}

fn parse_one<I: Iterator<Item = char>>(
    chars: &mut std::iter::Peekable<I>,
) -> Result<SExpr, String> {
    skip_ws(chars);
    let Some(&c) = chars.peek() else {
        return Err("S式の終端に予期せず到達しました".to_string());
    };
    if c == '(' {
        chars.next();
        let mut items = Vec::new();
        loop {
            skip_ws(chars);
            match chars.peek() {
                Some(')') => {
                    chars.next();
                    return Ok(SExpr::List(items));
                }
                Some(_) => items.push(parse_one(chars)?),
                None => return Err("閉じ括弧 ')' が不足しています".to_string()),
            }
        }
    } else if c == '"' {
        chars.next();
        let mut s = String::new();
        let mut escaped = false;
        for ch in chars.by_ref() {
            if escaped {
                match ch {
                    'n' => s.push('\n'),
                    'r' => s.push('\r'),
                    't' => s.push('\t'),
                    other => s.push(other),
                }
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                return Ok(SExpr::Atom(s));
            } else {
                s.push(ch);
            }
        }
        Err("引用符文字列が閉じられていません".to_string())
    } else {
        let mut s = String::new();
        while let Some(&ch) = chars.peek() {
            if ch.is_whitespace() || ch == '(' || ch == ')' {
                break;
            }
            s.push(ch);
            chars.next();
        }
        Ok(SExpr::Atom(s))
    }
}

/// KiCad フットプリント (.kicad_mod) を読み込み，NihiPerfCAD ComponentDef および 3Dモデル参照パスを返す
pub fn import_kicad_mod(path: &Path, category: &str) -> AppResult<(ComponentDef, Option<String>)> {
    let raw = fs::read_to_string(path).map_err(|e| {
        AppError::io(
            "KICAD_MOD_READ",
            "KiCadフットプリント(.kicad_mod)の読み込みに失敗しました",
            path,
            &e,
        )
    })?;
    let root = parse_sexpr(&raw).map_err(|e| {
        AppError::new(
            "KICAD_MOD_PARSE",
            "KiCadフットプリント(.kicad_mod)の構文解析に失敗しました",
            e,
        )
        .with_path(path)
    })?;
    let tag = root.tag().unwrap_or("");
    if tag != "footprint" && tag != "module" {
        return Err(AppError::new(
            "KICAD_MOD_FORMAT",
            "有効な KiCad フットプリント形式ではありません",
            format!("ルートタグ: {tag}"),
        )
        .with_path(path));
    }

    let list = root.as_list().unwrap_or(&[]);
    let fp_name = list
        .get(1)
        .and_then(SExpr::as_atom)
        .unwrap_or("kicad_imported")
        .to_string();

    let mut pins = Vec::new();
    let mut seen_pins = HashSet::new();
    for pad in root.children_with_tag("pad") {
        let items = pad.as_list().unwrap_or(&[]);
        let Some(num) = items.get(1).and_then(SExpr::as_atom) else {
            continue;
        };
        let pad_type = items.get(2).and_then(SExpr::as_atom).unwrap_or("");
        if !matches!(pad_type, "thru_hole" | "np_thru_hole" | "smd") {
            continue;
        }
        if num.is_empty() || !seen_pins.insert(num.to_string()) {
            continue;
        }
        let pos = pad
            .find_child("at")
            .and_then(parse_xy_mm)
            .unwrap_or(Coord::ZERO);
        let pad_size = pad
            .find_child("size")
            .and_then(parse_xy_mm)
            .map(|c| c.x.max(c.y).max(1200))
            .unwrap_or(1600);
        let drill_um = pad
            .find_child("drill")
            .and_then(|d| {
                d.as_list()?
                    .iter()
                    .skip(1)
                    .find_map(|x| x.as_atom()?.parse::<f64>().ok())
            })
            .map(|mm| (mm * 1000.0).round() as i32)
            .unwrap_or(900);

        pins.push(PinDef {
            number: num.to_string(),
            name: format!("P{num}"),
            pos,
            drill_um,
            pad_um: pad_size,
        });
    }

    if pins.is_empty() {
        return Err(AppError::new(
            "KICAD_MOD_NO_PADS",
            "フットプリント内に有効なピン/パッドが見つかりませんでした",
            fp_name,
        )
        .with_path(path));
    }

    // 1番ピンまたは最初のピンを原点 (0,0) に正規化（ユニバーサル基板グリッドに揃えやすくする）
    let origin_offset = pins
        .iter()
        .find(|p| p.number == "1")
        .or_else(|| pins.first())
        .map(|p| p.pos)
        .unwrap_or(Coord::ZERO);
    for p in &mut pins {
        p.pos = p.pos.sub(origin_offset);
    }

    let mut graphics = Vec::new();
    let silk_color = [0xE5, 0xE7, 0xEB, 0xFF];
    for line in root.children_with_tag("fp_line") {
        if let (Some(st), Some(en)) = (
            line.find_child("start").and_then(parse_xy_mm),
            line.find_child("end").and_then(parse_xy_mm),
        ) {
            graphics.push(GraphicPrimitive::Line {
                start: st.sub(origin_offset),
                end: en.sub(origin_offset),
                stroke: silk_color,
                stroke_width_um: 200,
            });
        }
    }
    for rect in root.children_with_tag("fp_rect") {
        if let (Some(st), Some(en)) = (
            rect.find_child("start").and_then(parse_xy_mm),
            rect.find_child("end").and_then(parse_xy_mm),
        ) {
            let a = st.sub(origin_offset);
            let b = en.sub(origin_offset);
            graphics.push(GraphicPrimitive::Rect {
                min: Coord::new(a.x.min(b.x), a.y.min(b.y)),
                max: Coord::new(a.x.max(b.x), a.y.max(b.y)),
                fill: Some([0x33, 0x41, 0x55, 0xC0]),
                stroke: Some(silk_color),
                stroke_width_um: 200,
                corner_radius_um: 200,
            });
        }
    }
    for circle in root.children_with_tag("fp_circle") {
        if let (Some(center), Some(end)) = (
            circle.find_child("center").and_then(parse_xy_mm),
            circle.find_child("end").and_then(parse_xy_mm),
        ) {
            let c = center.sub(origin_offset);
            let e = end.sub(origin_offset);
            let r = c.distance_um(e).round() as i32;
            graphics.push(GraphicPrimitive::Circle {
                center: c,
                radius_um: r.max(200),
                fill: Some([0x33, 0x41, 0x55, 0xB0]),
                stroke: Some(silk_color),
                stroke_width_um: 200,
            });
        }
    }

    let model_path = root
        .find_child("model")
        .and_then(|m| m.as_list()?.get(1)?.as_atom())
        .map(ToString::to_string);

    let safe_id = format!("kicad/{}", sanitize_folder_name(&fp_name));
    let mut def = ComponentDef {
        schema_version: COMPONENT_SCHEMA_VERSION,
        id: safe_id,
        name: fp_name.clone(),
        name_i18n: BTreeMap::new(),
        category: if category.trim().is_empty() {
            "KiCad Import".to_string()
        } else {
            category.to_string()
        },
        ref_prefix: guess_prefix_from_name(&fp_name),
        default_value: fp_name.clone(),
        description: format!("Imported from KiCad footprint '{fp_name}'"),
        description_i18n: BTreeMap::new(),
        variable_span: false,
        min_span_um: 2540,
        default_span_um: 10160,
        span_body_length_um: 6000,
        span_body_width_um: 2400,
        span_body_color: [0x47, 0x55, 0x69, 0xFF],
        polarity_band_color: None,
        parametric: None,
        pins,
        graphics,
        body_bounds: None,
        kicad_footprints: vec![fp_name],
        kicad_symbols: Vec::new(),
        top_image_path: None,
    };
    let bounds = def.local_bounds();
    def.body_bounds = Some(bounds);
    Ok((def, model_path))
}

/// KiCad シンボル (.kicad_sym) からピン番号→ピン名一覧を抽出する補助関数
pub fn read_kicad_sym_pins(path: &Path) -> AppResult<HashMap<String, String>> {
    let raw = fs::read_to_string(path).map_err(|e| {
        AppError::io(
            "KICAD_SYM_READ",
            "KiCadシンボル(.kicad_sym)の読み込みに失敗しました",
            path,
            &e,
        )
    })?;
    let root = parse_sexpr(&raw).map_err(|e| {
        AppError::new(
            "KICAD_SYM_PARSE",
            "KiCadシンボル(.kicad_sym)の構文解析に失敗しました",
            e,
        )
        .with_path(path)
    })?;
    let mut map = HashMap::new();
    collect_sym_pins(&root, &mut map);
    Ok(map)
}

fn collect_sym_pins(expr: &SExpr, out: &mut HashMap<String, String>) {
    if expr.tag() == Some("pin") {
        let name = expr
            .find_child("name")
            .and_then(|n| n.as_list()?.get(1)?.as_atom())
            .unwrap_or("");
        let number = expr
            .find_child("number")
            .and_then(|n| n.as_list()?.get(1)?.as_atom())
            .unwrap_or("");
        if !number.is_empty() && !name.is_empty() {
            out.insert(number.to_string(), name.to_string());
        }
    }
    if let Some(items) = expr.as_list() {
        for item in items {
            collect_sym_pins(item, out);
        }
    }
}

fn parse_xy_mm(expr: &SExpr) -> Option<Coord> {
    let items = expr.as_list()?;
    let x = items.get(1)?.as_atom()?.parse::<f64>().ok()?;
    let y = items.get(2)?.as_atom()?.parse::<f64>().ok()?;
    Some(Coord::from_mm(x, y))
}

fn guess_prefix_from_name(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower.starts_with("r_") || lower.contains("resistor") {
        "R".to_string()
    } else if lower.starts_with("c_") || lower.contains("cap") {
        "C".to_string()
    } else if lower.starts_with("d_") || lower.contains("diode") || lower.contains("led") {
        "D".to_string()
    } else if lower.starts_with("l_") || lower.contains("inductor") {
        "L".to_string()
    } else if lower.contains("pinheader") || lower.contains("conn") || lower.contains("jst") {
        "J".to_string()
    } else if lower.contains("sw") || lower.contains("switch") || lower.contains("button") {
        "SW".to_string()
    } else if lower.contains("to-92") || lower.contains("to-220") || lower.contains("sot") {
        "Q".to_string()
    } else {
        "U".to_string()
    }
}

// =========================================================================
// VRML (.wrl) 3Dモデルからのトップビュー 2D 実体画像生成（正射影レンダラ）
// =========================================================================

#[derive(Debug, Clone, Copy)]
struct Vec3 {
    x: f32,
    y: f32,
    z: f32,
}

impl Vec3 {
    fn sub(self, o: Self) -> Self {
        Self {
            x: self.x - o.x,
            y: self.y - o.y,
            z: self.z - o.z,
        }
    }
    fn cross(self, o: Self) -> Self {
        Self {
            x: self.y * o.z - self.z * o.y,
            y: self.z * o.x - self.x * o.z,
            z: self.x * o.y - self.y * o.x,
        }
    }
    fn norm(self) -> Self {
        let len = (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if len > 1e-6 {
            Self {
                x: self.x / len,
                y: self.y / len,
                z: self.z / len,
            }
        } else {
            Self {
                x: 0.0,
                y: 0.0,
                z: 1.0,
            }
        }
    }
}

struct WrlTriangle {
    v: [Vec3; 3],
    color: [u8; 3],
    avg_z: f32,
}

/// KiCad VRML (.wrl) 3Dファイルから真上（Top View）の 2D PNG 実体画像を正射影レンダリングして保存する
pub fn render_wrl_top_view_png(
    wrl_path: &Path,
    out_png: &Path,
    width_px: u32,
    height_px: u32,
) -> AppResult<RectUm> {
    let raw = fs::read_to_string(wrl_path).map_err(|e| {
        AppError::io(
            "WRL_READ",
            "VRML 3Dモデル(.wrl)の読み込みに失敗しました",
            wrl_path,
            &e,
        )
    })?;
    let mut tris = parse_wrl_triangles(&raw);
    if tris.is_empty() {
        return Err(AppError::new(
            "WRL_EMPTY",
            "VRML 3Dモデル内に描画可能なポリゴンメッシュが見つかりませんでした",
            wrl_path.display().to_string(),
        )
        .with_path(wrl_path));
    }

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for t in &tris {
        for v in &t.v {
            min_x = min_x.min(v.x);
            max_x = max_x.max(v.x);
            min_y = min_y.min(v.y);
            max_y = max_y.max(v.y);
        }
    }

    let span_x = (max_x - min_x).max(0.001);
    let span_y = (max_y - min_y).max(0.001);
    let w = width_px.clamp(64, 1024);
    let h = height_px.clamp(64, 1024);

    let pad = 6.0_f32;
    let scale = ((w as f32 - pad * 2.0) / span_x).min((h as f32 - pad * 2.0) / span_y);
    let off_x = (w as f32 - span_x * scale) * 0.5;
    let off_y = (h as f32 - span_y * scale) * 0.5;

    // Z昇順（奥から手前へペインター法で描画）
    tris.sort_by(|a, b| a.avg_z.total_cmp(&b.avg_z));

    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or_else(|| {
        AppError::new(
            "WRL_PIXMAP",
            "画像バッファの確保に失敗しました",
            format!("{w}x{h}"),
        )
    })?;

    let light = Vec3 {
        x: 0.25,
        y: -0.35,
        z: 0.90,
    }
    .norm();

    for tri in &tris {
        let e1 = tri.v[1].sub(tri.v[0]);
        let e2 = tri.v[2].sub(tri.v[0]);
        let n = e1.cross(e2).norm();
        let ndotl = (n.x * light.x + n.y * light.y + n.z * light.z).abs();
        let shade = 0.42 + 0.58 * ndotl;

        let r = ((tri.color[0] as f32) * shade).clamp(0.0, 255.0) as u8;
        let g = ((tri.color[1] as f32) * shade).clamp(0.0, 255.0) as u8;
        let b = ((tri.color[2] as f32) * shade).clamp(0.0, 255.0) as u8;

        let mut pb = tiny_skia::PathBuilder::new();
        for (i, v) in tri.v.iter().enumerate() {
            let sx = off_x + (v.x - min_x) * scale;
            // VRMLはY上が多いため反転して2D画面Y下へ
            let sy = off_y + (max_y - v.y) * scale;
            if i == 0 {
                pb.move_to(sx, sy);
            } else {
                pb.line_to(sx, sy);
            }
        }
        pb.close();
        if let Some(path) = pb.finish() {
            let mut paint = tiny_skia::Paint::default();
            paint.set_color_rgba8(r, g, b, 255);
            paint.anti_alias = true;
            pixmap.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                tiny_skia::Transform::identity(),
                None,
            );
        }
    }

    if let Some(parent) = out_png.parent() {
        let _ = fs::create_dir_all(parent);
    }
    pixmap.save_png(out_png).map_err(|e| {
        AppError::new(
            "WRL_PNG_SAVE",
            "生成した3Dトップビュー画像の保存に失敗しました",
            e.to_string(),
        )
        .with_path(out_png)
    })?;

    // KiCad VRML は 1 unit = 2.54 mm (0.1 inch) の場合が多いため µm 概算範囲を返す
    let unit_um = 2540.0_f32;
    Ok(RectUm::new(
        (min_x * unit_um).round() as i32,
        (-max_y * unit_um).round() as i32,
        (max_x * unit_um).round() as i32,
        (-min_y * unit_um).round() as i32,
    ))
}

fn parse_wrl_triangles(content: &str) -> Vec<WrlTriangle> {
    // コメント除去してトークン化
    let mut cleaned = String::with_capacity(content.len());
    for line in content.lines() {
        if let Some(pos) = line.find('#') {
            cleaned.push_str(&line[..pos]);
        } else {
            cleaned.push_str(line);
        }
        cleaned.push('\n');
    }

    let mut tokens = Vec::new();
    let mut buf = String::new();
    for ch in cleaned.chars() {
        if matches!(ch, '{' | '}' | '[' | ']' | ',') {
            if !buf.is_empty() {
                tokens.push(std::mem::take(&mut buf));
            }
            if ch != ',' {
                tokens.push(ch.to_string());
            }
        } else if ch.is_whitespace() {
            if !buf.is_empty() {
                tokens.push(std::mem::take(&mut buf));
            }
        } else {
            buf.push(ch);
        }
    }
    if !buf.is_empty() {
        tokens.push(buf);
    }

    let mut out = Vec::new();
    let mut i = 0;
    let mut current_color = [180u8, 185, 195];

    while i < tokens.len() {
        match tokens[i].as_str() {
            "diffuseColor" if i + 3 < tokens.len() => {
                if let (Ok(r), Ok(g), Ok(b)) = (
                    tokens[i + 1].parse::<f32>(),
                    tokens[i + 2].parse::<f32>(),
                    tokens[i + 3].parse::<f32>(),
                ) {
                    current_color = [
                        (r.clamp(0.0, 1.0) * 255.0) as u8,
                        (g.clamp(0.0, 1.0) * 255.0) as u8,
                        (b.clamp(0.0, 1.0) * 255.0) as u8,
                    ];
                }
                i += 4;
            }
            "IndexedFaceSet" => {
                i += 1;
                if i < tokens.len() && tokens[i] == "{" {
                    let end = find_matching_brace(&tokens, i);
                    let slice = &tokens[i + 1..end];
                    let points = extract_wrl_points(slice);
                    let indices = extract_wrl_indices(slice);
                    let mut face: Vec<usize> = Vec::new();
                    for idx in indices {
                        if idx < 0 {
                            if face.len() >= 3 {
                                for k in 1..face.len() - 1 {
                                    if let (Some(&a), Some(&b), Some(&c)) = (
                                        points.get(face[0]),
                                        points.get(face[k]),
                                        points.get(face[k + 1]),
                                    ) {
                                        out.push(WrlTriangle {
                                            v: [a, b, c],
                                            color: current_color,
                                            avg_z: (a.z + b.z + c.z) / 3.0,
                                        });
                                    }
                                }
                            }
                            face.clear();
                        } else {
                            face.push(idx as usize);
                        }
                    }
                    i = end + 1;
                }
            }
            _ => i += 1,
        }
    }
    out
}

fn find_matching_brace(tokens: &[String], open_idx: usize) -> usize {
    let mut depth = 0i32;
    for (idx, t) in tokens.iter().enumerate().skip(open_idx) {
        if t == "{" {
            depth += 1;
        } else if t == "}" {
            depth -= 1;
            if depth == 0 {
                return idx;
            }
        }
    }
    tokens.len().saturating_sub(1)
}

fn extract_wrl_points(slice: &[String]) -> Vec<Vec3> {
    let mut pts = Vec::new();
    let mut i = 0;
    while i < slice.len() {
        if slice[i] == "point" && i + 1 < slice.len() && slice[i + 1] == "[" {
            i += 2;
            let mut nums = Vec::new();
            while i < slice.len() && slice[i] != "]" {
                if let Ok(v) = slice[i].parse::<f32>() {
                    nums.push(v);
                }
                i += 1;
            }
            for chunk in nums.as_chunks::<3>().0 {
                pts.push(Vec3 {
                    x: chunk[0],
                    y: chunk[1],
                    z: chunk[2],
                });
            }
            break;
        }
        i += 1;
    }
    pts
}

fn extract_wrl_indices(slice: &[String]) -> Vec<i32> {
    let mut idxs = Vec::new();
    let mut i = 0;
    while i < slice.len() {
        if slice[i] == "coordIndex" && i + 1 < slice.len() && slice[i + 1] == "[" {
            i += 2;
            while i < slice.len() && slice[i] != "]" {
                if let Ok(v) = slice[i].parse::<i32>() {
                    idxs.push(v);
                }
                i += 1;
            }
            break;
        }
        i += 1;
    }
    idxs
}
