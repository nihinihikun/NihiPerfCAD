use crate::config::{AppSettings, atomic_write_bytes, atomic_write_text};
use crate::error::{AppError, AppResult};
use crate::library::LibraryManager;
use crate::model::{
    BoardDef, BoardOutline, BoardType, ComponentDef, Coord, GraphicPrimitive, PlacedComponent,
    Project, Side, Wire, WireKind,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::fmt::Write as FmtWrite;
use std::path::Path;

/// 3D エクスポート対応フォーマット
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Export3DFormat {
    /// glTF 2.0 バイナリ (.glb) - フルカラー PBR・単一ファイル（推奨）
    #[default]
    Glb,
    /// Wavefront OBJ + MTL (.obj + .mtl) - 色付き汎用 3D CAD
    Obj,
    /// Binary STL (.stl) - 機械CAD・筐体干渉チェック・3Dプリント
    Stl,
    /// VRML 2.0 / 97 (.wrl) - KiCad 標準 3D 形式
    Wrl,
}

impl Export3DFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Export3DFormat::Glb => "glb",
            Export3DFormat::Obj => "obj",
            Export3DFormat::Stl => "stl",
            Export3DFormat::Wrl => "wrl",
        }
    }
}

/// 3D モデル出力オプション
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Export3DOptions {
    /// 基板厚み (mm, 既定 1.6mm)
    pub board_thickness_mm: f32,
    /// 電子部品を3Dモデル化するか
    pub include_components: bool,
    /// 配線を3Dモデル化するか（各配線の個別 `width_um` を厳密に直径 mm として反映）
    pub include_wires: bool,
    /// 銅箔ランド・スルーホール・プリワイヤを含めるか
    pub include_pads: bool,
    /// リード・配線端の半田フィレットを含めるか
    pub include_solder_fillets: bool,
    /// 部品高さ倍率（既定 1.0）
    pub component_height_scale: f32,
    /// 配線・円柱の円周分割数（滑らかさ）
    pub wire_radial_segments: usize,
}

impl Default for Export3DOptions {
    fn default() -> Self {
        Self {
            board_thickness_mm: 1.6,
            include_components: true,
            include_wires: true,
            include_pads: true,
            include_solder_fillets: true,
            component_height_scale: 1.0,
            wire_radial_segments: 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct MaterialKey {
    rgba: [u8; 4],
    metallic_q: u8,
    roughness_q: u8,
}

#[derive(Debug, Clone)]
pub struct MeshGroup3D {
    pub name: String,
    pub rgba: [u8; 4],
    pub metallic: f32,
    pub roughness: f32,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
}

impl MeshGroup3D {
    fn new(name: String, rgba: [u8; 4], metallic: f32, roughness: f32) -> Self {
        Self {
            name,
            rgba,
            metallic,
            roughness,
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
        }
    }

    fn push_tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3]) {
        let n = tri_normal(a, b, c);
        if n[0] == 0.0 && n[1] == 0.0 && n[2] == 0.0 {
            return;
        }
        let base = self.positions.len() as u32;
        self.positions.push(a);
        self.positions.push(b);
        self.positions.push(c);
        self.normals.push(n);
        self.normals.push(n);
        self.normals.push(n);
        self.indices.push(base);
        self.indices.push(base + 1);
        self.indices.push(base + 2);
    }

    fn push_quad(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) {
        self.push_tri(a, b, c);
        self.push_tri(a, c, d);
    }
}

/// 内部3Dシーン（mm単位，Z-up，基板上面=+Z，下面=-Z，2D上面と同一向き）
#[derive(Debug, Clone)]
pub struct Scene3D {
    pub groups: Vec<MeshGroup3D>,
    group_map: HashMap<MaterialKey, usize>,
    origin_x_um: i32,
    max_y_um: i32,
    pub bounds_min: [f32; 3],
    pub bounds_max: [f32; 3],
}

impl Scene3D {
    fn new(board: &BoardDef) -> Self {
        let b = board.outline.bounds();
        Self {
            groups: Vec::new(),
            group_map: HashMap::new(),
            origin_x_um: b.min_x,
            max_y_um: b.max_y,
            bounds_min: [0.0, 0.0, -3.0],
            bounds_max: [
                (b.width() as f32 / 1000.0).max(10.0),
                (b.height() as f32 / 1000.0).max(10.0),
                6.0,
            ],
        }
    }

    pub fn recompute_bounds(&mut self) {
        let mut mn = [f32::INFINITY; 3];
        let mut mx = [f32::NEG_INFINITY; 3];
        for g in &self.groups {
            for p in &g.positions {
                for k in 0..3 {
                    mn[k] = mn[k].min(p[k]);
                    mx[k] = mx[k].max(p[k]);
                }
            }
        }
        if mn[0].is_finite() {
            self.bounds_min = mn;
            self.bounds_max = mx;
        }
    }

    pub fn center(&self) -> [f32; 3] {
        [
            (self.bounds_min[0] + self.bounds_max[0]) * 0.5,
            (self.bounds_min[1] + self.bounds_max[1]) * 0.5,
            (self.bounds_min[2] + self.bounds_max[2]) * 0.5,
        ]
    }

    pub fn bounding_radius(&self) -> f32 {
        let dx = self.bounds_max[0] - self.bounds_min[0];
        let dy = self.bounds_max[1] - self.bounds_min[1];
        let dz = self.bounds_max[2] - self.bounds_min[2];
        ((dx * dx + dy * dy + dz * dz).sqrt() * 0.5).max(10.0)
    }

    /// 2D物理座標 (µm) を 3D基板座標 (mm, 左下原点・上面から見て2Dと同じ向き) へ変換
    fn to_xy_mm(&self, c: Coord) -> [f32; 2] {
        [
            (c.x - self.origin_x_um) as f32 / 1000.0,
            (self.max_y_um - c.y) as f32 / 1000.0,
        ]
    }

    fn group_mut(&mut self, rgba: [u8; 4], metallic: f32, roughness: f32) -> &mut MeshGroup3D {
        let key = MaterialKey {
            rgba,
            metallic_q: (metallic.clamp(0.0, 1.0) * 20.0).round() as u8,
            roughness_q: (roughness.clamp(0.0, 1.0) * 20.0).round() as u8,
        };
        if let Some(&idx) = self.group_map.get(&key) {
            return &mut self.groups[idx];
        }
        let idx = self.groups.len();
        let name = format!(
            "mat_{:02x}{:02x}{:02x}_m{}_r{}",
            rgba[0], rgba[1], rgba[2], key.metallic_q, key.roughness_q
        );
        self.groups.push(MeshGroup3D::new(
            name,
            rgba,
            metallic.clamp(0.0, 1.0),
            roughness.clamp(0.05, 1.0),
        ));
        self.group_map.insert(key, idx);
        &mut self.groups[idx]
    }

    fn add_box(&mut self, min: [f32; 3], max: [f32; 3], rgba: [u8; 4], metal: f32, rough: f32) {
        let x0 = min[0].min(max[0]);
        let x1 = min[0].max(max[0]);
        let y0 = min[1].min(max[1]);
        let y1 = min[1].max(max[1]);
        let z0 = min[2].min(max[2]);
        let z1 = min[2].max(max[2]);
        if (x1 - x0).abs() < 1e-4 || (y1 - y0).abs() < 1e-4 || (z1 - z0).abs() < 1e-4 {
            return;
        }
        let g = self.group_mut(rgba, metal, rough);
        // +Z (top)
        g.push_quad([x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]);
        // -Z (bottom)
        g.push_quad([x0, y1, z0], [x1, y1, z0], [x1, y0, z0], [x0, y0, z0]);
        // -Y (front)
        g.push_quad([x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]);
        // +Y (back)
        g.push_quad([x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]);
        // -X (left)
        g.push_quad([x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]);
        // +X (right)
        g.push_quad([x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]);
    }

    /// 2D凸/単純多角形を Z=[z0, z1] に押し出す（反時計回り CCW に自動正規化）
    fn add_extruded_polygon(
        &mut self,
        pts_2d: &[[f32; 2]],
        z0: f32,
        z1: f32,
        rgba: [u8; 4],
        metal: f32,
        rough: f32,
    ) {
        if pts_2d.len() < 3 {
            return;
        }
        let (zlo, zhi) = if z0 <= z1 { (z0, z1) } else { (z1, z0) };
        if (zhi - zlo).abs() < 1e-4 {
            return;
        }
        let mut poly: Vec<[f32; 2]> = pts_2d.to_vec();
        if signed_area_2d(&poly) < 0.0 {
            poly.reverse();
        }
        let tris = triangulate_polygon_2d(&poly);
        let g = self.group_mut(rgba, metal, rough);

        // 上面 (+Z)
        for &[i0, i1, i2] in &tris {
            g.push_tri(
                [poly[i0][0], poly[i0][1], zhi],
                [poly[i1][0], poly[i1][1], zhi],
                [poly[i2][0], poly[i2][1], zhi],
            );
            // 下面 (-Z, 逆巻き)
            g.push_tri(
                [poly[i0][0], poly[i0][1], zlo],
                [poly[i2][0], poly[i2][1], zlo],
                [poly[i1][0], poly[i1][1], zlo],
            );
        }
        // 側面
        let n = poly.len();
        for i in 0..n {
            let a = poly[i];
            let b = poly[(i + 1) % n];
            g.push_quad(
                [a[0], a[1], zlo],
                [b[0], b[1], zlo],
                [b[0], b[1], zhi],
                [a[0], a[1], zhi],
            );
        }
    }

    /// 任意の2点 `p0 -> p1` を結ぶ円柱または円錐台を追加（配線・リード・半田フィレット・円柱部品用）
    #[allow(clippy::too_many_arguments)]
    fn add_cylinder(
        &mut self,
        p0: [f32; 3],
        p1: [f32; 3],
        r0: f32,
        r1: f32,
        segments: usize,
        cap0: bool,
        cap1: bool,
        rgba: [u8; 4],
        metal: f32,
        rough: f32,
    ) {
        let axis = vsub(p1, p0);
        let len = vlen(axis);
        if len < 1e-4 || (r0 < 1e-4 && r1 < 1e-4) {
            return;
        }
        let segs = segments.max(6);
        let dir = vscale(axis, 1.0 / len);
        let (u, v) = ortho_basis(dir);

        let mut ring0 = Vec::with_capacity(segs);
        let mut ring1 = Vec::with_capacity(segs);
        for i in 0..segs {
            let ang = TAU * (i as f32) / (segs as f32);
            let (s, c) = ang.sin_cos();
            let rad_dir = vadd(vscale(u, c), vscale(v, s));
            ring0.push(vadd(p0, vscale(rad_dir, r0)));
            ring1.push(vadd(p1, vscale(rad_dir, r1)));
        }

        let g = self.group_mut(rgba, metal, rough);
        for i in 0..segs {
            let j = (i + 1) % segs;
            g.push_quad(ring0[i], ring0[j], ring1[j], ring1[i]);
            if cap0 && r0 > 1e-4 {
                g.push_tri(p0, ring0[j], ring0[i]);
            }
            if cap1 && r1 > 1e-4 {
                g.push_tri(p1, ring1[i], ring1[j]);
            }
        }
    }

    /// 球体を追加（配線の折れ曲がりジョイント・LED先端ドーム用）
    #[allow(clippy::too_many_arguments)]
    fn add_sphere(
        &mut self,
        center: [f32; 3],
        radius: f32,
        stacks: usize,
        slices: usize,
        rgba: [u8; 4],
        metal: f32,
        rough: f32,
    ) {
        if radius < 1e-4 {
            return;
        }
        let stacks = stacks.max(4);
        let slices = slices.max(8);
        let g = self.group_mut(rgba, metal, rough);

        for st in 0..stacks {
            let phi0 = std::f32::consts::PI * (st as f32) / (stacks as f32);
            let phi1 = std::f32::consts::PI * ((st + 1) as f32) / (stacks as f32);
            let z0 = phi0.cos();
            let r0 = phi0.sin();
            let z1 = phi1.cos();
            let r1 = phi1.sin();

            for sl in 0..slices {
                let th0 = TAU * (sl as f32) / (slices as f32);
                let th1 = TAU * ((sl + 1) as f32) / (slices as f32);

                let p00 = [
                    center[0] + radius * r0 * th0.cos(),
                    center[1] + radius * r0 * th0.sin(),
                    center[2] + radius * z0,
                ];
                let p01 = [
                    center[0] + radius * r0 * th1.cos(),
                    center[1] + radius * r0 * th1.sin(),
                    center[2] + radius * z0,
                ];
                let p10 = [
                    center[0] + radius * r1 * th0.cos(),
                    center[1] + radius * r1 * th0.sin(),
                    center[2] + radius * z1,
                ];
                let p11 = [
                    center[0] + radius * r1 * th1.cos(),
                    center[1] + radius * r1 * th1.sin(),
                    center[2] + radius * z1,
                ];

                if st > 0 {
                    g.push_tri(p00, p10, p01);
                }
                if st + 1 < stacks {
                    g.push_tri(p01, p10, p11);
                }
            }
        }
    }

    /// 中空リング（銅箔ランド・スルーホールバレル）を追加
    #[allow(clippy::too_many_arguments)]
    fn add_ring(
        &mut self,
        cx: f32,
        cy: f32,
        inner_r: f32,
        outer_r: f32,
        z0: f32,
        z1: f32,
        segments: usize,
        rgba: [u8; 4],
        metal: f32,
        rough: f32,
    ) {
        let (zlo, zhi) = if z0 <= z1 { (z0, z1) } else { (z1, z0) };
        let segs = segments.max(8);
        let ir = inner_r.max(0.05);
        let or = outer_r.max(ir + 0.05);

        let mut in_lo = Vec::with_capacity(segs);
        let mut in_hi = Vec::with_capacity(segs);
        let mut out_lo = Vec::with_capacity(segs);
        let mut out_hi = Vec::with_capacity(segs);
        for i in 0..segs {
            let ang = TAU * (i as f32) / (segs as f32);
            let (s, c) = ang.sin_cos();
            in_lo.push([cx + ir * c, cy + ir * s, zlo]);
            in_hi.push([cx + ir * c, cy + ir * s, zhi]);
            out_lo.push([cx + or * c, cy + or * s, zlo]);
            out_hi.push([cx + or * c, cy + or * s, zhi]);
        }
        let g = self.group_mut(rgba, metal, rough);
        for i in 0..segs {
            let j = (i + 1) % segs;
            // 上面リング
            g.push_quad(in_hi[i], out_hi[i], out_hi[j], in_hi[j]);
            // 下面リング
            g.push_quad(out_lo[i], in_lo[i], in_lo[j], out_lo[j]);
            // 外側面
            g.push_quad(out_lo[i], out_lo[j], out_hi[j], out_hi[i]);
            // 内側面（穴壁）
            g.push_quad(in_lo[j], in_lo[i], in_hi[i], in_hi[j]);
        }
    }

    pub fn total_triangles(&self) -> usize {
        self.groups.iter().map(|g| g.indices.len() / 3).sum()
    }
}

/// プロジェクト全体から 3D シーンを構築する（3Dビューワ・3Dファイル出力共通）
pub fn build_scene_3d(
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    settings: &AppSettings,
    opts: &Export3DOptions,
) -> Scene3D {
    let mut scene = Scene3D::new(board);
    let thick = opts.board_thickness_mm.clamp(0.4, 5.0);
    let half_t = thick * 0.5;
    let h_scale = opts.component_height_scale.clamp(0.2, 3.0);
    let wire_segs = opts.wire_radial_segments.clamp(6, 24);

    // 1. 基板本体
    build_board_mesh(&mut scene, board, half_t);

    // 2. 銅箔ランド・穴・プリワイヤ
    if opts.include_pads {
        let copper = [216, 166, 82, 255];
        let hole_dark = [16, 20, 28, 255];
        let is_pth = matches!(board.board_type, BoardType::DoubleSidedPth);
        let pad_t = 0.04_f32;

        for hole in board.resolved_holes() {
            let [cx, cy] = scene.to_xy_mm(hole.pos);
            let outer_r = (hole.pad_diameter_um as f32 / 2000.0).max(0.45);
            let inner_r = (hole.hole_diameter_um as f32 / 2000.0)
                .max(0.25)
                .min(outer_r - 0.12);

            // 裏面パッド（全基板タイプ）
            scene.add_ring(
                cx,
                cy,
                inner_r,
                outer_r,
                -half_t - pad_t,
                -half_t,
                12,
                copper,
                0.85,
                0.28,
            );
            // 表面パッド（両面基板）
            if !matches!(board.board_type, BoardType::SingleSided) {
                scene.add_ring(
                    cx,
                    cy,
                    inner_r,
                    outer_r,
                    half_t,
                    half_t + pad_t,
                    12,
                    copper,
                    0.85,
                    0.28,
                );
            }
            // スルーホール内壁バレル or 穴の暗い円柱表現
            if is_pth {
                scene.add_ring(
                    cx,
                    cy,
                    (inner_r - 0.06).max(0.15),
                    inner_r,
                    -half_t,
                    half_t,
                    10,
                    copper,
                    0.85,
                    0.30,
                );
            }
            scene.add_cylinder(
                [cx, cy, -half_t - 0.01],
                [cx, cy, half_t + 0.01],
                (inner_r - 0.06).max(0.14),
                (inner_r - 0.06).max(0.14),
                10,
                true,
                true,
                hole_dark,
                0.0,
                0.95,
            );
        }

        // 取付穴の暗い表現
        for mh in &board.mounting_holes {
            let [cx, cy] = scene.to_xy_mm(mh.pos);
            let r = (mh.diameter_um as f32 / 2000.0).max(0.8);
            scene.add_cylinder(
                [cx, cy, -half_t - 0.02],
                [cx, cy, half_t + 0.02],
                r,
                r,
                16,
                true,
                true,
                hole_dark,
                0.0,
                0.95,
            );
        }

        // プリワイヤ（初期銅箔パターン）
        for pw in &board.prewires {
            if pw.points.len() < 2 {
                continue;
            }
            let sz = if matches!(pw.side, Side::Top) {
                1.0_f32
            } else {
                -1.0_f32
            };
            let z0 = sz * half_t;
            let z1 = sz * (half_t + 0.05);
            let hw = (pw.width_um as f32 / 2000.0).max(0.25);
            for seg in pw.points.windows(2) {
                let a = scene.to_xy_mm(seg[0]);
                let b = scene.to_xy_mm(seg[1]);
                add_strip_2d(&mut scene, a, b, hw, z0, z1, copper, 0.85, 0.28);
            }
        }
    }

    // 3. ビア
    for via in &project.vias {
        let [cx, cy] = scene.to_xy_mm(via.pos);
        let pad_r = (via.pad_um as f32 / 2000.0).max(0.5);
        let drill_r = (via.drill_um as f32 / 2000.0).max(0.25).min(pad_r - 0.12);
        let silver = [212, 218, 226, 255];
        scene.add_ring(
            cx,
            cy,
            drill_r,
            pad_r,
            -half_t - 0.08,
            half_t + 0.08,
            12,
            silver,
            0.90,
            0.22,
        );
    }

    // 4. 電子部品
    if opts.include_components {
        for comp in &project.components {
            let Some(base_def) = library
                .get_component(&comp.component_id)
                .or(comp.snapshot.as_ref())
            else {
                continue;
            };
            build_component_3d(
                &mut scene,
                comp,
                base_def,
                half_t,
                h_scale,
                opts.include_solder_fillets,
            );
        }
    }

    // 5. 配線（各配線の個別 `width_um` を厳密に直径 mm として3Dチューブ化）
    if opts.include_wires {
        for wire in &project.wires {
            build_wire_3d(
                &mut scene,
                wire,
                settings,
                half_t,
                wire_segs,
                opts.include_solder_fillets,
            );
        }
    }

    scene.recompute_bounds();
    scene
}

fn build_board_mesh(scene: &mut Scene3D, board: &BoardDef, half_t: f32) {
    let col = board.board_color;
    match &board.outline {
        BoardOutline::Rect {
            width_um,
            height_um,
            corner_radius_um,
        } => {
            let w = (*width_um as f32 / 1000.0).max(2.0);
            let h = (*height_um as f32 / 1000.0).max(2.0);
            let cr = (*corner_radius_um as f32 / 1000.0)
                .min(w * 0.25)
                .min(h * 0.25);
            if cr > 0.15 {
                let poly = rounded_rect_2d(0.0, 0.0, w, h, cr, 4);
                scene.add_extruded_polygon(&poly, -half_t, half_t, col, 0.05, 0.65);
            } else {
                scene.add_box([0.0, 0.0, -half_t], [w, h, half_t], col, 0.05, 0.65);
            }
        }
        BoardOutline::Circle {
            center,
            diameter_um,
        } => {
            let [cx, cy] = scene.to_xy_mm(*center);
            let r = (*diameter_um as f32 / 2000.0).max(2.0);
            scene.add_cylinder(
                [cx, cy, -half_t],
                [cx, cy, half_t],
                r,
                r,
                40,
                true,
                true,
                col,
                0.05,
                0.65,
            );
        }
        BoardOutline::Polygon { points } => {
            let poly: Vec<[f32; 2]> = points.iter().map(|p| scene.to_xy_mm(*p)).collect();
            scene.add_extruded_polygon(&poly, -half_t, half_t, col, 0.05, 0.65);
        }
    }
}

fn build_component_3d(
    scene: &mut Scene3D,
    comp: &PlacedComponent,
    base_def: &ComponentDef,
    half_t: f32,
    h_scale: f32,
    include_solder: bool,
) {
    let eff = comp.effective_def(base_def);
    let def = eff.as_ref();
    let sz = if matches!(comp.side, Side::Top) {
        1.0_f32
    } else {
        -1.0_f32
    };
    let z_surf = sz * half_t;
    let lead_col = [206, 214, 224, 255];
    let solder_col = [226, 232, 240, 255];

    // パターン A: 可変スパン部品（抵抗・ダイオード・コンデンサ・インダクタ等）
    if def.variable_span
        && let Some(end) = comp.span_end
    {
        let p1 = scene.to_xy_mm(comp.pos);
        let p2 = scene.to_xy_mm(end);
        let body_r = ((def.span_body_width_um as f32 / 2000.0).max(0.6) * h_scale).min(6.0);
        let body_len = (def.span_body_length_um as f32 / 1000.0).max(1.5);
        let lead_r = 0.28_f32;
        let z_body = z_surf + sz * (body_r + 0.35);
        let z_tail = -sz * (half_t + 1.6);

        // 両端の貫通垂直リード＋エルボ球＋水平リード
        let a_top = [p1[0], p1[1], z_body];
        let b_top = [p2[0], p2[1], z_body];
        scene.add_cylinder(
            [p1[0], p1[1], z_tail],
            a_top,
            lead_r,
            lead_r,
            8,
            true,
            true,
            lead_col,
            0.9,
            0.22,
        );
        scene.add_cylinder(
            [p2[0], p2[1], z_tail],
            b_top,
            lead_r,
            lead_r,
            8,
            true,
            true,
            lead_col,
            0.9,
            0.22,
        );
        scene.add_sphere(a_top, lead_r, 4, 8, lead_col, 0.9, 0.22);
        scene.add_sphere(b_top, lead_r, 4, 8, lead_col, 0.9, 0.22);
        scene.add_cylinder(
            a_top, b_top, lead_r, lead_r, 8, false, false, lead_col, 0.9, 0.22,
        );

        // 中央円筒ボディ
        let dx = p2[0] - p1[0];
        let dy = p2[1] - p1[1];
        let span = (dx * dx + dy * dy).sqrt().max(0.5);
        let ux = dx / span;
        let uy = dy / span;
        let mx = (p1[0] + p2[0]) * 0.5;
        let my = (p1[1] + p2[1]) * 0.5;
        let half_bl = (body_len * 0.5).min(span * 0.44);

        let b0 = [mx - ux * half_bl, my - uy * half_bl, z_body];
        let b1 = [mx + ux * half_bl, my + uy * half_bl, z_body];
        scene.add_cylinder(
            b0,
            b1,
            body_r,
            body_r,
            14,
            true,
            true,
            def.span_body_color,
            0.05,
            0.50,
        );

        // 極性帯（ダイオードのカソード帯等）
        if let Some(band_col) = def.polarity_band_color {
            let band0 = [
                mx + ux * (half_bl * 0.42),
                my + uy * (half_bl * 0.42),
                z_body,
            ];
            let band1 = [
                mx + ux * (half_bl * 0.78),
                my + uy * (half_bl * 0.78),
                z_body,
            ];
            scene.add_cylinder(
                band0,
                band1,
                body_r + 0.04,
                body_r + 0.04,
                14,
                false,
                false,
                band_col,
                0.2,
                0.35,
            );
        }

        if include_solder {
            add_solder_fillet(scene, p1, -sz, half_t, solder_col);
            add_solder_fillet(scene, p2, -sz, half_t, solder_col);
        }
        return;
    }

    // パターン B: パラメトリック部品（ピンヘッダ・ピンソケット）
    if let Some(spec) = &def.parametric {
        let is_socket = spec.is_socket();
        let b = def.local_bounds();
        let corners_2d = [
            scene.to_xy_mm(comp.local_to_world(Coord::new(b.min_x, b.min_y))),
            scene.to_xy_mm(comp.local_to_world(Coord::new(b.max_x, b.min_y))),
            scene.to_xy_mm(comp.local_to_world(Coord::new(b.max_x, b.max_y))),
            scene.to_xy_mm(comp.local_to_world(Coord::new(b.min_x, b.max_y))),
        ];
        let body_h = if is_socket { 8.5 } else { 2.54 } * h_scale;
        let body_col = if is_socket {
            [22, 26, 34, 255]
        } else {
            [30, 35, 44, 255]
        };
        scene.add_extruded_polygon(
            &corners_2d,
            z_surf,
            z_surf + sz * body_h,
            body_col,
            0.05,
            0.55,
        );

        let gold_col = [234, 185, 52, 255];
        let z_tail = -sz * (half_t + 2.8);
        for (_, _, wp) in comp.world_pins(base_def) {
            let [px, py] = scene.to_xy_mm(wp);
            if is_socket {
                // 下向きスルーホールピン
                scene.add_box(
                    [px - 0.28, py - 0.28, z_tail.min(z_surf)],
                    [px + 0.28, py + 0.28, z_tail.max(z_surf)],
                    lead_col,
                    0.9,
                    0.22,
                );
                // 上面ソケット穴の凹み表現
                let z_top = z_surf + sz * body_h;
                scene.add_box(
                    [px - 0.42, py - 0.42, z_top - sz * 0.05],
                    [px + 0.42, py + 0.42, z_top + sz * 0.06],
                    [8, 10, 14, 255],
                    0.0,
                    0.9,
                );
            } else {
                // 上下に突き抜ける金色角ピン
                let z_tip = z_surf + sz * (body_h + 6.0 * h_scale);
                scene.add_box(
                    [px - 0.32, py - 0.32, z_tail.min(z_tip)],
                    [px + 0.32, py + 0.32, z_tail.max(z_tip)],
                    gold_col,
                    0.92,
                    0.18,
                );
            }
            if include_solder {
                add_solder_fillet(scene, [px, py], -sz, half_t, solder_col);
            }
        }
        return;
    }

    // パターン C: 一般部品（IC / LED / 電解コンデンサ / TO-92 / タクトスイッチ / マイコンボード等）
    let (standoff_mm, body_h_mm, is_led, is_tact) = estimate_component_3d_profile(def);
    let standoff = standoff_mm * h_scale;
    let body_h = body_h_mm * h_scale;
    let z_base = z_surf + sz * standoff;
    let z_top = z_base + sz * body_h;

    let mut rendered_any_solid = false;
    for (g_idx, g) in def.graphics.iter().enumerate() {
        match g {
            GraphicPrimitive::Rect { min, max, fill, .. } => {
                let Some(fill_col) = fill else {
                    continue;
                };
                let corners = [
                    scene.to_xy_mm(comp.local_to_world(*min)),
                    scene.to_xy_mm(comp.local_to_world(Coord::new(max.x, min.y))),
                    scene.to_xy_mm(comp.local_to_world(*max)),
                    scene.to_xy_mm(comp.local_to_world(Coord::new(min.x, max.y))),
                ];
                // 後続レイヤー（装飾・チップ・ボタン等）は少し上に乗せる
                let (zb, zt) = if g_idx == 0 {
                    (z_base, z_top)
                } else {
                    (z_top, z_top + sz * (0.45 * h_scale))
                };
                scene.add_extruded_polygon(&corners, zb, zt, *fill_col, 0.08, 0.52);
                rendered_any_solid = true;
            }
            GraphicPrimitive::Circle {
                center,
                radius_um,
                fill,
                ..
            } => {
                let Some(fill_col) = fill else {
                    continue;
                };
                let [cx, cy] = scene.to_xy_mm(comp.local_to_world(*center));
                let r = (*radius_um as f32 / 1000.0).max(0.3);
                if is_led && g_idx == 0 {
                    let cyl_top = z_base + sz * (body_h * 0.65);
                    scene.add_cylinder(
                        [cx, cy, z_base],
                        [cx, cy, cyl_top],
                        r,
                        r,
                        18,
                        true,
                        false,
                        *fill_col,
                        0.05,
                        0.22,
                    );
                    scene.add_sphere([cx, cy, cyl_top], r, 8, 16, *fill_col, 0.05, 0.22);
                } else if is_tact && g_idx > 0 {
                    // タクトスイッチの中央押しボタン
                    scene.add_cylinder(
                        [cx, cy, z_top],
                        [cx, cy, z_top + sz * (1.8 * h_scale)],
                        r,
                        r * 0.94,
                        16,
                        true,
                        true,
                        *fill_col,
                        0.05,
                        0.45,
                    );
                } else {
                    let (zb, zt) = if g_idx == 0 {
                        (z_base, z_top)
                    } else {
                        (z_top, z_top + sz * (0.35 * h_scale))
                    };
                    scene.add_cylinder(
                        [cx, cy, zb],
                        [cx, cy, zt],
                        r,
                        r,
                        18,
                        true,
                        true,
                        *fill_col,
                        0.10,
                        0.45,
                    );
                }
                rendered_any_solid = true;
            }
            GraphicPrimitive::Polyline {
                points,
                closed,
                fill: Some(fill_col),
                ..
            } if *closed && points.len() >= 3 => {
                let poly: Vec<[f32; 2]> = points
                    .iter()
                    .map(|p| scene.to_xy_mm(comp.local_to_world(*p)))
                    .collect();
                scene.add_extruded_polygon(&poly, z_base, z_top, *fill_col, 0.08, 0.52);
                rendered_any_solid = true;
            }
            _ => {}
        }
    }

    if !rendered_any_solid {
        let b = def.local_bounds();
        let corners = [
            scene.to_xy_mm(comp.local_to_world(Coord::new(b.min_x, b.min_y))),
            scene.to_xy_mm(comp.local_to_world(Coord::new(b.max_x, b.min_y))),
            scene.to_xy_mm(comp.local_to_world(Coord::new(b.max_x, b.max_y))),
            scene.to_xy_mm(comp.local_to_world(Coord::new(b.min_x, b.max_y))),
        ];
        scene.add_extruded_polygon(&corners, z_base, z_top, [45, 52, 65, 255], 0.08, 0.55);
    }

    // 全ピンの金属リード＋反対面半田フィレット
    let z_tail = -sz * (half_t + 1.8);
    let z_pin_end = z_base + sz * (0.4_f32.min(body_h * 0.5));
    for (_, _, wp) in comp.world_pins(base_def) {
        let [px, py] = scene.to_xy_mm(wp);
        scene.add_cylinder(
            [px, py, z_tail],
            [px, py, z_pin_end],
            0.26,
            0.26,
            8,
            true,
            true,
            lead_col,
            0.90,
            0.22,
        );
        if include_solder {
            add_solder_fillet(scene, [px, py], -sz, half_t, solder_col);
        }
    }
}

/// 部品カテゴリ・IDから自然な 3D 高さプロファイル `(standoff_mm, body_height_mm, is_led, is_tact)` を推定
fn estimate_component_3d_profile(def: &ComponentDef) -> (f32, f32, bool, bool) {
    let id = def.id.to_ascii_lowercase();
    let cat = def.category.to_ascii_lowercase();
    if id.contains("led_7seg") {
        (0.4, 7.5, false, false)
    } else if id.contains("led") {
        (1.5, 6.2, true, false)
    } else if id.contains("electrolytic") {
        (0.4, 10.5, false, false)
    } else if id.contains("supercap") {
        (0.4, 5.2, false, false)
    } else if id.contains("trimmer_cap") {
        (0.4, 4.5, false, false)
    } else if id.contains("film")
        || id.contains("tantalum")
        || id.contains("mlcc")
        || id.contains("ceramic")
    {
        (1.2, 5.0, false, false)
    } else if id.contains("tact_switch_12mm") {
        (0.2, 5.0, false, true)
    } else if id.contains("tact") {
        (0.2, 3.2, false, true)
    } else if id.contains("rotary_encoder") {
        (0.3, 14.0, false, false)
    } else if id.contains("dip_rotary") {
        (0.3, 5.2, false, false)
    } else if id.contains("dip_switch") {
        (0.3, 4.0, false, false)
    } else if id.contains("polyfuse") {
        (1.2, 7.5, false, false)
    } else if id.contains("photointerrupter") {
        (0.3, 7.5, false, false)
    } else if id.contains("relay") {
        (0.3, 11.2, false, false)
    } else if id.contains("terminal_block") {
        (0.2, 10.0, false, false)
    } else if id.contains("rj45") || id.contains("usb_b") || id.contains("rca_jack") {
        (0.2, 12.5, false, false)
    } else if id.contains("sma_jack") {
        (0.2, 11.0, false, false)
    } else if id.contains("dc_jack") || id.contains("audio_jack") {
        (0.2, 9.0, false, false)
    } else if id.contains("jst_") && id.contains("_ra") {
        (0.2, 5.2, false, false)
    } else if id.contains("jst_") {
        (0.2, 6.8, false, false)
    } else if id.contains("to247_horizontal") {
        (0.3, 5.0, false, false)
    } else if id.contains("to247") {
        (1.6, 20.0, false, false)
    } else if id.contains("to220_horizontal") {
        (0.3, 4.2, false, false)
    } else if id.contains("to220") {
        (1.5, 14.5, false, false)
    } else if id.contains("to251") || id.contains("to126") {
        (1.5, 10.5, false, false)
    } else if id.ends_with("/to3") || id.contains("to3_can") {
        (0.4, 8.2, false, false)
    } else if id.contains("to92l") {
        (2.4, 7.6, false, false)
    } else if id.contains("to92") {
        (2.4, 4.6, false, false)
    } else if id.contains("sip3_horizontal") || id.contains("oki_78sr_horizontal") {
        (0.5, 7.5, false, false)
    } else if id.contains("iso_sip")
        || id.contains("sip3_vertical")
        || id.contains("oki_78sr")
        || id.contains("bp5293")
        || id.contains("recom_r78e")
        || id.contains("dcdc_buck")
    {
        (0.6, 10.4, false, false)
    } else if id.contains("iso_dip") {
        (0.5, 7.0, false, false)
    } else if id.starts_with("dcdc/") {
        (2.4, 3.6, false, false)
    } else if id.contains("trimpot_3296") {
        (0.4, 10.0, false, false)
    } else if id.contains("trimpot_3006") {
        (0.4, 6.4, false, false)
    } else if id.contains("pot_") {
        (0.4, 12.0, false, false)
    } else if id.contains("trimpot") {
        (0.5, 4.8, false, false)
    } else if id.contains("dht11") {
        (1.0, 15.5, false, false)
    } else if id.contains("lcd_1602") {
        (4.0, 8.5, false, false)
    } else if id.contains("buzzer") {
        (0.3, 8.5, false, false)
    } else if id.contains("crystal_hc49") {
        (0.5, 3.6, false, false)
    } else if id.contains("crystal_cyl") {
        (0.8, 7.5, false, false)
    } else if id.contains("radial_inductor") {
        (0.4, 9.5, false, false)
    } else if id.contains("fuse_holder") {
        (0.3, 7.2, false, false)
    } else if id.contains("dip") {
        (0.8, 3.4, false, false)
    } else if id.contains("sip") || id.contains("res_array") {
        (0.8, 6.5, false, false)
    } else if id.contains("xiao")
        || id.contains("pico")
        || id.contains("arduino")
        || id.contains("esp32")
        || id.contains("oled")
        || id.contains("ae_")
        || cat.contains("モジュール")
        || cat.contains("module")
    {
        (2.6, 1.8, false, false)
    } else {
        (0.6, 3.8, false, false)
    }
}

/// 配線1本を個別太さ (`wire.width_um`) で 3D チューブ＋ジョイント球＋端点立ち下がりとして構築
fn build_wire_3d(
    scene: &mut Scene3D,
    wire: &Wire,
    settings: &AppSettings,
    half_t: f32,
    radial_segments: usize,
    include_solder: bool,
) {
    if wire.points.len() < 2 {
        return;
    }
    let sz = if matches!(wire.side, Side::Top) {
        1.0_f32
    } else {
        -1.0_f32
    };
    let z_surf = sz * half_t;
    let diameter_mm = (wire.width_um as f32 / 1000.0).clamp(0.10, 4.0);
    let r = diameter_mm * 0.5;

    // 3D 表示/出力では実体感を優先し，スズメッキ線=銀色，エナメル線=銅色，ジャンパ線=それぞれの設定色とする
    let (rgba, metal, rough, lift_mm) = match wire.kind {
        WireKind::Tinned => ([214, 222, 232, 255], 0.92_f32, 0.18_f32, 0.05_f32),
        WireKind::Enamel => ([202, 114, 54, 255], 0.82_f32, 0.22_f32, 0.24_f32),
        WireKind::Jumper => (
            wire.color_override
                .unwrap_or_else(|| settings.wire_colors.color_for(wire.side, wire.kind)),
            0.06_f32,
            0.55_f32,
            1.05_f32,
        ),
    };
    let z_run = z_surf + sz * (r + lift_mm);

    let pts_2d: Vec<[f32; 2]> = wire.points.iter().map(|p| scene.to_xy_mm(*p)).collect();

    // 始点・終点の基板接続立ち下がり脚
    let first_xy = pts_2d[0];
    let last_xy = *pts_2d.last().unwrap();
    let z_anchor = if matches!(wire.kind, WireKind::Jumper) {
        z_surf - sz * (half_t * 0.5)
    } else {
        z_surf
    };
    scene.add_cylinder(
        [first_xy[0], first_xy[1], z_anchor],
        [first_xy[0], first_xy[1], z_run],
        r,
        r,
        radial_segments,
        true,
        false,
        rgba,
        metal,
        rough,
    );
    scene.add_cylinder(
        [last_xy[0], last_xy[1], z_anchor],
        [last_xy[0], last_xy[1], z_run],
        r,
        r,
        radial_segments,
        true,
        false,
        rgba,
        metal,
        rough,
    );

    // 折れ線各セグメントと頂点エルボ球
    for (idx, xy) in pts_2d.iter().enumerate() {
        let p = [xy[0], xy[1], z_run];
        scene.add_sphere(p, r, 5, radial_segments, rgba, metal, rough);
        if idx + 1 < pts_2d.len() {
            let next_xy = pts_2d[idx + 1];
            let q = [next_xy[0], next_xy[1], z_run];
            scene.add_cylinder(
                p,
                q,
                r,
                r,
                radial_segments,
                false,
                false,
                rgba,
                metal,
                rough,
            );
        }
    }

    if include_solder {
        let solder_col = [226, 232, 240, 255];
        add_solder_fillet(scene, first_xy, sz, half_t, solder_col);
        add_solder_fillet(scene, last_xy, sz, half_t, solder_col);
    }
}

fn add_solder_fillet(
    scene: &mut Scene3D,
    xy: [f32; 2],
    side_sign: f32,
    half_t: f32,
    solder_col: [u8; 4],
) {
    let z0 = side_sign * half_t;
    let z1 = side_sign * (half_t + 0.65);
    scene.add_cylinder(
        [xy[0], xy[1], z0],
        [xy[0], xy[1], z1],
        0.72,
        0.32,
        10,
        true,
        true,
        solder_col,
        0.92,
        0.18,
    );
}

#[allow(clippy::too_many_arguments)]
fn add_strip_2d(
    scene: &mut Scene3D,
    a: [f32; 2],
    b: [f32; 2],
    half_w: f32,
    z0: f32,
    z1: f32,
    rgba: [u8; 4],
    metal: f32,
    rough: f32,
) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-4 {
        return;
    }
    let nx = -dy / len * half_w;
    let ny = dx / len * half_w;
    let poly = [
        [a[0] - nx, a[1] - ny],
        [b[0] - nx, b[1] - ny],
        [b[0] + nx, b[1] + ny],
        [a[0] + nx, a[1] + ny],
    ];
    scene.add_extruded_polygon(&poly, z0, z1, rgba, metal, rough);
}

fn rounded_rect_2d(x0: f32, y0: f32, x1: f32, y1: f32, r: f32, arc_segs: usize) -> Vec<[f32; 2]> {
    let mut pts = Vec::with_capacity((arc_segs + 1) * 4);
    let corners = [
        (x1 - r, y0 + r, -std::f32::consts::FRAC_PI_2, 0.0_f32),
        (x1 - r, y1 - r, 0.0_f32, std::f32::consts::FRAC_PI_2),
        (
            x0 + r,
            y1 - r,
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
        (
            x0 + r,
            y0 + r,
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5,
        ),
    ];
    for (cx, cy, a0, a1) in corners {
        for i in 0..=arc_segs {
            let t = i as f32 / arc_segs as f32;
            let ang = a0 + (a1 - a0) * t;
            pts.push([cx + r * ang.cos(), cy + r * ang.sin()]);
        }
    }
    pts
}

// =========================================================================
// 公開エクスポート関数 (GLB / OBJ+MTL / STL / VRML)
// =========================================================================

pub fn export_3d_file(
    path: &Path,
    format: Export3DFormat,
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
    settings: &AppSettings,
    opts: &Export3DOptions,
) -> AppResult<usize> {
    let scene = build_scene_3d(project, board, library, settings, opts);
    let tri_count = scene.total_triangles();
    match format {
        Export3DFormat::Glb => write_glb(path, &scene)?,
        Export3DFormat::Obj => write_obj_mtl(path, &scene)?,
        Export3DFormat::Stl => write_binary_stl(path, &scene)?,
        Export3DFormat::Wrl => write_vrml(path, &scene)?,
    }
    Ok(tri_count)
}

/// glTF 2.0 バイナリ (.glb) を生成・出力する（mm→m かつ Z-up→Y-up 変換で標準ビューア・Blender・CAD互換）
fn write_glb(path: &Path, scene: &Scene3D) -> AppResult<()> {
    let mut bin: Vec<u8> = Vec::new();
    let mut buffer_views = Vec::new();
    let mut accessors = Vec::new();
    let mut materials = Vec::new();
    let mut primitives = Vec::new();

    for (m_idx, grp) in scene.groups.iter().enumerate() {
        if grp.indices.is_empty() {
            continue;
        }
        let mat_index = materials.len();
        materials.push(json!({
            "name": grp.name,
            "pbrMetallicRoughness": {
                "baseColorFactor": [
                    srgb_to_linear(grp.rgba[0]),
                    srgb_to_linear(grp.rgba[1]),
                    srgb_to_linear(grp.rgba[2]),
                    grp.rgba[3] as f32 / 255.0
                ],
                "metallicFactor": grp.metallic,
                "roughnessFactor": grp.roughness
            },
            "doubleSided": false
        }));

        // 1. Positions (glTF: meters, Y-up => (x*0.001, z*0.001, -y*0.001))
        pad_4(&mut bin, 0);
        let pos_offset = bin.len();
        let mut pmin = [f32::INFINITY; 3];
        let mut pmax = [f32::NEG_INFINITY; 3];
        for p in &grp.positions {
            let gp = [p[0] * 0.001, p[2] * 0.001, -p[1] * 0.001];
            for k in 0..3 {
                pmin[k] = pmin[k].min(gp[k]);
                pmax[k] = pmax[k].max(gp[k]);
                bin.extend_from_slice(&gp[k].to_le_bytes());
            }
        }
        let pos_len = bin.len() - pos_offset;
        let pos_bv = buffer_views.len();
        buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": pos_offset,
            "byteLength": pos_len,
            "target": 34962
        }));
        let pos_acc = accessors.len();
        accessors.push(json!({
            "bufferView": pos_bv,
            "componentType": 5126,
            "count": grp.positions.len(),
            "type": "VEC3",
            "min": pmin,
            "max": pmax
        }));

        // 2. Normals (Z-up => Y-up: (nx, nz, -ny))
        pad_4(&mut bin, 0);
        let norm_offset = bin.len();
        for n in &grp.normals {
            let gn = [n[0], n[2], -n[1]];
            for v in gn {
                bin.extend_from_slice(&v.to_le_bytes());
            }
        }
        let norm_len = bin.len() - norm_offset;
        let norm_bv = buffer_views.len();
        buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": norm_offset,
            "byteLength": norm_len,
            "target": 34962
        }));
        let norm_acc = accessors.len();
        accessors.push(json!({
            "bufferView": norm_bv,
            "componentType": 5126,
            "count": grp.normals.len(),
            "type": "VEC3"
        }));

        // 3. Indices (UNSIGNED_INT = 5125)
        pad_4(&mut bin, 0);
        let idx_offset = bin.len();
        for &i in &grp.indices {
            bin.extend_from_slice(&i.to_le_bytes());
        }
        let idx_len = bin.len() - idx_offset;
        let idx_bv = buffer_views.len();
        buffer_views.push(json!({
            "buffer": 0,
            "byteOffset": idx_offset,
            "byteLength": idx_len,
            "target": 34963
        }));
        let idx_acc = accessors.len();
        accessors.push(json!({
            "bufferView": idx_bv,
            "componentType": 5125,
            "count": grp.indices.len(),
            "type": "SCALAR"
        }));

        let _ = m_idx;
        primitives.push(json!({
            "attributes": {
                "POSITION": pos_acc,
                "NORMAL": norm_acc
            },
            "indices": idx_acc,
            "material": mat_index,
            "mode": 4
        }));
    }

    pad_4(&mut bin, 0);
    let gltf = json!({
        "asset": {
            "version": "2.0",
            "generator": format!("NihiPerfCAD v{}", crate::APP_VERSION)
        },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "name": "NihiPerfCAD_Board", "mesh": 0 }],
        "meshes": [{ "name": "BoardAssembly", "primitives": primitives }],
        "materials": materials,
        "buffers": [{ "byteLength": bin.len() }],
        "bufferViews": buffer_views,
        "accessors": accessors
    });

    let mut json_bytes = serde_json::to_vec(&gltf).map_err(|e| {
        AppError::new(
            "EXP3D_GLB_JSON",
            "GLB JSON生成に失敗しました",
            e.to_string(),
        )
    })?;
    pad_4(&mut json_bytes, b' ');

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total_len);
    // GLB Header
    out.extend_from_slice(&0x46546C67u32.to_le_bytes()); // "glTF"
    out.extend_from_slice(&2u32.to_le_bytes()); // version 2
    out.extend_from_slice(&(total_len as u32).to_le_bytes());
    // JSON Chunk
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F534Au32.to_le_bytes()); // "JSON"
    out.extend_from_slice(&json_bytes);
    // BIN Chunk
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E4942u32.to_le_bytes()); // "BIN\0"
    out.extend_from_slice(&bin);

    atomic_write_bytes(path, &out)
}

/// Wavefront OBJ + MTL を出力（mm単位・Z-up）
fn write_obj_mtl(path: &Path, scene: &Scene3D) -> AppResult<()> {
    let mtl_path = path.with_extension("mtl");
    let mtl_name = mtl_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("model.mtl");

    let mut mtl = String::from("# NihiPerfCAD Material Library\n");
    let mut obj = format!("# NihiPerfCAD 3D Model (Units: mm, Z-up)\nmtllib {mtl_name}\n");

    let mut v_base: usize = 1;
    for grp in &scene.groups {
        if grp.indices.is_empty() {
            continue;
        }
        let r = grp.rgba[0] as f32 / 255.0;
        let g = grp.rgba[1] as f32 / 255.0;
        let b = grp.rgba[2] as f32 / 255.0;
        let a = grp.rgba[3] as f32 / 255.0;
        let _ = writeln!(
            mtl,
            "\nnewmtl {}\nKd {:.4} {:.4} {:.4}\nKa {:.4} {:.4} {:.4}\nKs {:.4} {:.4} {:.4}\nd {:.4}",
            grp.name,
            r,
            g,
            b,
            r * 0.25,
            g * 0.25,
            b * 0.25,
            grp.metallic * 0.7,
            grp.metallic * 0.7,
            grp.metallic * 0.7,
            a
        );

        let _ = writeln!(obj, "\no {}\nusemtl {}", grp.name, grp.name);
        for p in &grp.positions {
            let _ = writeln!(obj, "v {:.4} {:.4} {:.4}", p[0], p[1], p[2]);
        }
        for n in &grp.normals {
            let _ = writeln!(obj, "vn {:.4} {:.4} {:.4}", n[0], n[1], n[2]);
        }
        for tri in grp.indices.as_chunks::<3>().0 {
            let i0 = v_base + tri[0] as usize;
            let i1 = v_base + tri[1] as usize;
            let i2 = v_base + tri[2] as usize;
            let _ = writeln!(obj, "f {i0}//{i0} {i1}//{i1} {i2}//{i2}");
        }
        v_base += grp.positions.len();
    }

    atomic_write_text(&mtl_path, &mtl)?;
    atomic_write_text(path, &obj)
}

/// Binary STL を出力（mm単位・Z-up）
fn write_binary_stl(path: &Path, scene: &Scene3D) -> AppResult<()> {
    let tri_count = scene.total_triangles();
    let mut buf = Vec::with_capacity(84 + tri_count * 50);
    let mut header = [0u8; 80];
    let title = b"NihiPerfCAD 3D Model (Units: mm, Z-up)";
    header[..title.len()].copy_from_slice(title);
    buf.extend_from_slice(&header);
    buf.extend_from_slice(&(tri_count as u32).to_le_bytes());

    for grp in &scene.groups {
        for tri in grp.indices.as_chunks::<3>().0 {
            let a = grp.positions[tri[0] as usize];
            let b = grp.positions[tri[1] as usize];
            let c = grp.positions[tri[2] as usize];
            let n = tri_normal(a, b, c);
            for v in [n, a, b, c] {
                for comp in v {
                    buf.extend_from_slice(&comp.to_le_bytes());
                }
            }
            buf.extend_from_slice(&0u16.to_le_bytes());
        }
    }

    atomic_write_bytes(path, &buf)
}

/// VRML 2.0 / 97 (.wrl, KiCad 標準3D互換) を出力（mm単位・Z-up）
fn write_vrml(path: &Path, scene: &Scene3D) -> AppResult<()> {
    let mut out = String::from("#VRML V2.0 utf8\n# Generated by NihiPerfCAD (Units: mm, Z-up)\n");
    for grp in &scene.groups {
        if grp.indices.is_empty() {
            continue;
        }
        let r = grp.rgba[0] as f32 / 255.0;
        let g = grp.rgba[1] as f32 / 255.0;
        let b = grp.rgba[2] as f32 / 255.0;
        let shine = (1.0 - grp.roughness).clamp(0.05, 1.0);
        let _ = writeln!(
            out,
            "Shape {{\n  appearance Appearance {{\n    material Material {{\n      diffuseColor {r:.4} {g:.4} {b:.4}\n      shininess {shine:.3}\n    }}\n  }}\n  geometry IndexedFaceSet {{\n    coord Coordinate {{\n      point ["
        );
        for p in &grp.positions {
            let _ = writeln!(out, "        {:.4} {:.4} {:.4},", p[0], p[1], p[2]);
        }
        out.push_str("      ]\n    }\n    coordIndex [\n");
        for tri in grp.indices.as_chunks::<3>().0 {
            let _ = writeln!(out, "      {}, {}, {}, -1,", tri[0], tri[1], tri[2]);
        }
        out.push_str("    ]\n  }\n}\n");
    }
    atomic_write_text(path, &out)
}

// =========================================================================
// 数学・ジオメトリ補助関数
// =========================================================================

fn vadd(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn vsub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn vscale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn vcross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn vlen(a: [f32; 3]) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}
fn vnorm(a: [f32; 3]) -> [f32; 3] {
    let l = vlen(a);
    if l < 1e-8 {
        [0.0, 0.0, 0.0]
    } else {
        vscale(a, 1.0 / l)
    }
}
fn tri_normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    vnorm(vcross(vsub(b, a), vsub(c, a)))
}
fn ortho_basis(dir: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let ref_v = if dir[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let u = vnorm(vcross(ref_v, dir));
    let v = vcross(dir, u);
    (u, v)
}

fn signed_area_2d(pts: &[[f32; 2]]) -> f32 {
    let mut sum = 0.0_f32;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        sum += a[0] * b[1] - b[0] * a[1];
    }
    sum * 0.5
}

/// 単純2D多角形の耳切り法（Ear Clipping）三角形分割（CCW前提）
fn triangulate_polygon_2d(pts: &[[f32; 2]]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return Vec::new();
    }
    let mut indices: Vec<usize> = (0..n).collect();
    let mut out = Vec::with_capacity(n - 2);
    let mut guard = n * n + 8;

    while indices.len() > 3 && guard > 0 {
        guard -= 1;
        let m = indices.len();
        let mut clipped = false;
        for i in 0..m {
            let prev = indices[(i + m - 1) % m];
            let curr = indices[i];
            let next = indices[(i + 1) % m];
            let a = pts[prev];
            let b = pts[curr];
            let c = pts[next];
            if cross_2d(a, b, c) <= 1e-6 {
                continue;
            }
            let any_inside = indices
                .iter()
                .any(|&k| k != prev && k != curr && k != next && point_in_tri_2d(pts[k], a, b, c));
            if !any_inside {
                out.push([prev, curr, next]);
                indices.remove(i);
                clipped = true;
                break;
            }
        }
        if !clipped {
            break;
        }
    }
    if indices.len() >= 3 {
        for i in 1..(indices.len() - 1) {
            out.push([indices[0], indices[i], indices[i + 1]]);
        }
    }
    out
}

fn cross_2d(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn point_in_tri_2d(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let c1 = cross_2d(a, b, p);
    let c2 = cross_2d(b, c, p);
    let c3 = cross_2d(c, a, p);
    c1 >= -1e-6 && c2 >= -1e-6 && c3 >= -1e-6
}

fn srgb_to_linear(v: u8) -> f32 {
    let c = v as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn pad_4(buf: &mut Vec<u8>, byte: u8) {
    while !buf.len().is_multiple_of(4) {
        buf.push(byte);
    }
}

// =========================================================================
// KiCad 風リアルタイム 3D ビューワ向け ソフトウェア Z-バッファ レンダラ
// =========================================================================

/// 3D ビューワ用オービットカメラ（Z-up, mm単位）
#[derive(Debug, Clone, Copy)]
pub struct Camera3D {
    pub target: [f32; 3],
    /// 方位角（度，-90° で2D正面手前から見下ろす向き）
    pub yaw_deg: f32,
    /// 仰角（度，+89°=真上，-89°=真下/裏面）
    pub pitch_deg: f32,
    /// カメラ距離 (mm)
    pub distance: f32,
    /// 垂直視野角 (度)
    pub fov_y_deg: f32,
}

impl Default for Camera3D {
    fn default() -> Self {
        Self {
            target: [36.0, 23.5, 0.0],
            yaw_deg: -62.0,
            pitch_deg: 42.0,
            distance: 115.0,
            fov_y_deg: 38.0,
        }
    }
}

impl Camera3D {
    pub fn fit_scene(&mut self, scene: &Scene3D) {
        self.target = scene.center();
        let r = scene.bounding_radius();
        let half_fov = (self.fov_y_deg * 0.5).to_radians().tan().max(0.15);
        self.distance = (r / half_fov * 1.18).clamp(20.0, 1200.0);
    }

    /// カメラの基底ベクトル `(eye, right, up, forward)` を返す
    pub fn basis(&self) -> ([f32; 3], [f32; 3], [f32; 3], [f32; 3]) {
        let yaw = self.yaw_deg.to_radians();
        let pitch = self.pitch_deg.clamp(-89.2, 89.2).to_radians();
        let cp = pitch.cos();
        let sp = pitch.sin();
        let cy = yaw.cos();
        let sy = yaw.sin();

        let dir_from_target = [cp * cy, cp * sy, sp];
        let eye = vadd(self.target, vscale(dir_from_target, self.distance.max(8.0)));
        let forward = vnorm(vsub(self.target, eye));
        let world_up = [0.0, 0.0, 1.0];
        let mut right = vcross(forward, world_up);
        if vlen(right) < 1e-4 {
            right = [1.0, 0.0, 0.0];
        } else {
            right = vnorm(right);
        }
        let up = vnorm(vcross(right, forward));
        (eye, right, up, forward)
    }
}

/// 3D シーンをソフトウェア Z-バッファ＋Blinn-Phong PBR風シェーディングで RGBA8 バッファへ描画する
pub fn render_scene_3d_rgba(
    scene: &Scene3D,
    camera: &Camera3D,
    width: usize,
    height: usize,
    bg_top: [u8; 3],
    bg_bottom: [u8; 3],
) -> Vec<u8> {
    let w = width.max(2);
    let h = height.max(2);
    let mut color = vec![0u8; w * h * 4];
    let mut depth = vec![f32::INFINITY; w * h];

    // 上下グラデーション背景
    let inv_h = 1.0 / (h.saturating_sub(1).max(1) as f32);
    for y in 0..h {
        let t = y as f32 * inv_h;
        let r = (bg_top[0] as f32 * (1.0 - t) + bg_bottom[0] as f32 * t).round() as u8;
        let g = (bg_top[1] as f32 * (1.0 - t) + bg_bottom[1] as f32 * t).round() as u8;
        let b = (bg_top[2] as f32 * (1.0 - t) + bg_bottom[2] as f32 * t).round() as u8;
        let row_off = y * w * 4;
        for x in 0..w {
            let p = row_off + x * 4;
            color[p] = r;
            color[p + 1] = g;
            color[p + 2] = b;
            color[p + 3] = 255;
        }
    }

    let (eye, right, up, forward) = camera.basis();
    let wf = w as f32;
    let hf = h as f32;
    let half_w = wf * 0.5;
    let half_h = hf * 0.5;
    let focal = half_h / (camera.fov_y_deg * 0.5).to_radians().tan().max(0.05);
    let near_z = 0.5_f32;

    // カメラ相対の2灯ライティング（キーライト右上＋フィルライト左下）
    let key_light = vnorm(vadd(
        vadd(vscale(right, 0.45), vscale(up, 0.65)),
        vscale(forward, -0.62),
    ));
    let fill_light = vnorm(vadd(
        vadd(vscale(right, -0.55), vscale(up, -0.35)),
        vscale(forward, -0.50),
    ));

    let project = |p: [f32; 3]| -> Option<[f32; 3]> {
        let rel = vsub(p, eye);
        let cz = vdot(rel, forward);
        if cz <= near_z {
            return None;
        }
        let cx = vdot(rel, right);
        let cy = vdot(rel, up);
        let inv_z = focal / cz;
        Some([half_w + cx * inv_z, half_h - cy * inv_z, cz])
    };

    for grp in &scene.groups {
        let base_r = grp.rgba[0] as f32 / 255.0;
        let base_g = grp.rgba[1] as f32 / 255.0;
        let base_b = grp.rgba[2] as f32 / 255.0;
        let shininess = ((1.0 - grp.roughness).clamp(0.05, 0.95) * 42.0).max(4.0);
        let spec_strength = 0.14 + grp.metallic * 0.58;

        for tri in grp.indices.as_chunks::<3>().0 {
            let p0 = grp.positions[tri[0] as usize];
            let p1 = grp.positions[tri[1] as usize];
            let p2 = grp.positions[tri[2] as usize];

            let (Some(s0), Some(s1), Some(s2)) = (project(p0), project(p1), project(p2)) else {
                continue;
            };

            // 画面空間符号付き面積（背面カリング＋退化三角形除外）
            // Y下向きスクリーン空間では表向き(CCW)三角形の edge_fn 面積は正になる
            let area = edge_fn(s0[0], s0[1], s1[0], s1[1], s2[0], s2[1]);
            if area <= 0.05 {
                continue;
            }
            let inv_area = 1.0 / area;

            let min_x = s0[0].min(s1[0]).min(s2[0]).floor().max(0.0) as usize;
            let max_x = s0[0].max(s1[0]).max(s2[0]).ceil().min(wf - 1.0) as usize;
            let min_y = s0[1].min(s1[1]).min(s2[1]).floor().max(0.0) as usize;
            let max_y = s0[1].max(s1[1]).max(s2[1]).ceil().min(hf - 1.0) as usize;
            if min_x > max_x || min_y > max_y {
                continue;
            }

            // フラット法線シェーディング（高速かつ CAD 部品のエッジがくっきり立つ）
            let n = grp.normals[tri[0] as usize];
            let center = [
                (p0[0] + p1[0] + p2[0]) / 3.0,
                (p0[1] + p1[1] + p2[1]) / 3.0,
                (p0[2] + p1[2] + p2[2]) / 3.0,
            ];
            let view_dir = vnorm(vsub(eye, center));
            let n_eff = if vdot(n, view_dir) < 0.0 {
                vscale(n, -1.0)
            } else {
                n
            };

            let diff_key = vdot(n_eff, key_light).max(0.0);
            let diff_fill = vdot(n_eff, fill_light).max(0.0);
            let hemi = 0.24 + 0.08 * (n_eff[2] * 0.5 + 0.5);
            let diffuse = hemi + diff_key * 0.68 + diff_fill * 0.24;

            let half_v = vnorm(vadd(key_light, view_dir));
            let spec = vdot(n_eff, half_v).max(0.0).powf(shininess) * spec_strength;

            // 金属は鏡面反射に母材色を少し混ぜる
            let sr = spec * (1.0 - grp.metallic * 0.5 + grp.metallic * 0.5 * base_r);
            let sg = spec * (1.0 - grp.metallic * 0.5 + grp.metallic * 0.5 * base_g);
            let sb = spec * (1.0 - grp.metallic * 0.5 + grp.metallic * 0.5 * base_b);

            let cr = ((base_r * diffuse + sr).clamp(0.0, 1.0) * 255.0).round() as u8;
            let cg = ((base_g * diffuse + sg).clamp(0.0, 1.0) * 255.0).round() as u8;
            let cb = ((base_b * diffuse + sb).clamp(0.0, 1.0) * 255.0).round() as u8;

            let iz0 = 1.0 / s0[2];
            let iz1 = 1.0 / s1[2];
            let iz2 = 1.0 / s2[2];

            for py in min_y..=max_y {
                let fy = py as f32 + 0.5;
                let row_idx = py * w;
                for px in min_x..=max_x {
                    let fx = px as f32 + 0.5;
                    let w0 = edge_fn(s1[0], s1[1], s2[0], s2[1], fx, fy);
                    if w0 < 0.0 {
                        continue;
                    }
                    let w1 = edge_fn(s2[0], s2[1], s0[0], s0[1], fx, fy);
                    if w1 < 0.0 {
                        continue;
                    }
                    let w2 = edge_fn(s0[0], s0[1], s1[0], s1[1], fx, fy);
                    if w2 < 0.0 {
                        continue;
                    }
                    let b0 = w0 * inv_area;
                    let b1 = w1 * inv_area;
                    let b2 = w2 * inv_area;
                    let inv_z = b0 * iz0 + b1 * iz1 + b2 * iz2;
                    let z = 1.0 / inv_z;
                    let idx = row_idx + px;
                    if z < depth[idx] {
                        depth[idx] = z;
                        let ci = idx * 4;
                        color[ci] = cr;
                        color[ci + 1] = cg;
                        color[ci + 2] = cb;
                        color[ci + 3] = 255;
                    }
                }
            }
        }
    }

    color
}

fn vdot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}
