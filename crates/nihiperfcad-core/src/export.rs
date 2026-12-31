use crate::config::{AppSettings, atomic_write_bytes, atomic_write_text};
use crate::error::{AppError, AppResult};
use crate::library::LibraryManager;
use crate::model::{
    BoardDef, BoardOutline, ComponentDef, Coord, GraphicPrimitive, PlacedComponent, Project, Side,
    WireKind, col_index_to_letters,
};
use crate::visual::{
    ceramic_cap_marking, compute_wire_layout_2d, is_ceramic_capacitor, is_color_coded_resistor,
    is_vertical_axial, led_color_from_value, resistor_color_bands,
};
use serde::{Deserialize, Serialize};
use std::fmt::Write as FmtWrite;
use std::path::Path;

/// 2D 出力の対象面モード
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportSideMode {
    /// 表面のみ（部品面）
    #[default]
    TopOnly,
    /// 裏面のみ（ハンダ面）
    BottomOnly,
    /// 表面と裏面を1枚の画像・実寸PDFへ並べて同時出力
    TopAndBottom,
}

/// 「表面と裏面」同時出力時の2パネルの配置（並べ方）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DualSideLayout {
    /// 横並び（左: 表面 ／ 右: 裏面）
    #[default]
    TopLeftBottomRight,
    /// 横並び（左: 裏面 ／ 右: 表面）
    BottomLeftTopRight,
    /// 縦並び（上: 表面 ／ 下: 裏面）
    TopOverBottom,
    /// 縦並び（上: 裏面 ／ 下: 表面）
    BottomOverTop,
}

impl DualSideLayout {
    pub const ALL: [DualSideLayout; 4] = [
        DualSideLayout::TopLeftBottomRight,
        DualSideLayout::BottomLeftTopRight,
        DualSideLayout::TopOverBottom,
        DualSideLayout::BottomOverTop,
    ];

    /// 横並びなら true，縦並びなら false
    pub fn is_horizontal(self) -> bool {
        matches!(
            self,
            DualSideLayout::TopLeftBottomRight | DualSideLayout::BottomLeftTopRight
        )
    }

    /// 表面が先（左または上）に来るなら true
    pub fn top_comes_first(self) -> bool {
        matches!(
            self,
            DualSideLayout::TopLeftBottomRight | DualSideLayout::TopOverBottom
        )
    }

    pub fn filename_tag(self) -> &'static str {
        match self {
            DualSideLayout::TopLeftBottomRight => "lr",
            DualSideLayout::BottomLeftTopRight => "rl",
            DualSideLayout::TopOverBottom => "tb",
            DualSideLayout::BottomOverTop => "bt",
        }
    }
}

/// 「表面と裏面」同時出力時の裏面パネルの反転・向き
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BottomFlipMode {
    /// 反転なし（表と同じ向き・透視図：左上が左上に来る）
    None,
    /// 左右反転（左右辺を軸に1回裏返し：左上が右上に来る）
    #[default]
    MirrorHorizontal,
    /// 上下反転（上下辺を軸に1回裏返し：左上が左下に来る）
    MirrorVertical,
    /// 180°反転（左右＋上下反転／2回軸回転：左上が右下に来る）
    Rotate180,
}

impl BottomFlipMode {
    pub const ALL: [BottomFlipMode; 4] = [
        BottomFlipMode::None,
        BottomFlipMode::MirrorHorizontal,
        BottomFlipMode::MirrorVertical,
        BottomFlipMode::Rotate180,
    ];

    /// 裏面のミラー方向 `(mirror_x, mirror_y)`
    pub fn mirrors(self) -> (bool, bool) {
        match self {
            BottomFlipMode::None => (false, false),
            BottomFlipMode::MirrorHorizontal => (true, false),
            BottomFlipMode::MirrorVertical => (false, true),
            BottomFlipMode::Rotate180 => (true, true),
        }
    }

    pub fn filename_tag(self) -> &'static str {
        match self {
            BottomFlipMode::None => "same",
            BottomFlipMode::MirrorHorizontal => "hmirror",
            BottomFlipMode::MirrorVertical => "vmirror",
            BottomFlipMode::Rotate180 => "rot180",
        }
    }

    pub fn panel_header_en(self) -> &'static str {
        match self {
            BottomFlipMode::None => "Bottom (Solder Side / Same Orientation)",
            BottomFlipMode::MirrorHorizontal => "Bottom (Solder Side / H-Mirror)",
            BottomFlipMode::MirrorVertical => "Bottom (Solder Side / V-Mirror)",
            BottomFlipMode::Rotate180 => "Bottom (Solder Side / 180 deg)",
        }
    }
}

/// 基板を裏返す際に軸（ヒンジ）とする辺（物理1回裏返しの定番プリセット・後方互換）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardFlipEdge {
    /// 右辺を軸に裏返す（横並び: 左＝表面 ／ 右＝裏面［左右反転］）
    #[default]
    RightEdge,
    /// 左辺を軸に裏返す（横並び: 左＝裏面［左右反転］ ／ 右＝表面）
    LeftEdge,
    /// 下辺を軸に裏返す（縦並び: 上＝表面 ／ 下＝裏面［上下反転］）
    BottomEdge,
    /// 上辺を軸に裏返す（縦並び: 上＝裏面［上下反転］ ／ 下＝表面）
    TopEdge,
}

impl BoardFlipEdge {
    pub const ALL: [BoardFlipEdge; 4] = [
        BoardFlipEdge::RightEdge,
        BoardFlipEdge::LeftEdge,
        BoardFlipEdge::BottomEdge,
        BoardFlipEdge::TopEdge,
    ];

    /// 対応する `DualSideLayout` へ変換
    pub fn to_layout(self) -> DualSideLayout {
        match self {
            BoardFlipEdge::RightEdge => DualSideLayout::TopLeftBottomRight,
            BoardFlipEdge::LeftEdge => DualSideLayout::BottomLeftTopRight,
            BoardFlipEdge::BottomEdge => DualSideLayout::TopOverBottom,
            BoardFlipEdge::TopEdge => DualSideLayout::BottomOverTop,
        }
    }

    /// 対応する `BottomFlipMode` へ変換
    pub fn to_bottom_flip(self) -> BottomFlipMode {
        if self.is_horizontal_layout() {
            BottomFlipMode::MirrorHorizontal
        } else {
            BottomFlipMode::MirrorVertical
        }
    }

    /// 配置と裏面反転が物理1回折り返し軸に一致する場合に `Some(BoardFlipEdge)` を返す
    pub fn from_layout_and_flip(
        layout: DualSideLayout,
        flip: BottomFlipMode,
    ) -> Option<BoardFlipEdge> {
        match (layout, flip) {
            (DualSideLayout::TopLeftBottomRight, BottomFlipMode::MirrorHorizontal) => {
                Some(BoardFlipEdge::RightEdge)
            }
            (DualSideLayout::BottomLeftTopRight, BottomFlipMode::MirrorHorizontal) => {
                Some(BoardFlipEdge::LeftEdge)
            }
            (DualSideLayout::TopOverBottom, BottomFlipMode::MirrorVertical) => {
                Some(BoardFlipEdge::BottomEdge)
            }
            (DualSideLayout::BottomOverTop, BottomFlipMode::MirrorVertical) => {
                Some(BoardFlipEdge::TopEdge)
            }
            _ => None,
        }
    }

    /// 横並び（左右辺軸）なら true，縦並び（上下辺軸）なら false
    pub fn is_horizontal_layout(self) -> bool {
        matches!(self, BoardFlipEdge::RightEdge | BoardFlipEdge::LeftEdge)
    }

    /// 裏面のミラー方向 `(mirror_x, mirror_y)`
    pub fn bottom_mirrors(self) -> (bool, bool) {
        self.to_bottom_flip().mirrors()
    }

    /// 2枚並べたとき表面が先（左または上）に来るか
    pub fn top_comes_first(self) -> bool {
        matches!(self, BoardFlipEdge::RightEdge | BoardFlipEdge::BottomEdge)
    }

    pub fn filename_tag(self) -> &'static str {
        match self {
            BoardFlipEdge::RightEdge => "right",
            BoardFlipEdge::LeftEdge => "left",
            BoardFlipEdge::BottomEdge => "bottom",
            BoardFlipEdge::TopEdge => "top",
        }
    }

    pub fn fold_axis_label_en(self) -> &'static str {
        match self {
            BoardFlipEdge::RightEdge => "Fold Axis: Right Edge (H-Mirror)",
            BoardFlipEdge::LeftEdge => "Fold Axis: Left Edge (H-Mirror)",
            BoardFlipEdge::BottomEdge => "Fold Axis: Bottom Edge (V-Mirror)",
            BoardFlipEdge::TopEdge => "Fold Axis: Top Edge (V-Mirror)",
        }
    }
}

#[derive(Debug, Clone)]
pub struct ExportOptions {
    /// 出力対象面モード（表面のみ / 裏面のみ / 表面と裏面）
    pub side_mode: ExportSideMode,
    /// 単面モード互換用の対象面（`side_mode` と連動）
    pub view_side: Side,
    /// 左右ミラー反転（単面モード用）
    pub mirror_horizontal: bool,
    /// 上下ミラー反転（単面モード用）
    pub mirror_vertical: bool,
    /// 「表面と裏面」同時出力時の裏返し軸（後方互換・`dual_layout`/`bottom_flip` 未指定時に参照）
    pub flip_edge: BoardFlipEdge,
    /// 「表面と裏面」同時出力時のパネル配置（`None` の場合は `flip_edge` から導出）
    pub dual_layout: Option<DualSideLayout>,
    /// 「表面と裏面」同時出力時の裏面の向き・反転（`None` の場合は `flip_edge` から導出）
    pub bottom_flip: Option<BottomFlipMode>,
    /// 「表面と裏面」同時出力時の2パネル間の間隔 (mm)
    pub panel_gap_mm: f64,
    /// 反対面（非アクティブ面）の配線・部品を薄く透かして表示するか
    pub show_opposite_side: bool,
    pub show_wires: bool,
    pub show_components: bool,
    pub show_labels: bool,
    pub show_rulers: bool,
    pub dpi: u32,
    pub margin_mm: f64,
    pub white_background: bool,
    pub pdf_a4_centered: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            side_mode: ExportSideMode::TopOnly,
            view_side: Side::Top,
            mirror_horizontal: false,
            mirror_vertical: false,
            flip_edge: BoardFlipEdge::RightEdge,
            dual_layout: None,
            bottom_flip: None,
            panel_gap_mm: 14.0,
            show_opposite_side: true,
            show_wires: true,
            show_components: true,
            show_labels: true,
            show_rulers: true,
            dpi: 300,
            margin_mm: 6.0,
            white_background: true,
            pdf_a4_centered: true,
        }
    }
}

impl ExportOptions {
    /// 旧来コードが `view_side: Side::Bottom` のみ指定した場合も含めて実効モードを解決する
    pub fn resolved_side_mode(&self) -> ExportSideMode {
        match self.side_mode {
            ExportSideMode::TopAndBottom => ExportSideMode::TopAndBottom,
            ExportSideMode::BottomOnly => ExportSideMode::BottomOnly,
            ExportSideMode::TopOnly => {
                if matches!(self.view_side, Side::Bottom) {
                    ExportSideMode::BottomOnly
                } else {
                    ExportSideMode::TopOnly
                }
            }
        }
    }

    /// 実効の表裏配置（`dual_layout` 優先，未指定なら `flip_edge` から導出）
    pub fn resolved_dual_layout(&self) -> DualSideLayout {
        self.dual_layout
            .unwrap_or_else(|| self.flip_edge.to_layout())
    }

    /// 実効の裏面反転モード（`bottom_flip` 優先，未指定なら `flip_edge` から導出）
    pub fn resolved_bottom_flip(&self) -> BottomFlipMode {
        self.bottom_flip
            .unwrap_or_else(|| self.flip_edge.to_bottom_flip())
    }

    /// 現在の配置と裏面反転が物理1回折り返し軸に一致していれば `Some(BoardFlipEdge)`
    pub fn matched_flip_edge(&self) -> Option<BoardFlipEdge> {
        BoardFlipEdge::from_layout_and_flip(
            self.resolved_dual_layout(),
            self.resolved_bottom_flip(),
        )
    }

    /// 物理1回折り返し軸プリセットを適用
    pub fn apply_flip_edge(&mut self, edge: BoardFlipEdge) {
        self.flip_edge = edge;
        self.dual_layout = Some(edge.to_layout());
        self.bottom_flip = Some(edge.to_bottom_flip());
    }

    /// 配置と裏面反転を直接設定（物理軸一致時は `flip_edge` も同期）
    pub fn set_dual_preset(&mut self, layout: DualSideLayout, flip: BottomFlipMode) {
        self.dual_layout = Some(layout);
        self.bottom_flip = Some(flip);
        if let Some(edge) = BoardFlipEdge::from_layout_and_flip(layout, flip) {
            self.flip_edge = edge;
        }
    }

    /// パネル配置のみ変更（現在の実効裏面反転を維持）
    pub fn set_dual_layout(&mut self, layout: DualSideLayout) {
        let cur_flip = self.resolved_bottom_flip();
        self.set_dual_preset(layout, cur_flip);
    }

    /// 裏面反転モードのみ変更（現在の実効パネル配置を維持）
    pub fn set_bottom_flip(&mut self, flip: BottomFlipMode) {
        let cur_layout = self.resolved_dual_layout();
        self.set_dual_preset(cur_layout, flip);
    }

    /// 両面出力時の中央ガイド・フッター用の英語説明ラベル
    pub fn dual_guide_label_en(&self) -> &'static str {
        if let Some(edge) = self.matched_flip_edge() {
            return edge.fold_axis_label_en();
        }
        match self.resolved_bottom_flip() {
            BottomFlipMode::None => "Same Orientation (Top-Left Aligned)",
            BottomFlipMode::MirrorHorizontal => "Bottom: H-Mirror (Left/Right Flip)",
            BottomFlipMode::MirrorVertical => "Bottom: V-Mirror (Top/Bottom Flip)",
            BottomFlipMode::Rotate180 => "Bottom: 180 deg Flipped (H+V Mirror)",
        }
    }

    /// 出力ファイル名の既定サフィックスを生成
    pub fn filename_suffix(&self) -> String {
        match self.resolved_side_mode() {
            ExportSideMode::TopOnly => match (self.mirror_horizontal, self.mirror_vertical) {
                (false, false) => "top".to_string(),
                (true, false) => "top_mirror".to_string(),
                (false, true) => "top_mirror_v".to_string(),
                (true, true) => "top_180".to_string(),
            },
            ExportSideMode::BottomOnly => match (self.mirror_horizontal, self.mirror_vertical) {
                (false, false) => "bottom".to_string(),
                (true, false) => "bottom_mirror".to_string(),
                (false, true) => "bottom_mirror_v".to_string(),
                (true, true) => "bottom_180".to_string(),
            },
            ExportSideMode::TopAndBottom => {
                if let Some(edge) = self.matched_flip_edge() {
                    format!("top_bottom_{}", edge.filename_tag())
                } else {
                    format!(
                        "top_bottom_{}_{}",
                        self.resolved_dual_layout().filename_tag(),
                        self.resolved_bottom_flip().filename_tag()
                    )
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct PanelSpec {
    side: Side,
    mirror_x: bool,
    mirror_y: bool,
    origin_x_mm: f64,
    origin_y_mm: f64,
    /// 列ルーラーを上側に出すか（false なら下側）
    col_ruler_top: bool,
    /// 行ルーラーを左側に出すか（false なら右側）
    row_ruler_left: bool,
    /// パネル見出し（両面出力時のみ Some）
    header: Option<&'static str>,
}

fn rgba_hex(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn rgba_opacity(c: [u8; 4], scale: f32) -> f32 {
    (c[3] as f32 / 255.0) * scale
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

struct ExportLayout {
    total_w: f64,
    total_h: f64,
    panels: Vec<PanelSpec>,
    fold_line: Option<[f64; 4]>,
    is_physical_fold: bool,
}

/// SVG / PDF 共通の両面・単面レイアウト算出
fn compute_export_layout(
    board_w_mm: f64,
    board_h_mm: f64,
    margin: f64,
    opts: &ExportOptions,
) -> ExportLayout {
    match opts.resolved_side_mode() {
        ExportSideMode::TopOnly => {
            let total_w = board_w_mm + margin * 2.0;
            let total_h = board_h_mm + margin * 2.0;
            let panel = PanelSpec {
                side: Side::Top,
                mirror_x: opts.mirror_horizontal,
                mirror_y: opts.mirror_vertical,
                origin_x_mm: margin,
                origin_y_mm: margin,
                col_ruler_top: true,
                row_ruler_left: true,
                header: None,
            };
            ExportLayout {
                total_w,
                total_h,
                panels: vec![panel],
                fold_line: None,
                is_physical_fold: false,
            }
        }
        ExportSideMode::BottomOnly => {
            let total_w = board_w_mm + margin * 2.0;
            let total_h = board_h_mm + margin * 2.0;
            let panel = PanelSpec {
                side: Side::Bottom,
                mirror_x: opts.mirror_horizontal,
                mirror_y: opts.mirror_vertical,
                origin_x_mm: margin,
                origin_y_mm: margin,
                col_ruler_top: true,
                row_ruler_left: true,
                header: None,
            };
            ExportLayout {
                total_w,
                total_h,
                panels: vec![panel],
                fold_line: None,
                is_physical_fold: false,
            }
        }
        ExportSideMode::TopAndBottom => {
            let layout = opts.resolved_dual_layout();
            let flip = opts.resolved_bottom_flip();
            let (bm_x, bm_y) = flip.mirrors();
            let top_first = layout.top_comes_first();
            let is_physical_fold = opts.matched_flip_edge().is_some();
            let header_h = 6.5;
            let bottom_hdr = flip.panel_header_en();
            let top_hdr = "Top (Component Side)";

            if layout.is_horizontal() {
                let gap = opts.panel_gap_mm.max(10.0);
                let total_w = margin * 2.0 + board_w_mm * 2.0 + gap;
                let total_h = margin * 2.0 + header_h + board_h_mm;
                let left_x = margin;
                let right_x = margin + board_w_mm + gap;
                let y0 = margin + header_h;

                let (
                    left_side,
                    left_mx,
                    left_my,
                    left_hdr,
                    right_side,
                    right_mx,
                    right_my,
                    right_hdr,
                ) = if top_first {
                    (
                        Side::Top,
                        false,
                        false,
                        top_hdr,
                        Side::Bottom,
                        bm_x,
                        bm_y,
                        bottom_hdr,
                    )
                } else {
                    (
                        Side::Bottom,
                        bm_x,
                        bm_y,
                        bottom_hdr,
                        Side::Top,
                        false,
                        false,
                        top_hdr,
                    )
                };

                let p_left = PanelSpec {
                    side: left_side,
                    mirror_x: left_mx,
                    mirror_y: left_my,
                    origin_x_mm: left_x,
                    origin_y_mm: y0,
                    col_ruler_top: true,
                    row_ruler_left: true,
                    header: Some(left_hdr),
                };
                let p_right = PanelSpec {
                    side: right_side,
                    mirror_x: right_mx,
                    mirror_y: right_my,
                    origin_x_mm: right_x,
                    origin_y_mm: y0,
                    col_ruler_top: true,
                    row_ruler_left: false,
                    header: Some(right_hdr),
                };
                let fold_x = margin + board_w_mm + gap * 0.5;
                ExportLayout {
                    total_w,
                    total_h,
                    panels: vec![p_left, p_right],
                    fold_line: Some([fold_x, y0 - 2.0, fold_x, y0 + board_h_mm + 2.0]),
                    is_physical_fold,
                }
            } else {
                let gap = opts.panel_gap_mm.max(14.0);
                let extra_bottom_ruler = if opts.show_rulers { 3.5 } else { 0.0 };
                let total_w = margin * 2.0 + board_w_mm;
                let total_h = margin * 2.0 + header_h + board_h_mm * 2.0 + gap + extra_bottom_ruler;
                let x0 = margin;
                let top_y = margin + header_h;
                let bot_y = top_y + board_h_mm + gap;

                let (first_side, first_mx, first_my, first_hdr, sec_side, sec_mx, sec_my, sec_hdr) =
                    if top_first {
                        (
                            Side::Top,
                            false,
                            false,
                            top_hdr,
                            Side::Bottom,
                            bm_x,
                            bm_y,
                            bottom_hdr,
                        )
                    } else {
                        (
                            Side::Bottom,
                            bm_x,
                            bm_y,
                            bottom_hdr,
                            Side::Top,
                            false,
                            false,
                            top_hdr,
                        )
                    };

                let p_top = PanelSpec {
                    side: first_side,
                    mirror_x: first_mx,
                    mirror_y: first_my,
                    origin_x_mm: x0,
                    origin_y_mm: top_y,
                    col_ruler_top: true,
                    row_ruler_left: true,
                    header: Some(first_hdr),
                };
                let p_bot = PanelSpec {
                    side: sec_side,
                    mirror_x: sec_mx,
                    mirror_y: sec_my,
                    origin_x_mm: x0,
                    origin_y_mm: bot_y,
                    col_ruler_top: false,
                    row_ruler_left: true,
                    header: Some(sec_hdr),
                };
                let fold_y = top_y + board_h_mm + gap * 0.42;
                ExportLayout {
                    total_w,
                    total_h,
                    panels: vec![p_top, p_bot],
                    fold_line: Some([x0 - 2.0, fold_y, x0 + board_w_mm + 2.0, fold_y]),
                    is_physical_fold,
                }
            }
        }
    }
}

/// 基板・配置・配線を物理実寸(mm)のベクタSVGとしてレンダリングする
pub fn render_svg(
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    settings: &AppSettings,
    opts: &ExportOptions,
) -> String {
    let bounds = board.outline.bounds();
    let margin = opts.margin_mm.max(1.0);
    let board_w_mm = bounds.width() as f64 / 1000.0;
    let board_h_mm = bounds.height() as f64 / 1000.0;

    let ExportLayout {
        total_w,
        total_h,
        panels,
        fold_line,
        is_physical_fold,
    } = compute_export_layout(board_w_mm, board_h_mm, margin, opts);

    let mut svg = String::with_capacity(if panels.len() > 1 {
        64 * 1024
    } else {
        32 * 1024
    });
    let _ = writeln!(
        svg,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{total_w:.3}mm\" height=\"{total_h:.3}mm\" viewBox=\"0 0 {total_w:.3} {total_h:.3}\">"
    );

    // 背景
    let bg = if opts.white_background {
        "#ffffff"
    } else {
        "#181c24"
    };
    let text_color = if opts.white_background {
        "#1e293b"
    } else {
        "#e2e8f0"
    };
    let muted_color = if opts.white_background {
        "#64748b"
    } else {
        "#94a3b8"
    };
    let _ = writeln!(
        svg,
        "  <rect x=\"0\" y=\"0\" width=\"{total_w:.3}\" height=\"{total_h:.3}\" fill=\"{bg}\"/>"
    );

    // 各パネルを描画
    for panel in &panels {
        render_board_panel_svg(
            &mut svg, project, board, library, settings, opts, *panel, bg, text_color,
        );
    }

    // 両面同時出力時: 折り返し軸（または区切り線）ガイドとラベル
    if let Some([x1, y1, x2, y2]) = fold_line {
        let dash_attr = if is_physical_fold {
            "2.4 1.6"
        } else {
            "1.0 2.0"
        };
        let line_color = if is_physical_fold {
            if opts.white_background {
                "#b45309"
            } else {
                "#f59e0b"
            }
        } else {
            muted_color
        };
        let _ = writeln!(
            svg,
            "  <line x1=\"{x1:.3}\" y1=\"{y1:.3}\" x2=\"{x2:.3}\" y2=\"{y2:.3}\" stroke=\"{line_color}\" stroke-width=\"0.32\" stroke-dasharray=\"{dash_attr}\"/>"
        );
        let mx = (x1 + x2) * 0.5;
        let my = (y1 + y2) * 0.5;
        let axis_label = opts.dual_guide_label_en();
        if opts.resolved_dual_layout().is_horizontal() {
            let _ = writeln!(
                svg,
                "  <text x=\"{mx:.3}\" y=\"{:.3}\" font-family=\"sans-serif\" font-size=\"1.7\" fill=\"{muted_color}\" text-anchor=\"middle\">{}</text>",
                (margin + 1.8).min(y1 - 0.8),
                xml_escape(axis_label)
            );
        } else {
            let pill_w = (axis_label.len() as f64 * 1.05 + 4.0).clamp(44.0, board_w_mm.max(46.0));
            let _ = writeln!(
                svg,
                "  <rect x=\"{:.3}\" y=\"{:.3}\" width=\"{pill_w:.3}\" height=\"3.0\" rx=\"0.8\" fill=\"{bg}\"/>",
                mx - pill_w * 0.5,
                my - 1.6
            );
            let _ = writeln!(
                svg,
                "  <text x=\"{mx:.3}\" y=\"{:.3}\" font-family=\"sans-serif\" font-size=\"1.8\" fill=\"{muted_color}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                my - 0.1,
                xml_escape(axis_label)
            );
        }
    }

    svg.push_str("</svg>\n");
    svg
}

#[allow(clippy::too_many_arguments)]
fn render_board_panel_svg(
    svg: &mut String,
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    settings: &AppSettings,
    opts: &ExportOptions,
    panel: PanelSpec,
    bg: &str,
    text_color: &str,
) {
    let bounds = board.outline.bounds();
    let board_w_mm = bounds.width() as f64 / 1000.0;
    let board_h_mm = bounds.height() as f64 / 1000.0;

    let map_pt = |c: Coord| -> (f64, f64) {
        let x_mm = if panel.mirror_x {
            (bounds.max_x - c.x) as f64 / 1000.0
        } else {
            (c.x - bounds.min_x) as f64 / 1000.0
        };
        let y_mm = if panel.mirror_y {
            (bounds.max_y - c.y) as f64 / 1000.0
        } else {
            (c.y - bounds.min_y) as f64 / 1000.0
        };
        (x_mm + panel.origin_x_mm, y_mm + panel.origin_y_mm)
    };

    // パネル見出し（表裏同時出力時）
    if let Some(hdr) = panel.header {
        let hx = panel.origin_x_mm + board_w_mm * 0.5;
        let hy = if panel.col_ruler_top {
            panel.origin_y_mm - 3.6
        } else {
            panel.origin_y_mm - 1.6
        };
        let _ = writeln!(
            svg,
            "  <text x=\"{hx:.3}\" y=\"{hy:.3}\" font-family=\"sans-serif\" font-size=\"2.3\" font-weight=\"bold\" fill=\"{text_color}\" text-anchor=\"middle\">{}</text>",
            xml_escape(hdr)
        );
    }

    // 基板外形
    let board_fill = rgba_hex(board.board_color);
    match &board.outline {
        BoardOutline::Rect {
            width_um,
            height_um,
            corner_radius_um,
        } => {
            let (x0, y0) = (panel.origin_x_mm, panel.origin_y_mm);
            let w = *width_um as f64 / 1000.0;
            let h = *height_um as f64 / 1000.0;
            let rx = *corner_radius_um as f64 / 1000.0;
            let _ = writeln!(
                svg,
                "  <rect x=\"{x0:.3}\" y=\"{y0:.3}\" width=\"{w:.3}\" height=\"{h:.3}\" rx=\"{rx:.3}\" fill=\"{board_fill}\" stroke=\"#111827\" stroke-width=\"0.35\"/>"
            );
        }
        BoardOutline::Circle {
            center,
            diameter_um,
        } => {
            let (cx, cy) = map_pt(*center);
            let r = *diameter_um as f64 / 2000.0;
            let _ = writeln!(
                svg,
                "  <circle cx=\"{cx:.3}\" cy=\"{cy:.3}\" r=\"{r:.3}\" fill=\"{board_fill}\" stroke=\"#111827\" stroke-width=\"0.35\"/>"
            );
        }
        BoardOutline::Polygon { points } => {
            let pts_str = points
                .iter()
                .map(|p| {
                    let (x, y) = map_pt(*p);
                    format!("{x:.3},{y:.3}")
                })
                .collect::<Vec<_>>()
                .join(" ");
            let _ = writeln!(
                svg,
                "  <polygon points=\"{pts_str}\" fill=\"{board_fill}\" stroke=\"#111827\" stroke-width=\"0.35\"/>"
            );
        }
    }

    // 座標ルーラー（鏡像対称配置でヒンジ線と重ならないように描画）
    if opts.show_rulers
        && let Some(grid) = board.hole_grids.first()
    {
        let ruler_color = if opts.white_background {
            "#334155"
        } else {
            "#cbd5e1"
        };
        let col_y = if panel.col_ruler_top {
            panel.origin_y_mm - 1.2
        } else {
            panel.origin_y_mm + board_h_mm + 2.3
        };
        for c in 0..grid.cols {
            let (x, _) = map_pt(Coord::new(
                grid.origin_x_um + (c as i32) * grid.pitch_x_um,
                grid.origin_y_um,
            ));
            let label = col_index_to_letters(c);
            let _ = writeln!(
                svg,
                "  <text x=\"{x:.3}\" y=\"{col_y:.3}\" font-family=\"sans-serif\" font-size=\"1.5\" fill=\"{ruler_color}\" text-anchor=\"middle\">{label}</text>"
            );
        }
        let (row_x, row_anchor) = if panel.row_ruler_left {
            (panel.origin_x_mm - 1.2, "end")
        } else {
            (panel.origin_x_mm + board_w_mm + 1.2, "start")
        };
        for r in 0..grid.rows {
            let (_, y) = map_pt(Coord::new(
                grid.origin_x_um,
                grid.origin_y_um + (r as i32) * grid.pitch_y_um,
            ));
            let _ = writeln!(
                svg,
                "  <text x=\"{row_x:.3}\" y=\"{:.3}\" font-family=\"sans-serif\" font-size=\"1.5\" fill=\"{ruler_color}\" text-anchor=\"{row_anchor}\">{}</text>",
                y + 0.5,
                r + 1
            );
        }
    }

    // 取付穴
    for mh in &board.mounting_holes {
        let (cx, cy) = map_pt(mh.pos);
        let r = mh.diameter_um as f64 / 2000.0;
        let _ = writeln!(
            svg,
            "  <circle cx=\"{cx:.3}\" cy=\"{cy:.3}\" r=\"{r:.3}\" fill=\"{bg}\" stroke=\"#64748b\" stroke-width=\"0.25\"/>"
        );
    }

    // プリワイヤ（銅箔パターン）
    for pw in &board.prewires {
        if pw.points.len() < 2 {
            continue;
        }
        if pw.side != panel.side && !opts.show_opposite_side {
            continue;
        }
        let opacity = if pw.side == panel.side { 0.85 } else { 0.35 };
        let pts = pw
            .points
            .iter()
            .map(|p| {
                let (x, y) = map_pt(*p);
                format!("{x:.3},{y:.3}")
            })
            .collect::<Vec<_>>()
            .join(" ");
        let w = (pw.width_um as f64 / 1000.0).max(0.35);
        let _ = writeln!(
            svg,
            "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"#d4a259\" stroke-width=\"{w:.3}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"{opacity:.2}\"/>"
        );
    }

    // ランドと穴
    for hole in board.resolved_holes() {
        let (cx, cy) = map_pt(hole.pos);
        let pad_r = hole.pad_diameter_um as f64 / 2000.0;
        let hole_r = hole.hole_diameter_um as f64 / 2000.0;
        let _ = writeln!(
            svg,
            "  <circle cx=\"{cx:.3}\" cy=\"{cy:.3}\" r=\"{pad_r:.3}\" fill=\"#d6a354\" stroke=\"#8f6827\" stroke-width=\"0.12\"/>"
        );
        let _ = writeln!(
            svg,
            "  <circle cx=\"{cx:.3}\" cy=\"{cy:.3}\" r=\"{hole_r:.3}\" fill=\"#1e293b\"/>"
        );
    }

    // パターンカット
    for cut in &project.pattern_cuts {
        let (cx, cy) = map_pt(cut.pos);
        let r = (cut.size_um as f64 / 2000.0).max(0.45);
        let _ = writeln!(
            svg,
            "  <g stroke=\"#ef4444\" stroke-width=\"0.3\"><line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\"/><line x1=\"{:.3}\" y1=\"{:.3}\" x2=\"{:.3}\" y2=\"{:.3}\"/></g>",
            cx - r,
            cy - r,
            cx + r,
            cy + r,
            cx - r,
            cy + r,
            cx + r,
            cy - r
        );
    }

    // 非アクティブ面 → アクティブ面の順で描画（反対面非表示時はアクティブ面のみ）
    let render_order_both = [panel.side.flip(), panel.side];
    let render_order_single = [panel.side];
    let render_order: &[Side] = if opts.show_opposite_side {
        &render_order_both
    } else {
        &render_order_single
    };

    // 配線描画（Issue #9: 線種順・重複レーンずらし・立体交差ハロー・接続ジャンクションドット）
    if opts.show_wires {
        let layout_2d = compute_wire_layout_2d(&project.wires, settings);
        let wire_map: std::collections::HashMap<u64, &crate::model::Wire> =
            project.wires.iter().map(|w| (w.uid, w)).collect();
        for &side in render_order {
            let is_active = side == panel.side;
            let opacity = if is_active {
                1.0
            } else {
                settings.inactive_side_opacity
            };
            let ordered = match side {
                Side::Top => &layout_2d.ordered_uids_top,
                Side::Bottom => &layout_2d.ordered_uids_bottom,
            };
            for &uid in ordered {
                let Some(&wire) = wire_map.get(&uid) else {
                    continue;
                };
                let draw_pts = layout_2d
                    .display_points
                    .get(&uid)
                    .map(|v| v.as_slice())
                    .unwrap_or(&wire.points);
                if draw_pts.len() < 2 {
                    continue;
                }
                let col = wire
                    .color_override
                    .unwrap_or_else(|| settings.wire_colors.color_for(wire.side, wire.kind));
                let hex = rgba_hex(col);
                let op = rgba_opacity(col, opacity);
                let w_mm = match wire.kind {
                    WireKind::Tinned => (wire.width_um as f64 / 1000.0).max(0.45),
                    WireKind::Enamel => (wire.width_um as f64 / 1000.0 * 0.72).max(0.32),
                    WireKind::Jumper => (wire.width_um as f64 / 1000.0 * 1.25).max(0.65),
                };
                let pts = draw_pts
                    .iter()
                    .map(|p| {
                        let (x, y) = map_pt(*p);
                        format!("{x:.3},{y:.3}")
                    })
                    .collect::<Vec<_>>()
                    .join(" ");

                // 交差上側の絶縁配線には基板色ハロー（隙間抜き）を敷いて立体交差を明示
                if layout_2d.needs_halo.contains(&uid) && is_active {
                    let halo_w = w_mm + 0.52;
                    let _ = writeln!(
                        svg,
                        "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"{board_fill}\" stroke-width=\"{halo_w:.3}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"0.92\"/>"
                    );
                }

                let dash = match wire.kind {
                    WireKind::Enamel => " stroke-dasharray=\"1.4 0.7\"",
                    _ => "",
                };
                if matches!(wire.kind, WireKind::Enamel) {
                    let under_op = (op * 0.35).clamp(0.05, 1.0);
                    let _ = writeln!(
                        svg,
                        "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"{hex}\" stroke-width=\"{:.3}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"{under_op:.2}\"/>",
                        w_mm * 0.85
                    );
                } else if matches!(wire.kind, WireKind::Jumper) {
                    let _ = writeln!(
                        svg,
                        "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"{:.3}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"{:.2}\"/>",
                        w_mm + 0.24,
                        (op * 0.65).clamp(0.05, 1.0)
                    );
                }
                let _ = writeln!(
                    svg,
                    "  <polyline points=\"{pts}\" fill=\"none\" stroke=\"{hex}\" stroke-width=\"{w_mm:.3}\" stroke-linecap=\"round\" stroke-linejoin=\"round\" opacity=\"{op:.2}\"{dash}/>"
                );
                if let (Some(&first), Some(&last)) = (wire.points.first(), wire.points.last()) {
                    for ep in [first, last] {
                        let (ex, ey) = map_pt(ep);
                        let _ = writeln!(
                            svg,
                            "  <circle cx=\"{ex:.3}\" cy=\"{ey:.3}\" r=\"{:.3}\" fill=\"{hex}\" opacity=\"{op:.2}\"/>",
                            w_mm * 0.62
                        );
                    }
                }
            }
            // 接続点（ジャンクションドット）のみ明示
            for &(j_side, j_pos, j_col) in &layout_2d.junctions {
                if j_side != side {
                    continue;
                }
                let (jx, jy) = map_pt(j_pos);
                let jhex = rgba_hex(j_col);
                let jop = rgba_opacity(j_col, opacity);
                let _ = writeln!(
                    svg,
                    "  <circle cx=\"{jx:.3}\" cy=\"{jy:.3}\" r=\"0.62\" fill=\"{jhex}\" stroke=\"#0f172a\" stroke-width=\"0.16\" opacity=\"{jop:.2}\"/>"
                );
            }
        }
    }

    // ビア描画
    for via in &project.vias {
        let (cx, cy) = map_pt(via.pos);
        let pad_r = via.pad_um as f64 / 2000.0;
        let hole_r = via.drill_um as f64 / 2000.0;
        let _ = writeln!(
            svg,
            "  <circle cx=\"{cx:.3}\" cy=\"{cy:.3}\" r=\"{pad_r:.3}\" fill=\"#cbd5e1\" stroke=\"#0f172a\" stroke-width=\"0.2\"/>"
        );
        let _ = writeln!(
            svg,
            "  <circle cx=\"{cx:.3}\" cy=\"{cy:.3}\" r=\"{hole_r:.3}\" fill=\"#0f172a\"/>"
        );
    }

    // 部品描画
    if opts.show_components {
        for &side in render_order {
            let opacity = if side == panel.side {
                0.96
            } else {
                settings.inactive_side_opacity.max(0.22)
            };
            for comp in project.components.iter().filter(|c| c.side == side) {
                let Some(def) = library
                    .get_component(&comp.component_id)
                    .or(comp.snapshot.as_ref())
                else {
                    continue;
                };
                write_component_svg(svg, comp, def, &map_pt, opacity, opts.show_labels);
            }
        }
    }

    // テキスト注釈
    for t in &project.texts {
        if t.side != panel.side && !opts.show_opposite_side {
            continue;
        }
        let opacity = if t.side == panel.side {
            1.0
        } else {
            settings.inactive_side_opacity
        };
        let (x, y) = map_pt(t.pos);
        let col = t
            .color_override
            .map(rgba_hex)
            .unwrap_or_else(|| "#f8fafc".to_string());
        let size_mm = (t.size_um as f64 / 1000.0).max(1.2);
        let _ = writeln!(
            svg,
            "  <text x=\"{x:.3}\" y=\"{y:.3}\" font-family=\"sans-serif\" font-size=\"{size_mm:.3}\" fill=\"{col}\" opacity=\"{opacity:.2}\">{}</text>",
            xml_escape(&t.text)
        );
    }
}

fn write_component_svg<F>(
    svg: &mut String,
    comp: &PlacedComponent,
    base_def: &ComponentDef,
    map_pt: &F,
    opacity: f32,
    show_labels: bool,
) where
    F: Fn(Coord) -> (f64, f64),
{
    let eff = comp.effective_def(base_def);
    let def: &ComponentDef = eff.as_ref();
    let _ = writeln!(svg, "  <g opacity=\"{opacity:.2}\">");
    if is_ceramic_capacitor(def) {
        // Issue #3: 青い丸みのあるディップ型セラミックコンデンサ
        let (p1, p2) = if def.variable_span
            && let Some(end) = comp.span_end
        {
            (comp.pos, end)
        } else {
            let pins = comp.world_pins(def);
            if pins.len() >= 2 {
                (pins[0].2, pins[1].2)
            } else {
                (comp.pos, comp.pos.offset(2540, 0))
            }
        };
        let (x1, y1) = map_pt(p1);
        let (x2, y2) = map_pt(p2);
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = (dx * dx + dy * dy).sqrt().max(0.1);
        let angle_deg = dy.atan2(dx).to_degrees();
        let cx = (x1 + x2) * 0.5;
        let cy = (y1 + y2) * 0.5;
        let _ = writeln!(
            svg,
            "    <line x1=\"{x1:.3}\" y1=\"{y1:.3}\" x2=\"{x2:.3}\" y2=\"{y2:.3}\" stroke=\"#cbd5e1\" stroke-width=\"0.60\" stroke-linecap=\"round\"/>"
        );
        let rx = (len * 0.44).clamp(1.6, 2.7);
        let ry = 1.25_f64;
        let mark = ceramic_cap_marking(&comp.value);
        let _ = writeln!(
            svg,
            "    <g transform=\"translate({cx:.3},{cy:.3}) rotate({angle_deg:.2})\">"
        );
        let _ = writeln!(
            svg,
            "      <rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" rx=\"{ry:.3}\" fill=\"#2a84e0\" stroke=\"#164a98\" stroke-width=\"0.24\"/>",
            -rx,
            -ry,
            rx * 2.0,
            ry * 2.0
        );
        let _ = writeln!(
            svg,
            "      <ellipse cx=\"{:.3}\" cy=\"{:.3}\" rx=\"{:.3}\" ry=\"{:.3}\" fill=\"#93c5fd\" opacity=\"0.42\"/>",
            -rx * 0.12,
            -ry * 0.34,
            rx * 0.58,
            ry * 0.28
        );
        let _ = writeln!(
            svg,
            "      <text x=\"0\" y=\"0.1\" font-family=\"sans-serif\" font-size=\"1.05\" font-weight=\"bold\" fill=\"#0f172a\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            xml_escape(&mark)
        );
        let _ = writeln!(svg, "    </g>");
    } else if def.variable_span
        && let Some(end) = comp.span_end
    {
        let (x1, y1) = map_pt(comp.pos);
        let (x2, y2) = map_pt(end);
        let _ = writeln!(
            svg,
            "    <line x1=\"{x1:.3}\" y1=\"{y1:.3}\" x2=\"{x2:.3}\" y2=\"{y2:.3}\" stroke=\"#cbd5e1\" stroke-width=\"0.62\" stroke-linecap=\"round\"/>"
        );
        if is_vertical_axial(def, comp.pos, end) {
            // Issue #2: 隣接ピン（1ピッチ）時の縦置き立ち抵抗・立ちダイオード表現
            let body_r = (def.span_body_width_um as f64 / 2000.0).clamp(1.30, 1.75);
            let fill = rgba_hex(def.span_body_color);
            let _ = writeln!(
                svg,
                "    <circle cx=\"{x1:.3}\" cy=\"{y1:.3}\" r=\"{body_r:.3}\" fill=\"{fill}\" stroke=\"#1e293b\" stroke-width=\"0.24\"/>"
            );
            if is_color_coded_resistor(def)
                && let Some(bands) = resistor_color_bands(&comp.value)
                && let Some(&b0) = bands.first()
            {
                let b0_hex = rgba_hex(b0);
                let _ = writeln!(
                    svg,
                    "    <circle cx=\"{x1:.3}\" cy=\"{y1:.3}\" r=\"{:.3}\" fill=\"none\" stroke=\"{b0_hex}\" stroke-width=\"0.30\"/>",
                    body_r * 0.72
                );
                if let Some(&b1) = bands.get(1) {
                    let b1_hex = rgba_hex(b1);
                    let _ = writeln!(
                        svg,
                        "    <circle cx=\"{x1:.3}\" cy=\"{y1:.3}\" r=\"{:.3}\" fill=\"none\" stroke=\"{b1_hex}\" stroke-width=\"0.24\"/>",
                        body_r * 0.46
                    );
                }
            } else if let Some(band) = def.polarity_band_color {
                let bhex = rgba_hex(band);
                let _ = writeln!(
                    svg,
                    "    <circle cx=\"{x1:.3}\" cy=\"{y1:.3}\" r=\"{:.3}\" fill=\"none\" stroke=\"{bhex}\" stroke-width=\"0.30\"/>",
                    body_r * 0.74
                );
            }
            // 上部折り返しリード（1番ピン中心から2番ピンへ渡る銀線：縁取り＋銀芯）
            let _ = writeln!(
                svg,
                "    <line x1=\"{x1:.3}\" y1=\"{y1:.3}\" x2=\"{x2:.3}\" y2=\"{y2:.3}\" stroke=\"#1e293b\" stroke-width=\"0.86\" stroke-linecap=\"round\"/>"
            );
            let _ = writeln!(
                svg,
                "    <line x1=\"{x1:.3}\" y1=\"{y1:.3}\" x2=\"{x2:.3}\" y2=\"{y2:.3}\" stroke=\"#eef2f8\" stroke-width=\"0.56\" stroke-linecap=\"round\"/>"
            );
            let _ = writeln!(
                svg,
                "    <circle cx=\"{x1:.3}\" cy=\"{y1:.3}\" r=\"0.36\" fill=\"#e2e8f0\" stroke=\"#1e293b\" stroke-width=\"0.14\"/>"
            );
        } else {
            // 横置きアキシャル（カラーコード帯対応・ひょうたん型ディテール）
            let dx = x2 - x1;
            let dy = y2 - y1;
            let len = (dx * dx + dy * dy).sqrt().max(0.1);
            let angle_deg = dy.atan2(dx).to_degrees();
            let cx = (x1 + x2) * 0.5;
            let cy = (y1 + y2) * 0.5;
            let body_l = (def.span_body_length_um as f64 / 1000.0).min(len * 0.78);
            let body_w = (def.span_body_width_um as f64 / 1000.0).max(1.2);
            let fill = rgba_hex(def.span_body_color);
            let _ = writeln!(
                svg,
                "    <g transform=\"translate({cx:.3},{cy:.3}) rotate({angle_deg:.2})\">"
            );
            if is_color_coded_resistor(def) {
                let cap_l = (body_l * 0.22).min(1.5);
                let waist_w = body_w * 0.84;
                // 中央くびれ胴体 + 両端キャップ
                let _ = writeln!(
                    svg,
                    "      <rect x=\"{:.3}\" y=\"{:.3}\" width=\"{body_l:.3}\" height=\"{waist_w:.3}\" rx=\"0.4\" fill=\"{fill}\" stroke=\"#1e293b\" stroke-width=\"0.20\"/>",
                    -body_l * 0.5,
                    -waist_w * 0.5
                );
                let _ = writeln!(
                    svg,
                    "      <rect x=\"{:.3}\" y=\"{:.3}\" width=\"{cap_l:.3}\" height=\"{body_w:.3}\" rx=\"0.5\" fill=\"{fill}\" stroke=\"#1e293b\" stroke-width=\"0.20\"/>",
                    -body_l * 0.5,
                    -body_w * 0.5
                );
                let _ = writeln!(
                    svg,
                    "      <rect x=\"{:.3}\" y=\"{:.3}\" width=\"{cap_l:.3}\" height=\"{body_w:.3}\" rx=\"0.5\" fill=\"{fill}\" stroke=\"#1e293b\" stroke-width=\"0.20\"/>",
                    body_l * 0.5 - cap_l,
                    -body_w * 0.5
                );
                // カラーコード帯 (Issue #7)
                if let Some(bands) = resistor_color_bands(&comp.value) {
                    let n = bands.len();
                    let bw = (body_l * (if n >= 5 { 0.085 } else { 0.10 })).clamp(0.32, 0.72);
                    for (bi, &bcol) in bands.iter().enumerate() {
                        let frac = match n {
                            1 => 0.0,
                            4 => [-0.30, -0.11, 0.08, 0.31][bi],
                            5 => [-0.33, -0.17, -0.01, 0.15, 0.33][bi],
                            _ => -0.3 + 0.6 * (bi as f64 / (n - 1).max(1) as f64),
                        };
                        let bx = body_l * frac - bw * 0.5;
                        let bh = if frac.abs() > 0.28 {
                            body_w * 0.94
                        } else {
                            waist_w * 0.96
                        };
                        let _ = writeln!(
                            svg,
                            "      <rect x=\"{bx:.3}\" y=\"{:.3}\" width=\"{bw:.3}\" height=\"{bh:.3}\" fill=\"{}\"/>",
                            -bh * 0.5,
                            rgba_hex(bcol)
                        );
                    }
                }
                // 上面ハイライト
                let _ = writeln!(
                    svg,
                    "      <rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{:.3}\" rx=\"0.2\" fill=\"#ffffff\" opacity=\"0.24\"/>",
                    -body_l * 0.42,
                    -waist_w * 0.36,
                    body_l * 0.84,
                    waist_w * 0.22
                );
            } else {
                let _ = writeln!(
                    svg,
                    "      <rect x=\"{:.3}\" y=\"{:.3}\" width=\"{body_l:.3}\" height=\"{body_w:.3}\" rx=\"0.5\" fill=\"{fill}\" stroke=\"#1e293b\" stroke-width=\"0.22\"/>",
                    -body_l * 0.5,
                    -body_w * 0.5
                );
                if let Some(band) = def.polarity_band_color {
                    let bhex = rgba_hex(band);
                    let _ = writeln!(
                        svg,
                        "      <rect x=\"{:.3}\" y=\"{:.3}\" width=\"{:.3}\" height=\"{body_w:.3}\" fill=\"{bhex}\"/>",
                        body_l * 0.22,
                        -body_w * 0.5,
                        body_l * 0.16
                    );
                }
            }
            let _ = writeln!(svg, "    </g>");
        }
    } else {
        let is_led = def.id.to_ascii_lowercase().contains("led")
            && !def.id.to_ascii_lowercase().contains("7seg");
        for (g_idx, g) in def.graphics.iter().enumerate() {
            match g {
                GraphicPrimitive::Rect {
                    min,
                    max,
                    fill,
                    stroke,
                    stroke_width_um,
                    ..
                } => {
                    let corners = [
                        comp.local_to_world(*min),
                        comp.local_to_world(Coord::new(max.x, min.y)),
                        comp.local_to_world(*max),
                        comp.local_to_world(Coord::new(min.x, max.y)),
                    ];
                    let pts = corners
                        .iter()
                        .map(|p| {
                            let (x, y) = map_pt(*p);
                            format!("{x:.3},{y:.3}")
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    let fill_attr = fill.map(rgba_hex).unwrap_or_else(|| "none".to_string());
                    let stroke_attr = stroke.map(rgba_hex).unwrap_or_else(|| "none".to_string());
                    let sw = (*stroke_width_um as f64 / 1000.0).max(0.15);
                    let _ = writeln!(
                        svg,
                        "    <polygon points=\"{pts}\" fill=\"{fill_attr}\" stroke=\"{stroke_attr}\" stroke-width=\"{sw:.3}\"/>"
                    );
                }
                GraphicPrimitive::Circle {
                    center,
                    radius_um,
                    fill,
                    stroke,
                    stroke_width_um,
                } => {
                    let (cx, cy) = map_pt(comp.local_to_world(*center));
                    let r = *radius_um as f64 / 1000.0;
                    let fill_eff = if is_led && g_idx == 0 {
                        fill.map(|c| led_color_from_value(&comp.value, c))
                    } else {
                        *fill
                    };
                    let fill_attr = fill_eff.map(rgba_hex).unwrap_or_else(|| "none".to_string());
                    let stroke_attr = stroke.map(rgba_hex).unwrap_or_else(|| "none".to_string());
                    let sw = (*stroke_width_um as f64 / 1000.0).max(0.15);
                    let _ = writeln!(
                        svg,
                        "    <circle cx=\"{cx:.3}\" cy=\"{cy:.3}\" r=\"{r:.3}\" fill=\"{fill_attr}\" stroke=\"{stroke_attr}\" stroke-width=\"{sw:.3}\"/>"
                    );
                    if is_led && g_idx == 0 {
                        let _ = writeln!(
                            svg,
                            "    <circle cx=\"{:.3}\" cy=\"{:.3}\" r=\"{:.3}\" fill=\"#ffffff\" opacity=\"0.38\"/>",
                            cx - r * 0.28,
                            cy - r * 0.28,
                            r * 0.28
                        );
                    }
                }
                GraphicPrimitive::Line {
                    start,
                    end,
                    stroke,
                    stroke_width_um,
                } => {
                    let (x1, y1) = map_pt(comp.local_to_world(*start));
                    let (x2, y2) = map_pt(comp.local_to_world(*end));
                    let sw = (*stroke_width_um as f64 / 1000.0).max(0.15);
                    let _ = writeln!(
                        svg,
                        "    <line x1=\"{x1:.3}\" y1=\"{y1:.3}\" x2=\"{x2:.3}\" y2=\"{y2:.3}\" stroke=\"{}\" stroke-width=\"{sw:.3}\" stroke-linecap=\"round\"/>",
                        rgba_hex(*stroke)
                    );
                }
                GraphicPrimitive::Polyline {
                    points,
                    stroke,
                    stroke_width_um,
                    closed,
                    fill,
                } => {
                    let pts = points
                        .iter()
                        .map(|p| {
                            let (x, y) = map_pt(comp.local_to_world(*p));
                            format!("{x:.3},{y:.3}")
                        })
                        .collect::<Vec<_>>()
                        .join(" ");
                    let sw = (*stroke_width_um as f64 / 1000.0).max(0.15);
                    let fill_attr = fill.map(rgba_hex).unwrap_or_else(|| "none".to_string());
                    let tag = if *closed { "polygon" } else { "polyline" };
                    let _ = writeln!(
                        svg,
                        "    <{tag} points=\"{pts}\" fill=\"{fill_attr}\" stroke=\"{}\" stroke-width=\"{sw:.3}\"/>",
                        rgba_hex(*stroke)
                    );
                }
                GraphicPrimitive::Text {
                    pos,
                    text,
                    size_um,
                    color,
                } => {
                    let (x, y) = map_pt(comp.local_to_world(*pos));
                    let sz = (*size_um as f64 / 1000.0).max(0.9);
                    let _ = writeln!(
                        svg,
                        "    <text x=\"{x:.3}\" y=\"{y:.3}\" font-family=\"sans-serif\" font-size=\"{sz:.3}\" fill=\"{}\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
                        rgba_hex(*color),
                        xml_escape(text)
                    );
                }
            }
        }
    }

    // ピン描画（縦置き立ち抵抗・ダイオードの1番ピンは直立ボディ下になるため省略）
    let is_vert_axial = !is_ceramic_capacitor(def)
        && def.variable_span
        && comp
            .span_end
            .is_some_and(|e| is_vertical_axial(def, comp.pos, e));
    for (num, _, wpos) in comp.world_pins(def) {
        if is_vert_axial && num == "1" {
            continue;
        }
        let (px, py) = map_pt(wpos);
        let fill = if num == "1" { "#f59e0b" } else { "#e2e8f0" };
        let _ = writeln!(
            svg,
            "    <circle cx=\"{px:.3}\" cy=\"{py:.3}\" r=\"0.55\" fill=\"{fill}\" stroke=\"#0f172a\" stroke-width=\"0.16\"/>"
        );
    }

    // 参照記号・定数ラベル
    if show_labels && comp.show_label {
        let center = comp.world_bounds(def).center().add(comp.label_offset);
        let (lx, ly) = map_pt(center);
        let text = if comp.value.is_empty() {
            comp.ref_des.clone()
        } else {
            format!("{} {}", comp.ref_des, comp.value)
        };
        let _ = writeln!(
            svg,
            "    <text x=\"{lx:.3}\" y=\"{ly:.3}\" font-family=\"sans-serif\" font-size=\"1.45\" font-weight=\"bold\" fill=\"#ffffff\" stroke=\"#0f172a\" stroke-width=\"0.28\" paint-order=\"stroke\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text>",
            xml_escape(&text)
        );
    }
    let _ = writeln!(svg, "  </g>");
}

/// SVGファイルとして出力する
pub fn export_svg_file(
    path: &Path,
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    settings: &AppSettings,
    opts: &ExportOptions,
) -> AppResult<()> {
    let svg = render_svg(project, board, library, settings, opts);
    atomic_write_text(path, &svg)
}

/// SVGをラスタライズし，(幅px, 高さpx, RGBAピクセル, PNGバイト列) を生成する
pub fn render_raster_image(
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    settings: &AppSettings,
    opts: &ExportOptions,
) -> AppResult<(u32, u32, Vec<u8>, Vec<u8>)> {
    let svg = render_svg(project, board, library, settings, opts);
    let mut usvg_opts = resvg::usvg::Options::default();
    usvg_opts.fontdb_mut().load_system_fonts();
    let tree = resvg::usvg::Tree::from_str(&svg, &usvg_opts).map_err(|e| {
        AppError::new(
            "EXP_SVG_PARSE",
            "SVGレンダリングの解析に失敗しました",
            e.to_string(),
        )
    })?;

    let dpi = opts.dpi.clamp(72, 600) as f32;
    let scale = dpi / 96.0;
    let size = tree.size();
    let width = ((size.width() * scale).ceil() as u32).clamp(16, 8192);
    let height = ((size.height() * scale).ceil() as u32).clamp(16, 8192);

    let mut pixmap = tiny_skia::Pixmap::new(width, height).ok_or_else(|| {
        AppError::new(
            "EXP_PIXMAP",
            "PNGレンダリング用画像バッファの確保に失敗しました",
            format!("{width}x{height}"),
        )
    })?;

    let transform = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for px in pixmap.pixels() {
        let a = px.alpha();
        if a == 0 {
            rgba.extend_from_slice(&[0, 0, 0, 0]);
        } else {
            let af = a as f32 / 255.0;
            let r = ((px.red() as f32 / af).round()).clamp(0.0, 255.0) as u8;
            let g = ((px.green() as f32 / af).round()).clamp(0.0, 255.0) as u8;
            let b = ((px.blue() as f32 / af).round()).clamp(0.0, 255.0) as u8;
            rgba.extend_from_slice(&[r, g, b, a]);
        }
    }

    let png_bytes = pixmap
        .encode_png()
        .map_err(|e| AppError::new("EXP_PNG_ENC", "PNGエンコードに失敗しました", e.to_string()))?;

    Ok((width, height, rgba, png_bytes))
}

/// PNGファイルとして出力する
pub fn export_png_file(
    path: &Path,
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    settings: &AppSettings,
    opts: &ExportOptions,
) -> AppResult<()> {
    let (_, _, _, png_bytes) = render_raster_image(project, board, library, settings, opts)?;
    atomic_write_bytes(path, &png_bytes)
}

/// 実寸（1:1）印刷用ベクタPDFを生成する（1 pt = 25.4 / 72 mm で厳密計算・表裏同時出力対応）
pub fn export_exact_scale_pdf(
    path: &Path,
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    settings: &AppSettings,
    opts: &ExportOptions,
) -> AppResult<()> {
    const MM_TO_PT: f64 = 72.0 / 25.4;
    let bounds = board.outline.bounds();
    let board_w_mm = bounds.width() as f64 / 1000.0;
    let board_h_mm = bounds.height() as f64 / 1000.0;
    let margin_mm = opts.margin_mm.max(10.0);

    let ExportLayout {
        total_w: content_w_mm,
        total_h: content_h_mm,
        panels,
        fold_line,
        is_physical_fold,
    } = compute_export_layout(board_w_mm, board_h_mm, margin_mm, opts);

    // A4 縦 (210x297) または A4 横 (297x210) に 1:1 実寸で収まる場合は A4 中央配置
    let footer_reserve = 12.0;
    let req_h_mm = content_h_mm + footer_reserve;
    let (page_w_mm, page_h_mm) =
        if opts.pdf_a4_centered && content_w_mm <= 210.0 && req_h_mm <= 297.0 {
            (210.0, 297.0)
        } else if opts.pdf_a4_centered && content_w_mm <= 297.0 && req_h_mm <= 210.0 {
            (297.0, 210.0)
        } else {
            (content_w_mm, req_h_mm)
        };

    let page_w_pt = page_w_mm * MM_TO_PT;
    let page_h_pt = page_h_mm * MM_TO_PT;
    let shift_x_mm = (page_w_mm - content_w_mm) * 0.5;
    let shift_y_mm = ((page_h_mm - footer_reserve) - content_h_mm) * 0.5;

    let mut stream = String::with_capacity(if panels.len() > 1 {
        64 * 1024
    } else {
        32 * 1024
    });
    let _ = writeln!(stream, "1 J 1 j"); // 丸キャップ・丸ジョイン

    for panel in &panels {
        let mut shifted = *panel;
        shifted.origin_x_mm += shift_x_mm;
        shifted.origin_y_mm += shift_y_mm;
        render_board_panel_pdf(
            &mut stream,
            project,
            board,
            library,
            settings,
            opts,
            shifted,
            page_h_mm,
        );
    }

    // 両面同時出力時の折り返し軸（または区切り線）破線
    if let Some([fx1, fy1, fx2, fy2]) = fold_line {
        let px1 = (fx1 + shift_x_mm) * MM_TO_PT;
        let py1 = (page_h_mm - (fy1 + shift_y_mm)) * MM_TO_PT;
        let px2 = (fx2 + shift_x_mm) * MM_TO_PT;
        let py2 = (page_h_mm - (fy2 + shift_y_mm)) * MM_TO_PT;
        if is_physical_fold {
            let _ = writeln!(
                stream,
                "0.72 0.35 0.05 RG 0.85 w [5 3] 0 d {px1:.3} {py1:.3} m {px2:.3} {py2:.3} l S [] 0 d"
            );
        } else {
            let _ = writeln!(
                stream,
                "0.55 0.60 0.68 RG 0.6 w [2 4] 0 d {px1:.3} {py1:.3} m {px2:.3} {py2:.3} l S [] 0 d"
            );
        }
    }

    // 実寸確認用 25.4mm (10ピッチ) スケールバー＋メタ情報
    let bar_x = 12.0 * MM_TO_PT;
    let bar_y = 10.0 * MM_TO_PT;
    let bar_len = 25.4 * MM_TO_PT;
    let _ = writeln!(
        stream,
        "0 0 0 RG 0 0 0 rg 1.0 w {bar_x:.3} {bar_y:.3} m {:.3} {bar_y:.3} l S",
        bar_x + bar_len
    );
    let _ = writeln!(
        stream,
        "{bar_x:.3} {:.3} m {bar_x:.3} {:.3} l {:.3} {:.3} m {:.3} {:.3} l S",
        bar_y - 3.0,
        bar_y + 3.0,
        bar_x + bar_len,
        bar_y - 3.0,
        bar_x + bar_len,
        bar_y + 3.0
    );
    let mode_desc = match opts.resolved_side_mode() {
        ExportSideMode::TopOnly => format!(
            "Top | MirrorH: {} MirrorV: {}",
            opts.mirror_horizontal, opts.mirror_vertical
        ),
        ExportSideMode::BottomOnly => format!(
            "Bottom | MirrorH: {} MirrorV: {}",
            opts.mirror_horizontal, opts.mirror_vertical
        ),
        ExportSideMode::TopAndBottom => {
            format!("Top & Bottom | {}", opts.dual_guide_label_en())
        }
    };
    let title = pdf_ascii_safe(&format!(
        "NihiPerfCAD 1:1 Scale | {} | {} | Scale Bar = 25.40mm (1.00 inch)",
        project.name, mode_desc
    ));
    let _ = writeln!(
        stream,
        "BT /F1 8 Tf {bar_x:.3} {:.3} Td ({title}) Tj ET",
        bar_y + 6.0
    );

    let pdf_bytes = assemble_single_page_pdf(page_w_pt, page_h_pt, &stream);
    atomic_write_bytes(path, &pdf_bytes)
}

#[allow(clippy::too_many_arguments)]
fn render_board_panel_pdf(
    stream: &mut String,
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    settings: &AppSettings,
    opts: &ExportOptions,
    panel: PanelSpec,
    page_h_mm: f64,
) {
    const MM_TO_PT: f64 = 72.0 / 25.4;
    let bounds = board.outline.bounds();
    let board_w_mm = bounds.width() as f64 / 1000.0;
    let board_h_mm = bounds.height() as f64 / 1000.0;

    let map_pt = |c: Coord| -> (f64, f64) {
        let x_mm = if panel.mirror_x {
            (bounds.max_x - c.x) as f64 / 1000.0
        } else {
            (c.x - bounds.min_x) as f64 / 1000.0
        };
        let y_mm = if panel.mirror_y {
            (bounds.max_y - c.y) as f64 / 1000.0
        } else {
            (c.y - bounds.min_y) as f64 / 1000.0
        };
        let px = (panel.origin_x_mm + x_mm) * MM_TO_PT;
        let py = (page_h_mm - (panel.origin_y_mm + y_mm)) * MM_TO_PT;
        (px, py)
    };

    // パネル見出し（両面出力時・ルーラーと重ならない位置に配置）
    if let Some(hdr) = panel.header {
        let hx = panel.origin_x_mm * MM_TO_PT;
        let hy_mm = if panel.col_ruler_top && opts.show_rulers {
            panel.origin_y_mm - 4.0
        } else {
            panel.origin_y_mm - 2.0
        };
        let hy = (page_h_mm - hy_mm) * MM_TO_PT;
        let safe = pdf_ascii_safe(hdr);
        let _ = writeln!(
            stream,
            "0.1 0.12 0.18 rg BT /F1 7.5 Tf {hx:.3} {hy:.3} Td ({safe}) Tj ET"
        );
    }

    // 基板外形
    let bc = board.board_color;
    let _ = writeln!(
        stream,
        "{:.3} {:.3} {:.3} rg 0.1 0.1 0.1 RG 0.8 w",
        bc[0] as f64 / 255.0,
        bc[1] as f64 / 255.0,
        bc[2] as f64 / 255.0
    );
    match &board.outline {
        BoardOutline::Rect {
            width_um,
            height_um,
            ..
        } => {
            let x = panel.origin_x_mm * MM_TO_PT;
            let y = (page_h_mm - (panel.origin_y_mm + *height_um as f64 / 1000.0)) * MM_TO_PT;
            let w = (*width_um as f64 / 1000.0) * MM_TO_PT;
            let h = (*height_um as f64 / 1000.0) * MM_TO_PT;
            let _ = writeln!(stream, "{x:.3} {y:.3} {w:.3} {h:.3} re B");
        }
        BoardOutline::Circle {
            center,
            diameter_um,
        } => {
            let (cx, cy) = map_pt(*center);
            let r = (*diameter_um as f64 / 2000.0) * MM_TO_PT;
            pdf_circle(stream, cx, cy, r, "B");
        }
        BoardOutline::Polygon { points } => {
            if let Some(first) = points.first() {
                let (x0, y0) = map_pt(*first);
                let _ = writeln!(stream, "{x0:.3} {y0:.3} m");
                for p in points.iter().skip(1) {
                    let (x, y) = map_pt(*p);
                    let _ = writeln!(stream, "{x:.3} {y:.3} l");
                }
                let _ = writeln!(stream, "h B");
            }
        }
    }

    // 座標ルーラー（PDF実寸出力でも反転方向に完全追従してA,B,C.../1,2,3...を表示）
    if opts.show_rulers
        && let Some(grid) = board.hole_grids.first()
    {
        let col_y_pt = if panel.col_ruler_top {
            (page_h_mm - (panel.origin_y_mm - 1.2)) * MM_TO_PT
        } else {
            (page_h_mm - (panel.origin_y_mm + board_h_mm + 2.5)) * MM_TO_PT
        };
        let _ = writeln!(stream, "0.25 0.30 0.38 rg");
        for c in 0..grid.cols {
            let (px, _) = map_pt(Coord::new(
                grid.origin_x_um + (c as i32) * grid.pitch_x_um,
                grid.origin_y_um,
            ));
            let label = col_index_to_letters(c);
            let approx_half = (label.len() as f64) * 1.3;
            let _ = writeln!(
                stream,
                "BT /F1 4.5 Tf {:.3} {col_y_pt:.3} Td ({label}) Tj ET",
                px - approx_half
            );
        }
        let row_x_pt = if panel.row_ruler_left {
            (panel.origin_x_mm - 3.2) * MM_TO_PT
        } else {
            (panel.origin_x_mm + board_w_mm + 1.0) * MM_TO_PT
        };
        for r in 0..grid.rows {
            let (_, py) = map_pt(Coord::new(
                grid.origin_x_um,
                grid.origin_y_um + (r as i32) * grid.pitch_y_um,
            ));
            let _ = writeln!(
                stream,
                "BT /F1 4.5 Tf {row_x_pt:.3} {:.3} Td ({}) Tj ET",
                py - 1.4,
                r + 1
            );
        }
    }

    // プリワイヤ
    let _ = writeln!(stream, "0.83 0.64 0.35 RG");
    for pw in &board.prewires {
        if pw.points.len() < 2 {
            continue;
        }
        if pw.side != panel.side && !opts.show_opposite_side {
            continue;
        }
        let w_pt = (pw.width_um as f64 / 1000.0).max(0.35) * MM_TO_PT;
        let _ = writeln!(stream, "{w_pt:.3} w");
        let (x0, y0) = map_pt(pw.points[0]);
        let _ = writeln!(stream, "{x0:.3} {y0:.3} m");
        for p in pw.points.iter().skip(1) {
            let (x, y) = map_pt(*p);
            let _ = writeln!(stream, "{x:.3} {y:.3} l");
        }
        let _ = writeln!(stream, "S");
    }

    // ランドと穴
    for hole in board.resolved_holes() {
        let (cx, cy) = map_pt(hole.pos);
        let pad_r = (hole.pad_diameter_um as f64 / 2000.0) * MM_TO_PT;
        let hole_r = (hole.hole_diameter_um as f64 / 2000.0) * MM_TO_PT;
        let _ = writeln!(stream, "0.84 0.64 0.33 rg");
        pdf_circle(stream, cx, cy, pad_r, "f");
        let _ = writeln!(stream, "1 1 1 rg");
        pdf_circle(stream, cx, cy, hole_r, "f");
    }

    // 取付穴
    for mh in &board.mounting_holes {
        let (cx, cy) = map_pt(mh.pos);
        let r = (mh.diameter_um as f64 / 2000.0) * MM_TO_PT;
        let _ = writeln!(stream, "1 1 1 rg 0.3 0.3 0.3 RG 0.6 w");
        pdf_circle(stream, cx, cy, r, "B");
    }

    let pdf_sides_both = [panel.side.flip(), panel.side];
    let pdf_sides_single = [panel.side];
    let pdf_sides: &[Side] = if opts.show_opposite_side {
        &pdf_sides_both
    } else {
        &pdf_sides_single
    };

    // 配線（非アクティブ面 → アクティブ面の順，重複レーンずらし・接続ドット反映）
    if opts.show_wires {
        let layout_2d = compute_wire_layout_2d(&project.wires, settings);
        let wire_map: std::collections::HashMap<u64, &crate::model::Wire> =
            project.wires.iter().map(|w| (w.uid, w)).collect();
        for &side in pdf_sides {
            let is_active = side == panel.side;
            let ordered = match side {
                Side::Top => &layout_2d.ordered_uids_top,
                Side::Bottom => &layout_2d.ordered_uids_bottom,
            };
            for &uid in ordered {
                let Some(&wire) = wire_map.get(&uid) else {
                    continue;
                };
                let draw_pts = layout_2d
                    .display_points
                    .get(&uid)
                    .map(|v| v.as_slice())
                    .unwrap_or(&wire.points);
                if draw_pts.len() < 2 {
                    continue;
                }
                let col = wire
                    .color_override
                    .unwrap_or_else(|| settings.wire_colors.color_for(wire.side, wire.kind));
                let blend = if is_active { 1.0 } else { 0.45 };
                let r = (col[0] as f64 / 255.0) * blend + 0.55 * (1.0 - blend);
                let g = (col[1] as f64 / 255.0) * blend + 0.55 * (1.0 - blend);
                let b = (col[2] as f64 / 255.0) * blend + 0.55 * (1.0 - blend);
                let w_pt = (wire.width_um as f64 / 1000.0).max(0.35) * MM_TO_PT;
                if layout_2d.needs_halo.contains(&uid) && is_active {
                    let halo_pt = w_pt + 0.45 * MM_TO_PT;
                    let _ = writeln!(stream, "1 1 1 RG {halo_pt:.3} w [] 0 d");
                    let (x0, y0) = map_pt(draw_pts[0]);
                    let _ = writeln!(stream, "{x0:.3} {y0:.3} m");
                    for p in draw_pts.iter().skip(1) {
                        let (x, y) = map_pt(*p);
                        let _ = writeln!(stream, "{x:.3} {y:.3} l");
                    }
                    let _ = writeln!(stream, "S");
                }
                let _ = writeln!(stream, "{r:.3} {g:.3} {b:.3} RG {w_pt:.3} w");
                if matches!(wire.kind, WireKind::Enamel) {
                    let _ = writeln!(stream, "[4 2] 0 d");
                } else if !is_active {
                    let _ = writeln!(stream, "[2 2] 0 d");
                } else {
                    let _ = writeln!(stream, "[] 0 d");
                }
                let (x0, y0) = map_pt(draw_pts[0]);
                let _ = writeln!(stream, "{x0:.3} {y0:.3} m");
                for p in draw_pts.iter().skip(1) {
                    let (x, y) = map_pt(*p);
                    let _ = writeln!(stream, "{x:.3} {y:.3} l");
                }
                let _ = writeln!(stream, "S");
            }
            for &(j_side, j_pos, j_col) in &layout_2d.junctions {
                if j_side != side {
                    continue;
                }
                let (jx, jy) = map_pt(j_pos);
                let blend = if is_active { 1.0 } else { 0.45 };
                let r = (j_col[0] as f64 / 255.0) * blend + 0.55 * (1.0 - blend);
                let g = (j_col[1] as f64 / 255.0) * blend + 0.55 * (1.0 - blend);
                let b = (j_col[2] as f64 / 255.0) * blend + 0.55 * (1.0 - blend);
                let _ = writeln!(stream, "{r:.3} {g:.3} {b:.3} rg");
                pdf_circle(stream, jx, jy, 0.58 * MM_TO_PT, "f");
            }
        }
        let _ = writeln!(stream, "[] 0 d");
    }

    // 部品外形・ピン・RefDes
    if opts.show_components {
        for &side in pdf_sides {
            let is_active = side == panel.side;
            for comp in project.components.iter().filter(|c| c.side == side) {
                let Some(def) = library
                    .get_component(&comp.component_id)
                    .or(comp.snapshot.as_ref())
                else {
                    continue;
                };
                let b = comp.world_bounds(def);
                let (x1, y1) = map_pt(Coord::new(b.min_x, b.min_y));
                let (x2, y2) = map_pt(Coord::new(b.max_x, b.max_y));
                let rx = x1.min(x2);
                let ry = y1.min(y2);
                let rw = (x2 - x1).abs();
                let rh = (y2 - y1).abs();
                if is_active {
                    let _ = writeln!(
                        stream,
                        "[] 0 d 0.15 0.18 0.25 RG 0.7 w {rx:.3} {ry:.3} {rw:.3} {rh:.3} re S"
                    );
                } else {
                    let _ = writeln!(
                        stream,
                        "[2 2] 0 d 0.55 0.58 0.65 RG 0.45 w {rx:.3} {ry:.3} {rw:.3} {rh:.3} re S [] 0 d"
                    );
                }

                for (_, _, p) in comp.world_pins(def) {
                    let (px, py) = map_pt(p);
                    let _ = writeln!(stream, "0.1 0.1 0.1 rg");
                    pdf_circle(stream, px, py, 0.45 * MM_TO_PT, "f");
                }

                if opts.show_labels && comp.show_label {
                    let (cx, cy) = map_pt(b.center());
                    let label = pdf_ascii_safe(&comp.ref_des);
                    let gray = if is_active { 0.0 } else { 0.45 };
                    let _ = writeln!(
                        stream,
                        "{gray:.2} {gray:.2} {gray:.2} rg BT /F1 6 Tf {:.3} {:.3} Td ({label}) Tj ET",
                        cx - 4.0,
                        cy - 2.0
                    );
                }
            }
        }
    }

    // 右側境界の未使用警告抑制用（将来ルーラー拡張にも利用）
    let _ = board_w_mm;
}

fn pdf_circle(stream: &mut String, cx: f64, cy: f64, r: f64, op: &str) {
    let k = r * 0.5522847498;
    let _ = writeln!(stream, "{:.3} {:.3} m", cx + r, cy);
    let _ = writeln!(
        stream,
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c",
        cx + r,
        cy + k,
        cx + k,
        cy + r,
        cx,
        cy + r
    );
    let _ = writeln!(
        stream,
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c",
        cx - k,
        cy + r,
        cx - r,
        cy + k,
        cx - r,
        cy
    );
    let _ = writeln!(
        stream,
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c",
        cx - r,
        cy - k,
        cx - k,
        cy - r,
        cx,
        cy - r
    );
    let _ = writeln!(
        stream,
        "{:.3} {:.3} {:.3} {:.3} {:.3} {:.3} c {op}",
        cx + k,
        cy - r,
        cx + r,
        cy - k,
        cx + r,
        cy
    );
}

fn pdf_ascii_safe(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii() && !c.is_ascii_control() {
                match c {
                    '(' => '[',
                    ')' => ']',
                    '\\' => '/',
                    other => other,
                }
            } else {
                '_'
            }
        })
        .collect()
}

fn assemble_single_page_pdf(page_w_pt: f64, page_h_pt: f64, content: &str) -> Vec<u8> {
    let mut pdf = Vec::new();
    pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");

    let mut offsets = vec![0usize];
    let objects = [
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string(),
        "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_string(),
        format!(
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w_pt:.3} {page_h_pt:.3}] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>\nendobj\n"
        ),
        "4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>\nendobj\n".to_string(),
        format!(
            "5 0 obj\n<< /Length {} >>\nstream\n{}endstream\nendobj\n",
            content.len(),
            content
        ),
    ];

    for obj in &objects {
        offsets.push(pdf.len());
        pdf.extend_from_slice(obj.as_bytes());
    }

    let xref_pos = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", offsets.len()).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for &off in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
            offsets.len()
        )
        .as_bytes(),
    );
    pdf
}
