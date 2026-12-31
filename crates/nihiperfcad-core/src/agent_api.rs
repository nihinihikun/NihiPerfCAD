use crate::command::{CommandHistory, drag_move_selected, move_selected};
use crate::config::{AppSettings, RootPaths, atomic_write_text};
use crate::error::{AppError, AppLogger, AppResult};
use crate::export::{
    BoardFlipEdge, BottomFlipMode, DualSideLayout, ExportOptions, ExportSideMode,
    export_exact_scale_pdf, export_png_file, export_svg_file,
};
use crate::export3d::{Export3DFormat, Export3DOptions, export_3d_file};
use crate::i18n::{Language, translate_category};
use crate::io::{export_bom_csv, load_project, save_project};
use crate::library::LibraryManager;
use crate::model::{
    BoardDef, BoardText, Coord, EntityId, PatternCut, PlacedComponent, Project, Rotation, Side,
    Via, Wire, WireKind,
};
use crate::netlist::{
    DrcSeverity, NetAnalysis, analyze_project, auto_map_netlist, export_kicad_netlist,
    parse_kicad_netlist,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::path::PathBuf;

/// AI・自動化スクリプトが座標を指定するための柔軟な表現．
/// - マイクロメートル配列: `[14410, 12070]`
/// - グリッド行列指定: `{ "grid": "E4" }`
/// - 配置済み部品ピン参照: `{ "pin": "U1.3" }`
/// - ミリメートル指定: `{ "mm": [14.41, 12.07] }`
/// - 基準点からのオフセット: `{ "offset": { "from": { "pin": "U1.1" }, "dx_pitch": -2, "dy_pitch": 0 } }`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum PointSpec {
    Um([i32; 2]),
    Named(NamedPoint),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NamedPoint {
    Grid(String),
    Pin(String),
    Mm([f64; 2]),
    Um([i32; 2]),
    Offset {
        from: Box<PointSpec>,
        #[serde(default)]
        dx_pitch: i32,
        #[serde(default)]
        dy_pitch: i32,
        #[serde(default)]
        dx_um: i32,
        #[serde(default)]
        dy_um: i32,
    },
}

/// AI・自動化向けの構造化コマンド定義（GUI非依存・決定論的実行）
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum AgentCommand {
    /// 利用可能な基板ライブラリ一覧を取得
    ListBoards,
    /// 利用可能な部品ライブラリ一覧を取得（カテゴリ絞り込み任意）
    ListComponents {
        #[serde(default)]
        category: Option<String>,
    },
    /// 新規プロジェクトを作成
    NewProject { name: String, board_id: String },
    /// 現在のプロジェクトの基板を切り替え
    SwitchBoard { board_id: String },
    /// 基板自体を90度回転（部品・配線も一緒に回転するか選択可）
    RotateBoard {
        #[serde(default = "default_true_api")]
        cw: bool,
        #[serde(default = "default_true_api")]
        rotate_contents: bool,
    },
    /// プロジェクトファイル (.npass) を読み込み（基準ルートからの相対パス優先）
    LoadProject { path: String },
    /// プロジェクトファイル (.npass) をアトミック保存
    SaveProject { path: String },
    /// 部品を配置（グリッド名・ピン参照・可変スパン終点に対応）
    PlaceComponent {
        component_id: String,
        pos: PointSpec,
        #[serde(default)]
        span_end: Option<PointSpec>,
        #[serde(default)]
        ref_des: Option<String>,
        #[serde(default)]
        value: Option<String>,
        #[serde(default)]
        side: Option<Side>,
        #[serde(default)]
        rotation: Option<Rotation>,
        #[serde(default)]
        mirrored: Option<bool>,
        /// パラメトリック部品（ピンヘッダ・ピンソケット等）の列数 (1 or 2)
        #[serde(default)]
        rows: Option<usize>,
        /// パラメトリック部品の1列あたりピン数 (1..=40)
        #[serde(default)]
        cols: Option<usize>,
        /// 自由配置モード（false=既定：基板穴スナップ，true：穴の間等へ自由配置可）
        #[serde(default)]
        free_placement: Option<bool>,
        #[serde(default)]
        notes: Option<String>,
    },
    /// 配置済み部品の属性・面・向き・リード伸縮・ピン数を更新
    UpdateComponent {
        ref_des: String,
        #[serde(default)]
        new_ref_des: Option<String>,
        #[serde(default)]
        value: Option<String>,
        #[serde(default)]
        side: Option<Side>,
        #[serde(default)]
        rotation: Option<Rotation>,
        #[serde(default)]
        mirrored: Option<bool>,
        #[serde(default)]
        pos: Option<PointSpec>,
        #[serde(default)]
        span_end: Option<PointSpec>,
        #[serde(default)]
        rows: Option<usize>,
        #[serde(default)]
        cols: Option<usize>,
        #[serde(default)]
        free_placement: Option<bool>,
        #[serde(default)]
        notes: Option<String>,
    },
    /// 配置済み部品を移動またはドラッグ移動（配線追従）
    MoveComponent {
        ref_des: String,
        #[serde(default)]
        to: Option<PointSpec>,
        #[serde(default)]
        delta_pitch: Option<[i32; 2]>,
        #[serde(default)]
        delta_um: Option<[i32; 2]>,
        #[serde(default)]
        drag_wires: bool,
    },
    /// 配置済み部品を削除
    DeleteComponent { ref_des: String },
    /// 配線を1本追加（ピン参照・グリッド名混在可）
    AddWire {
        side: Side,
        kind: WireKind,
        points: Vec<PointSpec>,
        #[serde(default)]
        width_um: Option<i32>,
        #[serde(default)]
        net_name: Option<String>,
        #[serde(default)]
        color_override: Option<[u8; 4]>,
        #[serde(default)]
        free_placement: Option<bool>,
    },
    /// 配線の太さ・種別・自由配置等を更新
    UpdateWire {
        uid: u64,
        #[serde(default)]
        side: Option<Side>,
        #[serde(default)]
        kind: Option<WireKind>,
        #[serde(default)]
        width_um: Option<i32>,
        #[serde(default)]
        net_name: Option<String>,
        #[serde(default)]
        free_placement: Option<bool>,
    },
    /// 配線をUID指定で削除
    DeleteWire { uid: u64 },
    /// ビアを配置
    AddVia { pos: PointSpec },
    /// パターンカットを配置
    AddPatternCut { side: Side, pos: PointSpec },
    /// テキスト注釈を配置
    AddText {
        side: Side,
        pos: PointSpec,
        text: String,
        #[serde(default)]
        size_um: Option<i32>,
    },
    /// 直前の操作をUndo
    Undo,
    /// 直前のUndoをRedo
    Redo,
    /// 電気的接続解析・ネット一覧・ラッツネスト・DRCチェック結果を返す
    Analyze,
    /// プロジェクトの完全状態（部品と解決済み全ピン座標・配線・基板情報）を返す
    InspectProject,
    /// KiCad ネットリスト (.net) を読み込み自動マッピング
    ImportKicadNetlist { path: String },
    /// KiCad 互換ネットリスト (.net) を出力
    ExportKicadNetlist { path: String },
    /// SVG出力
    ExportSvg {
        path: String,
        #[serde(default)]
        side_mode: Option<ExportSideMode>,
        #[serde(default)]
        view_side: Option<Side>,
        #[serde(default)]
        flip_edge: Option<BoardFlipEdge>,
        #[serde(default)]
        dual_layout: Option<DualSideLayout>,
        #[serde(default)]
        bottom_flip: Option<BottomFlipMode>,
        #[serde(default)]
        mirror_horizontal: Option<bool>,
        #[serde(default)]
        mirror_vertical: Option<bool>,
        #[serde(default)]
        show_opposite_side: Option<bool>,
        #[serde(default)]
        show_wires: Option<bool>,
        #[serde(default)]
        show_components: Option<bool>,
    },
    /// PNG出力
    ExportPng {
        path: String,
        #[serde(default)]
        side_mode: Option<ExportSideMode>,
        #[serde(default)]
        view_side: Option<Side>,
        #[serde(default)]
        flip_edge: Option<BoardFlipEdge>,
        #[serde(default)]
        dual_layout: Option<DualSideLayout>,
        #[serde(default)]
        bottom_flip: Option<BottomFlipMode>,
        #[serde(default)]
        mirror_horizontal: Option<bool>,
        #[serde(default)]
        mirror_vertical: Option<bool>,
        #[serde(default)]
        show_opposite_side: Option<bool>,
        #[serde(default)]
        dpi: Option<u32>,
    },
    /// 実寸(1:1) PDF出力
    ExportPdf {
        path: String,
        #[serde(default)]
        side_mode: Option<ExportSideMode>,
        #[serde(default)]
        view_side: Option<Side>,
        #[serde(default)]
        flip_edge: Option<BoardFlipEdge>,
        #[serde(default)]
        dual_layout: Option<DualSideLayout>,
        #[serde(default)]
        bottom_flip: Option<BottomFlipMode>,
        #[serde(default)]
        mirror_horizontal: Option<bool>,
        #[serde(default)]
        mirror_vertical: Option<bool>,
        #[serde(default)]
        show_opposite_side: Option<bool>,
        #[serde(default)]
        pdf_a4_centered: Option<bool>,
    },
    /// BOM (CSV) 出力
    ExportBom { path: String },
    /// 3D モデル出力 (glb / obj / stl / wrl)
    #[serde(rename = "export_3d", alias = "export3d")]
    Export3d {
        path: String,
        #[serde(default)]
        format: Option<Export3DFormat>,
        #[serde(default)]
        board_thickness_mm: Option<f32>,
        #[serde(default)]
        include_components: Option<bool>,
        #[serde(default)]
        include_wires: Option<bool>,
        #[serde(default)]
        include_pads: Option<bool>,
        #[serde(default)]
        include_solder_fillets: Option<bool>,
    },
}

/// 各コマンドの実行結果（構造化JSON）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentStepResult {
    pub index: usize,
    pub ok: bool,
    pub op: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<AppError>,
}

/// バッチ実行の統合レポート
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentBatchReport {
    pub ok: bool,
    pub executed: usize,
    pub failed: usize,
    pub drc_errors: usize,
    pub drc_warnings: usize,
    pub steps: Vec<AgentStepResult>,
}

/// GUI・CLI 双方から共通利用できるヘッドレス編集セッション
pub struct HeadlessSession {
    pub roots: RootPaths,
    pub settings: AppSettings,
    pub library: LibraryManager,
    pub project: Project,
    pub history: CommandHistory,
    pub logger: AppLogger,
}

impl HeadlessSession {
    pub fn open(roots: RootPaths) -> AppResult<Self> {
        let mut logger = AppLogger::new(Some(roots.log_file_path()));
        let (settings, _) = AppSettings::load_or_create(&roots.setting_path())
            .unwrap_or_else(|_| (AppSettings::default(), None));
        let library = LibraryManager::load_from_root(&roots, &mut logger);
        let board = library.default_board();
        let project = Project::new("headless_project", board);
        Ok(Self {
            roots,
            settings,
            library,
            project,
            history: CommandHistory::default(),
            logger,
        })
    }

    pub fn current_board(&self) -> BoardDef {
        resolve_board(&self.project, &self.library)
    }

    /// 単一コマンドを実行して結果JSONを返す
    pub fn execute_one(&mut self, cmd: AgentCommand) -> AppResult<(String, Option<Value>)> {
        execute_command_on_state(
            &self.roots,
            &self.settings,
            &self.library,
            &mut self.project,
            &mut self.history,
            cmd,
        )
    }

    /// 複数コマンドを順次実行し，構造化レポートを返す
    pub fn execute_batch(
        &mut self,
        commands: Vec<AgentCommand>,
        stop_on_error: bool,
    ) -> AgentBatchReport {
        execute_batch_on_state(
            &self.roots,
            &self.settings,
            &self.library,
            &mut self.project,
            &mut self.history,
            commands,
            stop_on_error,
        )
    }
}

/// 既存の GUI 状態またはヘッドレス状態に対してコマンドバッチを直接実行する共通入口
pub fn execute_batch_on_state(
    roots: &RootPaths,
    settings: &AppSettings,
    library: &LibraryManager,
    project: &mut Project,
    history: &mut CommandHistory,
    commands: Vec<AgentCommand>,
    stop_on_error: bool,
) -> AgentBatchReport {
    let mut steps = Vec::with_capacity(commands.len());
    let mut failed = 0;

    for (idx, cmd) in commands.into_iter().enumerate() {
        let op_name = command_op_name(&cmd).to_string();
        match execute_command_on_state(roots, settings, library, project, history, cmd) {
            Ok((message, data)) => {
                steps.push(AgentStepResult {
                    index: idx,
                    ok: true,
                    op: op_name,
                    message,
                    data,
                    error: None,
                });
            }
            Err(err) => {
                failed += 1;
                steps.push(AgentStepResult {
                    index: idx,
                    ok: false,
                    op: op_name,
                    message: err.title.clone(),
                    data: None,
                    error: Some(err),
                });
                if stop_on_error {
                    break;
                }
            }
        }
    }

    let board = resolve_board(project, library);
    let analysis = analyze_project(project, &board, library);

    AgentBatchReport {
        ok: failed == 0,
        executed: steps.len(),
        failed,
        drc_errors: analysis.error_count(),
        drc_warnings: analysis.warning_count(),
        steps,
    }
}

/// 単一コマンドのディスパッチ処理
pub fn execute_command_on_state(
    roots: &RootPaths,
    settings: &AppSettings,
    library: &LibraryManager,
    project: &mut Project,
    history: &mut CommandHistory,
    cmd: AgentCommand,
) -> AppResult<(String, Option<Value>)> {
    match cmd {
        AgentCommand::ListBoards => {
            let list: Vec<Value> = library
                .boards()
                .iter()
                .map(|b| {
                    let bounds = b.def.outline.bounds();
                    let grid_info = b.def.hole_grids.first().map(|g| {
                        json!({
                            "cols": g.cols,
                            "rows": g.rows,
                            "origin_um": [g.origin_x_um, g.origin_y_um],
                            "pitch_um": [g.pitch_x_um, g.pitch_y_um]
                        })
                    });
                    json!({
                        "id": b.def.id,
                        "name": b.def.name,
                        "name_i18n": b.def.name_i18n,
                        "board_type": b.def.board_type,
                        "size_mm": [bounds.width() as f64 / 1000.0, bounds.height() as f64 / 1000.0],
                        "pitch_um": [b.def.pitch_x_um, b.def.pitch_y_um],
                        "hole_count": b.def.resolved_holes().len(),
                        "prewire_count": b.def.prewires.len(),
                        "primary_grid": grid_info,
                    })
                })
                .collect();
            Ok((
                format!("基板ライブラリ {} 件を取得しました", list.len()),
                Some(json!({ "boards": list })),
            ))
        }

        AgentCommand::ListComponents { category } => {
            let list: Vec<Value> = library
                .components()
                .iter()
                .filter(|c| {
                    category.as_deref().is_none_or(|cat| {
                        let q = cat.trim().to_ascii_lowercase();
                        let raw_l = c.def.category.to_ascii_lowercase();
                        let en_l =
                            translate_category(Language::En, &c.def.category).to_ascii_lowercase();
                        let ja_l =
                            translate_category(Language::Ja, &c.def.category).to_ascii_lowercase();
                        raw_l == q
                            || raw_l.contains(&q)
                            || en_l == q
                            || en_l.contains(&q)
                            || ja_l == q
                            || ja_l.contains(&q)
                    })
                })
                .map(|c| {
                    let eff = c.def.materialize(None, None);
                    let pins: Vec<Value> = eff
                        .pins
                        .iter()
                        .map(|p| {
                            json!({
                                "number": p.number,
                                "name": p.name,
                                "local_pos_um": [p.pos.x, p.pos.y]
                            })
                        })
                        .collect();
                    json!({
                        "id": c.def.id,
                        "name": c.def.name,
                        "name_i18n": c.def.name_i18n,
                        "category": c.def.category,
                        "ref_prefix": c.def.ref_prefix,
                        "default_value": eff.default_value,
                        "variable_span": c.def.variable_span,
                        "parametric": c.def.parametric,
                        "default_span_um": c.def.default_span_um,
                        "min_span_um": c.def.min_span_um,
                        "pins": pins,
                    })
                })
                .collect();
            Ok((
                format!("部品ライブラリ {} 件を取得しました", list.len()),
                Some(json!({ "components": list })),
            ))
        }

        AgentCommand::NewProject { name, board_id } => {
            let board = library.get_board(&board_id).cloned().ok_or_else(|| {
                AppError::new(
                    "API_BOARD_NOT_FOUND",
                    "指定された基板IDがライブラリに見つかりません",
                    board_id.clone(),
                )
            })?;
            *project = Project::new(name.clone(), board);
            history.clear();
            Ok((
                format!("新規プロジェクト '{name}' (基板: {board_id}) を作成しました"),
                Some(json!({ "name": name, "board_id": board_id })),
            ))
        }

        AgentCommand::SwitchBoard { board_id } => {
            let board = library.get_board(&board_id).cloned().ok_or_else(|| {
                AppError::new(
                    "API_BOARD_NOT_FOUND",
                    "指定された基板IDがライブラリに見つかりません",
                    board_id.clone(),
                )
            })?;
            history.execute(project, "AI: 基板変更", |p| {
                p.board_id = board.id.clone();
                p.board_snapshot = Some(board);
            });
            Ok((format!("基板を '{board_id}' へ変更しました"), None))
        }

        AgentCommand::RotateBoard {
            cw,
            rotate_contents,
        } => {
            let cur = resolve_board(project, library);
            history.execute(project, "AI: 基板回転", |p| {
                p.rotate_board(&cur, cw, rotate_contents);
            });
            let new_b = resolve_board(project, library);
            let bb = new_b.outline.bounds();
            Ok((
                format!(
                    "基板を{}90°回転しました (部品・配線連動: {}, 新サイズ: {:.1}x{:.1}mm)",
                    if cw { "右" } else { "左" },
                    rotate_contents,
                    bb.width() as f64 / 1000.0,
                    bb.height() as f64 / 1000.0
                ),
                Some(json!({
                    "size_mm": [bb.width() as f64 / 1000.0, bb.height() as f64 / 1000.0],
                    "rotate_contents": rotate_contents,
                })),
            ))
        }

        AgentCommand::LoadProject { path } => {
            let resolved = roots.resolve_user_path(&path);
            let (loaded, notice) = load_project(&resolved)?;
            *project = loaded;
            history.clear();
            Ok((
                notice.unwrap_or_else(|| format!("プロジェクトを読み込みました: {path}")),
                Some(json!({ "path": resolved.display().to_string(), "name": project.name })),
            ))
        }

        AgentCommand::SaveProject { path } => {
            let resolved = roots.resolve_user_path(&path);
            project.board_snapshot = Some(resolve_board(project, library));
            save_project(&resolved, project)?;
            history.mark_saved();
            Ok((
                format!("プロジェクトを保存しました: {}", resolved.display()),
                Some(json!({ "path": resolved.display().to_string() })),
            ))
        }

        AgentCommand::PlaceComponent {
            component_id,
            pos,
            span_end,
            ref_des,
            value,
            side,
            rotation,
            mirrored,
            rows,
            cols,
            free_placement,
            notes,
        } => {
            let def = library
                .get_component(&component_id)
                .cloned()
                .ok_or_else(|| {
                    AppError::new(
                        "API_COMP_NOT_FOUND",
                        "指定された部品IDがライブラリに見つかりません",
                        component_id.clone(),
                    )
                })?;
            let board = resolve_board(project, library);
            let resolved_pos = resolve_point(&pos, project, &board, library)?;
            let rot = rotation.unwrap_or(Rotation::Deg0);
            let (param_rows, param_cols) = if let Some(spec) = &def.parametric {
                let (dr, dc) = spec.default_dims();
                let max_r = if spec.allow_dual_row() { 2 } else { 1 };
                (
                    Some(rows.unwrap_or(dr).clamp(1, max_r)),
                    Some(cols.unwrap_or(dc).clamp(1, 40)),
                )
            } else {
                (None, None)
            };
            let eff_def = def.materialize(param_rows, param_cols);
            let resolved_span_end = if let Some(se) = span_end {
                Some(resolve_point(&se, project, &board, library)?)
            } else if eff_def.variable_span {
                Some(resolved_pos.add(Coord::new(eff_def.default_span_um, 0).rotate_cw(rot)))
            } else {
                None
            };

            let final_ref = ref_des.unwrap_or_else(|| project.next_ref_des(&def.ref_prefix));
            let final_val = value.unwrap_or_else(|| eff_def.default_value.clone());
            let final_side = side.unwrap_or(Side::Top);
            let final_mirror = mirrored.unwrap_or(false);
            let final_notes = notes.unwrap_or_default();

            let uid = history.execute(project, format!("AI: 部品 {final_ref} を配置"), |p| {
                let uid = p.alloc_uid();
                p.components.push(PlacedComponent {
                    uid,
                    component_id: def.id.clone(),
                    ref_des: final_ref.clone(),
                    value: final_val.clone(),
                    side: final_side,
                    pos: resolved_pos,
                    rotation: rot,
                    mirrored: final_mirror,
                    span_end: resolved_span_end,
                    param_rows,
                    param_cols,
                    free_placement: free_placement.unwrap_or(false),
                    label_offset: Coord::ZERO,
                    show_label: true,
                    notes: final_notes,
                    snapshot: Some(def.clone()),
                });
                uid
            });

            let placed = project.components.iter().find(|c| c.uid == uid).unwrap();
            let pins_json: Vec<Value> = placed
                .world_pins(&def)
                .into_iter()
                .map(|(num, name, wp)| {
                    json!({
                        "number": num,
                        "name": name,
                        "pos_um": [wp.x, wp.y],
                        "grid": board.coord_to_grid_label(wp),
                    })
                })
                .collect();

            Ok((
                format!("部品 {final_ref} ({component_id}) を配置しました"),
                Some(json!({
                    "uid": uid,
                    "ref_des": final_ref,
                    "pos_um": [resolved_pos.x, resolved_pos.y],
                    "span_end_um": resolved_span_end.map(|c| [c.x, c.y]),
                    "pins": pins_json,
                })),
            ))
        }

        AgentCommand::UpdateComponent {
            ref_des,
            new_ref_des,
            value,
            side,
            rotation,
            mirrored,
            pos,
            span_end,
            rows,
            cols,
            free_placement,
            notes,
        } => {
            let board = resolve_board(project, library);
            let resolved_pos = match pos {
                Some(p) => Some(resolve_point(&p, project, &board, library)?),
                None => None,
            };
            let resolved_span_end = match span_end {
                Some(p) => Some(resolve_point(&p, project, &board, library)?),
                None => None,
            };

            let exists = project.components.iter().any(|c| c.ref_des == ref_des);
            if !exists {
                return Err(AppError::new(
                    "API_REF_NOT_FOUND",
                    "指定された参照記号の部品が見つかりません",
                    ref_des,
                ));
            }
            history.execute(project, format!("AI: 部品 {ref_des} を更新"), |p| {
                if let Some(c) = p.components.iter_mut().find(|c| c.ref_des == ref_des) {
                    if let Some(nr) = new_ref_des {
                        c.ref_des = nr;
                    }
                    if let Some(v) = value {
                        c.value = v;
                    }
                    if let Some(s) = side {
                        c.side = s;
                    }
                    if let Some(r) = rotation {
                        c.rotation = r;
                    }
                    if let Some(m) = mirrored {
                        c.mirrored = m;
                    }
                    if let Some(np) = resolved_pos {
                        c.pos = np;
                    }
                    if let Some(se) = resolved_span_end {
                        c.span_end = Some(se);
                    }
                    if let Some(r) = rows {
                        c.param_rows = Some(r.clamp(1, 2));
                    }
                    if let Some(cl) = cols {
                        c.param_cols = Some(cl.clamp(1, 40));
                    }
                    if let Some(fp) = free_placement {
                        c.free_placement = fp;
                    }
                    if let Some(nt) = notes {
                        c.notes = nt;
                    }
                }
            });
            Ok((format!("部品 {ref_des} を更新しました"), None))
        }

        AgentCommand::MoveComponent {
            ref_des,
            to,
            delta_pitch,
            delta_um,
            drag_wires,
        } => {
            let board = resolve_board(project, library);
            let (uid, cur_pos) = project
                .components
                .iter()
                .find(|c| c.ref_des == ref_des)
                .map(|c| (c.uid, c.pos))
                .ok_or_else(|| {
                    AppError::new(
                        "API_REF_NOT_FOUND",
                        "指定された参照記号の部品が見つかりません",
                        ref_des.clone(),
                    )
                })?;

            let delta = if let Some(target_spec) = to {
                let target = resolve_point(&target_spec, project, &board, library)?;
                target.sub(cur_pos)
            } else if let Some([px, py]) = delta_pitch {
                Coord::new(px * board.pitch_x_um, py * board.pitch_y_um)
            } else if let Some([dx, dy]) = delta_um {
                Coord::new(dx, dy)
            } else {
                Coord::ZERO
            };

            let mut sel = HashSet::new();
            sel.insert(EntityId::Component(uid));
            let label = if drag_wires {
                format!("AI: 部品 {ref_des} をドラッグ移動")
            } else {
                format!("AI: 部品 {ref_des} を移動")
            };
            history.execute(project, label, |p| {
                if drag_wires {
                    drag_move_selected(p, library, &sel, delta);
                } else {
                    move_selected(p, &sel, delta);
                }
            });
            Ok((
                format!(
                    "部品 {ref_des} を移動しました (delta_um=[{}, {}])",
                    delta.x, delta.y
                ),
                None,
            ))
        }

        AgentCommand::DeleteComponent { ref_des } => {
            let before = project.components.len();
            history.execute(project, format!("AI: 部品 {ref_des} を削除"), |p| {
                p.components.retain(|c| c.ref_des != ref_des);
            });
            if project.components.len() == before {
                return Err(AppError::new(
                    "API_REF_NOT_FOUND",
                    "削除対象の部品が見つかりません",
                    ref_des,
                ));
            }
            Ok((format!("部品 {ref_des} を削除しました"), None))
        }

        AgentCommand::AddWire {
            side,
            kind,
            points,
            width_um,
            net_name,
            color_override,
            free_placement,
        } => {
            if points.len() < 2 {
                return Err(AppError::new(
                    "API_WIRE_POINTS",
                    "配線には2点以上の座標が必要です",
                    format!("指定点数: {}", points.len()),
                ));
            }
            let board = resolve_board(project, library);
            let mut resolved_pts = Vec::with_capacity(points.len());
            for ps in &points {
                resolved_pts.push(resolve_point(ps, project, &board, library)?);
            }
            let width = width_um
                .unwrap_or(settings.default_wire_width_um)
                .clamp(100, 3000);
            let uid = history.execute(project, "AI: 配線を追加", |p| {
                let uid = p.alloc_uid();
                p.wires.push(Wire {
                    uid,
                    side,
                    kind,
                    points: resolved_pts.clone(),
                    width_um: width,
                    color_override,
                    net_name,
                    free_placement: free_placement.unwrap_or(false),
                });
                uid
            });
            let pts_out: Vec<[i32; 2]> = resolved_pts.iter().map(|c| [c.x, c.y]).collect();
            Ok((
                format!(
                    "配線 #{uid} ({} {} / {:.2}mm) を追加しました",
                    side.label_ja(),
                    kind.label_ja(),
                    width as f64 / 1000.0
                ),
                Some(json!({ "uid": uid, "width_um": width, "points_um": pts_out })),
            ))
        }

        AgentCommand::UpdateWire {
            uid,
            side,
            kind,
            width_um,
            net_name,
            free_placement,
        } => {
            if !project.wires.iter().any(|w| w.uid == uid) {
                return Err(AppError::new(
                    "API_WIRE_NOT_FOUND",
                    "更新対象の配線UIDが見つかりません",
                    uid.to_string(),
                ));
            }
            history.execute(project, format!("AI: 配線 #{uid} を更新"), |p| {
                if let Some(w) = p.wires.iter_mut().find(|w| w.uid == uid) {
                    if let Some(s) = side {
                        w.side = s;
                    }
                    if let Some(k) = kind {
                        w.kind = k;
                    }
                    if let Some(wu) = width_um {
                        w.width_um = wu.clamp(100, 3000);
                    }
                    if let Some(nn) = net_name {
                        w.net_name = if nn.trim().is_empty() { None } else { Some(nn) };
                    }
                    if let Some(fp) = free_placement {
                        w.free_placement = fp;
                    }
                }
            });
            Ok((format!("配線 #{uid} を更新しました"), None))
        }

        AgentCommand::DeleteWire { uid } => {
            let before = project.wires.len();
            history.execute(project, format!("AI: 配線 #{uid} を削除"), |p| {
                p.wires.retain(|w| w.uid != uid);
            });
            if project.wires.len() == before {
                return Err(AppError::new(
                    "API_WIRE_NOT_FOUND",
                    "削除対象の配線UIDが見つかりません",
                    uid.to_string(),
                ));
            }
            Ok((format!("配線 #{uid} を削除しました"), None))
        }

        AgentCommand::AddVia { pos } => {
            let board = resolve_board(project, library);
            let p = resolve_point(&pos, project, &board, library)?;
            let uid = history.execute(project, "AI: ビア配置", |pr| {
                let uid = pr.alloc_uid();
                pr.vias.push(Via {
                    uid,
                    pos: p,
                    drill_um: 800,
                    pad_um: 1700,
                });
                uid
            });
            Ok((
                format!("ビア #{uid} を配置しました"),
                Some(json!({ "uid": uid, "pos_um": [p.x, p.y] })),
            ))
        }

        AgentCommand::AddPatternCut { side, pos } => {
            let board = resolve_board(project, library);
            let p = resolve_point(&pos, project, &board, library)?;
            let uid = history.execute(project, "AI: パターンカット配置", |pr| {
                let uid = pr.alloc_uid();
                pr.pattern_cuts.push(PatternCut {
                    uid,
                    side,
                    pos: p,
                    size_um: 1200,
                });
                uid
            });
            Ok((
                format!("パターンカット #{uid} を配置しました"),
                Some(json!({ "uid": uid, "pos_um": [p.x, p.y] })),
            ))
        }

        AgentCommand::AddText {
            side,
            pos,
            text,
            size_um,
        } => {
            let board = resolve_board(project, library);
            let p = resolve_point(&pos, project, &board, library)?;
            let uid = history.execute(project, "AI: テキスト配置", |pr| {
                let uid = pr.alloc_uid();
                pr.texts.push(BoardText {
                    uid,
                    side,
                    pos: p,
                    text,
                    size_um: size_um.unwrap_or(1800),
                    rotation: Rotation::Deg0,
                    color_override: None,
                });
                uid
            });
            Ok((
                format!("テキスト #{uid} を配置しました"),
                Some(json!({ "uid": uid, "pos_um": [p.x, p.y] })),
            ))
        }

        AgentCommand::Undo => {
            let lbl = history
                .undo(project)
                .unwrap_or_else(|| "Undo可能な履歴はありません".to_string());
            Ok((format!("Undo: {lbl}"), None))
        }

        AgentCommand::Redo => {
            let lbl = history
                .redo(project)
                .unwrap_or_else(|| "Redo可能な履歴はありません".to_string());
            Ok((format!("Redo: {lbl}"), None))
        }

        AgentCommand::Analyze => {
            let board = resolve_board(project, library);
            let analysis = analyze_project(project, &board, library);
            Ok((
                format!(
                    "解析完了: ネット {} 件，DRCエラー {} 件，DRC警告 {} 件",
                    analysis.nets.len(),
                    analysis.error_count(),
                    analysis.warning_count()
                ),
                Some(analysis_to_json(&analysis, &board)),
            ))
        }

        AgentCommand::InspectProject => {
            let board = resolve_board(project, library);
            let analysis = analyze_project(project, &board, library);
            let data = inspect_project_json(project, &board, library, &analysis);
            Ok((
                format!(
                    "プロジェクト '{}' (部品 {}, 配線 {}, ビア {})",
                    project.name,
                    project.components.len(),
                    project.wires.len(),
                    project.vias.len()
                ),
                Some(data),
            ))
        }

        AgentCommand::ImportKicadNetlist { path } => {
            let resolved = roots.resolve_user_path(&path);
            let raw = std::fs::read_to_string(&resolved).map_err(|e| {
                AppError::io("API_NET_READ", "KiCadネットリスト読込失敗", &resolved, &e)
            })?;
            let src = resolved
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("imported.net");
            let mut nl = parse_kicad_netlist(&raw, src)?;
            auto_map_netlist(&mut nl, library);
            let count_c = nl.components.len();
            let count_n = nl.nets.len();
            history.execute(project, "AI: KiCadネットリスト取込", |p| {
                p.imported_netlist = Some(nl);
            });
            Ok((
                format!("KiCadネットリストを読み込みました (部品 {count_c}, ネット {count_n})"),
                Some(json!({ "components": count_c, "nets": count_n })),
            ))
        }

        AgentCommand::ExportKicadNetlist { path } => {
            let resolved = roots.resolve_user_path(&path);
            let board = resolve_board(project, library);
            let analysis = analyze_project(project, &board, library);
            let text = export_kicad_netlist(project, &board, library, &analysis);
            atomic_write_text(&resolved, &text)?;
            Ok((
                format!("KiCadネットリストを出力しました: {}", resolved.display()),
                Some(json!({ "path": resolved.display().to_string() })),
            ))
        }

        AgentCommand::ExportSvg {
            path,
            side_mode,
            view_side,
            flip_edge,
            dual_layout,
            bottom_flip,
            mirror_horizontal,
            mirror_vertical,
            show_opposite_side,
            show_wires,
            show_components,
        } => {
            let resolved = roots.resolve_user_path(&path);
            let board = resolve_board(project, library);
            let vs = view_side.unwrap_or(Side::Top);
            let sm = side_mode.unwrap_or(match vs {
                Side::Top => ExportSideMode::TopOnly,
                Side::Bottom => ExportSideMode::BottomOnly,
            });
            let opts = ExportOptions {
                side_mode: sm,
                view_side: vs,
                flip_edge: flip_edge.unwrap_or(BoardFlipEdge::RightEdge),
                dual_layout,
                bottom_flip,
                mirror_horizontal: mirror_horizontal.unwrap_or(false),
                mirror_vertical: mirror_vertical.unwrap_or(false),
                show_opposite_side: show_opposite_side.unwrap_or(true),
                show_wires: show_wires.unwrap_or(true),
                show_components: show_components.unwrap_or(true),
                ..Default::default()
            };
            export_svg_file(&resolved, project, &board, library, settings, &opts)?;
            Ok((
                format!("SVGを出力しました: {}", resolved.display()),
                Some(json!({ "path": resolved.display().to_string() })),
            ))
        }

        AgentCommand::ExportPng {
            path,
            side_mode,
            view_side,
            flip_edge,
            dual_layout,
            bottom_flip,
            mirror_horizontal,
            mirror_vertical,
            show_opposite_side,
            dpi,
        } => {
            let resolved = roots.resolve_user_path(&path);
            let board = resolve_board(project, library);
            let vs = view_side.unwrap_or(Side::Top);
            let sm = side_mode.unwrap_or(match vs {
                Side::Top => ExportSideMode::TopOnly,
                Side::Bottom => ExportSideMode::BottomOnly,
            });
            let opts = ExportOptions {
                side_mode: sm,
                view_side: vs,
                flip_edge: flip_edge.unwrap_or(BoardFlipEdge::RightEdge),
                dual_layout,
                bottom_flip,
                mirror_horizontal: mirror_horizontal.unwrap_or(false),
                mirror_vertical: mirror_vertical.unwrap_or(false),
                show_opposite_side: show_opposite_side.unwrap_or(true),
                dpi: dpi.unwrap_or(300),
                ..Default::default()
            };
            export_png_file(&resolved, project, &board, library, settings, &opts)?;
            Ok((
                format!("PNGを出力しました: {}", resolved.display()),
                Some(json!({ "path": resolved.display().to_string() })),
            ))
        }

        AgentCommand::ExportPdf {
            path,
            side_mode,
            view_side,
            flip_edge,
            dual_layout,
            bottom_flip,
            mirror_horizontal,
            mirror_vertical,
            show_opposite_side,
            pdf_a4_centered,
        } => {
            let resolved = roots.resolve_user_path(&path);
            let board = resolve_board(project, library);
            let vs = view_side.unwrap_or(Side::Top);
            let sm = side_mode.unwrap_or(match vs {
                Side::Top => ExportSideMode::TopOnly,
                Side::Bottom => ExportSideMode::BottomOnly,
            });
            let opts = ExportOptions {
                side_mode: sm,
                view_side: vs,
                flip_edge: flip_edge.unwrap_or(BoardFlipEdge::RightEdge),
                dual_layout,
                bottom_flip,
                mirror_horizontal: mirror_horizontal.unwrap_or(false),
                mirror_vertical: mirror_vertical.unwrap_or(false),
                show_opposite_side: show_opposite_side.unwrap_or(true),
                pdf_a4_centered: pdf_a4_centered.unwrap_or(true),
                ..Default::default()
            };
            export_exact_scale_pdf(&resolved, project, &board, library, settings, &opts)?;
            Ok((
                format!("実寸(1:1) PDFを出力しました: {}", resolved.display()),
                Some(json!({ "path": resolved.display().to_string() })),
            ))
        }

        AgentCommand::ExportBom { path } => {
            let resolved = roots.resolve_user_path(&path);
            export_bom_csv(&resolved, project, library)?;
            Ok((
                format!("BOM CSVを出力しました: {}", resolved.display()),
                Some(json!({ "path": resolved.display().to_string() })),
            ))
        }

        AgentCommand::Export3d {
            path,
            format,
            board_thickness_mm,
            include_components,
            include_wires,
            include_pads,
            include_solder_fillets,
        } => {
            let resolved = roots.resolve_user_path(&path);
            let fmt = format.unwrap_or_else(|| {
                match resolved
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase())
                    .as_deref()
                {
                    Some("obj") => Export3DFormat::Obj,
                    Some("stl") => Export3DFormat::Stl,
                    Some("wrl") => Export3DFormat::Wrl,
                    _ => Export3DFormat::Glb,
                }
            });
            let board = resolve_board(project, library);
            let opts = Export3DOptions {
                board_thickness_mm: board_thickness_mm.unwrap_or(1.6),
                include_components: include_components.unwrap_or(true),
                include_wires: include_wires.unwrap_or(true),
                include_pads: include_pads.unwrap_or(true),
                include_solder_fillets: include_solder_fillets.unwrap_or(true),
                ..Default::default()
            };
            let tris = export_3d_file(&resolved, fmt, project, &board, library, settings, &opts)?;
            Ok((
                format!(
                    "3Dモデル ({}) を出力しました ({tris} 三角形): {}",
                    fmt.extension(),
                    resolved.display()
                ),
                Some(json!({
                    "path": resolved.display().to_string(),
                    "format": fmt,
                    "triangles": tris,
                })),
            ))
        }
    }
}

/// 座標指定（グリッド行列ラベル "C5"・ピン参照 "U1.3"・mm・µm・オフセット）を物理µm座標へ解決する
pub fn resolve_point(
    spec: &PointSpec,
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
) -> AppResult<Coord> {
    match spec {
        PointSpec::Um([x, y]) => Ok(Coord::new(*x, *y)),
        PointSpec::Named(named) => match named {
            NamedPoint::Um([x, y]) => Ok(Coord::new(*x, *y)),
            NamedPoint::Mm([x, y]) => Ok(Coord::from_mm(*x, *y)),
            NamedPoint::Grid(label) => parse_grid_label_to_coord(label, board),
            NamedPoint::Pin(pin_ref) => resolve_pin_reference(pin_ref, project, library),
            NamedPoint::Offset {
                from,
                dx_pitch,
                dy_pitch,
                dx_um,
                dy_um,
            } => {
                let base = resolve_point(from, project, board, library)?;
                Ok(base.offset(
                    dx_pitch * board.pitch_x_um + dx_um,
                    dy_pitch * board.pitch_y_um + dy_um,
                ))
            }
        },
    }
}

/// "C5" / "AA12" のような基板行列ラベルを物理µm座標へ変換する
pub fn parse_grid_label_to_coord(label: &str, board: &BoardDef) -> AppResult<Coord> {
    let trimmed = label.trim();
    let letters: String = trimmed
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    let digits: String = trimmed.chars().skip(letters.len()).collect();

    if letters.is_empty() || digits.is_empty() {
        return Err(AppError::new(
            "API_GRID_LABEL",
            "基板グリッド座標の形式が不正です",
            format!("指定値: '{label}'"),
        )
        .with_hint("例: \"A1\", \"E4\", \"AA10\" の形式で指定してください．"));
    }

    let mut col_idx: usize = 0;
    for ch in letters.to_ascii_uppercase().bytes() {
        col_idx = col_idx * 26 + ((ch - b'A') as usize + 1);
    }
    let col = col_idx - 1;
    let row_1based: usize = digits.parse().map_err(|_| {
        AppError::new(
            "API_GRID_ROW",
            "基板グリッド行番号の数値変換に失敗しました",
            format!("指定値: '{label}'"),
        )
    })?;
    if row_1based == 0 {
        return Err(AppError::new(
            "API_GRID_ROW",
            "基板グリッド行番号は 1 以上である必要があります",
            format!("指定値: '{label}'"),
        ));
    }
    let row = row_1based - 1;

    let grid = board.hole_grids.first().ok_or_else(|| {
        AppError::new(
            "API_NO_GRID",
            "現在の基板に格子グリッド定義が存在しません",
            board.id.clone(),
        )
    })?;

    Ok(Coord::new(
        grid.origin_x_um + (col as i32) * grid.pitch_x_um,
        grid.origin_y_um + (row as i32) * grid.pitch_y_um,
    ))
}

/// "U1.3" / "R1.2" のような部品ピン参照を物理µm座標へ解決する
pub fn resolve_pin_reference(
    pin_ref: &str,
    project: &Project,
    library: &LibraryManager,
) -> AppResult<Coord> {
    let Some((ref_des, pin_key)) = pin_ref.trim().split_once('.') else {
        return Err(AppError::new(
            "API_PIN_SYNTAX",
            "ピン参照の形式が不正です",
            format!("指定値: '{pin_ref}'"),
        )
        .with_hint("例: \"U1.3\", \"R1.1\", \"U1.GND\" のように 'RefDes.ピン番号(またはピン名)' で指定してください．"));
    };

    let comp = project
        .components
        .iter()
        .find(|c| c.ref_des.eq_ignore_ascii_case(ref_des))
        .ok_or_else(|| {
            AppError::new(
                "API_PIN_COMP_MISSING",
                "ピン参照で指定された部品が基板上に存在しません",
                format!("部品: {ref_des} (参照: {pin_ref})"),
            )
        })?;

    let def = library
        .get_component(&comp.component_id)
        .or(comp.snapshot.as_ref())
        .ok_or_else(|| {
            AppError::new(
                "API_PIN_DEF_MISSING",
                "部品の定義データを解決できませんでした",
                comp.component_id.clone(),
            )
        })?;

    let pins = comp.world_pins(def);
    // ピン番号優先一致 → ピン名一致
    if let Some((_, _, pos)) = pins
        .iter()
        .find(|(num, _, _)| num.eq_ignore_ascii_case(pin_key))
    {
        return Ok(*pos);
    }
    if let Some((_, _, pos)) = pins
        .iter()
        .find(|(_, name, _)| name.eq_ignore_ascii_case(pin_key))
    {
        return Ok(*pos);
    }

    Err(AppError::new(
        "API_PIN_NOT_FOUND",
        "指定されたピン番号/ピン名が部品内に見つかりません",
        format!("参照: {pin_ref}"),
    ))
}

fn default_true_api() -> bool {
    true
}

fn resolve_board(project: &Project, library: &LibraryManager) -> BoardDef {
    if let Some(s) = &project.board_snapshot {
        return s.clone();
    }
    if let Some(b) = library.get_board(&project.board_id) {
        return b.clone();
    }
    library.default_board()
}

pub fn analysis_to_json(analysis: &NetAnalysis, board: &BoardDef) -> Value {
    let nets: Vec<Value> = analysis
        .nets
        .iter()
        .map(|n| {
            json!({
                "id": n.id,
                "name": n.name,
                "pins": n.pins.iter().map(|p| json!({
                    "ref_des": p.ref_des,
                    "pin": p.pin_number,
                    "pos_um": [p.pos.x, p.pos.y],
                    "grid": board.coord_to_grid_label(p.pos),
                })).collect::<Vec<_>>(),
                "wire_uids": n.wire_uids,
                "via_uids": n.via_uids,
            })
        })
        .collect();
    let drc: Vec<Value> = analysis
        .drc_issues
        .iter()
        .map(|i| {
            json!({
                "severity": match i.severity { DrcSeverity::Error => "error", DrcSeverity::Warning => "warning" },
                "kind": i.kind.label_ja(),
                "message": i.message,
                "pos_um": [i.pos.x, i.pos.y],
                "grid": board.coord_to_grid_label(i.pos),
                "related_uids": i.related_uids,
            })
        })
        .collect();
    let ratsnest: Vec<Value> = analysis
        .ratsnest
        .iter()
        .map(|r| {
            json!({
                "net_name": r.net_name,
                "from_um": [r.from.x, r.from.y],
                "to_um": [r.to.x, r.to.y],
            })
        })
        .collect();

    json!({
        "drc_errors": analysis.error_count(),
        "drc_warnings": analysis.warning_count(),
        "drc_issues": drc,
        "nets": nets,
        "ratsnest": ratsnest,
    })
}

pub fn inspect_project_json(
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    analysis: &NetAnalysis,
) -> Value {
    let comps: Vec<Value> = project
        .components
        .iter()
        .map(|c| {
            let pins = library
                .get_component(&c.component_id)
                .or(c.snapshot.as_ref())
                .map(|def| {
                    c.world_pins(def)
                        .into_iter()
                        .map(|(num, name, wp)| {
                            json!({
                                "number": num,
                                "name": name,
                                "pos_um": [wp.x, wp.y],
                                "grid": board.coord_to_grid_label(wp),
                            })
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            json!({
                "uid": c.uid,
                "ref_des": c.ref_des,
                "component_id": c.component_id,
                "value": c.value,
                "side": c.side,
                "rotation": c.rotation,
                "mirrored": c.mirrored,
                "pos_um": [c.pos.x, c.pos.y],
                "grid": board.coord_to_grid_label(c.pos),
                "span_end_um": c.span_end.map(|e| [e.x, e.y]),
                "span_end_grid": c.span_end.and_then(|e| board.coord_to_grid_label(e)),
                "free_placement": c.free_placement,
                "notes": c.notes,
                "pins": pins,
            })
        })
        .collect();
    let wires: Vec<Value> = project
        .wires
        .iter()
        .map(|w| {
            json!({
                "uid": w.uid,
                "side": w.side,
                "kind": w.kind,
                "width_um": w.width_um,
                "free_placement": w.free_placement,
                "net_name": w.net_name,
                "points_um": w.points.iter().map(|p| [p.x, p.y]).collect::<Vec<_>>(),
                "points_grid": w.points.iter().map(|p| board.coord_to_grid_label(*p)).collect::<Vec<_>>(),
            })
        })
        .collect();

    json!({
        "name": project.name,
        "board": {
            "id": board.id,
            "name": board.name,
            "pitch_um": [board.pitch_x_um, board.pitch_y_um],
            "board_type": board.board_type,
        },
        "components": comps,
        "wires": wires,
        "vias": project.vias,
        "pattern_cuts": project.pattern_cuts,
        "texts": project.texts,
        "analysis": analysis_to_json(analysis, board),
    })
}

/// AIがコマンド仕様を自己参照するためのJSONスキーマ概要・サンプルを返す
pub fn agent_api_schema_doc() -> Value {
    json!({
        "version": "1.0",
        "description": "NihiPerfCAD AI / 自動化向けヘッドレスJSONコマンドAPI",
        "point_spec_examples": [
            { "grid": "E4" },
            { "pin": "U1.3" },
            { "mm": [14.41, 12.07] },
            [14410, 12070],
            { "offset": { "from": { "pin": "U1.1" }, "dx_pitch": -2, "dy_pitch": 0 } }
        ],
        "wire_sides": ["top", "bottom"],
        "wire_kinds": ["tinned", "enamel", "jumper"],
        "rotations": ["deg0", "deg90", "deg180", "deg270"],
        "export_dual_layouts": ["top_left_bottom_right", "bottom_left_top_right", "top_over_bottom", "bottom_over_top"],
        "export_bottom_flips": ["none", "mirror_horizontal", "mirror_vertical", "rotate180"],
        "sample_batch": [
            { "op": "new_project", "name": "led_blink", "board_id": "akizuki_ae_c_th" },
            { "op": "place_component", "component_id": "ic/dip8_300mil", "pos": { "grid": "G5" }, "ref_des": "U1", "value": "NE555" },
            { "op": "place_component", "component_id": "resistor/axial_1_4w", "pos": { "grid": "C5" }, "span_end": { "grid": "F5" }, "ref_des": "R1", "value": "10k" },
            { "op": "add_wire", "side": "bottom", "kind": "tinned", "points": [{ "pin": "R1.2" }, { "pin": "U1.1" }] },
            { "op": "analyze" },
            { "op": "save_project", "path": "led_blink.npass" }
        ]
    })
}

fn command_op_name(cmd: &AgentCommand) -> &'static str {
    match cmd {
        AgentCommand::ListBoards => "list_boards",
        AgentCommand::ListComponents { .. } => "list_components",
        AgentCommand::NewProject { .. } => "new_project",
        AgentCommand::SwitchBoard { .. } => "switch_board",
        AgentCommand::RotateBoard { .. } => "rotate_board",
        AgentCommand::LoadProject { .. } => "load_project",
        AgentCommand::SaveProject { .. } => "save_project",
        AgentCommand::PlaceComponent { .. } => "place_component",
        AgentCommand::UpdateComponent { .. } => "update_component",
        AgentCommand::MoveComponent { .. } => "move_component",
        AgentCommand::DeleteComponent { .. } => "delete_component",
        AgentCommand::AddWire { .. } => "add_wire",
        AgentCommand::UpdateWire { .. } => "update_wire",
        AgentCommand::DeleteWire { .. } => "delete_wire",
        AgentCommand::AddVia { .. } => "add_via",
        AgentCommand::AddPatternCut { .. } => "add_pattern_cut",
        AgentCommand::AddText { .. } => "add_text",
        AgentCommand::Undo => "undo",
        AgentCommand::Redo => "redo",
        AgentCommand::Analyze => "analyze",
        AgentCommand::InspectProject => "inspect_project",
        AgentCommand::ImportKicadNetlist { .. } => "import_kicad_netlist",
        AgentCommand::ExportKicadNetlist { .. } => "export_kicad_netlist",
        AgentCommand::ExportSvg { .. } => "export_svg",
        AgentCommand::ExportPng { .. } => "export_png",
        AgentCommand::ExportPdf { .. } => "export_pdf",
        AgentCommand::ExportBom { .. } => "export_bom",
        AgentCommand::Export3d { .. } => "export_3d",
    }
}

/// JSON文字列（単一コマンドオブジェクト または コマンド配列）をパースする
pub fn parse_agent_commands_json(raw: &str) -> AppResult<Vec<AgentCommand>> {
    let trimmed = raw.trim();
    if trimmed.starts_with('[') {
        serde_json::from_str::<Vec<AgentCommand>>(trimmed).map_err(|e| {
            AppError::new(
                "API_JSON_PARSE",
                "JSONコマンド配列のパースに失敗しました",
                e.to_string(),
            )
            .with_hint("各要素に \"op\" フィールドを指定してください（`nihiperfcad-cli schema` で仕様参照可）．")
        })
    } else {
        let single = serde_json::from_str::<AgentCommand>(trimmed).map_err(|e| {
            AppError::new(
                "API_JSON_PARSE",
                "JSONコマンドのパースに失敗しました",
                e.to_string(),
            )
            .with_hint("単一オブジェクトまたは配列形式で指定してください．")
        })?;
        Ok(vec![single])
    }
}

/// プロジェクト保存パスを既定で基準ルート相対解決する補助
pub fn resolve_project_path(roots: &RootPaths, p: &str) -> PathBuf {
    roots.resolve_user_path(p)
}
