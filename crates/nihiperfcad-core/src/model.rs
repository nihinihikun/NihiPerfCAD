use crate::i18n::{Language, tr, translate_category};
use crate::{BOARD_SCHEMA_VERSION, COMPONENT_SCHEMA_VERSION, PROJECT_SCHEMA_VERSION};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashSet};

/// 内部物理座標（単位: マイクロメートル µm, 2.54mm = 2540 µm）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Coord {
    pub x: i32,
    pub y: i32,
}

impl Coord {
    pub const ZERO: Self = Self { x: 0, y: 0 };

    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn from_mm(x_mm: f64, y_mm: f64) -> Self {
        Self {
            x: (x_mm * 1000.0).round() as i32,
            y: (y_mm * 1000.0).round() as i32,
        }
    }

    pub fn x_mm(self) -> f64 {
        self.x as f64 / 1000.0
    }

    pub fn y_mm(self) -> f64 {
        self.y as f64 / 1000.0
    }

    pub fn offset(self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x.saturating_add(dx),
            y: self.y.saturating_add(dy),
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(self, other: Self) -> Self {
        Self {
            x: self.x.saturating_add(other.x),
            y: self.y.saturating_add(other.y),
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn sub(self, other: Self) -> Self {
        Self {
            x: self.x.saturating_sub(other.x),
            y: self.y.saturating_sub(other.y),
        }
    }

    pub fn distance_um(self, other: Self) -> f64 {
        let dx = (self.x - other.x) as f64;
        let dy = (self.y - other.y) as f64;
        (dx * dx + dy * dy).sqrt()
    }

    pub fn dist_sq(self, other: Self) -> i64 {
        let dx = (self.x - other.x) as i64;
        let dy = (self.y - other.y) as i64;
        dx * dx + dy * dy
    }

    /// 原点周りに時計回り回転（画面Y軸下向き座標系で右90°回転）
    pub fn rotate_cw(self, rot: Rotation) -> Self {
        match rot {
            Rotation::Deg0 => self,
            Rotation::Deg90 => Self::new(-self.y, self.x),
            Rotation::Deg180 => Self::new(-self.x, -self.y),
            Rotation::Deg270 => Self::new(self.y, -self.x),
        }
    }

    /// 左右ミラー反転（X反転）
    pub fn mirror_x(self) -> Self {
        Self::new(-self.x, self.y)
    }
}

/// マイクロメートル単位の軸平行矩形
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RectUm {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

impl RectUm {
    pub fn new(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Self {
        Self {
            min_x: min_x.min(max_x),
            min_y: min_y.min(max_y),
            max_x: min_x.max(max_x),
            max_y: min_y.max(max_y),
        }
    }

    pub fn from_points(pts: &[Coord]) -> Self {
        if pts.is_empty() {
            return Self::default();
        }
        let mut min_x = i32::MAX;
        let mut min_y = i32::MAX;
        let mut max_x = i32::MIN;
        let mut max_y = i32::MIN;
        for p in pts {
            min_x = min_x.min(p.x);
            min_y = min_y.min(p.y);
            max_x = max_x.max(p.x);
            max_y = max_y.max(p.y);
        }
        Self {
            min_x,
            min_y,
            max_x,
            max_y,
        }
    }

    pub fn width(self) -> i32 {
        (self.max_x - self.min_x).max(0)
    }

    pub fn height(self) -> i32 {
        (self.max_y - self.min_y).max(0)
    }

    pub fn center(self) -> Coord {
        Coord::new(
            ((self.min_x as i64 + self.max_x as i64) / 2) as i32,
            ((self.min_y as i64 + self.max_y as i64) / 2) as i32,
        )
    }

    pub fn contains(self, p: Coord) -> bool {
        p.x >= self.min_x && p.x <= self.max_x && p.y >= self.min_y && p.y <= self.max_y
    }

    pub fn intersects_strict(self, other: Self) -> bool {
        self.min_x < other.max_x
            && self.max_x > other.min_x
            && self.min_y < other.max_y
            && self.max_y > other.min_y
    }

    pub fn intersects_inclusive(self, other: Self) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }

    pub fn expand(self, margin_um: i32) -> Self {
        Self {
            min_x: self.min_x - margin_um,
            min_y: self.min_y - margin_um,
            max_x: self.max_x + margin_um,
            max_y: self.max_y + margin_um,
        }
    }

    pub fn shrink(self, margin_um: i32) -> Self {
        let nx1 = self.min_x + margin_um;
        let ny1 = self.min_y + margin_um;
        let nx2 = self.max_x - margin_um;
        let ny2 = self.max_y - margin_um;
        if nx1 >= nx2 || ny1 >= ny2 {
            let c = self.center();
            Self::new(c.x, c.y, c.x, c.y)
        } else {
            Self {
                min_x: nx1,
                min_y: ny1,
                max_x: nx2,
                max_y: ny2,
            }
        }
    }
}

/// 基板の面（表面＝部品面，裏面＝ハンダ面）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    #[default]
    Top,
    Bottom,
}

impl Side {
    pub fn flip(self) -> Self {
        match self {
            Side::Top => Side::Bottom,
            Side::Bottom => Side::Top,
        }
    }

    pub fn label_ja(self) -> &'static str {
        match self {
            Side::Top => "表面",
            Side::Bottom => "裏面",
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            Side::Top => tr(lang, "side.top"),
            Side::Bottom => tr(lang, "side.bottom"),
        }
    }
}

/// 配線種別（各面3種，計6種）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireKind {
    /// スズメッキ線（裸線・同層交差はショート警告対象）
    #[default]
    Tinned,
    /// エナメル線（絶縁被覆細線・同層交差可）
    Enamel,
    /// ジャンパ線（被覆ワイヤー・同層交差可）
    Jumper,
}

impl WireKind {
    pub fn label_ja(self) -> &'static str {
        match self {
            WireKind::Tinned => "スズメッキ線",
            WireKind::Enamel => "エナメル線",
            WireKind::Jumper => "ジャンパ線",
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            WireKind::Tinned => tr(lang, "wire.tinned"),
            WireKind::Enamel => tr(lang, "wire.enamel"),
            WireKind::Jumper => tr(lang, "wire.jumper"),
        }
    }

    pub fn short_label(self, lang: Language) -> &'static str {
        match self {
            WireKind::Tinned => tr(lang, "wire.tinned_short"),
            WireKind::Enamel => tr(lang, "wire.enamel_short"),
            WireKind::Jumper => tr(lang, "wire.jumper_short"),
        }
    }

    pub fn is_bare(self) -> bool {
        matches!(self, WireKind::Tinned)
    }

    pub const ALL: [WireKind; 3] = [WireKind::Tinned, WireKind::Enamel, WireKind::Jumper];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rotation {
    #[default]
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

impl Rotation {
    pub fn cw(self) -> Self {
        match self {
            Rotation::Deg0 => Rotation::Deg90,
            Rotation::Deg90 => Rotation::Deg180,
            Rotation::Deg180 => Rotation::Deg270,
            Rotation::Deg270 => Rotation::Deg0,
        }
    }

    pub fn ccw(self) -> Self {
        match self {
            Rotation::Deg0 => Rotation::Deg270,
            Rotation::Deg90 => Rotation::Deg0,
            Rotation::Deg180 => Rotation::Deg90,
            Rotation::Deg270 => Rotation::Deg180,
        }
    }

    /// ワールドX軸で左右ミラー反転したときに整合する回転角を返す（M_x ∘ R(θ) = R(-θ) ∘ M_x）
    pub fn mirror_x(self) -> Self {
        match self {
            Rotation::Deg0 => Rotation::Deg0,
            Rotation::Deg90 => Rotation::Deg270,
            Rotation::Deg180 => Rotation::Deg180,
            Rotation::Deg270 => Rotation::Deg90,
        }
    }

    pub fn degrees(self) -> i32 {
        match self {
            Rotation::Deg0 => 0,
            Rotation::Deg90 => 90,
            Rotation::Deg180 => 180,
            Rotation::Deg270 => 270,
        }
    }

    pub fn radians(self) -> f32 {
        (self.degrees() as f32).to_radians()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AngleMode {
    #[default]
    Snap45,
    Snap90,
    Free,
}

impl AngleMode {
    pub fn label_ja(self) -> &'static str {
        match self {
            AngleMode::Snap45 => "45°/90°",
            AngleMode::Snap90 => "90°のみ",
            AngleMode::Free => "自由角度",
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            AngleMode::Snap45 => tr(lang, "angle.45"),
            AngleMode::Snap90 => tr(lang, "angle.90"),
            AngleMode::Free => tr(lang, "angle.free"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapMode {
    #[default]
    Pitch1x,
    PitchHalf,
    Free,
}

impl SnapMode {
    pub fn toggle(self) -> Self {
        match self {
            SnapMode::Pitch1x => SnapMode::PitchHalf,
            SnapMode::PitchHalf => SnapMode::Pitch1x,
            SnapMode::Free => SnapMode::Pitch1x,
        }
    }

    pub fn label_ja(self) -> &'static str {
        match self {
            SnapMode::Pitch1x => "1xピッチ",
            SnapMode::PitchHalf => "1/2ピッチ",
            SnapMode::Free => "フリー",
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            SnapMode::Pitch1x => tr(lang, "snap.1x"),
            SnapMode::PitchHalf => tr(lang, "snap.half"),
            SnapMode::Free => tr(lang, "snap.free"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardType {
    SingleSided,
    #[default]
    DoubleSidedPth,
    DoubleSidedNonPth,
}

impl BoardType {
    pub fn is_through_hole_plated(self) -> bool {
        matches!(self, BoardType::DoubleSidedPth)
    }

    pub fn label_ja(self) -> &'static str {
        match self {
            BoardType::SingleSided => "片面",
            BoardType::DoubleSidedPth => "両面スルーホール",
            BoardType::DoubleSidedNonPth => "両面ノンスルーホール",
        }
    }

    pub fn label(self, lang: Language) -> &'static str {
        match self {
            BoardType::SingleSided => tr(lang, "board.single"),
            BoardType::DoubleSidedPth => tr(lang, "board.double_pth"),
            BoardType::DoubleSidedNonPth => tr(lang, "board.double_non_pth"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum BoardOutline {
    Rect {
        width_um: i32,
        height_um: i32,
        #[serde(default)]
        corner_radius_um: i32,
    },
    Circle {
        center: Coord,
        diameter_um: i32,
    },
    Polygon {
        points: Vec<Coord>,
    },
}

impl BoardOutline {
    pub fn bounds(&self) -> RectUm {
        match self {
            BoardOutline::Rect {
                width_um,
                height_um,
                ..
            } => RectUm::new(0, 0, *width_um, *height_um),
            BoardOutline::Circle {
                center,
                diameter_um,
            } => {
                let r = *diameter_um / 2;
                RectUm::new(center.x - r, center.y - r, center.x + r, center.y + r)
            }
            BoardOutline::Polygon { points } => RectUm::from_points(points),
        }
    }

    pub fn contains_point(&self, p: Coord, margin_um: i32) -> bool {
        match self {
            BoardOutline::Rect {
                width_um,
                height_um,
                ..
            } => {
                p.x >= margin_um
                    && p.x <= width_um - margin_um
                    && p.y >= margin_um
                    && p.y <= height_um - margin_um
            }
            BoardOutline::Circle {
                center,
                diameter_um,
            } => {
                let r = (*diameter_um as f64 / 2.0) - margin_um as f64;
                if r <= 0.0 {
                    return false;
                }
                p.distance_um(*center) <= r
            }
            BoardOutline::Polygon { points } => {
                if points.len() < 3 {
                    return false;
                }
                point_in_polygon(p, points)
            }
        }
    }
}

fn point_in_polygon(p: Coord, poly: &[Coord]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let pi = poly[i];
        let pj = poly[j];
        let intersect = ((pi.y > p.y) != (pj.y > p.y))
            && ((p.x as f64)
                < (pj.x - pi.x) as f64 * (p.y - pi.y) as f64 / (pj.y - pi.y) as f64 + pi.x as f64);
        if intersect {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// 規則格子ランドの定義（board.toml を簡潔に記述するため）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoleGrid {
    pub origin_x_um: i32,
    pub origin_y_um: i32,
    pub cols: usize,
    pub rows: usize,
    pub pitch_x_um: i32,
    pub pitch_y_um: i32,
    #[serde(default = "default_hole_diam")]
    pub hole_diameter_um: i32,
    #[serde(default = "default_pad_diam")]
    pub pad_diameter_um: i32,
    #[serde(default = "default_true")]
    pub clip_to_outline: bool,
    #[serde(default = "default_margin_um")]
    pub clip_margin_um: i32,
}

fn default_hole_diam() -> i32 {
    900
}
fn default_pad_diam() -> i32 {
    1800
}
fn default_margin_um() -> i32 {
    1200
}
fn default_true() -> bool {
    true
}
fn default_board_schema() -> u32 {
    BOARD_SCHEMA_VERSION
}
fn default_component_schema() -> u32 {
    COMPONENT_SCHEMA_VERSION
}
fn default_project_schema() -> u32 {
    PROJECT_SCHEMA_VERSION
}
fn default_board_color() -> [u8; 4] {
    [0x24, 0x6A, 0x45, 0xFF]
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HoleDef {
    pub pos: Coord,
    #[serde(default = "default_hole_diam")]
    pub hole_diameter_um: i32,
    #[serde(default = "default_pad_diam")]
    pub pad_diameter_um: i32,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MountingHole {
    pub pos: Coord,
    pub diameter_um: i32,
}

/// 基板上の初期銅箔接続（ブレッドボードパターン・電源バス・十字配線等）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Prewire {
    #[serde(default)]
    pub side: Side,
    pub points: Vec<Coord>,
    #[serde(default = "default_prewire_width")]
    pub width_um: i32,
    #[serde(default)]
    pub label: Option<String>,
}

fn default_prewire_width() -> i32 {
    800
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoardDef {
    #[serde(default = "default_board_schema")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    /// 多言語表示名マップ（任意．例: `{ "ja" = "...", "zh-CN" = "..." }`．未設定時は `name` を使用）
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub name_i18n: BTreeMap<String, String>,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub part_number: String,
    #[serde(default)]
    pub description: String,
    /// 多言語説明文マップ（任意）
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub description_i18n: BTreeMap<String, String>,
    #[serde(default)]
    pub board_type: BoardType,
    #[serde(default = "default_pitch")]
    pub pitch_x_um: i32,
    #[serde(default = "default_pitch")]
    pub pitch_y_um: i32,
    #[serde(default = "default_board_color")]
    pub board_color: [u8; 4],
    pub outline: BoardOutline,
    #[serde(default)]
    pub hole_grids: Vec<HoleGrid>,
    #[serde(default)]
    pub holes: Vec<HoleDef>,
    #[serde(default)]
    pub mounting_holes: Vec<MountingHole>,
    #[serde(default)]
    pub prewires: Vec<Prewire>,
}

fn default_pitch() -> i32 {
    2540
}

impl BoardDef {
    /// 現在の表示言語に合わせた基板表示名を返す（`name_i18n` 未定義時はベース `name` をそのまま返す）
    pub fn display_name(&self, lang: Language) -> &str {
        if let Some(s) = self.name_i18n.get(lang.code())
            && !s.trim().is_empty()
        {
            return s.as_str();
        }
        if lang == Language::En
            && let Some(s) = self.name_i18n.get("en")
            && !s.trim().is_empty()
        {
            return s.as_str();
        }
        &self.name
    }

    /// 現在の表示言語に合わせた基板説明文を返す
    pub fn display_description(&self, lang: Language) -> &str {
        if let Some(s) = self.description_i18n.get(lang.code())
            && !s.trim().is_empty()
        {
            return s.as_str();
        }
        &self.description
    }

    /// 格子定義＋個別ランド定義を展開し，重複除去・外形クリップ・取付穴干渉除外したランド一覧を返す
    pub fn resolved_holes(&self) -> Vec<HoleDef> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();

        for grid in &self.hole_grids {
            for r in 0..grid.rows {
                for c in 0..grid.cols {
                    let pos = Coord::new(
                        grid.origin_x_um + (c as i32) * grid.pitch_x_um,
                        grid.origin_y_um + (r as i32) * grid.pitch_y_um,
                    );
                    if grid.clip_to_outline
                        && !self.outline.contains_point(pos, grid.clip_margin_um)
                    {
                        continue;
                    }
                    // 取付穴と重なるランドは自動除外
                    let hits_mount = self.mounting_holes.iter().any(|mh| {
                        pos.distance_um(mh.pos)
                            < (mh.diameter_um as f64 / 2.0) + (grid.pad_diameter_um as f64 / 2.0)
                    });
                    if hits_mount {
                        continue;
                    }
                    if seen.insert(pos) {
                        let label = format!("{}{}", col_index_to_letters(c), r + 1);
                        out.push(HoleDef {
                            pos,
                            hole_diameter_um: grid.hole_diameter_um,
                            pad_diameter_um: grid.pad_diameter_um,
                            label,
                        });
                    }
                }
            }
        }

        for h in &self.holes {
            if seen.insert(h.pos) {
                out.push(h.clone());
            }
        }
        out
    }

    /// 基準グリッド原点を返す
    pub fn grid_origin(&self) -> Coord {
        if let Some(g) = self.hole_grids.first() {
            Coord::new(g.origin_x_um, g.origin_y_um)
        } else if let Some(h) = self.holes.first() {
            h.pos
        } else {
            Coord::ZERO
        }
    }

    /// 基板の穴座標に対する一致許容誤差 (µm)
    pub const HOLE_TOLERANCE_UM: i32 = 160;

    /// 基板上の全有効穴（ランド）座標一覧を返す
    pub fn hole_positions(&self) -> Vec<Coord> {
        self.resolved_holes().into_iter().map(|h| h.pos).collect()
    }

    /// 指定座標がいずれかの基板穴と一致するか判定する
    pub fn is_on_hole(pos: Coord, holes: &[Coord]) -> bool {
        let tol = Self::HOLE_TOLERANCE_UM;
        holes
            .iter()
            .any(|h| (h.x - pos.x).abs() <= tol && (h.y - pos.y).abs() <= tol)
    }

    /// 指定座標から最も近い基板の穴を返す
    pub fn nearest_hole(pos: Coord, holes: &[Coord]) -> Option<Coord> {
        holes.iter().copied().min_by(|a, b| {
            let da = ((a.x - pos.x) as i64).pow(2) + ((a.y - pos.y) as i64).pow(2);
            let db = ((b.x - pos.x) as i64).pow(2) + ((b.y - pos.y) as i64).pow(2);
            da.cmp(&db)
        })
    }

    /// 部品のすべてのピンが基板の穴に収まっているか検証する（`free_placement == true` なら常に許可）
    pub fn validate_component_on_holes(
        comp: &PlacedComponent,
        base_def: &ComponentDef,
        holes: &[Coord],
    ) -> bool {
        if comp.free_placement {
            return true;
        }
        let pins = comp.world_pins(base_def);
        if pins.is_empty() {
            return Self::is_on_hole(comp.pos, holes);
        }
        pins.iter().all(|(_, _, wp)| Self::is_on_hole(*wp, holes))
    }

    /// 配線が穴制約を満たしているか検証する（`free_placement == true` なら常に許可）
    /// - 裸線（スズメッキ線）: 全頂点が基板の穴上にあること
    /// - 被覆線（エナメル線・ジャンパ線）: 始点・終点（ハンダ接続端）が基板の穴上にあれば，
    ///   途中の曲げ経由点は穴の間にも配置可能 (Issue #16 案A)
    pub fn validate_wire_on_holes(wire: &Wire, holes: &[Coord]) -> bool {
        if wire.free_placement {
            return true;
        }
        if wire.kind.is_bare() {
            wire.points.iter().all(|p| Self::is_on_hole(*p, holes))
        } else {
            let first_ok = wire
                .points
                .first()
                .is_none_or(|p| Self::is_on_hole(*p, holes));
            let last_ok = wire
                .points
                .last()
                .is_none_or(|p| Self::is_on_hole(*p, holes));
            first_ok && last_ok
        }
    }

    /// 固定ピン部品を `desired_pos` 付近で「全ピンが基板の穴に入る最も近い位置」へスナップする．
    /// 基板端や取付穴等で近傍に有効配置が無い場合は `None` を返す．
    pub fn snap_component_pos_to_holes(
        &self,
        template: &PlacedComponent,
        base_def: &ComponentDef,
        desired_pos: Coord,
        holes: &[Coord],
    ) -> Option<Coord> {
        if holes.is_empty() {
            return None;
        }
        let eff = template.effective_def(base_def);
        let first_pin_local = eff.pins.first().map(|p| p.pos).unwrap_or(Coord::ZERO);
        let mut probe = template.clone();
        probe.pos = Coord::ZERO;
        let pin0_world_offset = probe.local_to_world(first_pin_local);
        let desired_pin0 = desired_pos.add(pin0_world_offset);

        // 1番ピンが desired_pin0 に近い穴から順にチェック（最大半径: 2.2ピッチ，最大24候補）
        let max_search_dist = (self.pitch_x_um.max(self.pitch_y_um) as f64) * 2.25;
        let mut candidates: Vec<(i64, Coord)> = holes
            .iter()
            .filter_map(|&h| {
                let dx = (h.x - desired_pin0.x) as i64;
                let dy = (h.y - desired_pin0.y) as i64;
                let d2 = dx * dx + dy * dy;
                if (d2 as f64).sqrt() <= max_search_dist {
                    Some((d2, h))
                } else {
                    None
                }
            })
            .collect();
        candidates.sort_by_key(|(d2, _)| *d2);

        for (_, h) in candidates.into_iter().take(24) {
            let cand_pos = h.sub(pin0_world_offset);
            let mut test = template.clone();
            test.pos = cand_pos;
            test.free_placement = false;
            if Self::validate_component_on_holes(&test, base_def, holes) {
                return Some(cand_pos);
            }
        }
        None
    }

    /// 配線点（通常モード＝穴のみ）を角度制約を考慮しつつ最も近い基板の穴へスナップする
    pub fn snap_wire_point_to_hole(
        target: Coord,
        prev: Option<Coord>,
        angle_mode: AngleMode,
        holes: &[Coord],
    ) -> Option<Coord> {
        let constrained = match prev {
            Some(p) => Project::constrain_wire_point(p, target, angle_mode),
            None => target,
        };
        Self::nearest_hole(constrained, holes)
    }

    /// 被覆線（エナメル線・ジャンパ線）の途中曲げ経由点・終点候補をスナップする (Issue #16 案A)．
    /// `SnapMode::Free` はフリー座標，それ以外は 1/2 ピッチグリッドへスナップし，
    /// 穴の上（接続端）にも穴と穴の間（絶縁曲げ点）にも滑らかに配置できるようにする．
    pub fn snap_insulated_wire_point(
        &self,
        raw: Coord,
        prev: Option<Coord>,
        angle_mode: AngleMode,
        snap_mode: SnapMode,
    ) -> Coord {
        let effective_snap = match snap_mode {
            SnapMode::Free => SnapMode::Free,
            SnapMode::Pitch1x | SnapMode::PitchHalf => SnapMode::PitchHalf,
        };
        let snapped = self.snap_coord(raw, effective_snap);
        match prev {
            Some(p) => {
                let constrained = Project::constrain_wire_point(p, snapped, angle_mode);
                self.snap_coord(constrained, effective_snap)
            }
            None => snapped,
        }
    }

    /// 座標を現在のスナップ設定に合わせてスナップする
    pub fn snap_coord(&self, raw: Coord, mode: SnapMode) -> Coord {
        let (step_x, step_y) = match mode {
            SnapMode::Pitch1x => (self.pitch_x_um.max(100), self.pitch_y_um.max(100)),
            SnapMode::PitchHalf => (
                (self.pitch_x_um / 2).max(100),
                (self.pitch_y_um / 2).max(100),
            ),
            SnapMode::Free => return raw,
        };
        let origin = self.grid_origin();
        let dx = raw.x - origin.x;
        let dy = raw.y - origin.y;
        let sx = ((dx as f64 / step_x as f64).round() as i32) * step_x + origin.x;
        let sy = ((dy as f64 / step_y as f64).round() as i32) * step_y + origin.y;
        Coord::new(sx, sy)
    }

    /// 座標を行列ラベル（例: "C5"）へ変換（該当グリッド内なら Some）
    pub fn coord_to_grid_label(&self, pos: Coord) -> Option<String> {
        let g = self.hole_grids.first()?;
        if g.pitch_x_um <= 0 || g.pitch_y_um <= 0 {
            return None;
        }
        let dx = pos.x - g.origin_x_um;
        let dy = pos.y - g.origin_y_um;
        let col = (dx as f64 / g.pitch_x_um as f64).round() as i32;
        let row = (dy as f64 / g.pitch_y_um as f64).round() as i32;
        if col >= 0 && (col as usize) < g.cols && row >= 0 && (row as usize) < g.rows {
            Some(format!("{}{}", col_index_to_letters(col as usize), row + 1))
        } else {
            None
        }
    }

    /// 基板自体を90度回転させた新しい基板定義と，旧座標→新座標への変換関数を返す
    pub fn rotate_90(&self, cw: bool) -> (Self, impl Fn(Coord) -> Coord + Copy) {
        let bounds = self.outline.bounds();
        let min_x = bounds.min_x;
        let min_y = bounds.min_y;
        let max_x = bounds.max_x;
        let max_y = bounds.max_y;
        let w = bounds.width();
        let h = bounds.height();

        let map_pt = move |p: Coord| -> Coord {
            if cw {
                Coord::new(max_y - p.y, p.x - min_x)
            } else {
                Coord::new(p.y - min_y, max_x - p.x)
            }
        };

        let new_outline = match &self.outline {
            BoardOutline::Rect {
                corner_radius_um, ..
            } => BoardOutline::Rect {
                width_um: h,
                height_um: w,
                corner_radius_um: *corner_radius_um,
            },
            BoardOutline::Circle {
                center,
                diameter_um,
            } => BoardOutline::Circle {
                center: map_pt(*center),
                diameter_um: *diameter_um,
            },
            BoardOutline::Polygon { points } => BoardOutline::Polygon {
                points: points.iter().copied().map(map_pt).collect(),
            },
        };

        let new_grids: Vec<HoleGrid> = self
            .hole_grids
            .iter()
            .map(|g| {
                let last_x = g.origin_x_um + (g.cols.saturating_sub(1) as i32) * g.pitch_x_um;
                let last_y = g.origin_y_um + (g.rows.saturating_sub(1) as i32) * g.pitch_y_um;
                let (new_ox, new_oy) = if cw {
                    (max_y - last_y, g.origin_x_um - min_x)
                } else {
                    (g.origin_y_um - min_y, max_x - last_x)
                };
                HoleGrid {
                    origin_x_um: new_ox,
                    origin_y_um: new_oy,
                    cols: g.rows,
                    rows: g.cols,
                    pitch_x_um: g.pitch_y_um,
                    pitch_y_um: g.pitch_x_um,
                    hole_diameter_um: g.hole_diameter_um,
                    pad_diameter_um: g.pad_diameter_um,
                    clip_to_outline: g.clip_to_outline,
                    clip_margin_um: g.clip_margin_um,
                }
            })
            .collect();

        let new_holes: Vec<HoleDef> = self
            .holes
            .iter()
            .map(|hd| HoleDef {
                pos: map_pt(hd.pos),
                hole_diameter_um: hd.hole_diameter_um,
                pad_diameter_um: hd.pad_diameter_um,
                label: hd.label.clone(),
            })
            .collect();

        let new_mounting: Vec<MountingHole> = self
            .mounting_holes
            .iter()
            .map(|mh| MountingHole {
                pos: map_pt(mh.pos),
                diameter_um: mh.diameter_um,
            })
            .collect();

        let new_prewires: Vec<Prewire> = self
            .prewires
            .iter()
            .map(|pw| Prewire {
                side: pw.side,
                points: pw.points.iter().copied().map(map_pt).collect(),
                width_um: pw.width_um,
                label: pw.label.clone(),
            })
            .collect();

        let rotated = Self {
            schema_version: self.schema_version,
            id: self.id.clone(),
            name: self.name.clone(),
            name_i18n: self.name_i18n.clone(),
            manufacturer: self.manufacturer.clone(),
            part_number: self.part_number.clone(),
            description: self.description.clone(),
            description_i18n: self.description_i18n.clone(),
            board_type: self.board_type,
            pitch_x_um: self.pitch_y_um,
            pitch_y_um: self.pitch_x_um,
            board_color: self.board_color,
            outline: new_outline,
            hole_grids: new_grids,
            holes: new_holes,
            mounting_holes: new_mounting,
            prewires: new_prewires,
        };

        (rotated, map_pt)
    }

    /// カスタム基板を即座に生成する
    pub fn create_custom(
        id: String,
        name: String,
        cols: usize,
        rows: usize,
        pitch_um: i32,
        board_type: BoardType,
    ) -> Self {
        let cols = cols.max(2);
        let rows = rows.max(2);
        let pitch_um = pitch_um.clamp(500, 10000);
        let margin = pitch_um;
        let width_um = (cols as i32 - 1) * pitch_um + margin * 2;
        let height_um = (rows as i32 - 1) * pitch_um + margin * 2;
        let pad_d = ((pitch_um as f64) * 0.72).round() as i32;
        let hole_d = ((pitch_um as f64) * 0.36).round() as i32;

        Self {
            schema_version: BOARD_SCHEMA_VERSION,
            id,
            name,
            name_i18n: BTreeMap::new(),
            manufacturer: "Custom".to_string(),
            part_number: format!("{cols}x{rows}"),
            description: format!(
                "Custom perfboard ({cols}x{rows} holes, pitch {:.2}mm, {})",
                pitch_um as f64 / 1000.0,
                board_type.label(Language::En)
            ),
            description_i18n: BTreeMap::new(),
            board_type,
            pitch_x_um: pitch_um,
            pitch_y_um: pitch_um,
            board_color: match board_type {
                BoardType::SingleSided => [0x8B, 0x69, 0x3A, 0xFF],
                BoardType::DoubleSidedPth => [0x1E, 0x6B, 0x45, 0xFF],
                BoardType::DoubleSidedNonPth => [0x2B, 0x5E, 0x4B, 0xFF],
            },
            outline: BoardOutline::Rect {
                width_um,
                height_um,
                corner_radius_um: 1000,
            },
            hole_grids: vec![HoleGrid {
                origin_x_um: margin,
                origin_y_um: margin,
                cols,
                rows,
                pitch_x_um: pitch_um,
                pitch_y_um: pitch_um,
                hole_diameter_um: hole_d,
                pad_diameter_um: pad_d,
                clip_to_outline: true,
                clip_margin_um: 400,
            }],
            holes: Vec::new(),
            mounting_holes: Vec::new(),
            prewires: Vec::new(),
        }
    }
}

pub fn col_index_to_letters(mut index: usize) -> String {
    let mut chars = Vec::new();
    loop {
        let rem = index % 26;
        chars.push((b'A' + rem as u8) as char);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    chars.into_iter().rev().collect()
}

/// 部品のピン定義（ローカル座標 µm）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PinDef {
    pub number: String,
    #[serde(default)]
    pub name: String,
    pub pos: Coord,
    #[serde(default = "default_pin_drill")]
    pub drill_um: i32,
    #[serde(default = "default_pin_pad")]
    pub pad_um: i32,
}

fn default_pin_drill() -> i32 {
    800
}
fn default_pin_pad() -> i32 {
    1500
}

/// 部品外形・シルク・極性マークのベクタ描画プリミティブ（ローカル座標 µm）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GraphicPrimitive {
    Rect {
        min: Coord,
        max: Coord,
        #[serde(default)]
        fill: Option<[u8; 4]>,
        #[serde(default)]
        stroke: Option<[u8; 4]>,
        #[serde(default = "default_stroke_um")]
        stroke_width_um: i32,
        #[serde(default)]
        corner_radius_um: i32,
    },
    Circle {
        center: Coord,
        radius_um: i32,
        #[serde(default)]
        fill: Option<[u8; 4]>,
        #[serde(default)]
        stroke: Option<[u8; 4]>,
        #[serde(default = "default_stroke_um")]
        stroke_width_um: i32,
    },
    Line {
        start: Coord,
        end: Coord,
        stroke: [u8; 4],
        #[serde(default = "default_stroke_um")]
        stroke_width_um: i32,
    },
    Polyline {
        points: Vec<Coord>,
        stroke: [u8; 4],
        #[serde(default = "default_stroke_um")]
        stroke_width_um: i32,
        #[serde(default)]
        closed: bool,
        #[serde(default)]
        fill: Option<[u8; 4]>,
    },
    Text {
        pos: Coord,
        text: String,
        #[serde(default = "default_text_size")]
        size_um: i32,
        color: [u8; 4],
    },
}

fn default_stroke_um() -> i32 {
    200
}
fn default_text_size() -> i32 {
    1200
}

/// パラメトリック部品仕様（ピンヘッダ・ピンソケット等を1定義で任意ピン数に展開する）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParametricSpec {
    PinHeader {
        #[serde(default = "default_param_rows")]
        default_rows: usize,
        #[serde(default = "default_param_cols")]
        default_cols: usize,
        #[serde(default = "default_pitch")]
        pitch_um: i32,
        #[serde(default = "default_true")]
        allow_dual_row: bool,
    },
    PinSocket {
        #[serde(default = "default_param_rows")]
        default_rows: usize,
        #[serde(default = "default_param_cols")]
        default_cols: usize,
        #[serde(default = "default_pitch")]
        pitch_um: i32,
        #[serde(default = "default_true")]
        allow_dual_row: bool,
    },
}

fn default_param_rows() -> usize {
    1
}
fn default_param_cols() -> usize {
    4
}

impl ParametricSpec {
    pub fn default_dims(&self) -> (usize, usize) {
        match self {
            ParametricSpec::PinHeader {
                default_rows,
                default_cols,
                ..
            }
            | ParametricSpec::PinSocket {
                default_rows,
                default_cols,
                ..
            } => ((*default_rows).clamp(1, 2), (*default_cols).clamp(1, 40)),
        }
    }

    pub fn allow_dual_row(&self) -> bool {
        match self {
            ParametricSpec::PinHeader { allow_dual_row, .. }
            | ParametricSpec::PinSocket { allow_dual_row, .. } => *allow_dual_row,
        }
    }

    pub fn default_value_for(&self, rows: usize, cols: usize) -> String {
        match self {
            ParametricSpec::PinHeader { .. } => format!("PinHeader_{rows}x{cols:02}"),
            ParametricSpec::PinSocket { .. } => format!("PinSocket_{rows}x{cols:02}"),
        }
    }

    pub fn is_socket(&self) -> bool {
        matches!(self, ParametricSpec::PinSocket { .. })
    }
}

/// 部品ライブラリ定義（component.toml）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComponentDef {
    #[serde(default = "default_component_schema")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    /// 多言語表示名マップ（任意．英語を `name` ベースにし，各国語訳をここに併記可能．日本語単独登録も可）
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub name_i18n: BTreeMap<String, String>,
    pub category: String,
    #[serde(default = "default_ref_prefix")]
    pub ref_prefix: String,
    #[serde(default)]
    pub default_value: String,
    #[serde(default)]
    pub description: String,
    /// 多言語説明文マップ（任意）
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub description_i18n: BTreeMap<String, String>,
    /// true の場合，配置時に2端子間を伸縮配置可能（抵抗・コンデンサ・ダイオード等）
    #[serde(default)]
    pub variable_span: bool,
    #[serde(default = "default_min_span")]
    pub min_span_um: i32,
    #[serde(default = "default_span")]
    pub default_span_um: i32,
    /// 可変スパン部品のボディ幅・長さ（描画用）
    #[serde(default = "default_body_len")]
    pub span_body_length_um: i32,
    #[serde(default = "default_body_width")]
    pub span_body_width_um: i32,
    #[serde(default = "default_span_body_color")]
    pub span_body_color: [u8; 4],
    /// 有極性（例: ダイオードのカソード帯など）
    #[serde(default)]
    pub polarity_band_color: Option<[u8; 4]>,
    /// ピンヘッダ・ピンソケット等の任意ピン数パラメトリック定義
    #[serde(default)]
    pub parametric: Option<ParametricSpec>,
    #[serde(default)]
    pub pins: Vec<PinDef>,
    #[serde(default)]
    pub graphics: Vec<GraphicPrimitive>,
    #[serde(default)]
    pub body_bounds: Option<RectUm>,
    #[serde(default)]
    pub kicad_footprints: Vec<String>,
    #[serde(default)]
    pub kicad_symbols: Vec<String>,
    /// 3Dデータ等から生成・キャッシュされたトップビュー画像（部品フォルダからの相対パス）
    #[serde(default)]
    pub top_image_path: Option<String>,
}

fn default_ref_prefix() -> String {
    "U".to_string()
}
fn default_min_span() -> i32 {
    2540
}
fn default_span() -> i32 {
    10160
}
fn default_body_len() -> i32 {
    6200
}
fn default_body_width() -> i32 {
    2400
}
fn default_span_body_color() -> [u8; 4] {
    [0xD6, 0xB8, 0x8A, 0xFF]
}

impl ComponentDef {
    /// 現在の表示言語に合わせた部品表示名を返す（未登録時はベース `name` をそのまま返す）
    pub fn display_name(&self, lang: Language) -> &str {
        if let Some(s) = self.name_i18n.get(lang.code())
            && !s.trim().is_empty()
        {
            return s.as_str();
        }
        if lang == Language::En
            && let Some(s) = self.name_i18n.get("en")
            && !s.trim().is_empty()
        {
            return s.as_str();
        }
        &self.name
    }

    /// 現在の表示言語に合わせたカテゴリ表示名を返す
    pub fn display_category(&self, lang: Language) -> String {
        translate_category(lang, &self.category)
    }

    /// 現在の表示言語に合わせた部品説明文を返す
    pub fn display_description(&self, lang: Language) -> &str {
        if let Some(s) = self.description_i18n.get(lang.code())
            && !s.trim().is_empty()
        {
            return s.as_str();
        }
        &self.description
    }

    /// 検索クエリ（小文字化済み）に英語ベース・各国語名・カテゴリ・ID・説明文のいずれかが一致するか判定
    pub fn matches_search(&self, query_lower: &str, lang: Language) -> bool {
        if query_lower.is_empty() {
            return true;
        }
        self.name.to_ascii_lowercase().contains(query_lower)
            || self.id.to_ascii_lowercase().contains(query_lower)
            || self.category.to_ascii_lowercase().contains(query_lower)
            || self
                .display_category(lang)
                .to_lowercase()
                .contains(query_lower)
            || self.description.to_lowercase().contains(query_lower)
            || self
                .name_i18n
                .values()
                .any(|v| v.to_lowercase().contains(query_lower))
            || self
                .description_i18n
                .values()
                .any(|v| v.to_lowercase().contains(query_lower))
    }

    /// パラメトリック部品（ピンヘッダ・ピンソケット等）を指定された列数×ピン数で実体化する
    pub fn materialize(
        &self,
        rows_override: Option<usize>,
        cols_override: Option<usize>,
    ) -> Cow<'_, ComponentDef> {
        let Some(spec) = &self.parametric else {
            return Cow::Borrowed(self);
        };
        let (def_r, def_c) = spec.default_dims();
        let max_r = if spec.allow_dual_row() { 2 } else { 1 };
        let rows = rows_override.unwrap_or(def_r).clamp(1, max_r);
        let cols = cols_override.unwrap_or(def_c).clamp(1, 40);
        let pitch = match spec {
            ParametricSpec::PinHeader { pitch_um, .. }
            | ParametricSpec::PinSocket { pitch_um, .. } => (*pitch_um).max(1000),
        };
        let is_socket = spec.is_socket();

        let mut pins = Vec::with_capacity(rows * cols);
        let mut graphics = Vec::new();
        let half = pitch / 2;

        let body_min = Coord::new(-half, -half);
        let body_max = Coord::new(
            (cols as i32 - 1) * pitch + half,
            (rows as i32 - 1) * pitch + half,
        );
        let body_fill = if is_socket {
            [20, 24, 32, 255]
        } else {
            [36, 42, 52, 255]
        };
        let body_stroke = if is_socket {
            [180, 192, 208, 255]
        } else {
            [148, 163, 184, 255]
        };
        graphics.push(GraphicPrimitive::Rect {
            min: body_min,
            max: body_max,
            fill: Some(body_fill),
            stroke: Some(body_stroke),
            stroke_width_um: 220,
            corner_radius_um: 180,
        });

        let mark_r = (pitch * 40 / 100).max(500);
        graphics.push(GraphicPrimitive::Rect {
            min: Coord::new(-mark_r, -mark_r),
            max: Coord::new(mark_r, mark_r),
            fill: None,
            stroke: Some([245, 158, 11, 255]),
            stroke_width_um: 220,
            corner_radius_um: 0,
        });

        for c in 0..cols {
            for r in 0..rows {
                let pin_num = if rows == 1 { c + 1 } else { c * 2 + r + 1 };
                let pos = Coord::new((c as i32) * pitch, (r as i32) * pitch);
                pins.push(PinDef {
                    number: pin_num.to_string(),
                    name: pin_num.to_string(),
                    pos,
                    drill_um: 1000,
                    pad_um: 1700,
                });

                if is_socket {
                    let sr = (pitch * 26 / 100).max(320);
                    graphics.push(GraphicPrimitive::Rect {
                        min: pos.offset(-sr, -sr),
                        max: pos.offset(sr, sr),
                        fill: Some([8, 10, 14, 255]),
                        stroke: Some([100, 116, 139, 255]),
                        stroke_width_um: 120,
                        corner_radius_um: 0,
                    });
                } else {
                    let pr = (pitch * 18 / 100).max(240);
                    graphics.push(GraphicPrimitive::Rect {
                        min: pos.offset(-pr, -pr),
                        max: pos.offset(pr, pr),
                        fill: Some([234, 179, 8, 255]),
                        stroke: Some([120, 53, 15, 255]),
                        stroke_width_um: 100,
                        corner_radius_um: 0,
                    });
                }
            }
        }

        let mut out = self.clone();
        out.pins = pins;
        out.graphics = graphics;
        out.body_bounds = Some(RectUm::new(body_min.x, body_min.y, body_max.x, body_max.y));
        out.default_value = spec.default_value_for(rows, cols);
        Cow::Owned(out)
    }

    /// ローカル座標系での外形バウンディングボックスを取得する
    pub fn local_bounds(&self) -> RectUm {
        if let Some(b) = self.body_bounds {
            return b;
        }
        let mut pts = Vec::new();
        for p in &self.pins {
            pts.push(p.pos.offset(-p.pad_um / 2, -p.pad_um / 2));
            pts.push(p.pos.offset(p.pad_um / 2, p.pad_um / 2));
        }
        for g in &self.graphics {
            match g {
                GraphicPrimitive::Rect { min, max, .. } => {
                    pts.push(*min);
                    pts.push(*max);
                }
                GraphicPrimitive::Circle {
                    center, radius_um, ..
                } => {
                    pts.push(center.offset(-radius_um, -radius_um));
                    pts.push(center.offset(*radius_um, *radius_um));
                }
                GraphicPrimitive::Line { start, end, .. } => {
                    pts.push(*start);
                    pts.push(*end);
                }
                GraphicPrimitive::Polyline { points, .. } => pts.extend_from_slice(points),
                GraphicPrimitive::Text { pos, .. } => pts.push(*pos),
            }
        }
        if pts.is_empty() {
            RectUm::new(-1270, -1270, 1270, 1270)
        } else {
            RectUm::from_points(&pts)
        }
    }
}

/// 基板上に配置された部品インスタンス
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedComponent {
    pub uid: u64,
    pub component_id: String,
    pub ref_des: String,
    pub value: String,
    #[serde(default)]
    pub side: Side,
    pub pos: Coord,
    #[serde(default)]
    pub rotation: Rotation,
    #[serde(default)]
    pub mirrored: bool,
    /// 可変スパン部品の終点（ピン2の位置）．Some の場合は pos -> span_end の2端子伸縮配置
    #[serde(default)]
    pub span_end: Option<Coord>,
    /// パラメトリック部品（ピンヘッダ・ピンソケット等）の列数 (1 or 2)
    #[serde(default)]
    pub param_rows: Option<usize>,
    /// パラメトリック部品の1列あたりピン数 (1..=40)
    #[serde(default)]
    pub param_cols: Option<usize>,
    /// 自由配置モード（false=既定：全ピンが基板の穴に入る位置のみ許可，true：穴の間等へ自由配置可）
    #[serde(default)]
    pub free_placement: bool,
    #[serde(default)]
    pub label_offset: Coord,
    #[serde(default = "default_true")]
    pub show_label: bool,
    #[serde(default)]
    pub notes: String,
    /// ポータビリティ用スナップショット（ライブラリ未存在時でも表示・編集可能にする）
    #[serde(default)]
    pub snapshot: Option<ComponentDef>,
}

impl PlacedComponent {
    /// この配置インスタンスの実効部品定義（パラメトリック部品なら指定ピン数で展開済み）を返す
    pub fn effective_def<'a>(&self, base_def: &'a ComponentDef) -> Cow<'a, ComponentDef> {
        base_def.materialize(self.param_rows, self.param_cols)
    }

    /// ローカル座標をワールド物理座標へ変換（裏面配置・ミラー・回転をすべて反映）
    pub fn local_to_world(&self, local: Coord) -> Coord {
        // 裏面配置時は部品を裏返すため実効ミラーが反転する
        let effective_mirror = self.mirrored ^ matches!(self.side, Side::Bottom);
        let p = if effective_mirror {
            local.mirror_x()
        } else {
            local
        };
        let rotated = p.rotate_cw(self.rotation);
        self.pos.add(rotated)
    }

    /// この部品の全ピンのワールド座標一覧 `(pin_number, pin_name, world_pos)` を返す
    pub fn world_pins(&self, base_def: &ComponentDef) -> Vec<(String, String, Coord)> {
        let def = self.effective_def(base_def);
        if def.variable_span
            && def.pins.len() == 2
            && let Some(end) = self.span_end
        {
            return vec![
                (
                    def.pins[0].number.clone(),
                    def.pins[0].name.clone(),
                    self.pos,
                ),
                (def.pins[1].number.clone(), def.pins[1].name.clone(), end),
            ];
        }
        def.pins
            .iter()
            .map(|pin| {
                (
                    pin.number.clone(),
                    pin.name.clone(),
                    self.local_to_world(pin.pos),
                )
            })
            .collect()
    }

    /// 部品のワールド外形バウンディングボックスを返す
    pub fn world_bounds(&self, base_def: &ComponentDef) -> RectUm {
        let def = self.effective_def(base_def);
        if def.variable_span
            && let Some(end) = self.span_end
        {
            let half_w = (def.span_body_width_um / 2).max(900);
            return RectUm::new(self.pos.x, self.pos.y, end.x, end.y).expand(half_w);
        }
        let b = def.local_bounds();
        let corners = [
            self.local_to_world(Coord::new(b.min_x, b.min_y)),
            self.local_to_world(Coord::new(b.max_x, b.min_y)),
            self.local_to_world(Coord::new(b.max_x, b.max_y)),
            self.local_to_world(Coord::new(b.min_x, b.max_y)),
        ];
        RectUm::from_points(&corners)
    }

    pub fn translate(&mut self, delta: Coord) {
        self.pos = self.pos.add(delta);
        if let Some(end) = &mut self.span_end {
            *end = end.add(delta);
        }
    }

    pub fn rotate_cw_in_place(&mut self) {
        if let Some(end) = self.span_end {
            let rel = end.sub(self.pos);
            self.span_end = Some(self.pos.add(rel.rotate_cw(Rotation::Deg90)));
        } else {
            self.rotation = self.rotation.cw();
        }
        self.label_offset = self.label_offset.rotate_cw(Rotation::Deg90);
    }

    pub fn rotate_ccw_in_place(&mut self) {
        if let Some(end) = self.span_end {
            let rel = end.sub(self.pos);
            self.span_end = Some(self.pos.add(rel.rotate_cw(Rotation::Deg270)));
        } else {
            self.rotation = self.rotation.ccw();
        }
        self.label_offset = self.label_offset.rotate_cw(Rotation::Deg270);
    }

    pub fn mirror_x_in_place(&mut self) {
        if let Some(end) = self.span_end {
            let rel = end.sub(self.pos);
            self.span_end = Some(self.pos.add(rel.mirror_x()));
        } else {
            self.mirrored = !self.mirrored;
            self.rotation = self.rotation.mirror_x();
        }
        self.label_offset = self.label_offset.mirror_x();
    }
}

/// 配線オブジェクト（折れ線ポリライン）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wire {
    pub uid: u64,
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub kind: WireKind,
    pub points: Vec<Coord>,
    #[serde(default = "default_wire_width")]
    pub width_um: i32,
    #[serde(default)]
    pub color_override: Option<[u8; 4]>,
    #[serde(default)]
    pub net_name: Option<String>,
    /// 自由配置モード（false=既定：全頂点が基板の穴上のみ許可，true：穴の間等へ自由配置可）
    #[serde(default)]
    pub free_placement: bool,
}

fn default_wire_width() -> i32 {
    600
}

impl Wire {
    pub fn bounds(&self) -> RectUm {
        RectUm::from_points(&self.points).expand(self.width_um / 2)
    }

    pub fn translate(&mut self, delta: Coord) {
        for p in &mut self.points {
            *p = p.add(delta);
        }
    }
}

/// 単独ビア（スルーホール接続要素）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Via {
    pub uid: u64,
    pub pos: Coord,
    #[serde(default = "default_pin_drill")]
    pub drill_um: i32,
    #[serde(default = "default_pad_diam")]
    pub pad_um: i32,
}

/// ストリップ/ブレッドボード基板のパターンカット記号
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatternCut {
    pub uid: u64,
    #[serde(default)]
    pub side: Side,
    pub pos: Coord,
    #[serde(default = "default_cut_size")]
    pub size_um: i32,
}

fn default_cut_size() -> i32 {
    1200
}

/// 基板上のテキスト注釈
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BoardText {
    pub uid: u64,
    #[serde(default)]
    pub side: Side,
    pub pos: Coord,
    pub text: String,
    #[serde(default = "default_board_text_size")]
    pub size_um: i32,
    #[serde(default)]
    pub rotation: Rotation,
    #[serde(default)]
    pub color_override: Option<[u8; 4]>,
}

fn default_board_text_size() -> i32 {
    1800
}

/// KiCad ネットリスト読込結果
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ImportedNetlist {
    pub source_name: String,
    pub components: Vec<ImportedComponent>,
    pub nets: Vec<ExpectedNet>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportedComponent {
    pub ref_des: String,
    pub value: String,
    pub footprint: String,
    pub lib_source: String,
    /// マッピング済みの NihiPerfCAD 部品ライブラリID
    pub mapped_component_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExpectedNet {
    pub code: i32,
    pub name: String,
    pub nodes: Vec<NetNode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NetNode {
    pub ref_des: String,
    pub pin: String,
}

/// NihiPerfCAD プロジェクトモデル (.npass)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    #[serde(default = "default_project_schema")]
    pub schema_version: u32,
    pub name: String,
    /// 参照基板のライブラリ相対ID（例: "akizuki_ae_c_th"）
    pub board_id: String,
    /// 基板定義スナップショット（ライブラリ未存在やカスタム基板でも常に開けるようにする）
    #[serde(default)]
    pub board_snapshot: Option<BoardDef>,
    #[serde(default = "default_next_uid")]
    pub next_uid: u64,
    #[serde(default)]
    pub components: Vec<PlacedComponent>,
    #[serde(default)]
    pub wires: Vec<Wire>,
    #[serde(default)]
    pub vias: Vec<Via>,
    #[serde(default)]
    pub pattern_cuts: Vec<PatternCut>,
    #[serde(default)]
    pub texts: Vec<BoardText>,
    #[serde(default)]
    pub imported_netlist: Option<ImportedNetlist>,
    #[serde(default)]
    pub notes: String,
}

fn default_next_uid() -> u64 {
    1
}

impl Project {
    pub fn new(name: impl Into<String>, board: BoardDef) -> Self {
        Self {
            schema_version: PROJECT_SCHEMA_VERSION,
            name: name.into(),
            board_id: board.id.clone(),
            board_snapshot: Some(board),
            next_uid: 1,
            components: Vec::new(),
            wires: Vec::new(),
            vias: Vec::new(),
            pattern_cuts: Vec::new(),
            texts: Vec::new(),
            imported_netlist: None,
            notes: String::new(),
        }
    }

    pub fn alloc_uid(&mut self) -> u64 {
        let id = self.next_uid;
        self.next_uid = self.next_uid.saturating_add(1);
        id
    }

    /// 指定プレフィックスに対する次の空き参照記号（例: R1, R2, ...）を自動採番する
    pub fn next_ref_des(&self, prefix: &str) -> String {
        let prefix = if prefix.is_empty() { "U" } else { prefix };
        let existing: HashSet<&str> = self.components.iter().map(|c| c.ref_des.as_str()).collect();
        for idx in 1..10000 {
            let candidate = format!("{prefix}{idx}");
            if !existing.contains(candidate.as_str()) {
                return candidate;
            }
        }
        format!("{prefix}{}", self.components.len() + 1)
    }

    /// 基板自体を90度回転させる（`rotate_contents = true` なら配置済み部品・配線・ビア等も一緒に回転）
    pub fn rotate_board(&mut self, current_board: &BoardDef, cw: bool, rotate_contents: bool) {
        let (rotated_board, map_pt) = current_board.rotate_90(cw);
        self.board_snapshot = Some(rotated_board);

        if !rotate_contents {
            return;
        }

        let rot_step = if cw {
            Rotation::Deg90
        } else {
            Rotation::Deg270
        };

        for c in &mut self.components {
            c.pos = map_pt(c.pos);
            if let Some(end) = c.span_end {
                c.span_end = Some(map_pt(end));
            } else {
                c.rotation = if cw {
                    c.rotation.cw()
                } else {
                    c.rotation.ccw()
                };
            }
            c.label_offset = c.label_offset.rotate_cw(rot_step);
        }

        for w in &mut self.wires {
            for pt in &mut w.points {
                *pt = map_pt(*pt);
            }
        }

        for v in &mut self.vias {
            v.pos = map_pt(v.pos);
        }

        for pc in &mut self.pattern_cuts {
            pc.pos = map_pt(pc.pos);
        }

        for t in &mut self.texts {
            t.pos = map_pt(t.pos);
            t.rotation = if cw {
                t.rotation.cw()
            } else {
                t.rotation.ccw()
            };
        }
    }

    /// 配線角度モードに従って始点から目標点への拘束点を計算する
    pub fn constrain_wire_point(start: Coord, target: Coord, mode: AngleMode) -> Coord {
        let dx = target.x - start.x;
        let dy = target.y - start.y;
        match mode {
            AngleMode::Free => target,
            AngleMode::Snap90 => {
                if dx.abs() >= dy.abs() {
                    Coord::new(target.x, start.y)
                } else {
                    Coord::new(start.x, target.y)
                }
            }
            AngleMode::Snap45 => {
                let adx = dx.abs();
                let ady = dy.abs();
                if adx == 0 && ady == 0 {
                    return start;
                }
                let angle = (dy as f64).atan2(dx as f64);
                let sector = (angle / (std::f64::consts::FRAC_PI_4)).round() as i32;
                match sector.rem_euclid(8) {
                    0 | 4 => Coord::new(target.x, start.y),
                    2 | 6 => Coord::new(start.x, target.y),
                    1 => {
                        let d = adx.max(ady);
                        Coord::new(start.x + d, start.y + d)
                    }
                    3 => {
                        let d = adx.max(ady);
                        Coord::new(start.x - d, start.y + d)
                    }
                    5 => {
                        let d = adx.max(ady);
                        Coord::new(start.x - d, start.y - d)
                    }
                    7 => {
                        let d = adx.max(ady);
                        Coord::new(start.x + d, start.y - d)
                    }
                    _ => target,
                }
            }
        }
    }
}

/// 選択オブジェクト識別子
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntityId {
    Component(u64),
    Wire(u64),
    Via(u64),
    PatternCut(u64),
    Text(u64),
}

/// クリップボード用コピーデータ
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClipboardData {
    pub anchor: Coord,
    pub components: Vec<PlacedComponent>,
    pub wires: Vec<Wire>,
    pub vias: Vec<Via>,
    pub pattern_cuts: Vec<PatternCut>,
    pub texts: Vec<BoardText>,
}

impl ClipboardData {
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
            && self.wires.is_empty()
            && self.vias.is_empty()
            && self.pattern_cuts.is_empty()
            && self.texts.is_empty()
    }
}
