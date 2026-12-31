use crate::config::AppSettings;
use crate::model::{ComponentDef, Coord, Side, Wire, WireKind};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

// =========================================================================
// 1. 抵抗カラーコード解析 (Issue #7) & 縦置き/セラコン/LED色判定 (Issue #2, #3)
// =========================================================================

const BAND_COLORS: [[u8; 4]; 10] = [
    [24, 24, 28, 255],    // 0: Black
    [139, 69, 19, 255],   // 1: Brown
    [220, 38, 38, 255],   // 2: Red
    [249, 115, 22, 255],  // 3: Orange
    [250, 204, 21, 255],  // 4: Yellow
    [22, 163, 74, 255],   // 5: Green
    [37, 99, 235, 255],   // 6: Blue
    [147, 51, 234, 255],  // 7: Violet
    [107, 114, 128, 255], // 8: Gray
    [248, 250, 252, 255], // 9: White
];
const BAND_GOLD: [u8; 4] = [212, 175, 55, 255];
const BAND_SILVER: [u8; 4] = [192, 198, 208, 255];

/// カラーコード帯を描画すべきアキシャル抵抗かどうか
pub fn is_color_coded_resistor(def: &ComponentDef) -> bool {
    let id = def.id.to_ascii_lowercase();
    def.variable_span && id.starts_with("resistor/") && !id.contains("cement")
}

/// 隣接ピン（1ピッチ 2.54mm 付近）に縮めた際に縦置き（立ち）表示するアキシャル部品か (Issue #2)
pub fn is_vertical_axial(def: &ComponentDef, p1: Coord, p2: Coord) -> bool {
    if !def.variable_span {
        return false;
    }
    let id = def.id.to_ascii_lowercase();
    if id.contains("cement") || is_ceramic_capacitor(def) {
        return false;
    }
    let eligible =
        id.starts_with("resistor/") || id.starts_with("diode/") || id.starts_with("inductor/");
    eligible && p1.distance_um(p2) <= 3700.0
}

/// 青いリード付きセラミックコンデンサとして描画すべきか (Issue #3)
pub fn is_ceramic_capacitor(def: &ComponentDef) -> bool {
    let id = def.id.to_ascii_lowercase();
    id.starts_with("capacitor/") && (id.contains("ceramic") || id.contains("mlcc"))
}

/// セラコンの value（例 "0.1uF", "100nF", "22pF", "104"）から本体印字用の短い3桁表記を作る
pub fn ceramic_cap_marking(value: &str) -> String {
    let s = value.trim();
    if s.is_empty() {
        return "104".to_string();
    }
    if s.len() <= 4 && s.chars().all(|c| c.is_ascii_digit()) {
        return s.to_string();
    }
    let lower = s
        .to_ascii_lowercase()
        .replace(['µ', 'μ'], "u")
        .replace(' ', "");
    // 数値 + 単位 (pF / nF / uF) をピコファラド換算して 3桁コード化
    let mut num_end = 0;
    for (i, ch) in lower.char_indices() {
        if ch.is_ascii_digit() || ch == '.' {
            num_end = i + ch.len_utf8();
        } else {
            break;
        }
    }
    if num_end > 0
        && let Ok(v) = lower[..num_end].parse::<f64>()
    {
        let unit = &lower[num_end..];
        let pf = if unit.starts_with('p') {
            Some(v)
        } else if unit.starts_with('n') {
            Some(v * 1_000.0)
        } else if unit.starts_with('u') {
            Some(v * 1_000_000.0)
        } else {
            None
        };
        if let Some(pf_val) = pf
            && (1.0..=99_000_000.0).contains(&pf_val)
        {
            if pf_val < 100.0 {
                return format!("{}", pf_val.round() as i64);
            }
            let exp = (pf_val.log10().floor() as i32 - 1).clamp(0, 6);
            let sig = (pf_val / 10_f64.powi(exp)).round() as i32;
            if (10..=99).contains(&sig) {
                return format!("{sig}{exp}");
            }
        }
    }
    s.chars().take(4).collect()
}

/// LED の value 文字列から発光色ヒント（赤/緑/青/黄/橙/白）を推定する
pub fn led_color_from_value(value: &str, fallback: [u8; 4]) -> [u8; 4] {
    let u = value.to_ascii_uppercase();
    if u.contains("GREEN") || u.contains("GRN") || u.contains("緑") || u == "G" {
        [34, 197, 94, 255]
    } else if u.contains("BLUE") || u.contains("BLU") || u.contains("青") || u == "B" {
        [59, 130, 246, 255]
    } else if u.contains("YELLOW") || u.contains("YEL") || u.contains("黄") || u == "Y" {
        [234, 179, 8, 255]
    } else if u.contains("ORANGE") || u.contains("ORG") || u.contains("橙") {
        [249, 115, 22, 255]
    } else if u.contains("WHITE") || u.contains("WHT") || u.contains("白") || u == "W" {
        [241, 245, 249, 255]
    } else if u.contains("RED") || u.contains("赤") || u == "R" {
        [220, 38, 38, 255]
    } else {
        fallback
    }
}

/// 抵抗値文字列（例: "10k", "4.7kΩ", "4k7", "330", "220R", "1M", "10k 1%", "0R"）をパースする．
/// 戻り値: `Some((ohms, tolerance_band_opt, force_5band))`
pub fn parse_resistor_value(value: &str) -> Option<(f64, Option<[u8; 4]>, bool)> {
    let cleaned = value
        .trim()
        .replace(['Ω', 'ω'], "")
        .replace("ohm", "")
        .replace("OHM", "")
        .replace("Ohm", "");
    if cleaned.is_empty() {
        return None;
    }

    // 許容差トークンの検出 (1%, 5%, 0.1%, 2%, 10% 等)
    let mut tol_band: Option<[u8; 4]> = None;
    let mut force_5band = false;
    let mut main_token: Option<&str> = None;

    for tok in cleaned.split_whitespace() {
        let tl = tok.to_ascii_lowercase();
        if tl.ends_with('%') {
            let pct = tl.trim_end_matches('%');
            match pct {
                "1" | "1.0" => {
                    tol_band = Some(BAND_COLORS[1]); // 茶 1%
                    force_5band = true;
                }
                "2" | "2.0" => {
                    tol_band = Some(BAND_COLORS[2]); // 赤 2%
                }
                "0.5" => {
                    tol_band = Some(BAND_COLORS[5]); // 緑 0.5%
                    force_5band = true;
                }
                "0.25" => {
                    tol_band = Some(BAND_COLORS[6]); // 青 0.25%
                    force_5band = true;
                }
                "0.1" => {
                    tol_band = Some(BAND_COLORS[7]); // 紫 0.1%
                    force_5band = true;
                }
                "5" | "5.0" => {
                    tol_band = Some(BAND_GOLD); // 金 5%
                }
                "10" => {
                    tol_band = Some(BAND_SILVER); // 銀 10%
                }
                _ => {}
            }
            continue;
        }
        // "1/4W" や "0.25W" などの電力表記はスキップ
        if tl.ends_with('w')
            && tl.len() >= 2
            && tl.chars().next().is_some_and(|c| c.is_ascii_digit())
        {
            continue;
        }
        if main_token.is_none() && tok.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            main_token = Some(tok);
        }
    }

    let tok = main_token?;
    let ohms = parse_ohm_token(tok)?;
    if !ohms.is_finite() || ohms < 0.0 || ohms > 999_000_000_000.0 {
        return None;
    }
    Some((ohms, tol_band, force_5band))
}

fn parse_ohm_token(tok: &str) -> Option<f64> {
    // 1) 欧州/IEC 略記 (例: 4k7, 2R2, 1M5, 0R, 470R, 10K)
    let bytes = tok.as_bytes();
    let mut unit_pos = None;
    let mut unit_char = '\0';
    for (idx, &b) in bytes.iter().enumerate() {
        let ch = b as char;
        if matches!(ch, 'r' | 'R' | 'k' | 'K' | 'm' | 'M' | 'g' | 'G') {
            unit_pos = Some(idx);
            unit_char = ch;
            break;
        }
    }

    let mult = |c: char| -> f64 {
        match c {
            'r' | 'R' => 1.0,
            'k' | 'K' => 1_000.0,
            'M' => 1_000_000.0,
            'm' => 0.001, // 小文字 m はミリΩ (例 100m -> 0.1Ω)
            'g' | 'G' => 1_000_000_000.0,
            _ => 1.0,
        }
    };

    if let Some(pos) = unit_pos {
        let left = &tok[..pos];
        let right = &tok[pos + 1..];
        let m = mult(unit_char);
        if left.is_empty() {
            return None;
        }
        if right.is_empty() {
            let v: f64 = left.parse().ok()?;
            return Some(v * m);
        }
        // 例: 4k7 -> 4.7 * 1000, 2R2 -> 2.2 * 1
        if right.chars().all(|c| c.is_ascii_digit()) && !left.contains('.') {
            let combined = format!("{left}.{right}");
            let v: f64 = combined.parse().ok()?;
            return Some(v * m);
        }
        return None;
    }

    tok.parse::<f64>().ok()
}

fn multiplier_band(exp: i32) -> Option<[u8; 4]> {
    match exp {
        -2 => Some(BAND_SILVER),
        -1 => Some(BAND_GOLD),
        0..=9 => Some(BAND_COLORS[exp as usize]),
        _ => None,
    }
}

/// 抵抗値文字列から 4 本帯（標準5%金帯）または 5 本帯（高精度/1%茶帯）のカラーコード配列を返す．
/// 0Ω（ジャンパ抵抗）の場合は黒 1 本帯を返す．
pub fn resistor_color_bands(value: &str) -> Option<Vec<[u8; 4]>> {
    let (ohms, tol_opt, force_5band) = parse_resistor_value(value)?;
    if ohms <= 1e-6 {
        return Some(vec![BAND_COLORS[0]]);
    }

    // 3桁の有効数字を計算して 4本帯で足りるか 5本帯が必要か判定
    let exp3 = ohms.log10().floor() as i32 - 2;
    let sig3_raw = (ohms / 10_f64.powi(exp3)).round() as i32;
    let (sig3, mult3) = if sig3_raw >= 1000 {
        (sig3_raw / 10, exp3 + 1)
    } else if sig3_raw < 100 {
        (sig3_raw * 10, exp3 - 1)
    } else {
        (sig3_raw, exp3)
    };

    let d1 = ((sig3 / 100) % 10).clamp(0, 9) as usize;
    let d2 = ((sig3 / 10) % 10).clamp(0, 9) as usize;
    let d3 = (sig3 % 10).clamp(0, 9) as usize;

    let use_5band = force_5band || d3 != 0;
    if use_5band {
        let mb = multiplier_band(mult3)?;
        let tb = tol_opt.unwrap_or(BAND_COLORS[1]); // 5本帯既定は茶 (1%)
        Some(vec![
            BAND_COLORS[d1],
            BAND_COLORS[d2],
            BAND_COLORS[d3],
            mb,
            tb,
        ])
    } else {
        let mult2 = mult3 + 1;
        let mb = multiplier_band(mult2)?;
        let tb = tol_opt.unwrap_or(BAND_GOLD); // 4本帯既定は金 (5%)
        Some(vec![BAND_COLORS[d1], BAND_COLORS[d2], mb, tb])
    }
}

// =========================================================================
// 2. 配線 2D 視認性レイアウト (Issue #9: 重複レーンずらし・ハロー・接続ドット)
// =========================================================================

#[derive(Debug, Clone, Default)]
pub struct WireLayout2D {
    /// 各配線 UID の描画用ポリライン（論理座標を変更せず，重複区間のみ法線レーンずらし済み）
    pub display_points: HashMap<u64, Vec<Coord>>,
    /// 各面の描画順（下側: スズメッキ → 中段: エナメル → 上段: ジャンパ）
    pub ordered_uids_top: Vec<u64>,
    pub ordered_uids_bottom: Vec<u64>,
    /// 交差または重複があり，下線との判別用にハロー（基板色縁取り）を描画すべき配線 UID
    pub needs_halo: HashSet<u64>,
    /// 電気的に接続している分岐・T字・十字箇所のジャンクションドット `(side, pos, rgba)`
    pub junctions: Vec<(Side, Coord, [u8; 4])>,
}

/// 2D 描画（キャンバス・SVG/PNG/PDF 共通）のための配線オフセット・ハロー・ジャンクション情報を計算する
pub fn compute_wire_layout_2d(wires: &[Wire], settings: &AppSettings) -> WireLayout2D {
    let mut layout = WireLayout2D::default();

    for side in [Side::Top, Side::Bottom] {
        let side_wires: Vec<&Wire> = wires
            .iter()
            .filter(|w| w.side == side && w.points.len() >= 2)
            .collect();

        // 描画優先順: スズメッキ (0) < エナメル (1) < ジャンパ (2)，同種は UID 順
        let mut sorted = side_wires.clone();
        sorted.sort_by_key(|w| (wire_kind_rank(w.kind), w.uid));
        let ordered_ids: Vec<u64> = sorted.iter().map(|w| w.uid).collect();
        match side {
            Side::Top => layout.ordered_uids_top = ordered_ids,
            Side::Bottom => layout.ordered_uids_bottom = ordered_ids,
        }

        // セグメント単位の重複グループ検出＆交差ハロー判定
        #[derive(Clone, Copy)]
        struct SegRef {
            wire_idx: usize,
            wire_uid: u64,
            seg_idx: usize,
            a: Coord,
            b: Coord,
        }
        let mut segs: Vec<SegRef> = Vec::new();
        for (wi, w) in sorted.iter().enumerate() {
            for (si, win) in w.points.windows(2).enumerate() {
                if win[0] != win[1] {
                    segs.push(SegRef {
                        wire_idx: wi,
                        wire_uid: w.uid,
                        seg_idx: si,
                        a: win[0],
                        b: win[1],
                    });
                }
            }
        }

        // 同一直線上で重複しているセグメント同士を隣接リストで収集
        let mut overlap_peers: HashMap<(u64, usize), BTreeSet<u64>> = HashMap::new();
        let mut cross_pairs: HashSet<(usize, usize)> = HashSet::new();

        for i in 0..segs.len() {
            for j in (i + 1)..segs.len() {
                let s1 = segs[i];
                let s2 = segs[j];
                if s1.wire_uid == s2.wire_uid {
                    continue;
                }
                if collinear_overlap_um(s1.a, s1.b, s2.a, s2.b) > 250.0 {
                    // スズメッキ線（裸導線）同士の重複は同電位で1本化されるべきなので，
                    // 二重線に見えるレーンずらしは絶縁線が関わる重複のみに限定する (Issue #13)
                    let both_tinned = matches!(sorted[s1.wire_idx].kind, WireKind::Tinned)
                        && matches!(sorted[s2.wire_idx].kind, WireKind::Tinned);
                    if !both_tinned {
                        overlap_peers
                            .entry((s1.wire_uid, s1.seg_idx))
                            .or_default()
                            .insert(s1.wire_uid);
                        overlap_peers
                            .entry((s1.wire_uid, s1.seg_idx))
                            .or_default()
                            .insert(s2.wire_uid);
                        overlap_peers
                            .entry((s2.wire_uid, s2.seg_idx))
                            .or_default()
                            .insert(s1.wire_uid);
                        overlap_peers
                            .entry((s2.wire_uid, s2.seg_idx))
                            .or_default()
                            .insert(s2.wire_uid);
                        cross_pairs.insert((s1.wire_idx, s2.wire_idx));
                    }
                } else if segments_properly_cross(s1.a, s1.b, s2.a, s2.b) {
                    cross_pairs.insert((s1.wire_idx, s2.wire_idx));
                }
            }
        }

        // 後から描かれる（上側に来る）配線にハロー（隙間抜き）フラグを付与
        for &(i, j) in &cross_pairs {
            let upper = sorted[i.max(j)];
            if !matches!(upper.kind, WireKind::Tinned)
                || !matches!(sorted[i.min(j)].kind, WireKind::Tinned)
            {
                layout.needs_halo.insert(upper.uid);
            }
        }

        // 各配線の描画用ポリラインを生成（重複セグメントのみ法線方向へ微小レーンずらし）
        for w in &sorted {
            let mut out_pts: Vec<Coord> = Vec::with_capacity(w.points.len() * 2);
            let n_segs = w.points.len().saturating_sub(1);
            for si in 0..n_segs {
                let a = w.points[si];
                let b = w.points[si + 1];
                if si == 0 {
                    out_pts.push(a);
                }
                let lane_offset = overlap_peers.get(&(w.uid, si)).and_then(|set| {
                    if set.len() < 2 {
                        return None;
                    }
                    let idx = set.iter().position(|&id| id == w.uid)?;
                    let count = set.len();
                    let step = (520.0_f64).min(1080.0 / (count - 1) as f64);
                    let off = (idx as f64 - (count - 1) as f64 * 0.5) * step;
                    if off.abs() < 10.0 { None } else { Some(off) }
                });

                if let Some(off_um) = lane_offset {
                    let dx = (b.x - a.x) as f64;
                    let dy = (b.y - a.y) as f64;
                    let len = (dx * dx + dy * dy).sqrt().max(1.0);
                    // 正規化方向（同じ直線上なら逆向きセグメントでも同じ法線符号になるように統一）
                    let (cdx, cdy) = if dx > 0.0 || (dx == 0.0 && dy > 0.0) {
                        (dx / len, dy / len)
                    } else {
                        (-dx / len, -dy / len)
                    };
                    let nx = -cdy;
                    let ny = cdx;
                    let ox = (nx * off_um).round() as i32;
                    let oy = (ny * off_um).round() as i32;

                    let ux = dx / len;
                    let uy = dy / len;
                    let inset = (540.0_f64).min(len * 0.24);
                    let ix = (ux * inset).round() as i32;
                    let iy = (uy * inset).round() as i32;

                    let p_start = Coord::new(a.x + ix + ox, a.y + iy + oy);
                    let p_end = Coord::new(b.x - ix + ox, b.y - iy + oy);
                    if out_pts.last() != Some(&p_start) {
                        out_pts.push(p_start);
                    }
                    if out_pts.last() != Some(&p_end) {
                        out_pts.push(p_end);
                    }
                }
                if out_pts.last() != Some(&b) {
                    out_pts.push(b);
                }
            }
            layout.display_points.insert(w.uid, out_pts);
        }

        // ジャンクションドット（電気的接続点のみ明示）
        // 1) 同一点に 3 本以上のセグメント端が集まる分岐（T字・十字）
        //    ※被覆線（エナメル線・ジャンパ線）は始点・終点のみ電気接続端とし，
        //      途中の曲げ経由点は絶縁されているため除外する (Issue #16)
        let mut incident_count: BTreeMap<(i32, i32), (usize, Coord, [u8; 4])> = BTreeMap::new();
        let quant = |c: Coord| -> (i32, i32) { ((c.x + 80) / 160, (c.y + 80) / 160) };
        for w in &sorted {
            let col = w
                .color_override
                .unwrap_or_else(|| settings.wire_colors.color_for(w.side, w.kind));
            let is_bare = w.kind.is_bare();
            let last_idx = w.points.len().saturating_sub(1);
            for (idx, &pt) in w.points.iter().enumerate() {
                let is_endpoint = idx == 0 || idx == last_idx;
                if !is_bare && !is_endpoint {
                    continue;
                }
                let deg = if is_endpoint { 1 } else { 2 };
                let entry = incident_count.entry(quant(pt)).or_insert((0, pt, col));
                entry.0 += deg;
            }
        }
        let mut added_junc: HashSet<(i32, i32)> = HashSet::new();
        for (q, (deg, pt, col)) in incident_count {
            if deg >= 3 && added_junc.insert(q) {
                layout.junctions.push((side, pt, col));
            }
        }

        // 2) ある配線の端点が他配線の途中セグメント上に接している T字接続（裸線同士 or 同ネット）
        for w in &sorted {
            let col = w
                .color_override
                .unwrap_or_else(|| settings.wire_colors.color_for(w.side, w.kind));
            for &ep in [w.points.first(), w.points.last()].into_iter().flatten() {
                let q = quant(ep);
                if added_junc.contains(&q) {
                    continue;
                }
                let touches_mid = sorted.iter().any(|other| {
                    if other.uid == w.uid {
                        return false;
                    }
                    let electrically_can_join = (matches!(w.kind, WireKind::Tinned)
                        && matches!(other.kind, WireKind::Tinned))
                        || (w.net_name.is_some() && w.net_name == other.net_name);
                    if !electrically_can_join {
                        return false;
                    }
                    other.points.windows(2).any(|seg| {
                        ep.distance_um(seg[0]) > 180.0
                            && ep.distance_um(seg[1]) > 180.0
                            && point_to_segment_dist_um(ep, seg[0], seg[1]) <= 180.0
                    })
                });
                if touches_mid && added_junc.insert(q) {
                    layout.junctions.push((side, ep, col));
                }
            }
        }
    }

    layout
}

// =========================================================================
// 3. 3D 配線 Z 高さ段積み（交差グラフ彩色 / Issue #9）
// =========================================================================

/// 同一面・同線種の絶縁配線（エナメル線・ジャンパ線）について，
/// 2D 上で交差または重複する配線同士に異なる Z レベル `0, 1, 2, ...` を貪欲グラフ彩色で割り当てる．
pub fn compute_wire_z_levels_3d(wires: &[Wire]) -> HashMap<u64, usize> {
    let mut levels: HashMap<u64, usize> = HashMap::new();

    for side in [Side::Top, Side::Bottom] {
        for kind in [WireKind::Enamel, WireKind::Jumper] {
            let group: Vec<&Wire> = wires
                .iter()
                .filter(|w| w.side == side && w.kind == kind && w.points.len() >= 2)
                .collect();
            let n = group.len();
            if n == 0 {
                continue;
            }
            let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
            for i in 0..n {
                for j in (i + 1)..n {
                    if wires_conflict_in_2d(group[i], group[j]) {
                        adj[i].push(j);
                        adj[j].push(i);
                    }
                }
            }
            // Welsh-Powell: 次数の大きい配線から貪欲に最小カラー（高さ段数）を割り当て
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|&a, &b| {
                adj[b]
                    .len()
                    .cmp(&adj[a].len())
                    .then_with(|| group[a].uid.cmp(&group[b].uid))
            });
            let mut color: Vec<Option<usize>> = vec![None; n];
            for u in order {
                let mut used = HashSet::new();
                for &v in &adj[u] {
                    if let Some(c) = color[v] {
                        used.insert(c);
                    }
                }
                let mut c = 0usize;
                while used.contains(&c) {
                    c += 1;
                }
                color[u] = Some(c);
                levels.insert(group[u].uid, c);
            }
        }
    }

    // スズメッキ線（最下段）は基本レベル 0
    for w in wires {
        levels.entry(w.uid).or_insert(0);
    }
    levels
}

/// 2 本の配線が 3D で同じ高さに置くと交差・重複・T字衝突してしまうか判定する．
/// 端点（パッド穴）同士のみを共有して合流しているだけの場合は衝突とみなさない．
fn wires_conflict_in_2d(w1: &Wire, w2: &Wire) -> bool {
    let ep1 = (w1.points.first().copied(), w1.points.last().copied());
    let ep2 = (w2.points.first().copied(), w2.points.last().copied());
    let tol_mm = ((w1.width_um + w2.width_um) as f64 * 0.55).max(380.0);

    for s1 in w1.points.windows(2) {
        for s2 in w2.points.windows(2) {
            if s1[0] == s1[1] || s2[0] == s2[1] {
                continue;
            }
            if collinear_overlap_um(s1[0], s1[1], s2[0], s2[1]) > 150.0 {
                return true;
            }
            if segments_properly_cross(s1[0], s1[1], s2[0], s2[1]) {
                return true;
            }
            // 途中頂点や端点が相手セグメントの中間に近接する T 字配置も高さを分けて融合防止
            for &p in &[s1[0], s1[1]] {
                let is_shared_endpoint = (ep1.0 == Some(p) || ep1.1 == Some(p))
                    && (ep2.0.is_some_and(|e| e.distance_um(p) <= 180.0)
                        || ep2.1.is_some_and(|e| e.distance_um(p) <= 180.0));
                if !is_shared_endpoint && point_to_segment_dist_um(p, s2[0], s2[1]) <= tol_mm {
                    return true;
                }
            }
            for &p in &[s2[0], s2[1]] {
                let is_shared_endpoint = (ep2.0 == Some(p) || ep2.1 == Some(p))
                    && (ep1.0.is_some_and(|e| e.distance_um(p) <= 180.0)
                        || ep1.1.is_some_and(|e| e.distance_um(p) <= 180.0));
                if !is_shared_endpoint && point_to_segment_dist_um(p, s1[0], s1[1]) <= tol_mm {
                    return true;
                }
            }
        }
    }
    false
}

fn wire_kind_rank(k: WireKind) -> u8 {
    match k {
        WireKind::Tinned => 0,
        WireKind::Enamel => 1,
        WireKind::Jumper => 2,
    }
}

/// 同一直線上の 2 線分が重なり合っている長さ (µm) を返す（非共線または非重複なら 0.0）
pub fn collinear_overlap_um(a1: Coord, a2: Coord, b1: Coord, b2: Coord) -> f64 {
    let dx = (a2.x - a1.x) as f64;
    let dy = (a2.y - a1.y) as f64;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return 0.0;
    }
    let ux = dx / len;
    let uy = dy / len;

    // b1, b2 の直線 A からの垂直距離
    let perp1 = ((b1.x - a1.x) as f64 * (-uy) + (b1.y - a1.y) as f64 * ux).abs();
    let perp2 = ((b2.x - a1.x) as f64 * (-uy) + (b2.y - a1.y) as f64 * ux).abs();
    if perp1 > 200.0 || perp2 > 200.0 {
        return 0.0;
    }

    let tb1 = (b1.x - a1.x) as f64 * ux + (b1.y - a1.y) as f64 * uy;
    let tb2 = (b2.x - a1.x) as f64 * ux + (b2.y - a1.y) as f64 * uy;
    let lo = tb1.min(tb2).max(0.0);
    let hi = tb1.max(tb2).min(len);
    (hi - lo).max(0.0)
}

/// 2 つの線分が端点共有ではなく内部で交差しているか判定する
pub fn segments_properly_cross(a1: Coord, a2: Coord, b1: Coord, b2: Coord) -> bool {
    let shared_end = a1.distance_um(b1) <= 180.0
        || a1.distance_um(b2) <= 180.0
        || a2.distance_um(b1) <= 180.0
        || a2.distance_um(b2) <= 180.0;
    if shared_end {
        return false;
    }
    let cross = |o: Coord, p: Coord, q: Coord| -> f64 {
        (p.x - o.x) as f64 * (q.y - o.y) as f64 - (p.y - o.y) as f64 * (q.x - o.x) as f64
    };
    let d1 = cross(a1, a2, b1);
    let d2 = cross(a1, a2, b2);
    let d3 = cross(b1, b2, a1);
    let d4 = cross(b1, b2, a2);
    ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0))
        && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0))
}

fn point_to_segment_dist_um(p: Coord, a: Coord, b: Coord) -> f64 {
    let abx = (b.x - a.x) as f64;
    let aby = (b.y - a.y) as f64;
    let len2 = abx * abx + aby * aby;
    if len2 < 1e-6 {
        return p.distance_um(a);
    }
    let t = (((p.x - a.x) as f64 * abx + (p.y - a.y) as f64 * aby) / len2).clamp(0.0, 1.0);
    let proj_x = a.x as f64 + abx * t;
    let proj_y = a.y as f64 + aby * t;
    ((p.x as f64 - proj_x).powi(2) + (p.y as f64 - proj_y).powi(2)).sqrt()
}
