use crate::canvas::CanvasView;
use crate::dialogs::{
    AgentConsoleDialogState, CustomBoardDialogState, CustomComponentDialogState, DialogState,
    ExportDialogState, ExportTab, KicadImportDialogState, NetlistMapDialogState, TextDialogState,
};
use crate::panels::{LeftTab, RightTab};
use crate::shortcuts::shortcut_pressed;
use crate::theme::{apply_theme, install_fonts_for_language};
use egui::{Context, Key, TextureHandle};
use nihiperfcad_core::agent_api::{
    agent_api_schema_doc, execute_batch_on_state, inspect_project_json, parse_agent_commands_json,
};
use nihiperfcad_core::command::{
    CommandHistory, DeleteFilter, copy_selected, delete_selected, delete_wire_segment,
    delete_wire_vertex, drag_move_selected, merge_overlapping_wires, mirror_clipboard_x,
    mirror_selected_x, move_selected, paste_clipboard, rotate_clipboard, rotate_selected,
    selection_transform_pivot, set_clipboard_side,
};
use nihiperfcad_core::config::{AppSettings, RootPaths, ThemeMode};
use nihiperfcad_core::error::{AppError, AppLogger};
use nihiperfcad_core::export::{
    ExportOptions, ExportSideMode, export_exact_scale_pdf, export_png_file, export_svg_file,
    render_raster_image,
};
use nihiperfcad_core::export3d::{Export3DFormat, Export3DOptions, export_3d_file};
use nihiperfcad_core::i18n::{Language, tr};
use nihiperfcad_core::io::{export_bom_csv, load_project, save_project};
use nihiperfcad_core::library::LibraryManager;
use nihiperfcad_core::model::{
    AngleMode, BoardDef, BoardText, ClipboardData, ComponentDef, Coord, EntityId, PatternCut,
    PlacedComponent, Project, Rotation, Side, SnapMode, Via, Wire, WireKind,
};
use nihiperfcad_core::netlist::{
    NetAnalysis, analyze_project, auto_map_netlist, export_kicad_netlist, parse_kicad_netlist,
};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// パニック時にクラッシュレポート＋緊急退避を行うための共有コンテキスト
#[derive(Debug, Default)]
pub struct CrashContext {
    pub logs_dir: Option<PathBuf>,
    pub autosave_dir: Option<PathBuf>,
    pub project_json: Option<String>,
}

/// 現在の編集ツール
#[derive(Debug, Clone)]
pub enum EditorTool {
    Select,
    PlaceComponent {
        component_id: String,
        side: Side,
        rotation: Rotation,
        mirrored: bool,
        /// 可変スパン部品を左ドラッグ配置している場合の始点座標
        drag_span_start: Option<Coord>,
        /// パラメトリック部品（ピンヘッダ・ピンソケット等）の配置時列数・ピン数
        param_rows: Option<usize>,
        param_cols: Option<usize>,
        /// 自由配置モード（false=既定：基板穴スナップ制約，true：穴の間等へ自由配置可）
        free_placement: bool,
        /// ネットリスト未配置リストから配置する場合の固定 RefDes / Value
        preset_ref: Option<String>,
        preset_value: Option<String>,
    },
    Wire {
        points: Vec<Coord>,
    },
    Move {
        anchor: Option<Coord>,
        last_applied: Option<Coord>,
        before_snapshot: Option<Project>,
    },
    Drag {
        anchor: Option<Coord>,
        last_applied: Option<Coord>,
        before_snapshot: Option<Project>,
    },
    Duplicate {
        clipboard: ClipboardData,
    },
    Delete,
    PlaceVia,
    PlacePatternCut,
    PlaceText,
}

impl EditorTool {
    pub fn label(&self, lang: Language) -> &'static str {
        match self {
            EditorTool::Select => tr(lang, "tool.select"),
            EditorTool::PlaceComponent { .. } => tr(lang, "tool.place_component"),
            EditorTool::Wire { .. } => tr(lang, "tool.wire"),
            EditorTool::Move { .. } => tr(lang, "tool.move"),
            EditorTool::Drag { .. } => tr(lang, "tool.drag"),
            EditorTool::Duplicate { .. } => tr(lang, "tool.duplicate"),
            EditorTool::Delete => tr(lang, "tool.delete"),
            EditorTool::PlaceVia => tr(lang, "tool.via"),
            EditorTool::PlacePatternCut => tr(lang, "tool.pattern_cut"),
            EditorTool::PlaceText => tr(lang, "tool.text"),
        }
    }
}

/// レイヤー表示制御
#[derive(Debug, Clone)]
pub struct LayerVisibility {
    pub top_components: bool,
    pub bottom_components: bool,
    pub top_wires: bool,
    pub bottom_wires: bool,
    pub prewires: bool,
    pub pads: bool,
    pub labels: bool,
    pub top_images_3d: bool,
}

impl Default for LayerVisibility {
    fn default() -> Self {
        Self {
            top_components: true,
            bottom_components: true,
            top_wires: true,
            bottom_wires: true,
            prewires: true,
            pads: true,
            labels: true,
            top_images_3d: true,
        }
    }
}

/// 選択中の配線頂点ドラッグ状態
#[derive(Debug, Clone)]
pub struct WireVertexDrag {
    pub wire_uid: u64,
    pub vertex_idx: usize,
    pub before_snapshot: Project,
}

/// 可変スパン（リード）部品の端ハンドルドラッグ伸縮状態
#[derive(Debug, Clone)]
pub struct ComponentSpanDrag {
    pub comp_uid: u64,
    /// true = ピン1 (pos) 側をドラッグ，false = ピン2 (span_end) 側をドラッグ
    pub drag_start_pin: bool,
    pub min_span_um: i32,
    pub before_snapshot: Project,
}

/// KiCad標準：選択モードで部品やオブジェクトを左クリック＆ドラッグして直接移動する状態
#[derive(Debug, Clone)]
pub struct DirectDragMove {
    pub last_snapped: Coord,
    pub before_snapshot: Project,
}

/// Fusion 360 風「左クリック長押し」選択候補ポップアップ用タイマー状態 (Issue #6)
#[derive(Debug, Clone)]
pub struct LongPressState {
    pub start_time: Instant,
    pub start_screen: egui::Pos2,
    pub world_pos: Coord,
}

/// 左クリック長押しで表示する重なりオブジェクト選択ポップアップ (Issue #6)
#[derive(Debug, Clone)]
pub struct SelectOtherPopupState {
    pub screen_pos: egui::Pos2,
    pub world_pos: Coord,
    pub candidates: Vec<EntityId>,
    pub hovered: Option<EntityId>,
}

/// 連続回転・反転中にピボット座標がドリフトしないよう固定保持するキャッシュ
#[derive(Debug, Clone)]
pub struct TransformPivotCache {
    pub sel_key: Vec<(u8, u64)>,
    pub revision: u64,
    pub pivot: Coord,
}

pub struct NihiPerfCadApp {
    pub roots: RootPaths,
    pub settings: AppSettings,
    pub logger: AppLogger,
    pub library: LibraryManager,
    pub project: Project,
    pub current_file: Option<PathBuf>,
    pub history: CommandHistory,
    pub analysis: NetAnalysis,
    pub analysis_dirty: bool,

    pub canvas: CanvasView,
    pub tool: EditorTool,
    pub active_wire_side: Side,
    pub active_wire_kind: WireKind,
    /// 新規配線に適用される太さ (µm，既定は設定のデフォルト値，ツールバーで随時変更可)
    pub active_wire_width_um: i32,
    /// 新規配線時の自由配置モード（false=既定：基板の穴のみ配置可能）
    pub active_wire_free_placement: bool,
    pub angle_mode: AngleMode,
    pub snap_mode: SnapMode,
    pub layers: LayerVisibility,

    pub selection: HashSet<EntityId>,
    /// 連続回転・反転中にピボットがドリフトしないよう固定保持するキャッシュ
    pub transform_pivot_cache: Option<TransformPivotCache>,
    pub clipboard: ClipboardData,
    pub highlighted_net: Option<usize>,
    pub cursor_world: Option<Coord>,
    pub box_select_start: Option<egui::Pos2>,
    pub vertex_drag: Option<WireVertexDrag>,
    pub span_drag: Option<ComponentSpanDrag>,
    pub direct_drag: Option<DirectDragMove>,
    pub long_press: Option<LongPressState>,
    pub select_other_popup: Option<SelectOtherPopupState>,
    pub hovered_entity: Option<EntityId>,
    pub last_context_click_world: Option<Coord>,
    pub space_pan_dragged: bool,
    pub needs_initial_fit: bool,

    pub left_tab: LeftTab,
    pub right_tab: RightTab,
    pub palette_search: String,
    pub focus_palette_search: bool,
    pub selected_palette_component: Option<String>,
    /// パラメトリック部品（ピンヘッダ・ピンソケット等）のパレット選択中 列数・ピン数
    pub palette_param_rows: usize,
    pub palette_param_cols: usize,
    /// 基板自体を回転する際に部品・配線も一緒に回転するかどうか
    pub rotate_board_with_contents: bool,
    pub status_message: String,
    pub active_error: Option<AppError>,
    pub library_banner_dismissed: bool,

    pub dialogs: DialogState,
    pub allowed_to_close: bool,
    pub viewer_3d: crate::viewer3d::Viewer3DState,
    pub scene_3d_revision: u64,
    pub last_autosave: Instant,
    pub last_theme: ThemeMode,
    pub last_language: Language,
    pub texture_cache: HashMap<String, Option<TextureHandle>>,
    pub crash_ctx: Arc<Mutex<CrashContext>>,
}

impl NihiPerfCadApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        roots: RootPaths,
        settings: AppSettings,
        mut logger: AppLogger,
        startup_error: Option<AppError>,
        initial_project_file: Option<PathBuf>,
        crash_ctx: Arc<Mutex<CrashContext>>,
    ) -> Self {
        let font_info = install_fonts_for_language(&cc.egui_ctx, settings.language);
        if let Some(info) = font_info {
            logger.info("Font", format!("多言語システムフォント読込: {info}"));
        } else {
            logger.warn(
                "Font",
                "システムフォントが見つかりませんでした（デフォルトフォントを使用）",
                None,
            );
        }
        apply_theme(&cc.egui_ctx, settings.theme);

        let library = LibraryManager::load_from_root(&roots, &mut logger);
        let default_board = library.default_board();
        let project = Project::new("新規基板", default_board);
        let angle_mode = settings.default_angle_mode;
        let snap_mode = settings.snap_mode;
        let last_theme = settings.theme;
        let last_language = settings.language;
        let active_wire_width_um = settings.default_wire_width_um;
        let first_comp = library.components().first().map(|c| c.def.id.clone());

        let kb = &settings.keybindings;
        let welcome = format!(
            "準備完了 (KiCadベース操作)．{}:部品 / {}:配線 / {}:回転 / {}/{}:表裏実装 / {}:基板表裏ビュー / {}:ハサミ削除",
            kb.component_palette,
            kb.wire_mode,
            kb.rotate_cw,
            kb.set_side_top,
            kb.set_side_bottom,
            kb.toggle_board_view,
            kb.delete_mode
        );

        let mut app = Self {
            roots,
            settings,
            logger,
            library,
            project,
            current_file: None,
            history: CommandHistory::default(),
            analysis: NetAnalysis::default(),
            analysis_dirty: true,
            canvas: CanvasView::default(),
            tool: EditorTool::Select,
            active_wire_side: Side::Bottom,
            active_wire_kind: WireKind::Tinned,
            active_wire_width_um,
            active_wire_free_placement: false,
            angle_mode,
            snap_mode,
            layers: LayerVisibility::default(),
            selection: HashSet::new(),
            transform_pivot_cache: None,
            clipboard: ClipboardData::default(),
            highlighted_net: None,
            cursor_world: None,
            box_select_start: None,
            vertex_drag: None,
            span_drag: None,
            direct_drag: None,
            long_press: None,
            select_other_popup: None,
            hovered_entity: None,
            last_context_click_world: None,
            space_pan_dragged: false,
            needs_initial_fit: true,
            left_tab: LeftTab::Components,
            right_tab: RightTab::Properties,
            palette_search: String::new(),
            focus_palette_search: false,
            selected_palette_component: first_comp,
            palette_param_rows: 1,
            palette_param_cols: 4,
            rotate_board_with_contents: true,
            status_message: welcome,
            active_error: startup_error,
            library_banner_dismissed: false,
            dialogs: DialogState::default(),
            allowed_to_close: false,
            viewer_3d: crate::viewer3d::Viewer3DState::default(),
            scene_3d_revision: 0,
            last_autosave: Instant::now(),
            last_theme,
            last_language,
            texture_cache: HashMap::new(),
            crash_ctx,
        };

        if let Some(proj_path) = initial_project_file {
            app.open_project_path(proj_path);
        }
        app.recompute_analysis();
        app.sync_crash_context();
        app
    }

    pub fn current_board(&self) -> BoardDef {
        // 基板の回転・カスタム設定を確実に保持するため，プロジェクト内スナップショットを最優先する
        if let Some(snap) = &self.project.board_snapshot {
            return snap.clone();
        }
        if let Some(def) = self.library.get_board(&self.project.board_id) {
            return def.clone();
        }
        self.library.default_board()
    }

    pub fn resolve_component_def<'a>(
        &'a self,
        comp: &'a PlacedComponent,
    ) -> Option<&'a ComponentDef> {
        self.library
            .get_component(&comp.component_id)
            .or(comp.snapshot.as_ref())
    }

    pub fn get_component_texture(&mut self, ctx: &Context, comp_id: &str) -> Option<TextureHandle> {
        if let Some(cached) = self.texture_cache.get(comp_id) {
            return cached.clone();
        }
        let handle = self
            .library
            .get_component_entry(comp_id)
            .and_then(|e| e.top_image_abs.as_ref())
            .and_then(|path| {
                let bytes = std::fs::read(path).ok()?;
                let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
                let size = [img.width() as usize, img.height() as usize];
                let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
                Some(ctx.load_texture(
                    format!("comp_3d_{comp_id}"),
                    color_image,
                    egui::TextureOptions::LINEAR,
                ))
            });
        self.texture_cache
            .insert(comp_id.to_string(), handle.clone());
        handle
    }

    pub fn recompute_analysis(&mut self) {
        let board = self.current_board();
        self.analysis = analyze_project(&self.project, &board, &self.library);
        if let Some(hl) = self.highlighted_net
            && hl >= self.analysis.nets.len()
        {
            self.highlighted_net = None;
        }
        self.analysis_dirty = false;
    }

    pub fn mark_modified(&mut self) {
        self.analysis_dirty = true;
        self.scene_3d_revision = self.scene_3d_revision.wrapping_add(1);
        self.sync_crash_context();
    }

    pub fn toggle_3d_viewer(&mut self) {
        if self.viewer_3d.open {
            self.viewer_3d.open = false;
        } else {
            self.viewer_3d.open_and_focus();
        }
    }

    pub fn sync_crash_context(&self) {
        if let Ok(mut guard) = self.crash_ctx.lock() {
            guard.logs_dir = Some(self.roots.logs_dir());
            guard.autosave_dir = Some(self.roots.autosave_dir());
            if self.history.is_dirty() {
                guard.project_json = serde_json::to_string_pretty(&self.project).ok();
            } else {
                guard.project_json = None;
            }
        }
    }

    pub fn report_error(&mut self, category: &str, err: AppError) {
        self.logger.error(category, &err);
        self.status_message = format!("エラー: {}", err.title);
        self.active_error = Some(err);
    }

    pub fn save_settings_safely(&mut self) {
        self.settings.default_angle_mode = self.angle_mode;
        self.settings.snap_mode = self.snap_mode;
        let path = self.roots.setting_path();
        if let Err(err) = self.settings.save(&path) {
            self.report_error("Settings", err);
        }
    }

    pub fn reload_libraries(&mut self) {
        self.library = LibraryManager::load_from_root(&self.roots, &mut self.logger);
        self.texture_cache.clear();
        self.library_banner_dismissed = false;
        self.analysis_dirty = true;
        self.status_message = format!(
            "ライブラリを再読み込みしました（基板 {} 件，部品 {} 件，警告 {} 件）",
            self.library.boards().len(),
            self.library.components().len(),
            self.library.issues().len()
        );
    }

    // =========================================================================
    // ファイル・プロジェクト操作
    // =========================================================================

    pub fn new_project_with_board(&mut self, board: BoardDef) {
        self.project = Project::new("新規基板", board);
        self.current_file = None;
        self.history.clear();
        self.selection.clear();
        self.highlighted_net = None;
        self.tool = EditorTool::Select;
        self.needs_initial_fit = true;
        self.mark_modified();
        self.status_message = format!(
            "新規プロジェクトを作成しました（基板: {}）",
            self.project.board_id
        );
    }

    pub fn switch_board_in_place(&mut self, board: BoardDef) {
        let board_name = board.display_name(self.settings.language).to_string();
        self.history.execute(&mut self.project, "基板変更", |p| {
            p.board_id = board.id.clone();
            p.board_snapshot = Some(board);
        });
        self.needs_initial_fit = true;
        self.viewer_3d.invalidate_scene();
        self.mark_modified();
        self.status_message = format!("基板を変更しました: {board_name}");
    }

    /// 基板自体を90°/180°回転させる（部品・配線も一緒に回転するかは `rotate_board_with_contents` で選択）
    pub fn rotate_board_action(&mut self, cw: bool, steps_90: usize) {
        let with_contents = self.rotate_board_with_contents;
        let angle_label = if steps_90 == 2 {
            "180°".to_string()
        } else if cw {
            "右90°".to_string()
        } else {
            "左90°".to_string()
        };
        let mode_label = if with_contents {
            "部品・配線も一緒に回転"
        } else {
            "基板のみ回転"
        };
        let label = format!("基板を{angle_label}回転 ({mode_label})");
        let start_board = self.current_board();
        self.history.execute(&mut self.project, &label, |p| {
            let mut cur = start_board;
            for _ in 0..steps_90 {
                p.rotate_board(&cur, cw, with_contents);
                if let Some(next) = p.board_snapshot.clone() {
                    cur = next;
                }
            }
        });
        self.needs_initial_fit = true;
        self.mark_modified();
        self.status_message = format!("{label} しました．");
    }

    /// ファイル開閉・保存ダイアログの初期フォルダを解決する．
    /// 1. すでに開いているプロジェクトがあればその親フォルダを優先．
    /// 2. macOS `.app` 等で基準ルートが隠しフォルダ (`~/Library/Application Support/...`) にある場合は
    ///    ユーザーが Finder で見つけやすい `~/Documents`（未存在時は `~`）を既定にする．
    /// 3. それ以外（ポータブル運用等）は従来通り基準ルートを返す．
    fn default_user_dialog_dir(&self) -> PathBuf {
        if let Some(parent) = self
            .current_file
            .as_ref()
            .and_then(|p| p.parent())
            .filter(|p| p.is_dir())
        {
            return parent.to_path_buf();
        }
        #[cfg(target_os = "macos")]
        {
            let root_str = self.roots.root_dir().to_string_lossy();
            if root_str.contains("/Library/Application Support/")
                && let Some(home) = std::env::var_os("HOME")
            {
                let docs = PathBuf::from(&home).join("Documents");
                if docs.is_dir() {
                    return docs;
                }
                return PathBuf::from(home);
            }
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            if let Some(default_data) = nihiperfcad_core::config::default_user_data_dir()
                && self.roots.root_dir() == default_data.as_path()
                && let Some(home) = std::env::var_os("HOME")
            {
                let docs = PathBuf::from(&home).join("Documents");
                if docs.is_dir() {
                    return docs;
                }
                return PathBuf::from(home);
            }
        }
        self.roots.root_dir().to_path_buf()
    }

    pub fn open_project_dialog(&mut self) {
        let file = rfd::FileDialog::new()
            .set_title("NihiPerfCAD プロジェクトを開く")
            .add_filter("NihiPerfCAD Project", &["npcad", "npass"])
            .set_directory(self.default_user_dialog_dir())
            .pick_file();
        if let Some(path) = file {
            self.open_project_path(path);
        }
    }

    pub fn reload_current_project_from_disk(&mut self) {
        if let Some(path) = self.current_file.clone() {
            self.open_project_path(path);
        } else {
            self.status_message = "再読み込み対象のプロジェクトファイルがありません．".to_string();
        }
    }

    pub fn open_project_path(&mut self, path: PathBuf) {
        match load_project(&path) {
            Ok((proj, notice)) => {
                self.project = proj;
                self.current_file = Some(path.clone());
                self.history.clear();
                self.selection.clear();
                self.highlighted_net = None;
                self.tool = EditorTool::Select;
                self.needs_initial_fit = true;
                self.mark_modified();

                let rel = self.roots.to_relative_string(&path);
                self.settings.add_recent_file(rel);
                self.save_settings_safely();
                self.logger.info(
                    "Project",
                    format!("プロジェクトを開きました: {}", path.display()),
                );
                if let Some(msg) = notice {
                    self.logger.info("Migration", msg.clone());
                    self.status_message = msg;
                } else {
                    self.status_message = format!("開きました: {}", path.display());
                }
            }
            Err(err) => self.report_error("Project", err),
        }
    }

    pub fn has_unsaved_changes(&self) -> bool {
        self.history.is_dirty()
            || matches!(&self.tool, EditorTool::Wire { points, .. } if !points.is_empty())
    }

    pub fn request_new_project(&mut self, board: BoardDef) {
        if self.has_unsaved_changes() {
            self.dialogs.pending_unsaved = Some(crate::dialogs::PendingUnsavedAction::NewProject(
                Box::new(board),
            ));
        } else {
            self.new_project_with_board(board);
        }
    }

    pub fn request_open_project_dialog(&mut self) {
        if self.has_unsaved_changes() {
            self.dialogs.pending_unsaved =
                Some(crate::dialogs::PendingUnsavedAction::OpenProjectDialog);
        } else {
            self.open_project_dialog();
        }
    }

    pub fn request_open_project_path(&mut self, path: PathBuf) {
        if self.has_unsaved_changes() {
            self.dialogs.pending_unsaved =
                Some(crate::dialogs::PendingUnsavedAction::OpenProjectPath(path));
        } else {
            self.open_project_path(path);
        }
    }

    pub fn request_reload_from_disk(&mut self) {
        if self.current_file.is_none() {
            self.status_message = "再読み込み対象のプロジェクトファイルがありません．".to_string();
            return;
        }
        if self.has_unsaved_changes() {
            self.dialogs.pending_unsaved =
                Some(crate::dialogs::PendingUnsavedAction::ReloadFromDisk);
        } else {
            self.reload_current_project_from_disk();
        }
    }

    pub fn execute_pending_unsaved_action(
        &mut self,
        ctx: &Context,
        action: crate::dialogs::PendingUnsavedAction,
    ) {
        match action {
            crate::dialogs::PendingUnsavedAction::CloseApp => {
                self.allowed_to_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            crate::dialogs::PendingUnsavedAction::NewProject(board) => {
                self.new_project_with_board(*board);
            }
            crate::dialogs::PendingUnsavedAction::OpenProjectDialog => {
                self.open_project_dialog();
            }
            crate::dialogs::PendingUnsavedAction::OpenProjectPath(path) => {
                self.open_project_path(path);
            }
            crate::dialogs::PendingUnsavedAction::ReloadFromDisk => {
                self.reload_current_project_from_disk();
            }
        }
    }

    pub fn save_project_current(&mut self) -> bool {
        if let Some(path) = self.current_file.clone() {
            self.save_project_to(path)
        } else {
            self.save_project_as_dialog()
        }
    }

    pub fn save_project_as_dialog(&mut self) -> bool {
        let default_name = format!("{}.npcad", self.project.name);
        let file = rfd::FileDialog::new()
            .set_title("プロジェクトを名前を付けて保存")
            .set_file_name(&default_name)
            .add_filter("NihiPerfCAD Project", &["npcad", "npass"])
            .set_directory(self.default_user_dialog_dir())
            .save_file();
        if let Some(path) = file {
            let path = ensure_default_extension(path, "npcad");
            self.save_project_to(path)
        } else {
            false
        }
    }

    fn save_project_to(&mut self, path: PathBuf) -> bool {
        self.project.board_snapshot = Some(self.current_board());
        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
            self.project.name = stem.to_string();
        }
        match save_project(&path, &self.project) {
            Ok(()) => {
                self.current_file = Some(path.clone());
                self.history.mark_saved();
                self.sync_crash_context();
                let rel = self.roots.to_relative_string(&path);
                self.settings.add_recent_file(rel);
                self.save_settings_safely();
                self.logger
                    .info("Project", format!("保存しました: {}", path.display()));
                self.status_message = format!("保存しました: {}", path.display());
                true
            }
            Err(err) => {
                self.report_error("Project", err);
                false
            }
        }
    }

    fn check_autosave(&mut self) {
        if !self.history.is_dirty() {
            return;
        }
        let elapsed = self.last_autosave.elapsed().as_secs();
        if elapsed < self.settings.autosave_interval_secs {
            return;
        }
        self.last_autosave = Instant::now();
        let autosave_path = self.roots.autosave_dir().join("autosave_latest.npcad");
        if let Err(err) = save_project(&autosave_path, &self.project) {
            self.logger.warn(
                "Autosave",
                "自動バックアップの保存に失敗しました",
                Some(err.to_copy_text()),
            );
        } else {
            self.logger.info(
                "Autosave",
                format!("自動バックアップ更新: {}", autosave_path.display()),
            );
        }
    }

    // =========================================================================
    // AI / ヘッドレスコマンド実行 (GUI統合)
    // =========================================================================

    pub fn run_agent_json_commands(&mut self, json_input: &str) -> String {
        match parse_agent_commands_json(json_input) {
            Ok(cmds) => {
                let report = execute_batch_on_state(
                    &self.roots,
                    &self.settings,
                    &self.library,
                    &mut self.project,
                    &mut self.history,
                    cmds,
                    true,
                );
                self.selection.clear();
                self.mark_modified();
                self.recompute_analysis();
                self.status_message = format!(
                    "AIコマンド実行完了: {} 件実行 / 失敗 {} 件 / DRCエラー {} 件",
                    report.executed, report.failed, report.drc_errors
                );
                serde_json::to_string_pretty(&report).unwrap_or_default()
            }
            Err(err) => {
                self.report_error("AgentAPI", err.clone());
                serde_json::to_string_pretty(&serde_json::json!({
                    "ok": false,
                    "error": err,
                }))
                .unwrap_or_default()
            }
        }
    }

    pub fn dump_project_for_ai_json(&mut self) -> String {
        if self.analysis_dirty {
            self.recompute_analysis();
        }
        let board = self.current_board();
        let v = inspect_project_json(&self.project, &board, &self.library, &self.analysis);
        serde_json::to_string_pretty(&v).unwrap_or_default()
    }

    // =========================================================================
    // 編集・ショートカット・ツール操作 (KiCadベース)
    // =========================================================================

    pub fn start_place_component(
        &mut self,
        component_id: String,
        preset_ref: Option<String>,
        preset_value: Option<String>,
    ) {
        let Some(def) = self.library.get_component(&component_id).cloned() else {
            self.status_message = format!("部品 '{component_id}' が見つかりません．");
            return;
        };
        self.selected_palette_component = Some(component_id.clone());
        let (param_rows, param_cols) = if let Some(spec) = &def.parametric {
            let max_r = if spec.allow_dual_row() { 2 } else { 1 };
            let r = self.palette_param_rows.clamp(1, max_r);
            let c = self.palette_param_cols.clamp(1, 40);
            self.palette_param_rows = r;
            self.palette_param_cols = c;
            (Some(r), Some(c))
        } else {
            (None, None)
        };
        self.tool = EditorTool::PlaceComponent {
            component_id,
            side: self.canvas.view_side,
            rotation: Rotation::Deg0,
            mirrored: false,
            drag_span_start: None,
            param_rows,
            param_cols,
            free_placement: false,
            preset_ref,
            preset_value,
        };
        let kb = &self.settings.keybindings;
        let disp_name = def.display_name(self.settings.language);
        if def.variable_span {
            self.status_message = format!(
                "部品配置: {}（クリックで即配置 / ドラッグで伸縮配置，配置後も端ドラッグで伸縮可 | {}:回転 {}/{}:表裏実装）",
                disp_name, kb.rotate_cw, kb.set_side_top, kb.set_side_bottom
            );
        } else {
            self.status_message = format!(
                "部品配置: {}（{}:回転 / {}:表面実装 / {}:裏面実装 / {}:ミラー / Esc:解除）",
                disp_name, kb.rotate_cw, kb.set_side_top, kb.set_side_bottom, kb.mirror_x
            );
        }
    }

    pub fn start_wire_mode(&mut self) {
        self.tool = EditorTool::Wire { points: Vec::new() };
        let kb = &self.settings.keybindings;
        self.status_message = format!(
            "配線モード: {} {}（{}:表面 / {}:裏面 / Tab:面切替 / 1:スズメッキ 2:エナメル 3:ジャンパ / 右クリック:確定）",
            self.active_wire_side.label_ja(),
            self.active_wire_kind.label_ja(),
            kb.set_side_top,
            kb.set_side_bottom,
        );
    }

    pub fn finish_current_wire(&mut self) {
        let (side, kind, width_um, free_placement) = (
            self.active_wire_side,
            self.active_wire_kind,
            self.active_wire_width_um.clamp(100, 3000),
            self.active_wire_free_placement,
        );
        // 案A (Issue #16): 被覆線（自由配置OFF）は途中曲げ経由点を穴の間に置けるが，
        // 終点（ハンダ接続端）は必ず基板の穴上にある状態で確定させる
        if !free_placement
            && !kind.is_bare()
            && let EditorTool::Wire { points } = &self.tool
            && points.len() >= 2
        {
            let board = self.current_board();
            let holes = board.hole_positions();
            if let Some(&last_pt) = points.last()
                && !BoardDef::is_on_hole(last_pt, &holes)
            {
                self.status_message =
                    "終点（最後の点）は基板の穴上でクリックしてから確定してください（現在の最後の点は途中の曲げ経由点です／Escでキャンセル）．"
                        .to_string();
                return;
            }
        }
        if let EditorTool::Wire { points } = &mut self.tool {
            let pts = std::mem::take(points);
            if pts.len() >= 2 {
                self.history.execute(&mut self.project, "配線を追加", |p| {
                    let uid = p.alloc_uid();
                    p.wires.push(Wire {
                        uid,
                        side,
                        kind,
                        points: pts,
                        width_um,
                        color_override: None,
                        net_name: None,
                        free_placement,
                    });
                    merge_overlapping_wires(p, None);
                });
                self.prune_invalid_selection();
                self.mark_modified();
                self.status_message = format!(
                    "配線を確定しました（線幅 {:.2}mm{}）．",
                    width_um as f64 / 1000.0,
                    if free_placement {
                        " / 自由配置"
                    } else {
                        ""
                    }
                );
            }
        }
    }

    /// 選択中の部品・配線の「自由配置モード（有効/無効）」を一括切替する（Undo対応）
    pub fn set_free_placement_for_selection(&mut self, enabled: bool) {
        if self.selection.is_empty() {
            return;
        }
        let sel = self.selection.clone();
        let label = if enabled {
            "自由配置モードを有効化"
        } else {
            "自由配置モードを無効化（穴制約）"
        };
        let mut count = 0usize;
        self.history.execute(&mut self.project, label, |p| {
            for c in &mut p.components {
                if sel.contains(&EntityId::Component(c.uid)) {
                    c.free_placement = enabled;
                    count += 1;
                }
            }
            for w in &mut p.wires {
                if sel.contains(&EntityId::Wire(w.uid)) {
                    w.free_placement = enabled;
                    count += 1;
                }
            }
        });
        if count > 0 {
            self.mark_modified();
            self.status_message = if enabled {
                format!("{count} 件の自由配置モードを有効にしました（穴の間にも配置可）．")
            } else {
                format!("{count} 件の自由配置モードを無効にしました（基板の穴のみ配置可）．")
            };
        }
    }

    /// 選択オブジェクト群に `delta` 移動を適用した際，自由配置が無効な全部品・全配線が基板の穴に収まるか検証する
    pub fn validate_selection_move_on_holes(
        &self,
        delta: Coord,
        drag_wires: bool,
        holes: &[Coord],
    ) -> bool {
        let mut trial = self.project.clone();
        if drag_wires {
            drag_move_selected(&mut trial, &self.library, &self.selection, delta);
        } else {
            move_selected(&mut trial, &self.selection, delta);
        }

        for c in &trial.components {
            if self.selection.contains(&EntityId::Component(c.uid))
                && !c.free_placement
                && let Some(def) = self
                    .library
                    .get_component(&c.component_id)
                    .or(c.snapshot.as_ref())
                && !BoardDef::validate_component_on_holes(c, def, holes)
            {
                return false;
            }
        }
        for w in &trial.wires {
            let check_wire = if drag_wires {
                !w.free_placement
            } else {
                self.selection.contains(&EntityId::Wire(w.uid)) && !w.free_placement
            };
            if check_wire && !BoardDef::validate_wire_on_holes(w, holes) {
                return false;
            }
        }
        true
    }

    pub fn undo(&mut self) {
        if let Some(label) = self.history.undo(&mut self.project) {
            self.selection.clear();
            self.mark_modified();
            self.status_message = format!("元に戻しました: {label}");
        }
    }

    pub fn redo(&mut self) {
        if let Some(label) = self.history.redo(&mut self.project) {
            self.selection.clear();
            self.mark_modified();
            self.status_message = format!("やり直しました: {label}");
        }
    }

    pub fn delete_selection_filtered(&mut self, filter: DeleteFilter) {
        if self.selection.is_empty() {
            return;
        }
        let label = match filter {
            DeleteFilter::All => "選択項目を削除",
            DeleteFilter::WiresOnly => "選択範囲の配線のみ削除",
            DeleteFilter::ComponentsOnly => "選択範囲の部品のみ削除",
            DeleteFilter::TextsOnly => "選択範囲のテキストのみ削除",
        };
        let sel = self.selection.clone();
        let removed = self.history.execute(&mut self.project, label, |p| {
            delete_selected(p, &sel, filter)
        });
        if removed > 0 {
            if matches!(filter, DeleteFilter::All) {
                self.selection.clear();
            } else {
                self.prune_invalid_selection();
            }
            self.mark_modified();
            self.status_message = format!("{label} ({removed} 件)");
        }
    }

    pub fn prune_invalid_selection(&mut self) {
        let valid_c: HashSet<u64> = self.project.components.iter().map(|c| c.uid).collect();
        let valid_w: HashSet<u64> = self.project.wires.iter().map(|w| w.uid).collect();
        let valid_v: HashSet<u64> = self.project.vias.iter().map(|v| v.uid).collect();
        let valid_p: HashSet<u64> = self.project.pattern_cuts.iter().map(|p| p.uid).collect();
        let valid_t: HashSet<u64> = self.project.texts.iter().map(|t| t.uid).collect();
        self.selection.retain(|id| match id {
            EntityId::Component(u) => valid_c.contains(u),
            EntityId::Wire(u) => valid_w.contains(u),
            EntityId::Via(u) => valid_v.contains(u),
            EntityId::PatternCut(u) => valid_p.contains(u),
            EntityId::Text(u) => valid_t.contains(u),
        });
    }

    /// 指定プロジェクト状態で選択オブジェクト（自由配置OFF）がすべて基板穴に収まるか検証する
    fn validate_selection_holes(
        project: &Project,
        library: &LibraryManager,
        selection: &HashSet<EntityId>,
        holes: &[Coord],
    ) -> bool {
        for c in &project.components {
            if selection.contains(&EntityId::Component(c.uid))
                && !c.free_placement
                && let Some(def) = library
                    .get_component(&c.component_id)
                    .or(c.snapshot.as_ref())
                && !BoardDef::validate_component_on_holes(c, def, holes)
            {
                return false;
            }
        }
        for w in &project.wires {
            if selection.contains(&EntityId::Wire(w.uid))
                && !w.free_placement
                && !BoardDef::validate_wire_on_holes(w, holes)
            {
                return false;
            }
        }
        true
    }

    /// グループ回転・反転後に穴から外れた場合，全選択要素を一括で穴へ収める最小並進シフトを探す
    fn find_group_hole_fit_shift(
        trial: &Project,
        library: &LibraryManager,
        selection: &HashSet<EntityId>,
        board: &BoardDef,
        holes: &[Coord],
    ) -> Option<Coord> {
        if Self::validate_selection_holes(trial, library, selection, holes) {
            return Some(Coord::ZERO);
        }
        // 単一固定部品なら既存の最近傍穴スナップも試す
        if selection.len() == 1
            && let Some(&EntityId::Component(uid)) = selection.iter().next()
            && let Some(c) = trial.components.iter().find(|c| c.uid == uid)
            && !c.free_placement
            && let Some(def) = library
                .get_component(&c.component_id)
                .or(c.snapshot.as_ref())
            && !def.variable_span
            && let Some(snapped) = board.snap_component_pos_to_holes(c, def, c.pos, holes)
        {
            return Some(snapped.sub(c.pos));
        }

        let px = board.pitch_x_um.max(100);
        let py = board.pitch_y_um.max(100);
        let mut offsets: Vec<(i32, i32, i32)> = Vec::new();
        for dy in -3..=3 {
            for dx in -3..=3 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                offsets.push((dx * dx + dy * dy, dx, dy));
            }
        }
        offsets.sort_by_key(|&(d2, dx, dy)| (d2, dx.abs(), dy.abs()));
        for (_, dx, dy) in offsets {
            let delta = Coord::new(dx * px, dy * py);
            let mut shifted = trial.clone();
            move_selected(&mut shifted, selection, delta);
            if Self::validate_selection_holes(&shifted, library, selection, holes) {
                return Some(delta);
            }
        }
        None
    }

    fn sorted_selection_key(selection: &HashSet<EntityId>) -> Vec<(u8, u64)> {
        let mut keys: Vec<(u8, u64)> = selection
            .iter()
            .map(|id| match *id {
                EntityId::Component(u) => (0, u),
                EntityId::Wire(u) => (1, u),
                EntityId::Via(u) => (2, u),
                EntityId::PatternCut(u) => (3, u),
                EntityId::Text(u) => (4, u),
            })
            .collect();
        keys.sort_unstable();
        keys
    }

    /// 連続回転・反転用のピボットを取得（同一選択＆同一リビジョン列なら初回ピボットを厳密維持しドリフトを防止）
    fn resolve_group_pivot(
        &self,
        sel: &HashSet<EntityId>,
        sel_key: &[(u8, u64)],
        holes: &[Coord],
    ) -> Option<Coord> {
        let rev = self.history.revision();
        if let Some(cache) = &self.transform_pivot_cache
            && cache.revision == rev
            && cache.sel_key.as_slice() == sel_key
        {
            return Some(cache.pivot);
        }
        selection_transform_pivot(&self.project, &self.library, sel, holes)
    }

    pub fn rotate_action(&mut self, cw: bool) {
        if let EditorTool::PlaceComponent { rotation, .. } = &mut self.tool {
            *rotation = if cw { rotation.cw() } else { rotation.ccw() };
            self.status_message = format!("配置向き: {}°", rotation.degrees());
            return;
        }
        if let EditorTool::Duplicate { clipboard } = &mut self.tool {
            rotate_clipboard(clipboard, cw);
            self.status_message = if cw {
                "貼り付けグループを右90°回転しました．".to_string()
            } else {
                "貼り付けグループを左90°回転しました．".to_string()
            };
            return;
        }
        if self.selection.is_empty() {
            return;
        }
        let sel = self.selection.clone();
        let sel_key = Self::sorted_selection_key(&sel);
        let is_single_comp =
            sel.len() == 1 && matches!(sel.iter().next(), Some(EntityId::Component(_)));
        let label = if cw { "右90°回転" } else { "左90°回転" };
        let board = self.current_board();
        let holes = board.hole_positions();

        let locked_pivot = if is_single_comp {
            None
        } else {
            self.resolve_group_pivot(&sel, &sel_key, &holes)
        };

        let mut trial = self.project.clone();
        if !rotate_selected(&mut trial, &self.library, &sel, cw, locked_pivot, &holes) {
            return;
        }
        let Some(shift) =
            Self::find_group_hole_fit_shift(&trial, &self.library, &sel, &board, &holes)
        else {
            self.status_message =
                "回転後に一部のピン・配線が基板の穴から外れるため回転できません（右クリックで自由配置を有効にできます）．"
                    .to_string();
            return;
        };
        if shift != Coord::ZERO {
            move_selected(&mut trial, &sel, shift);
        }

        // Move / Drag の移動途中であれば現在のプロジェクトを直接更新（確定時に1回のUndoへ統合）
        let in_interactive_move = matches!(
            self.tool,
            EditorTool::Move {
                anchor: Some(_),
                ..
            } | EditorTool::Drag {
                anchor: Some(_),
                ..
            }
        );
        if in_interactive_move {
            self.project = trial;
            self.recompute_analysis();
            if let Some(p) = locked_pivot {
                self.transform_pivot_cache = Some(TransformPivotCache {
                    sel_key,
                    revision: self.history.revision(),
                    pivot: p.add(shift),
                });
            }
        } else {
            let mut next_sel = sel.clone();
            merge_overlapping_wires(&mut trial, Some(&mut next_sel));
            let before = self.project.clone();
            self.project = trial;
            self.selection = next_sel;
            self.history.record_snapshot(label, before, &self.project);
            self.mark_modified();
            if let Some(p) = locked_pivot {
                let next_key = Self::sorted_selection_key(&self.selection);
                self.transform_pivot_cache = Some(TransformPivotCache {
                    sel_key: next_key,
                    revision: self.history.revision(),
                    pivot: p.add(shift),
                });
            }
        }
        self.status_message = if self.selection.len() > 1 {
            format!(
                "選択範囲（{} 件）をまとめて{label}しました．",
                self.selection.len()
            )
        } else {
            format!("選択オブジェクトを{label}しました．")
        };
    }

    /// 選択中または配置中の部品・配線の実装面を明示的に「表面(F)」または「裏面(B)」へ設定する
    pub fn set_side_action(&mut self, target_side: Side) {
        if let EditorTool::PlaceComponent { side, .. } = &mut self.tool {
            *side = target_side;
            self.status_message = format!(
                "部品の配置面を{}実装に設定しました．",
                target_side.label_ja()
            );
            return;
        }
        if let EditorTool::Duplicate { clipboard } = &mut self.tool {
            set_clipboard_side(clipboard, target_side);
            self.status_message = format!(
                "貼り付けグループの実装面を{}に設定しました．",
                target_side.label_ja()
            );
            return;
        }
        if let EditorTool::Wire { .. } = &self.tool {
            self.active_wire_side = target_side;
            self.status_message = format!(
                "配線面を{} ({}) に設定しました．",
                target_side.label_ja(),
                self.active_wire_kind.label_ja()
            );
            return;
        }
        if self.selection.is_empty() {
            self.status_message = format!(
                "対象が未選択です（部品選択中に {} で表面実装，{} で裏面実装に設定できます）",
                self.settings.keybindings.set_side_top, self.settings.keybindings.set_side_bottom
            );
            return;
        }
        let mut next_sel = self.selection.clone();
        let label = format!("{}実装へ変更", target_side.label_ja());
        self.history.execute(&mut self.project, &label, |p| {
            for c in &mut p.components {
                if next_sel.contains(&EntityId::Component(c.uid)) {
                    c.side = target_side;
                }
            }
            for w in &mut p.wires {
                if next_sel.contains(&EntityId::Wire(w.uid)) {
                    w.side = target_side;
                }
            }
            for t in &mut p.texts {
                if next_sel.contains(&EntityId::Text(t.uid)) {
                    t.side = target_side;
                }
            }
            merge_overlapping_wires(p, Some(&mut next_sel));
        });
        self.selection = next_sel;
        self.mark_modified();
        self.status_message = format!(
            "選択オブジェクトを{}実装へ設定しました．",
            target_side.label_ja()
        );
    }

    pub fn mirror_x_action(&mut self) {
        if let EditorTool::PlaceComponent { mirrored, .. } = &mut self.tool {
            *mirrored = !*mirrored;
            self.status_message = if *mirrored {
                "左右ミラー反転: ON".to_string()
            } else {
                "左右ミラー反転: OFF".to_string()
            };
            return;
        }
        if let EditorTool::Duplicate { clipboard } = &mut self.tool {
            mirror_clipboard_x(clipboard);
            self.status_message = "貼り付けグループを左右ミラー反転しました．".to_string();
            return;
        }
        if self.selection.is_empty() {
            return;
        }
        let sel = self.selection.clone();
        let sel_key = Self::sorted_selection_key(&sel);
        let is_single_comp =
            sel.len() == 1 && matches!(sel.iter().next(), Some(EntityId::Component(_)));
        let board = self.current_board();
        let holes = board.hole_positions();

        let locked_pivot = if is_single_comp {
            None
        } else {
            self.resolve_group_pivot(&sel, &sel_key, &holes)
        };

        let mut trial = self.project.clone();
        if !mirror_selected_x(
            &mut trial,
            &self.library,
            &sel,
            locked_pivot.map(|p| p.x),
            &holes,
        ) {
            return;
        }
        let Some(shift) =
            Self::find_group_hole_fit_shift(&trial, &self.library, &sel, &board, &holes)
        else {
            self.status_message =
                "反転後に一部のピン・配線が基板の穴から外れるためミラー反転できません（右クリックで自由配置を有効にできます）．"
                    .to_string();
            return;
        };
        if shift != Coord::ZERO {
            move_selected(&mut trial, &sel, shift);
        }

        let in_interactive_move = matches!(
            self.tool,
            EditorTool::Move {
                anchor: Some(_),
                ..
            } | EditorTool::Drag {
                anchor: Some(_),
                ..
            }
        );
        if in_interactive_move {
            self.project = trial;
            self.recompute_analysis();
            if let Some(p) = locked_pivot {
                self.transform_pivot_cache = Some(TransformPivotCache {
                    sel_key,
                    revision: self.history.revision(),
                    pivot: p.add(shift),
                });
            }
        } else {
            let mut next_sel = sel.clone();
            merge_overlapping_wires(&mut trial, Some(&mut next_sel));
            let before = self.project.clone();
            self.project = trial;
            self.selection = next_sel;
            self.history
                .record_snapshot("左右ミラー反転", before, &self.project);
            self.mark_modified();
            if let Some(p) = locked_pivot {
                let next_key = Self::sorted_selection_key(&self.selection);
                self.transform_pivot_cache = Some(TransformPivotCache {
                    sel_key: next_key,
                    revision: self.history.revision(),
                    pivot: p.add(shift),
                });
            }
        }
        self.status_message = if self.selection.len() > 1 {
            format!(
                "選択範囲（{} 件）をまとめて左右ミラー反転しました．",
                self.selection.len()
            )
        } else {
            "選択オブジェクトを左右ミラー反転しました．".to_string()
        };
    }

    pub fn copy_selection_to_clipboard(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        self.clipboard = copy_selected(&self.project, &self.selection);
        self.status_message = format!("選択項目をコピーしました ({} 件)．", self.selection.len());
    }

    pub fn start_paste_mode(&mut self) {
        if self.clipboard.is_empty() {
            self.status_message = "コピーされたオブジェクトがありません．".to_string();
            return;
        }
        self.select_other_popup = None;
        self.tool = EditorTool::Duplicate {
            clipboard: self.clipboard.clone(),
        };
        self.status_message = format!(
            "貼付位置をクリック（{}:回転 {}/{}:表裏 {}:反転 Shift+クリック:連続貼付 Esc:取消）",
            self.settings.keybindings.rotate_cw,
            self.settings.keybindings.set_side_top,
            self.settings.keybindings.set_side_bottom,
            self.settings.keybindings.mirror_x,
        );
    }

    pub fn start_duplicate_mode(&mut self) {
        if self.selection.is_empty() {
            self.status_message = "複製するオブジェクトを選択してください．".to_string();
            return;
        }
        let clip = copy_selected(&self.project, &self.selection);
        if !clip.is_empty() {
            self.select_other_popup = None;
            self.clipboard = clip.clone();
            self.tool = EditorTool::Duplicate { clipboard: clip };
            self.status_message = format!(
                "複製配置位置をクリック（{}:回転 {}/{}:表裏 {}:反転 Shift+クリック:連続貼付 Esc:取消）",
                self.settings.keybindings.rotate_cw,
                self.settings.keybindings.set_side_top,
                self.settings.keybindings.set_side_bottom,
                self.settings.keybindings.mirror_x,
            );
        }
    }

    /// クリップボード貼付時に自由配置OFFの全要素が基板穴へ収まるか検証する (Issue #5)
    pub fn validate_clipboard_paste_on_holes(
        &self,
        target: Coord,
        clipboard: &ClipboardData,
        holes: &[Coord],
    ) -> bool {
        let delta = target.sub(clipboard.anchor);
        for c in &clipboard.components {
            if c.free_placement {
                continue;
            }
            let mut moved = c.clone();
            moved.translate(delta);
            if let Some(def) = self.resolve_component_def(&moved)
                && !BoardDef::validate_component_on_holes(&moved, def, holes)
            {
                return false;
            }
        }
        for w in &clipboard.wires {
            if w.free_placement {
                continue;
            }
            let mut moved = w.clone();
            moved.translate(delta);
            if !BoardDef::validate_wire_on_holes(&moved, holes) {
                return false;
            }
        }
        true
    }

    /// 配線の一部（1セグメント）だけを削除・自動分割する (Issue #8)
    pub fn delete_wire_segment_action(&mut self, wire_uid: u64, seg_idx: usize) {
        let changed = self
            .history
            .execute(&mut self.project, "配線の一部を削除", |p| {
                delete_wire_segment(p, wire_uid, seg_idx)
            });
        if changed {
            self.prune_invalid_selection();
            self.mark_modified();
            self.status_message = "選択した配線区間（セグメント）を削除しました．".to_string();
        }
    }

    /// 配線の指定頂点を1点削除して直線化する (Issue #8)
    pub fn delete_wire_vertex_action(&mut self, wire_uid: u64, vertex_idx: usize) {
        let changed = self
            .history
            .execute(&mut self.project, "配線頂点を削除", |p| {
                delete_wire_vertex(p, wire_uid, vertex_idx)
            });
        if changed {
            self.prune_invalid_selection();
            self.mark_modified();
            self.status_message = "配線の頂点を削除しました．".to_string();
        }
    }

    /// 配置済み部品を別ライブラリ部品へ変更する (Issue #4)
    pub fn open_change_component_dialog(&mut self, target_uids: Vec<u64>) {
        if target_uids.is_empty() {
            return;
        }
        let initial_id = self
            .project
            .components
            .iter()
            .find(|c| c.uid == target_uids[0])
            .map(|c| c.component_id.clone())
            .unwrap_or_default();
        self.dialogs.change_component = Some(crate::dialogs::ChangeComponentDialogState {
            target_uids,
            search: String::new(),
            selected_comp_id: initial_id,
            keep_value: true,
        });
    }

    pub fn apply_change_component(
        &mut self,
        target_uids: &[u64],
        new_comp_id: &str,
        keep_value: bool,
    ) {
        let Some(new_def) = self.library.get_component(new_comp_id).cloned() else {
            return;
        };
        let board = self.current_board();
        let holes = board.hole_positions();
        let target_set: HashSet<u64> = target_uids.iter().copied().collect();
        let count = target_set.len();

        self.history.execute(&mut self.project, "部品を変更", |p| {
            for comp in &mut p.components {
                if !target_set.contains(&comp.uid) {
                    continue;
                }
                comp.component_id = new_def.id.clone();
                comp.snapshot = Some(new_def.clone());
                if !keep_value {
                    comp.value = new_def.default_value.clone();
                }
                if new_def.variable_span {
                    if comp.span_end.is_none() {
                        let desired_end = comp
                            .pos
                            .add(Coord::new(new_def.default_span_um, 0).rotate_cw(comp.rotation));
                        comp.span_end = if comp.free_placement {
                            Some(desired_end)
                        } else {
                            BoardDef::nearest_hole(desired_end, &holes)
                                .filter(|&h| h != comp.pos)
                                .or(Some(desired_end))
                        };
                    }
                    comp.param_rows = None;
                    comp.param_cols = None;
                } else {
                    comp.span_end = None;
                    if let Some(spec) = &new_def.parametric {
                        let (dr, dc) = spec.default_dims();
                        comp.param_rows = Some(dr);
                        comp.param_cols = Some(dc);
                    } else {
                        comp.param_rows = None;
                        comp.param_cols = None;
                    }
                }
            }
        });
        self.mark_modified();
        self.status_message = format!(
            "部品を '{}' に変更しました（{} 件）．",
            new_def.display_name(self.settings.language),
            count
        );
    }

    pub fn start_move_mode(&mut self, drag_wires: bool) {
        if self.selection.is_empty() {
            self.status_message = "移動するオブジェクトを先に選択してください．".to_string();
            return;
        }
        if drag_wires {
            self.tool = EditorTool::Drag {
                anchor: None,
                last_applied: None,
                before_snapshot: None,
            };
            self.status_message = format!(
                "ドラッグ移動({}): 基準点をクリックして移動先をクリック（接続配線が追従します）",
                self.settings.keybindings.drag_mode
            );
        } else {
            self.tool = EditorTool::Move {
                anchor: None,
                last_applied: None,
                before_snapshot: None,
            };
            self.status_message = format!(
                "移動({}): 基準点をクリックして移動先をクリック（配線は切り離されます）",
                self.settings.keybindings.move_mode
            );
        }
    }

    pub fn cancel_current_tool(&mut self) {
        if let EditorTool::Move {
            before_snapshot: Some(snap),
            ..
        }
        | EditorTool::Drag {
            before_snapshot: Some(snap),
            ..
        } = &mut self.tool
        {
            self.project = snap.clone();
            self.mark_modified();
        }
        if let Some(dd) = self.direct_drag.take() {
            self.project = dd.before_snapshot;
            self.mark_modified();
        }
        self.tool = EditorTool::Select;
        self.vertex_drag = None;
        self.span_drag = None;
        self.long_press = None;
        self.select_other_popup = None;
        self.status_message = "選択モードに戻りました．".to_string();
    }

    pub fn toggle_board_view(&mut self) {
        self.canvas.view_side = self.canvas.view_side.flip();
        self.canvas.mirror_horizontal = matches!(self.canvas.view_side, Side::Bottom);
        self.status_message = if self.canvas.mirror_horizontal {
            format!(
                "基板ビュー: 裏面（ハンダ付け用左右ミラー表示 / {}キーで切替）",
                self.settings.keybindings.toggle_board_view
            )
        } else {
            format!(
                "基板ビュー: 表面（部品面 / {}キーで切替）",
                self.settings.keybindings.toggle_board_view
            )
        };
    }

    pub fn select_all(&mut self) {
        self.selection.clear();
        for c in &self.project.components {
            self.selection.insert(EntityId::Component(c.uid));
        }
        for w in &self.project.wires {
            self.selection.insert(EntityId::Wire(w.uid));
        }
        for v in &self.project.vias {
            self.selection.insert(EntityId::Via(v.uid));
        }
        for p in &self.project.pattern_cuts {
            self.selection.insert(EntityId::PatternCut(p.uid));
        }
        for t in &self.project.texts {
            self.selection.insert(EntityId::Text(t.uid));
        }
        self.status_message = format!("すべて選択しました ({} 件)．", self.selection.len());
    }

    pub fn select_wires_of_net(&mut self, net_idx: usize) {
        if let Some(net) = self.analysis.nets.get(net_idx) {
            self.selection.clear();
            for &uid in &net.wire_uids {
                self.selection.insert(EntityId::Wire(uid));
            }
            self.highlighted_net = Some(net_idx);
            self.status_message = format!(
                "ネット '{}' の配線 {} 本を選択しました．",
                net.name,
                net.wire_uids.len()
            );
        }
    }

    // =========================================================================
    // ネットリスト・エクスポート操作
    // =========================================================================

    pub fn import_kicad_netlist_dialog(&mut self) {
        let file = rfd::FileDialog::new()
            .set_title("KiCad ネットリスト (.net) をインポート")
            .add_filter("KiCad Netlist", &["net"])
            .set_directory(self.default_user_dialog_dir())
            .pick_file();
        let Some(path) = file else {
            return;
        };
        let raw = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) => {
                self.report_error(
                    "Netlist",
                    AppError::io("NET_READ", "ネットリスト読込失敗", &path, &e),
                );
                return;
            }
        };
        let source_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("imported.net");
        match parse_kicad_netlist(&raw, source_name) {
            Ok(mut netlist) => {
                auto_map_netlist(&mut netlist, &self.library);
                self.dialogs.netlist_map = Some(NetlistMapDialogState { netlist });
                self.status_message =
                    "ネットリストを読み込みました．部品マッピングを確認してください．".to_string();
            }
            Err(err) => self.report_error("Netlist", err),
        }
    }

    pub fn export_kicad_netlist_dialog(&mut self) {
        if self.analysis_dirty {
            self.recompute_analysis();
        }
        let default_name = format!("{}.net", self.project.name);
        let file = rfd::FileDialog::new()
            .set_title("KiCad 互換ネットリスト (.net) をエクスポート")
            .set_file_name(&default_name)
            .add_filter("KiCad Netlist", &["net"])
            .set_directory(self.default_user_dialog_dir())
            .save_file();
        let Some(path) = file else {
            return;
        };
        let path = ensure_default_extension(path, "net");
        let board = self.current_board();
        let content = export_kicad_netlist(&self.project, &board, &self.library, &self.analysis);
        match nihiperfcad_core::config::atomic_write_text(&path, &content) {
            Ok(()) => {
                self.logger.info(
                    "Netlist",
                    format!("KiCadネットリスト出力: {}", path.display()),
                );
                self.status_message = format!("ネットリストを出力しました: {}", path.display());
            }
            Err(err) => self.report_error("Netlist", err),
        }
    }

    pub fn copy_board_image_to_clipboard(&mut self, opts: &ExportOptions) {
        let board = self.current_board();
        match render_raster_image(&self.project, &board, &self.library, &self.settings, opts) {
            Ok((w, h, rgba, _)) => match arboard::Clipboard::new() {
                Ok(mut cb) => {
                    let img_data = arboard::ImageData {
                        width: w as usize,
                        height: h as usize,
                        bytes: std::borrow::Cow::Owned(rgba),
                    };
                    if let Err(e) = cb.set_image(img_data) {
                        self.report_error(
                            "Clipboard",
                            AppError::new(
                                "CLIP_IMG",
                                "クリップボードへの画像コピーに失敗しました",
                                e.to_string(),
                            ),
                        );
                    } else {
                        self.status_message =
                            format!("高解像度画像 ({w}x{h} px) をクリップボードへコピーしました．");
                    }
                }
                Err(e) => self.report_error(
                    "Clipboard",
                    AppError::new(
                        "CLIP_OPEN",
                        "システムクリップボードを開けませんでした",
                        e.to_string(),
                    ),
                ),
            },
            Err(err) => self.report_error("Export", err),
        }
    }

    pub fn export_bom_dialog(&mut self) {
        let default_name = format!("{}_bom.csv", self.project.name);
        let file = rfd::FileDialog::new()
            .set_title("BOM (部品表 CSV) をエクスポート")
            .set_file_name(&default_name)
            .add_filter("CSV", &["csv"])
            .set_directory(self.default_user_dialog_dir())
            .save_file();
        if let Some(path) = file {
            let path = ensure_default_extension(path, "csv");
            match export_bom_csv(&path, &self.project, &self.library) {
                Ok(()) => {
                    self.status_message = format!("BOMを出力しました: {}", path.display());
                }
                Err(err) => self.report_error("Export", err),
            }
        }
    }

    pub fn execute_image_or_pdf_export(&mut self, format: &str, opts: &ExportOptions) {
        let board = self.current_board();
        let (title, ext, filter_name) = match format {
            "svg" => ("SVG ベクタ画像を出力", "svg", "SVG Image"),
            "png" => ("PNG 画像を出力", "png", "PNG Image"),
            "pdf" => ("実寸 (1:1) PDF を出力", "pdf", "PDF Document"),
            _ => return,
        };
        let suffix = opts.filename_suffix();
        let default_name = format!("{}_{}.{ext}", self.project.name, suffix);
        let file = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(&default_name)
            .add_filter(filter_name, &[ext])
            .set_directory(self.default_user_dialog_dir())
            .save_file();
        let Some(path) = file else {
            return;
        };
        let path = ensure_default_extension(path, ext);

        let result = match format {
            "svg" => export_svg_file(
                &path,
                &self.project,
                &board,
                &self.library,
                &self.settings,
                opts,
            ),
            "png" => export_png_file(
                &path,
                &self.project,
                &board,
                &self.library,
                &self.settings,
                opts,
            ),
            "pdf" => export_exact_scale_pdf(
                &path,
                &self.project,
                &board,
                &self.library,
                &self.settings,
                opts,
            ),
            _ => Ok(()),
        };
        match result {
            Ok(()) => {
                self.logger
                    .info("Export", format!("{ext} 出力完了: {}", path.display()));
                self.status_message = format!("出力しました: {}", path.display());
            }
            Err(err) => self.report_error("Export", err),
        }
    }

    pub fn execute_3d_export(&mut self, format: Export3DFormat, opts: &Export3DOptions) {
        let board = self.current_board();
        let (title, ext, filter_name) = match format {
            Export3DFormat::Glb => ("glTF 2.0 3Dモデル (.glb) を出力", "glb", "glTF Binary 3D"),
            Export3DFormat::Obj => (
                "Wavefront 3Dモデル (.obj + .mtl) を出力",
                "obj",
                "Wavefront OBJ",
            ),
            Export3DFormat::Stl => ("STL 3Dモデル (.stl) を出力", "stl", "Binary STL"),
            Export3DFormat::Wrl => (
                "VRML 2.0 3Dモデル (.wrl / KiCad互換) を出力",
                "wrl",
                "VRML 2.0",
            ),
        };
        let default_name = format!("{}_3d.{ext}", self.project.name);
        let file = rfd::FileDialog::new()
            .set_title(title)
            .set_file_name(&default_name)
            .add_filter(filter_name, &[ext])
            .set_directory(self.default_user_dialog_dir())
            .save_file();
        let Some(path) = file else {
            return;
        };
        let path = ensure_default_extension(path, ext);

        match export_3d_file(
            &path,
            format,
            &self.project,
            &board,
            &self.library,
            &self.settings,
            opts,
        ) {
            Ok(tris) => {
                self.logger.info(
                    "Export3D",
                    format!("{ext} 3D出力完了 ({tris} tris): {}", path.display()),
                );
                self.status_message = format!(
                    "3Dモデル ({ext}) を出力しました ({tris} 三角形): {}",
                    path.display()
                );
            }
            Err(err) => self.report_error("Export3D", err),
        }
    }

    pub fn open_folder_in_explorer(&mut self, path: &std::path::Path) {
        let _ = std::fs::create_dir_all(path);
        if let Err(e) = open_path_with_system(path) {
            self.report_error(
                "System",
                AppError::new("SYS_OPEN", "フォルダを開けませんでした", e.to_string())
                    .with_path(path),
            );
        }
    }

    pub fn open_how_to_create_guide(&mut self) {
        let guide = self.roots.library_dir().join("HOW_TO_CREATE.md");
        if guide.exists() {
            if let Err(e) = open_path_with_system(&guide) {
                self.report_error(
                    "System",
                    AppError::new("SYS_OPEN", "ガイドを開けませんでした", e.to_string())
                        .with_path(&guide),
                );
            }
        } else {
            self.status_message = format!("ガイドが見つかりません: {}", guide.display());
        }
    }

    /// 独立した部品ライブラリ作成ソフト (NihiPerfCAD-LibEditor) を起動する（Windows / macOS / Linux 対応）
    pub fn launch_library_editor(&mut self) {
        const BIN_NAME: &str = if cfg!(windows) {
            "NihiPerfCAD-LibEditor.exe"
        } else {
            "NihiPerfCAD-LibEditor"
        };

        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));
        let mut candidates = Vec::new();
        if let Some(d) = &exe_dir {
            candidates.push(d.join(BIN_NAME));
            // macOS .app バンドル並列配置 (NihiPerfCAD.app/Contents/MacOS/ -> ../../../NihiPerfCAD-LibEditor.app/Contents/MacOS/)
            if let Some(apps_dir) = d.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
                candidates.push(
                    apps_dir
                        .join("NihiPerfCAD-LibEditor.app")
                        .join("Contents")
                        .join("MacOS")
                        .join(BIN_NAME),
                );
            }
        }
        candidates.push(self.roots.root_dir().join(BIN_NAME));
        candidates.push(
            self.roots
                .root_dir()
                .join("target")
                .join("release")
                .join(BIN_NAME),
        );
        candidates.push(
            self.roots
                .root_dir()
                .join("target")
                .join("debug")
                .join(BIN_NAME),
        );

        let found = candidates.into_iter().find(|p| p.exists());
        let launch_target = found.unwrap_or_else(|| std::path::PathBuf::from(BIN_NAME));
        match std::process::Command::new(&launch_target)
            .arg("--directry")
            .arg(self.roots.directry_file())
            .spawn()
        {
            Ok(_) => {
                self.status_message =
                    "部品ライブラリ作成ソフト (NihiPerfCAD-LibEditor) を起動しました．保存後は「ライブラリ再読み込み」で反映されます．"
                        .to_string();
            }
            Err(e) => {
                self.report_error(
                    "LibEditor",
                    AppError::new(
                        "LIBED_SPAWN",
                        "部品ライブラリ作成ソフトの起動に失敗しました",
                        e.to_string(),
                    )
                    .with_path(launch_target)
                    .with_hint("NihiPerfCAD-LibEditor が同じフォルダまたは PATH 上に配置されているか確認してください．"),
                );
            }
        }
    }

    // =========================================================================
    // キーボードショートカット処理 (KiCadベース + カスタムキー対応)
    // =========================================================================

    fn handle_global_shortcuts(&mut self, ctx: &Context) {
        let text_focused = ctx.wants_keyboard_input();
        let kb = self.settings.keybindings.clone();

        let mut do_undo = false;
        let mut do_redo = false;
        let mut do_save = false;
        let mut do_save_as = false;
        let mut do_open = false;
        let mut do_new = false;
        let mut do_copy = false;
        let mut do_paste = false;
        let mut do_select_all = false;
        let mut do_esc = false;
        let mut do_delete_key = false;

        let mut do_rotate_cw = false;
        let mut do_rotate_ccw = false;
        let mut do_set_top = false;
        let mut do_set_bottom = false;
        let mut do_mirror = false;
        let mut do_palette = false;
        let mut do_wire = false;
        let mut do_delete_mode = false;
        let mut do_dup = false;
        let mut do_move = false;
        let mut do_drag = false;
        let mut do_toggle_view = false;
        let mut do_fit = false;
        let mut do_toggle_grid = false;
        let mut do_place_via = false;
        let mut do_place_cut = false;
        let mut do_place_text = false;
        let mut do_toggle_3d = false;
        let mut do_tab = false;
        let mut wire_kind_key: Option<WireKind> = None;

        ctx.input(|i| {
            let ctrl = i.modifiers.command || i.modifiers.ctrl;
            let shift = i.modifiers.shift;
            let alt = i.modifiers.alt;

            // Alt+3（KiCad標準）に加え，macOS で Option+3 が文字入力と競合する環境向けに Cmd/Ctrl+3 でも開閉可能
            if (alt && !ctrl && i.key_pressed(Key::Num3))
                || (ctrl && !alt && !shift && i.key_pressed(Key::Num3))
            {
                do_toggle_3d = true;
            }

            if ctrl && !shift && i.key_pressed(Key::Z) {
                do_undo = true;
            }
            if (ctrl && i.key_pressed(Key::Y)) || (ctrl && shift && i.key_pressed(Key::Z)) {
                do_redo = true;
            }
            if ctrl && !shift && i.key_pressed(Key::S) {
                do_save = true;
            }
            if ctrl && shift && i.key_pressed(Key::S) {
                do_save_as = true;
            }
            if ctrl && i.key_pressed(Key::O) {
                do_open = true;
            }
            if ctrl && i.key_pressed(Key::N) {
                do_new = true;
            }
            if !text_focused && ctrl && i.key_pressed(Key::C) {
                do_copy = true;
            }
            if !text_focused && ctrl && i.key_pressed(Key::V) {
                do_paste = true;
            }
            if !text_focused && ctrl && i.key_pressed(Key::A) {
                do_select_all = true;
            }
            if i.key_pressed(Key::Escape) {
                do_esc = true;
            }
            if !text_focused && (i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace)) {
                do_delete_key = true;
            }

            // カスタマイズ可能キーバインド（修飾キー付きを先に判定して誤発火を防ぐ）
            if shortcut_pressed(i, &kb.rotate_ccw, text_focused) {
                do_rotate_ccw = true;
            } else if shortcut_pressed(i, &kb.rotate_cw, text_focused) {
                do_rotate_cw = true;
            }
            if shortcut_pressed(i, &kb.set_side_top, text_focused) {
                do_set_top = true;
            }
            if shortcut_pressed(i, &kb.set_side_bottom, text_focused) {
                do_set_bottom = true;
            }
            if shortcut_pressed(i, &kb.mirror_x, text_focused) {
                do_mirror = true;
            }
            if shortcut_pressed(i, &kb.component_palette, text_focused) {
                do_palette = true;
            }
            if shortcut_pressed(i, &kb.wire_mode, text_focused) {
                do_wire = true;
            }
            if shortcut_pressed(i, &kb.delete_mode, text_focused) {
                do_delete_mode = true;
            }
            if shortcut_pressed(i, &kb.duplicate, text_focused) {
                do_dup = true;
            }
            if shortcut_pressed(i, &kb.move_mode, text_focused) {
                do_move = true;
            }
            if shortcut_pressed(i, &kb.drag_mode, text_focused) {
                do_drag = true;
            }
            if shortcut_pressed(i, &kb.place_via, text_focused) {
                do_place_via = true;
            } else if shortcut_pressed(i, &kb.toggle_board_view, text_focused) {
                do_toggle_view = true;
            }
            if shortcut_pressed(i, &kb.place_pattern_cut, text_focused) {
                do_place_cut = true;
            }
            if shortcut_pressed(i, &kb.place_text, text_focused) {
                do_place_text = true;
            }
            if shortcut_pressed(i, &kb.fit_view, text_focused) {
                do_fit = true;
            }
            if !text_focused && i.key_released(Key::Space) && !self.space_pan_dragged {
                do_fit = true;
            }
            if !text_focused && i.key_pressed(Key::Space) {
                self.space_pan_dragged = false;
            }
            if shortcut_pressed(i, &kb.toggle_grid_snap, text_focused) {
                do_toggle_grid = true;
            }

            if !text_focused && !ctrl && !alt {
                if i.key_pressed(Key::Tab) {
                    do_tab = true;
                }
                if i.key_pressed(Key::Num1) {
                    wire_kind_key = Some(WireKind::Tinned);
                } else if i.key_pressed(Key::Num2) {
                    wire_kind_key = Some(WireKind::Enamel);
                } else if i.key_pressed(Key::Num3) {
                    wire_kind_key = Some(WireKind::Jumper);
                }
            }
        });

        if do_undo {
            self.undo();
        }
        if do_redo {
            self.redo();
        }
        if do_save {
            self.save_project_current();
        }
        if do_save_as {
            self.save_project_as_dialog();
        }
        if do_open {
            self.request_open_project_dialog();
        }
        if do_new {
            let b = self.current_board();
            self.request_new_project(b);
        }
        if do_copy {
            self.copy_selection_to_clipboard();
        }
        if do_paste {
            self.start_paste_mode();
        }
        if do_select_all {
            self.select_all();
        }
        if do_esc {
            if matches!(self.tool, EditorTool::Wire { .. }) {
                self.finish_current_wire();
            }
            self.cancel_current_tool();
        }
        if do_delete_key {
            self.delete_selection_filtered(DeleteFilter::All);
        }
        if do_rotate_ccw {
            self.rotate_action(false);
        } else if do_rotate_cw {
            self.rotate_action(true);
        }
        if do_set_top {
            self.set_side_action(Side::Top);
        }
        if do_set_bottom {
            self.set_side_action(Side::Bottom);
        }
        if do_mirror {
            self.mirror_x_action();
        }
        if do_palette {
            self.settings.window.left_panel_open = true;
            self.left_tab = LeftTab::Components;
            self.focus_palette_search = true;
            self.status_message = "部品パレット検索にフォーカスしました．".to_string();
        }
        if do_wire {
            self.start_wire_mode();
        }
        if do_delete_mode {
            self.tool = EditorTool::Delete;
            self.status_message =
                "削除（ハサミ）モード: 削除したい配線や部品をクリックしてください（Escで解除）"
                    .to_string();
        }
        if do_dup {
            self.start_duplicate_mode();
        }
        if do_move {
            self.start_move_mode(false);
        }
        if do_drag {
            self.start_move_mode(true);
        }
        if do_place_via {
            self.tool = EditorTool::PlaceVia;
            self.status_message = "ビア配置モード: 配置する位置をクリック（Escで解除）".to_string();
        }
        if do_toggle_view {
            self.toggle_board_view();
        }
        if do_place_cut {
            self.tool = EditorTool::PlacePatternCut;
            self.status_message =
                "パターンカットモード: カット位置をクリック（Escで解除）".to_string();
        }
        if do_place_text {
            self.tool = EditorTool::PlaceText;
            self.status_message = "テキスト配置モード: 配置位置をクリック（Escで解除）".to_string();
        }
        if do_toggle_3d {
            self.toggle_3d_viewer();
        }
        if do_fit {
            self.needs_initial_fit = true;
        }
        if do_toggle_grid {
            self.snap_mode = self.snap_mode.toggle();
            self.status_message = format!("グリッドスナップ: {}", self.snap_mode.label_ja());
        }
        if do_tab && matches!(self.tool, EditorTool::Wire { .. }) {
            self.active_wire_side = self.active_wire_side.flip();
            self.status_message = format!(
                "配線面: {} ({})",
                self.active_wire_side.label_ja(),
                self.active_wire_kind.label_ja()
            );
        }
        if let Some(kind) = wire_kind_key {
            self.active_wire_kind = kind;
            self.status_message = format!(
                "配線種別: {} {}",
                self.active_wire_side.label_ja(),
                self.active_wire_kind.label_ja()
            );
        }
    }

    pub fn apply_interactive_move(&mut self, target_snapped: Coord, drag_wires: bool) {
        let last = match &self.tool {
            EditorTool::Move { last_applied, .. } | EditorTool::Drag { last_applied, .. } => {
                *last_applied
            }
            _ => None,
        };
        let Some(prev) = last else {
            return;
        };
        let delta = target_snapped.sub(prev);
        if delta == Coord::ZERO {
            return;
        }
        let board = self.current_board();
        let holes = board.hole_positions();
        if !self.validate_selection_move_on_holes(delta, drag_wires, &holes) {
            self.status_message =
                "移動先が基板の穴に合いません（右クリックで自由配置モードを有効にできます）．"
                    .to_string();
            return;
        }
        if drag_wires {
            drag_move_selected(&mut self.project, &self.library, &self.selection, delta);
        } else {
            move_selected(&mut self.project, &self.selection, delta);
        }
        if let Some(ref mut cache) = self.transform_pivot_cache {
            cache.pivot = cache.pivot.add(delta);
        }
        match &mut self.tool {
            EditorTool::Move { last_applied, .. } | EditorTool::Drag { last_applied, .. } => {
                *last_applied = Some(target_snapped);
            }
            _ => {}
        }
        self.analysis_dirty = true;
    }

    pub fn place_text_at(&mut self, pos: Coord, text: String, size_um: i32) {
        if text.trim().is_empty() {
            return;
        }
        let side = self.canvas.view_side;
        self.history
            .execute(&mut self.project, "テキスト配置", |p| {
                let uid = p.alloc_uid();
                p.texts.push(BoardText {
                    uid,
                    side,
                    pos,
                    text,
                    size_um,
                    rotation: Rotation::Deg0,
                    color_override: None,
                });
            });
        self.mark_modified();
    }

    pub fn place_via_at(&mut self, pos: Coord) {
        self.history.execute(&mut self.project, "ビア配置", |p| {
            let uid = p.alloc_uid();
            p.vias.push(Via {
                uid,
                pos,
                drill_um: 800,
                pad_um: 1700,
            });
        });
        self.mark_modified();
    }

    pub fn place_pattern_cut_at(&mut self, pos: Coord) {
        let side = self.canvas.view_side;
        self.history
            .execute(&mut self.project, "パターンカット配置", |p| {
                let uid = p.alloc_uid();
                p.pattern_cuts.push(PatternCut {
                    uid,
                    side,
                    pos,
                    size_um: 1200,
                });
            });
        self.mark_modified();
    }

    pub fn commit_paste_at(&mut self, target: Coord, clipboard: &ClipboardData) {
        let delta = target.sub(clipboard.anchor);
        let new_sel = self.history.execute(&mut self.project, "複製・貼付", |p| {
            let mut sel = paste_clipboard(p, clipboard, delta);
            merge_overlapping_wires(p, Some(&mut sel));
            sel
        });
        self.selection = new_sel;
        self.mark_modified();
        self.status_message = "オブジェクトを貼り付けました．".to_string();
    }
}

impl eframe::App for NihiPerfCadApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        // 未保存の変更がある状態でウィンドウを閉じようとしたら必ず保存確認ポップアップを表示
        if ctx.input(|i| i.viewport().close_requested())
            && self.has_unsaved_changes()
            && !self.allowed_to_close
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.dialogs.pending_unsaved = Some(crate::dialogs::PendingUnsavedAction::CloseApp);
        }

        // ウィンドウへの .npcad / .npass ドラッグ＆ドロップ読込（macOS Finder 連携にも便利）
        let dropped_project = ctx.input(|i| {
            i.raw.dropped_files.iter().find_map(|f| {
                let p = f.path.as_ref()?;
                let ext = p.extension()?.to_str()?;
                if ext.eq_ignore_ascii_case("npcad") || ext.eq_ignore_ascii_case("npass") {
                    Some(p.clone())
                } else {
                    None
                }
            })
        });
        if let Some(path) = dropped_project {
            self.request_open_project_path(path);
        }

        if self.settings.theme != self.last_theme {
            apply_theme(ctx, self.settings.theme);
            self.last_theme = self.settings.theme;
        }
        if self.settings.language != self.last_language {
            if let Some(info) = install_fonts_for_language(ctx, self.settings.language) {
                self.logger.info(
                    "Font",
                    format!(
                        "言語変更 ({}) に伴うフォント再読込: {info}",
                        self.settings.language.code()
                    ),
                );
            }
            self.last_language = self.settings.language;
        }

        let lang = self.settings.language;
        let dirty_mark = if self.has_unsaved_changes() { " *" } else { "" };
        let view_label = if self.canvas.mirror_horizontal {
            tr(lang, "side.bottom")
        } else {
            tr(lang, "side.top")
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "NihiPerfCAD - {}{dirty_mark} [{view_label}]",
            self.project.name
        )));

        if self.analysis_dirty {
            self.recompute_analysis();
        }
        self.check_autosave();

        // モーダルやキーキャプチャ中は通常ショートカットを抑止
        if self.active_error.is_none()
            && self.dialogs.pending_unsaved.is_none()
            && self.dialogs.change_component.is_none()
            && self.select_other_popup.is_none()
            && !self.dialogs.settings_open
            && self.dialogs.capturing_key_action.is_none()
            && self.dialogs.text_input.is_none()
            && self.dialogs.custom_board.is_none()
            && self.dialogs.custom_component.is_none()
            && self.dialogs.agent_console.is_none()
        {
            self.handle_global_shortcuts(ctx);
        }

        crate::panels::show_top_bars(self, ctx);
        crate::panels::show_status_bar(self, ctx);

        if !self.library.issues().is_empty() && !self.library_banner_dismissed {
            egui::TopBottomPanel::top("library_issue_banner").show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.colored_label(
                        egui::Color32::from_rgb(245, 158, 11),
                        format!(
                            "⚠ 一部のライブラリ ({} 件) に不具合があるためスキップしました（正常なライブラリは使用可能です）",
                            self.library.issues().len()
                        ),
                    );
                    if ui.button("詳細をログで確認").clicked() {
                        self.settings.window.right_panel_open = true;
                        self.right_tab = RightTab::Logs;
                    }
                    if ui.button("閉じる").clicked() {
                        self.library_banner_dismissed = true;
                    }
                });
            });
        }

        if self.settings.window.left_panel_open {
            let panel = egui::SidePanel::left("left_palette_panel")
                .resizable(true)
                .default_width(self.settings.window.left_panel_width)
                .width_range(190.0..=520.0)
                .show(ctx, |ui| {
                    crate::panels::show_left_panel(self, ctx, ui);
                });
            self.settings.window.left_panel_width = panel.response.rect.width();
        }

        if self.settings.window.right_panel_open {
            let panel = egui::SidePanel::right("right_inspector_panel")
                .resizable(true)
                .default_width(self.settings.window.right_panel_width)
                .width_range(210.0..=560.0)
                .show(ctx, |ui| {
                    crate::panels::show_right_panel(self, ui);
                });
            self.settings.window.right_panel_width = panel.response.rect.width();
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                crate::canvas::show_canvas(self, ctx, ui);
            });

        crate::dialogs::show_dialogs(self, ctx);
        crate::viewer3d::show_3d_viewer_window(self, ctx);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_settings_safely();
        self.logger.info("App", "NihiPerfCAD を正常終了しました．");
    }
}

impl NihiPerfCadApp {
    pub fn open_custom_board_dialog(&mut self) {
        self.dialogs.custom_board = Some(CustomBoardDialogState::default());
    }

    pub fn open_custom_component_dialog(&mut self) {
        self.dialogs.custom_component = Some(CustomComponentDialogState::default());
    }

    pub fn open_kicad_import_dialog(&mut self) {
        self.dialogs.kicad_import = Some(KicadImportDialogState::default());
    }

    pub fn open_export_dialog(&mut self) {
        let side_mode = match self.canvas.view_side {
            Side::Top => ExportSideMode::TopOnly,
            Side::Bottom => ExportSideMode::BottomOnly,
        };
        let opts = ExportOptions {
            side_mode,
            view_side: self.canvas.view_side,
            mirror_horizontal: self.canvas.mirror_horizontal,
            ..Default::default()
        };
        self.dialogs.export = Some(ExportDialogState {
            tab: ExportTab::TwoD,
            options: opts,
            options_3d: Export3DOptions::default(),
        });
    }

    pub fn open_export_dialog_3d(&mut self) {
        let side_mode = match self.canvas.view_side {
            Side::Top => ExportSideMode::TopOnly,
            Side::Bottom => ExportSideMode::BottomOnly,
        };
        let opts = ExportOptions {
            side_mode,
            view_side: self.canvas.view_side,
            mirror_horizontal: self.canvas.mirror_horizontal,
            ..Default::default()
        };
        self.dialogs.export = Some(ExportDialogState {
            tab: ExportTab::ThreeD,
            options: opts,
            options_3d: Export3DOptions::default(),
        });
    }

    pub fn open_text_dialog(&mut self, pos: Coord) {
        self.dialogs.text_input = Some(TextDialogState {
            pos,
            text: String::new(),
            size_um: 2000,
        });
    }

    pub fn open_agent_console_dialog(&mut self) {
        let sample = agent_api_schema_doc()
            .get("sample_batch")
            .and_then(|v| serde_json::to_string_pretty(v).ok())
            .unwrap_or_else(|| "[]".to_string());
        self.dialogs.agent_console = Some(AgentConsoleDialogState {
            input_json: sample,
            output_json: String::new(),
        });
    }
}

/// 保存ダイアログで拡張子が省略された場合（macOS NSSavePanel 等）に既定拡張子を補完する
fn ensure_default_extension(path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().is_none() {
        path.with_extension(ext)
    } else {
        path
    }
}

/// フォルダまたはファイルを各OSの標準アプリケーションで開く（Windows / macOS / Linux 対応）
fn open_path_with_system(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(target_os = "windows")]
    {
        if path.is_dir() {
            std::process::Command::new("explorer").arg(path).spawn()?;
        } else {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", &path.to_string_lossy()])
                .spawn()?;
        }
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn()?;
        Ok(())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn()?;
        Ok(())
    }
}
