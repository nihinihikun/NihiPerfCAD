use egui::{Color32, Context, FontData, FontDefinitions, FontFamily, Stroke, Visuals};
use nihiperfcad_core::config::ThemeMode;
use nihiperfcad_core::i18n::Language;
use nihiperfcad_core::model::Side;
use std::sync::Arc;

pub fn rgba_to_color32(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

pub fn with_alpha_scale(c: [u8; 4], scale: f32) -> Color32 {
    let a = ((c[3] as f32) * scale.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], a)
}

/// キャンバス表示用のテーマ・表裏連動カラーパレット
#[derive(Debug, Clone, Copy)]
pub struct CanvasPalette {
    pub background: Color32,
    pub grid_minor: Color32,
    pub grid_major: Color32,
    pub ruler_text: Color32,
    pub board_shadow: Color32,
    pub board_border: Color32,
    pub pad_copper: Color32,
    pub pad_stroke: Color32,
    pub hole_fill: Color32,
    pub prewire_copper: Color32,
    pub label_text: Color32,
    pub label_bg: Color32,
    pub snap_cursor: Color32,
    pub box_select_fill: Color32,
    pub box_select_stroke: Color32,
}

impl CanvasPalette {
    /// テーマ（ライト/ダーク）と表示面（表面/裏面）に応じた背景・配色を返す．
    /// テーマから大きく逸脱せず，表面＝クール系・裏面＝ほんのり暖色系で直感的に識別可能にする．
    pub fn for_theme_and_side(mode: ThemeMode, view_side: Side) -> Self {
        match (mode, view_side) {
            (ThemeMode::Dark, Side::Top) => Self {
                background: Color32::from_rgb(18, 25, 36),
                grid_minor: Color32::from_rgba_unmultiplied(148, 175, 210, 24),
                grid_major: Color32::from_rgba_unmultiplied(148, 175, 210, 52),
                ruler_text: Color32::from_rgb(198, 212, 230),
                board_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 115),
                board_border: Color32::from_rgb(148, 168, 194),
                pad_copper: Color32::from_rgb(218, 168, 86),
                pad_stroke: Color32::from_rgb(140, 100, 36),
                hole_fill: Color32::from_rgb(18, 24, 34),
                prewire_copper: Color32::from_rgb(210, 158, 78),
                label_text: Color32::from_rgb(248, 250, 252),
                label_bg: Color32::from_rgba_unmultiplied(15, 23, 42, 188),
                snap_cursor: Color32::from_rgb(56, 189, 248),
                box_select_fill: Color32::from_rgba_unmultiplied(56, 189, 248, 36),
                box_select_stroke: Color32::from_rgb(56, 189, 248),
            },
            (ThemeMode::Dark, Side::Bottom) => Self {
                // 裏面（ハンダ面）：落ち着いた深みのある暖色ブロンズスレート
                background: Color32::from_rgb(36, 27, 23),
                grid_minor: Color32::from_rgba_unmultiplied(214, 178, 148, 24),
                grid_major: Color32::from_rgba_unmultiplied(214, 178, 148, 52),
                ruler_text: Color32::from_rgb(232, 212, 192),
                board_shadow: Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                board_border: Color32::from_rgb(198, 164, 134),
                pad_copper: Color32::from_rgb(224, 174, 92),
                pad_stroke: Color32::from_rgb(142, 102, 38),
                hole_fill: Color32::from_rgb(30, 22, 19),
                prewire_copper: Color32::from_rgb(222, 168, 86),
                label_text: Color32::from_rgb(252, 248, 242),
                label_bg: Color32::from_rgba_unmultiplied(32, 22, 18, 192),
                snap_cursor: Color32::from_rgb(251, 191, 36),
                box_select_fill: Color32::from_rgba_unmultiplied(251, 191, 36, 34),
                box_select_stroke: Color32::from_rgb(251, 191, 36),
            },
            (ThemeMode::Light, Side::Top) => Self {
                background: Color32::from_rgb(232, 240, 249),
                grid_minor: Color32::from_rgba_unmultiplied(64, 90, 124, 28),
                grid_major: Color32::from_rgba_unmultiplied(64, 90, 124, 60),
                ruler_text: Color32::from_rgb(28, 44, 68),
                board_shadow: Color32::from_rgba_unmultiplied(15, 23, 42, 55),
                board_border: Color32::from_rgb(30, 48, 72),
                pad_copper: Color32::from_rgb(216, 164, 78),
                pad_stroke: Color32::from_rgb(132, 92, 30),
                hole_fill: Color32::from_rgb(238, 244, 250),
                prewire_copper: Color32::from_rgb(206, 152, 68),
                label_text: Color32::from_rgb(255, 255, 255),
                label_bg: Color32::from_rgba_unmultiplied(15, 23, 42, 200),
                snap_cursor: Color32::from_rgb(2, 132, 199),
                box_select_fill: Color32::from_rgba_unmultiplied(2, 132, 199, 36),
                box_select_stroke: Color32::from_rgb(2, 132, 199),
            },
            (ThemeMode::Light, Side::Bottom) => Self {
                // 裏面（ハンダ面）：ライトテーマ調和の温かみのある薄サンドベージュ
                background: Color32::from_rgb(246, 238, 226),
                grid_minor: Color32::from_rgba_unmultiplied(128, 92, 62, 28),
                grid_major: Color32::from_rgba_unmultiplied(128, 92, 62, 60),
                ruler_text: Color32::from_rgb(78, 48, 28),
                board_shadow: Color32::from_rgba_unmultiplied(45, 28, 15, 58),
                board_border: Color32::from_rgb(84, 54, 34),
                pad_copper: Color32::from_rgb(218, 166, 80),
                pad_stroke: Color32::from_rgb(134, 94, 32),
                hole_fill: Color32::from_rgb(246, 238, 226),
                prewire_copper: Color32::from_rgb(210, 154, 68),
                label_text: Color32::from_rgb(255, 255, 255),
                label_bg: Color32::from_rgba_unmultiplied(54, 34, 22, 205),
                snap_cursor: Color32::from_rgb(194, 92, 12),
                box_select_fill: Color32::from_rgba_unmultiplied(217, 119, 6, 36),
                box_select_stroke: Color32::from_rgb(217, 119, 6),
            },
        }
    }
}

/// ライト / ダークテーマを egui コンテキストへ適用する
pub fn apply_theme(ctx: &Context, mode: ThemeMode) {
    let mut visuals = match mode {
        ThemeMode::Dark => {
            let mut v = Visuals::dark();
            v.panel_fill = Color32::from_rgb(26, 31, 41);
            v.window_fill = Color32::from_rgb(30, 36, 48);
            v.extreme_bg_color = Color32::from_rgb(18, 22, 30);
            v.faint_bg_color = Color32::from_rgb(36, 43, 56);
            v.selection.bg_fill = Color32::from_rgb(2, 132, 199);
            v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(125, 211, 252));
            v
        }
        ThemeMode::Light => {
            let mut v = Visuals::light();
            v.panel_fill = Color32::from_rgb(246, 248, 251);
            v.window_fill = Color32::from_rgb(255, 255, 255);
            v.extreme_bg_color = Color32::from_rgb(232, 237, 244);
            v.faint_bg_color = Color32::from_rgb(238, 242, 248);
            v.selection.bg_fill = Color32::from_rgb(14, 165, 233);
            v.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(3, 105, 161));
            v
        }
    };
    visuals.window_corner_radius = egui::CornerRadius::same(6);
    ctx.set_visuals(visuals);
}

/// 表示言語とOS（Windows / macOS / Linux）に応じてシステムフォントをマルチスクリプト・フォールバック付きで登録する
/// （日本語・英語・簡体字・繁体字・韓国語・欧州言語を文字化けなく混在表示可能）
pub fn install_fonts_for_language(ctx: &Context, lang: Language) -> Option<String> {
    let mut fonts = FontDefinitions::default();
    let candidates = nihiperfcad_core::i18n::system_font_candidates(lang);

    let mut loaded_names = Vec::new();
    for (name, path) in candidates {
        if let Ok(bytes) = std::fs::read(&path) {
            fonts
                .font_data
                .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
            loaded_names.push(name);
        }
    }

    if loaded_names.is_empty() {
        return None;
    }

    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        for (idx, nm) in loaded_names.iter().enumerate() {
            list.insert(idx, nm.clone());
        }
    }
    if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
        for nm in &loaded_names {
            list.push(nm.clone());
        }
    }
    ctx.set_fonts(fonts);
    Some(loaded_names.join(", "))
}
