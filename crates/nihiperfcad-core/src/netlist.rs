use crate::error::{AppError, AppResult};
use crate::library::{LibraryManager, SExpr, parse_sexpr};
use crate::model::{
    BoardDef, Coord, ExpectedNet, ImportedComponent, ImportedNetlist, NetNode, Project, Side,
};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrcSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrcKind {
    BareWireShort,
    NetOpen,
    NetShort,
    PinCollision,
    BodyOverlap,
    OutOfBoard,
}

impl DrcKind {
    pub fn label_ja(self) -> &'static str {
        match self {
            DrcKind::BareWireShort => "裸線ショート",
            DrcKind::NetOpen => "未配線(オープン)",
            DrcKind::NetShort => "ネット間ショート",
            DrcKind::PinCollision => "ピン衝突",
            DrcKind::BodyOverlap => "部品外形干渉",
            DrcKind::OutOfBoard => "基板外はみ出し",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DrcIssue {
    pub severity: DrcSeverity,
    pub kind: DrcKind,
    pub message: String,
    pub pos: Coord,
    pub related_uids: Vec<u64>,
}

#[derive(Debug, Clone)]
pub struct ResolvedPinNode {
    pub component_uid: u64,
    pub ref_des: String,
    pub pin_number: String,
    pub pos: Coord,
}

#[derive(Debug, Clone)]
pub struct ResolvedNet {
    pub id: usize,
    pub name: String,
    pub pins: Vec<ResolvedPinNode>,
    pub wire_uids: Vec<u64>,
    pub via_uids: Vec<u64>,
    pub prewire_indices: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct RatsnestLine {
    pub net_name: String,
    pub from: Coord,
    pub to: Coord,
}

#[derive(Debug, Clone, Default)]
pub struct NetAnalysis {
    pub nets: Vec<ResolvedNet>,
    pub wire_to_net: HashMap<u64, usize>,
    pub pin_to_net: HashMap<(u64, String), usize>,
    pub via_to_net: HashMap<u64, usize>,
    pub ratsnest: Vec<RatsnestLine>,
    pub drc_issues: Vec<DrcIssue>,
}

impl NetAnalysis {
    pub fn error_count(&self) -> usize {
        self.drc_issues
            .iter()
            .filter(|i| i.severity == DrcSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.drc_issues
            .iter()
            .filter(|i| i.severity == DrcSeverity::Warning)
            .count()
    }
}

/// Union-Find (Disjoint Set Union)
struct Dsu {
    parent: Vec<usize>,
}

impl Dsu {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }
    fn add(&mut self) -> usize {
        let id = self.parent.len();
        self.parent.push(id);
        id
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }
    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

/// 座標量子化キー（100µm 精度で同一点を統合）
fn quantize_point(side: Side, p: Coord) -> (Side, i32, i32) {
    (
        side,
        (p.x as f64 / 100.0).round() as i32,
        (p.y as f64 / 100.0).round() as i32,
    )
}

/// 現在のプロジェクト・基板の電気的接続グラフ解析および簡易DRCを実行する
pub fn analyze_project(
    project: &Project,
    board: &BoardDef,
    library: &LibraryManager,
) -> NetAnalysis {
    const TOUCH_TOL_UM: f64 = 220.0;

    let mut dsu = Dsu::new(0);
    let mut point_node: HashMap<(Side, i32, i32), usize> = HashMap::new();
    // T字接続対象となる「実体のある電気ノード」（ピン・ビア・配線頂点・プリワイヤ端点）のみ記録する
    // ※空の基板ランド上をエナメル線・ジャンパ線・裸線が通過しただけでは接続しない
    let mut active_nodes: Vec<(Side, Coord, usize)> = Vec::new();

    let mut get_or_add = |dsu: &mut Dsu, side: Side, pos: Coord, is_active: bool| -> usize {
        let key = quantize_point(side, pos);
        let id = if let Some(&existing) = point_node.get(&key) {
            existing
        } else {
            let new_id = dsu.add();
            point_node.insert(key, new_id);
            new_id
        };
        if is_active {
            active_nodes.push((side, pos, id));
        }
        id
    };

    // 1. 両面スルーホール基板の全穴で表裏を導通（ただし空ランド自体は active_nodes に入れない）
    let board_holes = board.resolved_holes();
    if board.board_type.is_through_hole_plated() {
        for hole in &board_holes {
            let t = get_or_add(&mut dsu, Side::Top, hole.pos, false);
            let b = get_or_add(&mut dsu, Side::Bottom, hole.pos, false);
            dsu.union(t, b);
        }
    }

    // 2. 配置されたビアで表裏を導通
    let mut via_nodes: Vec<(u64, usize)> = Vec::new();
    for via in &project.vias {
        let t = get_or_add(&mut dsu, Side::Top, via.pos, true);
        let b = get_or_add(&mut dsu, Side::Bottom, via.pos, true);
        dsu.union(t, b);
        via_nodes.push((via.uid, t));
    }

    // 3. 部品ピンを収集（スルーホールリードとして表裏を貫通接続）
    type PinOwner = (u64, String, String, Coord);
    let mut pin_entries: Vec<(ResolvedPinNode, usize)> = Vec::new();
    let mut pin_pos_owners: HashMap<(i32, i32), Vec<PinOwner>> = HashMap::new();
    for comp in &project.components {
        let Some(def) = library
            .get_component(&comp.component_id)
            .or(comp.snapshot.as_ref())
        else {
            continue;
        };
        for (pin_num, _pin_name, pos) in comp.world_pins(def) {
            let t = get_or_add(&mut dsu, Side::Top, pos, true);
            let b = get_or_add(&mut dsu, Side::Bottom, pos, true);
            dsu.union(t, b);
            pin_entries.push((
                ResolvedPinNode {
                    component_uid: comp.uid,
                    ref_des: comp.ref_des.clone(),
                    pin_number: pin_num.clone(),
                    pos,
                },
                t,
            ));
            let q = (
                (pos.x as f64 / 200.0).round() as i32,
                (pos.y as f64 / 200.0).round() as i32,
            );
            pin_pos_owners.entry(q).or_default().push((
                comp.uid,
                comp.ref_des.clone(),
                pin_num,
                pos,
            ));
        }
    }

    // 4. 基板プリワイヤ（パターンカット考慮）を導通結合
    let mut prewire_nodes: Vec<(usize, usize)> = Vec::new();
    for (pw_idx, pw) in board.prewires.iter().enumerate() {
        if pw.points.len() < 2 {
            continue;
        }
        let mut first_node = None;
        for seg in pw.points.windows(2) {
            let a = seg[0];
            let b = seg[1];
            // この線分上にパターンカットが存在する場合は導通させない
            let is_cut = project.pattern_cuts.iter().any(|cut| {
                cut.side == pw.side
                    && point_to_segment_dist(cut.pos, a, b) <= (cut.size_um as f64 * 0.6).max(300.0)
            });
            let na = get_or_add(&mut dsu, pw.side, a, true);
            let nb = get_or_add(&mut dsu, pw.side, b, true);
            if first_node.is_none() {
                first_node = Some(na);
            }
            if !is_cut {
                dsu.union(na, nb);
            }
        }
        if let Some(n) = first_node {
            prewire_nodes.push((pw_idx, n));
        }
    }

    // 5. 配線ポリラインの導通結合 (Issue #16)
    //    - 裸線（スズメッキ線）: 全頂点をパッド・ピン・他配線へ導通結合する
    //    - 被覆線（エナメル線・ジャンパ線）: 始点・終点（両端）のみハンダ接続点として導通結合し，
    //      途中の曲げ経由点は絶縁被覆があるため非導通とする
    let mut wire_nodes: Vec<(u64, usize)> = Vec::new();
    for wire in &project.wires {
        if wire.points.is_empty() {
            continue;
        }
        if wire.kind.is_bare() {
            let first = get_or_add(&mut dsu, wire.side, wire.points[0], true);
            for pt in wire.points.iter().skip(1) {
                let n = get_or_add(&mut dsu, wire.side, *pt, true);
                dsu.union(first, n);
            }
            wire_nodes.push((wire.uid, first));
        } else {
            let first = get_or_add(&mut dsu, wire.side, wire.points[0], true);
            if wire.points.len() >= 2
                && let Some(&last_pt) = wire.points.last()
            {
                let last = get_or_add(&mut dsu, wire.side, last_pt, true);
                dsu.union(first, last);
            }
            wire_nodes.push((wire.uid, first));
        }
    }

    // 6. T字接続（実体のある電気ノードが同面の裸線セグメント・未切断プリワイヤ上に乗っている場合）を結合
    //    ※被覆線（エナメル/ジャンパ）は途中のピン上を跨いでも接続せず，端点・頂点一致のみで接続する
    drop(get_or_add);
    let snapshot_nodes = active_nodes;
    for wire in &project.wires {
        if !wire.kind.is_bare() {
            continue;
        }
        let Some(&(_, w_node)) = wire_nodes.iter().find(|(uid, _)| *uid == wire.uid) else {
            continue;
        };
        for seg in wire.points.windows(2) {
            let a = seg[0];
            let b = seg[1];
            for &(n_side, n_pos, n_id) in &snapshot_nodes {
                if n_side == wire.side && point_to_segment_dist(n_pos, a, b) <= TOUCH_TOL_UM {
                    dsu.union(w_node, n_id);
                }
            }
        }
    }
    for pw in &board.prewires {
        for seg in pw.points.windows(2) {
            let a = seg[0];
            let b = seg[1];
            let is_cut = project.pattern_cuts.iter().any(|cut| {
                cut.side == pw.side
                    && point_to_segment_dist(cut.pos, a, b) <= (cut.size_um as f64 * 0.6).max(300.0)
            });
            if is_cut {
                continue;
            }
            let Some(&na) = point_node.get(&quantize_point(pw.side, a)) else {
                continue;
            };
            for &(n_side, n_pos, n_id) in &snapshot_nodes {
                if n_side == pw.side && point_to_segment_dist(n_pos, a, b) <= TOUCH_TOL_UM {
                    dsu.union(na, n_id);
                }
            }
        }
    }

    // 7. 連結成分ごとにネットを構築
    let mut root_to_net_idx: BTreeMap<usize, usize> = BTreeMap::new();
    let mut nets: Vec<ResolvedNet> = Vec::new();
    let mut wire_to_net: HashMap<u64, usize> = HashMap::new();
    let mut pin_to_net: HashMap<(u64, String), usize> = HashMap::new();
    let mut via_to_net: HashMap<u64, usize> = HashMap::new();

    let mut get_net_idx = |root: usize, nets: &mut Vec<ResolvedNet>| -> usize {
        if let Some(&idx) = root_to_net_idx.get(&root) {
            idx
        } else {
            let idx = nets.len();
            root_to_net_idx.insert(root, idx);
            nets.push(ResolvedNet {
                id: idx + 1,
                name: format!("Net-{}", idx + 1),
                pins: Vec::new(),
                wire_uids: Vec::new(),
                via_uids: Vec::new(),
                prewire_indices: Vec::new(),
            });
            idx
        }
    };

    for (pin_node, dsu_id) in pin_entries {
        let root = dsu.find(dsu_id);
        let idx = get_net_idx(root, &mut nets);
        pin_to_net.insert((pin_node.component_uid, pin_node.pin_number.clone()), idx);
        nets[idx].pins.push(pin_node);
    }

    for (w_uid, dsu_id) in &wire_nodes {
        let root = dsu.find(*dsu_id);
        let idx = get_net_idx(root, &mut nets);
        wire_to_net.insert(*w_uid, idx);
        nets[idx].wire_uids.push(*w_uid);
    }

    for (v_uid, dsu_id) in &via_nodes {
        let root = dsu.find(*dsu_id);
        let idx = get_net_idx(root, &mut nets);
        via_to_net.insert(*v_uid, idx);
        nets[idx].via_uids.push(*v_uid);
    }

    for (pw_idx, dsu_id) in &prewire_nodes {
        let root = dsu.find(*dsu_id);
        if let Some(&idx) = root_to_net_idx.get(&root) {
            nets[idx].prewire_indices.push(*pw_idx);
        }
    }

    // 配線名やインポートネット名・プリワイヤ名から見やすいネット名を付与
    let mut wire_name_map: HashMap<u64, &str> = HashMap::new();
    for w in &project.wires {
        if let Some(n) = w.net_name.as_deref().filter(|s| !s.trim().is_empty()) {
            wire_name_map.insert(w.uid, n);
        }
    }

    for net in &mut nets {
        if let Some(named) = net
            .wire_uids
            .iter()
            .find_map(|uid| wire_name_map.get(uid).copied())
        {
            net.name = named.to_string();
            continue;
        }
        if let Some(pw_label) = net
            .prewire_indices
            .iter()
            .find_map(|&i| board.prewires.get(i)?.label.as_deref())
        {
            net.name = pw_label.to_string();
            continue;
        }
        if let Some(first_pin) = net.pins.first() {
            net.name = format!("Net-({}-Pad{})", first_pin.ref_des, first_pin.pin_number);
        }
    }

    // 8. 簡易DRCチェック
    let mut drc_issues = Vec::new();

    // 8-1. 裸線（スズメッキ線）同士の同層交差ショート警告
    let bare_wires: Vec<&crate::model::Wire> =
        project.wires.iter().filter(|w| w.kind.is_bare()).collect();
    for i in 0..bare_wires.len() {
        for j in (i + 1)..bare_wires.len() {
            let wa = bare_wires[i];
            let wb = bare_wires[j];
            if wa.side != wb.side {
                continue;
            }
            let net_a = wire_to_net.get(&wa.uid);
            let net_b = wire_to_net.get(&wb.uid);
            if net_a.is_some() && net_a == net_b {
                continue;
            }
            'seg_loop: for sa in wa.points.windows(2) {
                for sb in wb.points.windows(2) {
                    if let Some(cross_pt) = segments_proper_intersect(sa[0], sa[1], sb[0], sb[1]) {
                        drc_issues.push(DrcIssue {
                            severity: DrcSeverity::Error,
                            kind: DrcKind::BareWireShort,
                            message: format!(
                                "{}のスズメッキ線同士（別ネット）が交差しています (Wire #{} と #{})",
                                wa.side.label_ja(),
                                wa.uid,
                                wb.uid
                            ),
                            pos: cross_pt,
                            related_uids: vec![wa.uid, wb.uid],
                        });
                        break 'seg_loop;
                    }
                }
            }
        }
    }

    // 8-2. 部品ピン衝突警告（異なる部品のピンが同じ穴に重なっている）
    for owners in pin_pos_owners.values() {
        let unique_comps: HashSet<u64> = owners.iter().map(|o| o.0).collect();
        if unique_comps.len() > 1 {
            let desc = owners
                .iter()
                .map(|o| format!("{}.{}", o.1, o.2))
                .collect::<Vec<_>>()
                .join(", ");
            drc_issues.push(DrcIssue {
                severity: DrcSeverity::Error,
                kind: DrcKind::PinCollision,
                message: format!("複数部品のピンが同一穴に重複しています: {desc}"),
                pos: owners[0].3,
                related_uids: owners.iter().map(|o| o.0).collect(),
            });
        }
    }

    // 8-3. 部品外形干渉・基板外はみ出し警告
    let mut comp_boxes: Vec<(u64, String, Side, crate::model::RectUm)> = Vec::new();
    for comp in &project.components {
        let Some(def) = library
            .get_component(&comp.component_id)
            .or(comp.snapshot.as_ref())
        else {
            continue;
        };
        let bounds = comp.world_bounds(def);
        comp_boxes.push((comp.uid, comp.ref_des.clone(), comp.side, bounds));

        // 基板外はみ出しチェック（ピンが基板外形外にある場合）
        let pins = comp.world_pins(def);
        if let Some((_, _, bad_pos)) = pins
            .iter()
            .find(|(_, _, p)| !board.outline.contains_point(*p, 0))
        {
            drc_issues.push(DrcIssue {
                severity: DrcSeverity::Warning,
                kind: DrcKind::OutOfBoard,
                message: format!("部品 {} のピンが基板領域外にはみ出しています", comp.ref_des),
                pos: *bad_pos,
                related_uids: vec![comp.uid],
            });
        }
    }

    for i in 0..comp_boxes.len() {
        for j in (i + 1)..comp_boxes.len() {
            let (uid_a, ref_a, side_a, box_a) = &comp_boxes[i];
            let (uid_b, ref_b, side_b, box_b) = &comp_boxes[j];
            if side_a != side_b {
                continue;
            }
            // 接触だけの隣接配置を誤検知しないよう 250µm 縮めて厳密重複のみ検出
            let sa = box_a.shrink(250);
            let sb = box_b.shrink(250);
            if sa.intersects_strict(sb) {
                let mid = Coord::new(
                    (sa.center().x + sb.center().x) / 2,
                    (sa.center().y + sb.center().y) / 2,
                );
                drc_issues.push(DrcIssue {
                    severity: DrcSeverity::Warning,
                    kind: DrcKind::BodyOverlap,
                    message: format!(
                        "{}で部品 {} と {} の外形が重なっています",
                        side_a.label_ja(),
                        ref_a,
                        ref_b
                    ),
                    pos: mid,
                    related_uids: vec![*uid_a, *uid_b],
                });
            }
        }
    }

    // 8-4. インポート済みKiCadネットリストとの照合＋ラッツネスト生成
    let mut ratsnest = Vec::new();
    if let Some(imported) = &project.imported_netlist {
        // (ref_des, pin) -> (component_uid, pos, actual_net_idx)
        let mut ref_pin_map: HashMap<(String, String), (u64, Coord, usize)> = HashMap::new();
        for (net_idx, net) in nets.iter().enumerate() {
            for p in &net.pins {
                ref_pin_map.insert(
                    (p.ref_des.clone(), p.pin_number.clone()),
                    (p.component_uid, p.pos, net_idx),
                );
            }
        }

        // 実際のネットidx -> それに属している期待ネット名一覧（ショート検出用）
        let mut actual_to_expected: HashMap<usize, Vec<(String, Coord, u64)>> = HashMap::new();

        for exp_net in &imported.nets {
            let mut placed_pins: Vec<(u64, Coord, usize)> = Vec::new();
            for node in &exp_net.nodes {
                if let Some(&info) = ref_pin_map.get(&(node.ref_des.clone(), node.pin.clone())) {
                    placed_pins.push(info);
                    actual_to_expected.entry(info.2).or_default().push((
                        exp_net.name.clone(),
                        info.1,
                        info.0,
                    ));
                }
            }

            // 期待ネット名を実ネットにも反映
            if let Some(&(_, _, first_actual)) = placed_pins.first()
                && nets[first_actual].name.starts_with("Net-")
            {
                nets[first_actual].name = exp_net.name.clone();
            }

            if placed_pins.len() >= 2 {
                // 実際のネット番号ごとにグルーピング（複数グループに分かれていればオープン！）
                let mut groups: HashMap<usize, Vec<Coord>> = HashMap::new();
                for &(_, pos, actual_net) in &placed_pins {
                    groups.entry(actual_net).or_default().push(pos);
                }
                if groups.len() > 1 {
                    let group_list: Vec<Vec<Coord>> = groups.into_values().collect();
                    let edges = mst_between_groups(&group_list);
                    for (from, to) in edges {
                        ratsnest.push(RatsnestLine {
                            net_name: exp_net.name.clone(),
                            from,
                            to,
                        });
                    }
                    drc_issues.push(DrcIssue {
                        severity: DrcSeverity::Warning,
                        kind: DrcKind::NetOpen,
                        message: format!(
                            "ネット '{}' に未配線箇所（オープン）があります",
                            exp_net.name
                        ),
                        pos: placed_pins[0].1,
                        related_uids: placed_pins.iter().map(|p| p.0).collect(),
                    });
                }
            }
        }

        // 異なる期待ネットが同じ実ネットに導通していればネット間ショート
        for (_actual_net, items) in actual_to_expected {
            let unique_names: Vec<String> = items
                .iter()
                .map(|x| x.0.clone())
                .collect::<HashSet<_>>()
                .into_iter()
                .collect();
            if unique_names.len() > 1 {
                drc_issues.push(DrcIssue {
                    severity: DrcSeverity::Error,
                    kind: DrcKind::NetShort,
                    message: format!(
                        "異なるネット同士がショートしています: {}",
                        unique_names.join(" <-> ")
                    ),
                    pos: items[0].1,
                    related_uids: items.iter().map(|x| x.2).collect(),
                });
            }
        }
    }

    NetAnalysis {
        nets,
        wire_to_net,
        pin_to_net,
        via_to_net,
        ratsnest,
        drc_issues,
    }
}

/// グループ間の最小全域木（Prim法）で最短ラッツネスト線分を算出する
fn mst_between_groups(groups: &[Vec<Coord>]) -> Vec<(Coord, Coord)> {
    let n = groups.len();
    if n < 2 {
        return Vec::new();
    }
    let mut visited = vec![false; n];
    visited[0] = true;
    let mut edges = Vec::with_capacity(n - 1);

    for _ in 0..(n - 1) {
        let mut best_dist = f64::INFINITY;
        let mut best_pair = (Coord::ZERO, Coord::ZERO);
        let mut best_next = None;

        for i in 0..n {
            if !visited[i] {
                continue;
            }
            for j in 0..n {
                if visited[j] {
                    continue;
                }
                for &pa in &groups[i] {
                    for &pb in &groups[j] {
                        let d = pa.distance_um(pb);
                        if d < best_dist {
                            best_dist = d;
                            best_pair = (pa, pb);
                            best_next = Some(j);
                        }
                    }
                }
            }
        }

        if let Some(next) = best_next {
            visited[next] = true;
            edges.push(best_pair);
        } else {
            break;
        }
    }
    edges
}

/// 点 p と線分 (a, b) の最短距離 (µm)
pub fn point_to_segment_dist(p: Coord, a: Coord, b: Coord) -> f64 {
    let dx = (b.x - a.x) as f64;
    let dy = (b.y - a.y) as f64;
    let len_sq = dx * dx + dy * dy;
    if len_sq < 1e-6 {
        return p.distance_um(a);
    }
    let t = (((p.x - a.x) as f64 * dx + (p.y - a.y) as f64 * dy) / len_sq).clamp(0.0, 1.0);
    let proj_x = a.x as f64 + t * dx;
    let proj_y = a.y as f64 + t * dy;
    let ex = p.x as f64 - proj_x;
    let ey = p.y as f64 - proj_y;
    (ex * ex + ey * ey).sqrt()
}

/// 2線分 (a1,a2) と (b1,b2) の交差判定（交点を返す）
fn segments_proper_intersect(a1: Coord, a2: Coord, b1: Coord, b2: Coord) -> Option<Coord> {
    let x1 = a1.x as f64;
    let y1 = a1.y as f64;
    let x2 = a2.x as f64;
    let y2 = a2.y as f64;
    let x3 = b1.x as f64;
    let y3 = b1.y as f64;
    let x4 = b2.x as f64;
    let y4 = b2.y as f64;

    let denom = (x1 - x2) * (y3 - y4) - (y1 - y2) * (x3 - x4);
    if denom.abs() < 1e-6 {
        // 平行：微小距離で重なっているか簡易確認
        if point_to_segment_dist(b1, a1, a2) < 150.0 {
            return Some(b1);
        }
        if point_to_segment_dist(b2, a1, a2) < 150.0 {
            return Some(b2);
        }
        return None;
    }

    let t = ((x1 - x3) * (y3 - y4) - (y1 - y3) * (x3 - x4)) / denom;
    let u = -((x1 - x2) * (y1 - y3) - (y1 - y2) * (x1 - x3)) / denom;

    if (-1e-4..=1.0001).contains(&t) && (-1e-4..=1.0001).contains(&u) {
        let ix = (x1 + t * (x2 - x1)).round() as i32;
        let iy = (y1 + t * (y2 - y1)).round() as i32;
        return Some(Coord::new(ix, iy));
    }
    None
}

// =========================================================================
// KiCad S-expression ネットリスト (.net) インポート / エクスポート
// =========================================================================

pub fn parse_kicad_netlist(content: &str, source_name: &str) -> AppResult<ImportedNetlist> {
    let root = parse_sexpr(content).map_err(|e| {
        AppError::new(
            "NET_PARSE",
            "KiCadネットリスト(.net)の構文解析に失敗しました",
            e,
        )
        .with_hint("KiCadの標準S-expressionネットリスト形式 (.net) か確認してください．")
    })?;

    if root.tag() != Some("export") {
        return Err(AppError::new(
            "NET_FORMAT",
            "KiCadネットリストのルート要素 '(export ...)' が見つかりません",
            format!("検出タグ: {:?}", root.tag()),
        ));
    }

    let mut components = Vec::new();
    if let Some(comps_sec) = root.find_child("components") {
        for comp in comps_sec.children_with_tag("comp") {
            let ref_des = find_attr_value(comp, "ref").unwrap_or_default();
            if ref_des.is_empty() {
                continue;
            }
            let value = find_attr_value(comp, "value").unwrap_or_default();
            let footprint = find_attr_value(comp, "footprint").unwrap_or_default();
            let lib_source = comp
                .find_child("libsource")
                .map(|ls| {
                    let lib = find_attr_value(ls, "lib").unwrap_or_default();
                    let part = find_attr_value(ls, "part").unwrap_or_default();
                    if lib.is_empty() {
                        part
                    } else {
                        format!("{lib}:{part}")
                    }
                })
                .unwrap_or_default();

            components.push(ImportedComponent {
                ref_des,
                value,
                footprint,
                lib_source,
                mapped_component_id: None,
            });
        }
    }

    let mut nets = Vec::new();
    if let Some(nets_sec) = root.find_child("nets") {
        for net in nets_sec.children_with_tag("net") {
            let code = find_attr_value(net, "code")
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or((nets.len() + 1) as i32);
            let name = find_attr_value(net, "name").unwrap_or_else(|| format!("Net-{code}"));
            let mut nodes = Vec::new();
            for node in net.children_with_tag("node") {
                let ref_des = find_attr_value(node, "ref").unwrap_or_default();
                let pin = find_attr_value(node, "pin").unwrap_or_default();
                if !ref_des.is_empty() && !pin.is_empty() {
                    nodes.push(NetNode { ref_des, pin });
                }
            }
            nets.push(ExpectedNet { code, name, nodes });
        }
    }

    Ok(ImportedNetlist {
        source_name: source_name.to_string(),
        components,
        nets,
    })
}

fn find_attr_value(parent: &SExpr, key: &str) -> Option<String> {
    let child = parent.find_child(key)?;
    let list = child.as_list()?;
    list.get(1)?.as_atom().map(ToString::to_string)
}

/// インポートしたネットリストの各部品を NihiPerfCAD 部品ライブラリへ自動マッピングする
pub fn auto_map_netlist(netlist: &mut ImportedNetlist, library: &LibraryManager) {
    for ic in &mut netlist.components {
        if ic.mapped_component_id.is_some() {
            continue;
        }
        let fp_lower = ic.footprint.to_ascii_lowercase();
        let sym_lower = ic.lib_source.to_ascii_lowercase();
        let val_lower = ic.value.to_ascii_lowercase();

        // 1. kicad_footprints / kicad_symbols との部分一致
        let mut matched = None;
        for entry in library.components() {
            let fp_hit = !fp_lower.is_empty()
                && entry
                    .def
                    .kicad_footprints
                    .iter()
                    .any(|k| fp_lower.contains(&k.to_ascii_lowercase()));
            let sym_hit = !sym_lower.is_empty()
                && entry
                    .def
                    .kicad_symbols
                    .iter()
                    .any(|k| sym_lower.contains(&k.to_ascii_lowercase()));
            if fp_hit || sym_hit {
                matched = Some(entry.def.id.clone());
                break;
            }
        }

        // 2. 値・フットプリント文字列からのヒューリスティック一致
        if matched.is_none() {
            let combined = format!("{fp_lower} {sym_lower} {val_lower}");
            for entry in library.components() {
                let id_l = entry.def.id.to_ascii_lowercase();
                if (combined.contains("xiao") && id_l.contains("xiao"))
                    || (combined.contains("pico") && id_l.contains("pico"))
                    || (combined.contains("dip-8") && id_l.contains("dip8"))
                    || (combined.contains("dip-16") && id_l.contains("dip16"))
                    || (combined.contains("led") && id_l.contains("led"))
                    || (combined.contains("to-92") && id_l.contains("to92"))
                {
                    matched = Some(entry.def.id.clone());
                    break;
                }
            }
        }

        // 3. RefDes プレフィックスからのフォールバック
        if matched.is_none() {
            let prefix: String = ic
                .ref_des
                .chars()
                .take_while(|c| !c.is_ascii_digit())
                .collect();
            matched = library.find_default_component_for_prefix(&prefix);
        }

        ic.mapped_component_id = matched;
    }
}

/// 現在の基板配置・配線から KiCad 互換 S-expression ネットリスト (.net) を生成する
pub fn export_kicad_netlist(
    project: &Project,
    _board: &BoardDef,
    library: &LibraryManager,
    analysis: &NetAnalysis,
) -> String {
    let mut out = String::new();
    let now = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    out.push_str("(export (version \"E\")\n");
    out.push_str("  (design\n");
    out.push_str(&format!(
        "    (source \"{}\")\n",
        escape_sexpr(&project.name)
    ));
    out.push_str(&format!("    (date \"{now}\")\n"));
    out.push_str(&format!(
        "    (tool \"NihiPerfCAD {}\")\n",
        crate::APP_VERSION
    ));
    out.push_str("  )\n");

    out.push_str("  (components\n");
    let mut sorted_comps = project.components.clone();
    sorted_comps.sort_by(|a, b| a.ref_des.cmp(&b.ref_des));
    for c in &sorted_comps {
        let def = library
            .get_component(&c.component_id)
            .or(c.snapshot.as_ref());
        let fp = def
            .and_then(|d| d.kicad_footprints.first().cloned())
            .unwrap_or_else(|| c.component_id.clone());
        let lib_part = def
            .map(|d| d.name.clone())
            .unwrap_or_else(|| c.component_id.clone());

        out.push_str(&format!(
            "    (comp (ref \"{}\")\n",
            escape_sexpr(&c.ref_des)
        ));
        out.push_str(&format!("      (value \"{}\")\n", escape_sexpr(&c.value)));
        out.push_str(&format!("      (footprint \"{}\")\n", escape_sexpr(&fp)));
        out.push_str(&format!(
            "      (libsource (lib \"NihiPerfCAD\") (part \"{}\"))\n",
            escape_sexpr(&lib_part)
        ));
        if !c.notes.is_empty() {
            out.push_str(&format!(
                "      (property (name \"Notes\") (value \"{}\"))\n",
                escape_sexpr(&c.notes)
            ));
        }
        out.push_str("    )\n");
    }
    out.push_str("  )\n");

    out.push_str("  (nets\n");
    let mut code = 1;
    for net in &analysis.nets {
        if net.pins.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "    (net (code \"{code}\") (name \"{}\")\n",
            escape_sexpr(&net.name)
        ));
        let mut pins = net.pins.clone();
        pins.sort_by(|a, b| {
            a.ref_des
                .cmp(&b.ref_des)
                .then_with(|| a.pin_number.cmp(&b.pin_number))
        });
        for p in pins {
            out.push_str(&format!(
                "      (node (ref \"{}\") (pin \"{}\"))\n",
                escape_sexpr(&p.ref_des),
                escape_sexpr(&p.pin_number)
            ));
        }
        out.push_str("    )\n");
        code += 1;
    }
    out.push_str("  )\n");
    out.push_str(")\n");
    out
}

fn escape_sexpr(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}
