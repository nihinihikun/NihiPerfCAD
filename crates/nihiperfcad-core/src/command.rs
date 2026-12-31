use crate::library::LibraryManager;
use crate::model::{
    BoardText, ClipboardData, Coord, EntityId, PatternCut, PlacedComponent, Project, Rotation,
    Side, Via, Wire, WireKind,
};
use std::collections::{HashMap, HashSet};

/// Undo / Redo 履歴を管理するコマンドマネージャ（全操作対応・無制限に近い上限）
#[derive(Debug, Clone)]
pub struct CommandHistory {
    undo_stack: Vec<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    max_depth: usize,
    revision: u64,
    saved_revision: Option<u64>,
}

#[derive(Debug, Clone)]
struct HistoryEntry {
    label: String,
    before: Project,
    after: Project,
}

impl Default for CommandHistory {
    fn default() -> Self {
        Self::new(500)
    }
}

impl CommandHistory {
    pub fn new(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(10),
            revision: 0,
            saved_revision: Some(0),
        }
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.revision = 0;
        self.saved_revision = Some(0);
    }

    pub fn mark_saved(&mut self) {
        self.saved_revision = Some(self.revision);
    }

    pub fn is_dirty(&self) -> bool {
        self.saved_revision != Some(self.revision)
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo_stack.last().map(|e| e.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo_stack.last().map(|e| e.label.as_str())
    }

    /// プロジェクトに対して任意の変更を適用し，差分があれば履歴へ積む
    pub fn execute<F, R>(&mut self, project: &mut Project, label: impl Into<String>, f: F) -> R
    where
        F: FnOnce(&mut Project) -> R,
    {
        let before = project.clone();
        let result = f(project);
        if *project != before {
            self.push_transition(label.into(), before, project.clone());
        }
        result
    }

    /// 既に開始前スナップショットを取得済み（ドラッグ終了時等）の操作を1履歴として記録する
    pub fn record_snapshot(&mut self, label: impl Into<String>, before: Project, after: &Project) {
        if *after != before {
            self.push_transition(label.into(), before, after.clone());
        }
    }

    fn push_transition(&mut self, label: String, before: Project, after: Project) {
        if let Some(saved) = self.saved_revision
            && saved > self.revision
        {
            // Undoで保存地点より前へ戻った後に別操作を行った場合，保存地点の枝は破棄される
            self.saved_revision = None;
        }
        self.undo_stack.push(HistoryEntry {
            label,
            before,
            after,
        });
        if self.undo_stack.len() > self.max_depth {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
        self.revision = self.revision.wrapping_add(1);
    }

    pub fn undo(&mut self, project: &mut Project) -> Option<String> {
        let entry = self.undo_stack.pop()?;
        *project = entry.before.clone();
        let label = entry.label.clone();
        self.redo_stack.push(entry);
        self.revision = self.revision.wrapping_sub(1);
        Some(label)
    }

    pub fn redo(&mut self, project: &mut Project) -> Option<String> {
        let entry = self.redo_stack.pop()?;
        *project = entry.after.clone();
        let label = entry.label.clone();
        self.undo_stack.push(entry);
        self.revision = self.revision.wrapping_add(1);
        Some(label)
    }
}

/// 選択対象の一括削除フィルタ
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteFilter {
    All,
    WiresOnly,
    ComponentsOnly,
    TextsOnly,
}

/// 選択オブジェクトを指定フィルタで削除し，削除件数を返す
pub fn delete_selected(
    project: &mut Project,
    selection: &HashSet<EntityId>,
    filter: DeleteFilter,
) -> usize {
    let mut removed = 0;

    if matches!(filter, DeleteFilter::All | DeleteFilter::ComponentsOnly) {
        let before = project.components.len();
        project
            .components
            .retain(|c| !selection.contains(&EntityId::Component(c.uid)));
        removed += before - project.components.len();
    }

    if matches!(filter, DeleteFilter::All | DeleteFilter::WiresOnly) {
        let before = project.wires.len();
        project
            .wires
            .retain(|w| !selection.contains(&EntityId::Wire(w.uid)));
        removed += before - project.wires.len();
    }

    if matches!(filter, DeleteFilter::All) {
        let before_v = project.vias.len();
        project
            .vias
            .retain(|v| !selection.contains(&EntityId::Via(v.uid)));
        removed += before_v - project.vias.len();

        let before_p = project.pattern_cuts.len();
        project
            .pattern_cuts
            .retain(|p| !selection.contains(&EntityId::PatternCut(p.uid)));
        removed += before_p - project.pattern_cuts.len();
    }

    if matches!(filter, DeleteFilter::All | DeleteFilter::TextsOnly) {
        let before = project.texts.len();
        project
            .texts
            .retain(|t| !selection.contains(&EntityId::Text(t.uid)));
        removed += before - project.texts.len();
    }

    removed
}

/// 選択オブジェクトを単純移動する（LTspice Move: F7，配線は切り離す）
pub fn move_selected(project: &mut Project, selection: &HashSet<EntityId>, delta: Coord) {
    if delta == Coord::ZERO {
        return;
    }
    for c in &mut project.components {
        if selection.contains(&EntityId::Component(c.uid)) {
            c.translate(delta);
        }
    }
    for w in &mut project.wires {
        if selection.contains(&EntityId::Wire(w.uid)) {
            w.translate(delta);
        }
    }
    for v in &mut project.vias {
        if selection.contains(&EntityId::Via(v.uid)) {
            v.pos = v.pos.add(delta);
        }
    }
    for pc in &mut project.pattern_cuts {
        if selection.contains(&EntityId::PatternCut(pc.uid)) {
            pc.pos = pc.pos.add(delta);
        }
    }
    for t in &mut project.texts {
        if selection.contains(&EntityId::Text(t.uid)) {
            t.pos = t.pos.add(delta);
        }
    }
}

/// 選択オブジェクトを接続配線追従でドラッグ移動する（LTspice Drag: F8）
/// 移動前の部品ピン座標・ビア座標に接していた非選択配線の端点・頂点も同時に追従移動させる．
pub fn drag_move_selected(
    project: &mut Project,
    library: &LibraryManager,
    selection: &HashSet<EntityId>,
    delta: Coord,
) {
    if delta == Coord::ZERO {
        return;
    }
    // 移動対象のピン座標・ビア座標・選択配線端点を収集（移動前座標）
    let mut attached_points: HashSet<Coord> = HashSet::new();
    for c in &project.components {
        if selection.contains(&EntityId::Component(c.uid)) {
            if let Some(def) = library
                .get_component(&c.component_id)
                .or(c.snapshot.as_ref())
            {
                for (_, _, pin_pos) in c.world_pins(def) {
                    attached_points.insert(pin_pos);
                }
            } else {
                attached_points.insert(c.pos);
            }
        }
    }
    for v in &project.vias {
        if selection.contains(&EntityId::Via(v.uid)) {
            attached_points.insert(v.pos);
        }
    }

    // 選択オブジェクト自体を移動
    move_selected(project, selection, delta);

    // 非選択の配線について，接続されていた端点・頂点を追従移動
    // ※被覆線（エナメル線・ジャンパ線）は始点・終点のみハンダ接続されているため両端のみ追従させ，
    //   途中の曲げ経由点が別部品ピンの上を跨いでいても勝手に引っ張られないようにする (Issue #16)
    const ATTACH_TOLERANCE_UM: i32 = 250;
    for w in &mut project.wires {
        if selection.contains(&EntityId::Wire(w.uid)) {
            continue;
        }
        let is_bare = w.kind.is_bare();
        let last_idx = w.points.len().saturating_sub(1);
        for (idx, pt) in w.points.iter_mut().enumerate() {
            if !is_bare && idx != 0 && idx != last_idx {
                continue;
            }
            let hit = attached_points.iter().any(|ap| {
                (pt.x - ap.x).abs() <= ATTACH_TOLERANCE_UM
                    && (pt.y - ap.y).abs() <= ATTACH_TOLERANCE_UM
            });
            if hit {
                *pt = pt.add(delta);
            }
        }
    }
}

/// 配線の指定した1区間（セグメント `seg_idx` = `points[seg_idx]..points[seg_idx+1]`）だけを削除する (Issue #8)．
/// 中間セグメントを削除した場合は前後を2本の配線へ自動分割し，端点セグメントは短縮，1区間のみの配線は削除する．
pub fn delete_wire_segment(project: &mut Project, wire_uid: u64, seg_idx: usize) -> bool {
    let Some(pos) = project.wires.iter().position(|w| w.uid == wire_uid) else {
        return false;
    };
    let n = project.wires[pos].points.len();
    if n < 2 || seg_idx + 1 >= n {
        return false;
    }
    if n == 2 {
        project.wires.remove(pos);
        return true;
    }
    if seg_idx == 0 {
        project.wires[pos].points.remove(0);
        return true;
    }
    if seg_idx + 2 == n {
        project.wires[pos].points.pop();
        return true;
    }
    // 中間セグメント: 前半を残し，後半を新しい配線として分割追加
    let template = project.wires[pos].clone();
    let tail_pts = template.points[seg_idx + 1..].to_vec();
    project.wires[pos].points.truncate(seg_idx + 1);
    if tail_pts.len() >= 2 {
        let new_uid = project.alloc_uid();
        project.wires.push(Wire {
            uid: new_uid,
            side: template.side,
            kind: template.kind,
            points: tail_pts,
            width_um: template.width_um,
            color_override: template.color_override,
            net_name: template.net_name,
            free_placement: template.free_placement,
        });
    }
    true
}

/// 配線の指定頂点を1点削除して前後を直線化する（残り頂点が2未満になれば配線ごと削除）
pub fn delete_wire_vertex(project: &mut Project, wire_uid: u64, vertex_idx: usize) -> bool {
    let Some(pos) = project.wires.iter().position(|w| w.uid == wire_uid) else {
        return false;
    };
    if vertex_idx >= project.wires[pos].points.len() {
        return false;
    }
    project.wires[pos].points.remove(vertex_idx);
    if project.wires[pos].points.len() < 2 {
        project.wires.remove(pos);
    }
    true
}

/// 選択オブジェクトからコピー用クリップボードデータを作成する (Issue #5: KiCad準拠アンカー)
pub fn copy_selected(project: &Project, selection: &HashSet<EntityId>) -> ClipboardData {
    let mut data = ClipboardData::default();
    let mut coords = Vec::new();

    for c in &project.components {
        if selection.contains(&EntityId::Component(c.uid)) {
            coords.push(c.pos);
            if let Some(end) = c.span_end {
                coords.push(end);
            }
            data.components.push(c.clone());
        }
    }
    for w in &project.wires {
        if selection.contains(&EntityId::Wire(w.uid)) {
            coords.extend(w.points.iter().copied());
            data.wires.push(w.clone());
        }
    }
    for v in &project.vias {
        if selection.contains(&EntityId::Via(v.uid)) {
            coords.push(v.pos);
            data.vias.push(v.clone());
        }
    }
    for p in &project.pattern_cuts {
        if selection.contains(&EntityId::PatternCut(p.uid)) {
            coords.push(p.pos);
            data.pattern_cuts.push(p.clone());
        }
    }
    for t in &project.texts {
        if selection.contains(&EntityId::Text(t.uid)) {
            coords.push(t.pos);
            data.texts.push(t.clone());
        }
    }

    if !coords.is_empty() {
        // 単一部品のみならその基準ピン位置，複数選択なら中心に最も近い選択座標をアンカーにする
        // （穴グリッド位相を100%保持するため，必ず実在する選択点の中から中央寄りの点を選ぶ）
        if data.components.len() == 1
            && data.wires.is_empty()
            && data.vias.is_empty()
            && data.pattern_cuts.is_empty()
            && data.texts.is_empty()
        {
            data.anchor = data.components[0].pos;
        } else {
            let min_x = coords.iter().map(|c| c.x).min().unwrap_or(0);
            let max_x = coords.iter().map(|c| c.x).max().unwrap_or(0);
            let min_y = coords.iter().map(|c| c.y).min().unwrap_or(0);
            let max_y = coords.iter().map(|c| c.y).max().unwrap_or(0);
            let center = Coord::new((min_x + max_x) / 2, (min_y + max_y) / 2);
            data.anchor = coords
                .iter()
                .copied()
                .min_by(|a, b| a.distance_um(center).total_cmp(&b.distance_um(center)))
                .unwrap_or(coords[0]);
        }
    }
    data
}

/// 選択オブジェクト群のグループ回転・反転に使う中心ピボットを算出する (Issue #11)
/// 穴グリッド位相を崩さないよう，基板の穴がある場合はバウンディングボックス中心に最も近い穴座標を選ぶ
pub fn selection_transform_pivot(
    project: &Project,
    library: &LibraryManager,
    selection: &HashSet<EntityId>,
    holes: &[Coord],
) -> Option<Coord> {
    let mut coords = Vec::new();
    for c in &project.components {
        if selection.contains(&EntityId::Component(c.uid)) {
            if let Some(def) = library
                .get_component(&c.component_id)
                .or(c.snapshot.as_ref())
            {
                for (_, _, wp) in c.world_pins(def) {
                    coords.push(wp);
                }
            } else {
                coords.push(c.pos);
                if let Some(end) = c.span_end {
                    coords.push(end);
                }
            }
        }
    }
    for w in &project.wires {
        if selection.contains(&EntityId::Wire(w.uid)) {
            coords.extend(w.points.iter().copied());
        }
    }
    for v in &project.vias {
        if selection.contains(&EntityId::Via(v.uid)) {
            coords.push(v.pos);
        }
    }
    for pc in &project.pattern_cuts {
        if selection.contains(&EntityId::PatternCut(pc.uid)) {
            coords.push(pc.pos);
        }
    }
    for t in &project.texts {
        if selection.contains(&EntityId::Text(t.uid)) {
            coords.push(t.pos);
        }
    }
    if coords.is_empty() {
        return None;
    }

    let min_x = coords.iter().map(|c| c.x).min().unwrap_or(0);
    let max_x = coords.iter().map(|c| c.x).max().unwrap_or(0);
    let min_y = coords.iter().map(|c| c.y).min().unwrap_or(0);
    let max_y = coords.iter().map(|c| c.y).max().unwrap_or(0);
    let center = Coord::new((min_x + max_x) / 2, (min_y + max_y) / 2);

    let pick_nearest = |candidates: &[Coord]| -> Option<Coord> {
        candidates.iter().copied().min_by(|a, b| {
            let da = ((a.x - center.x) as i64).pow(2) + ((a.y - center.y) as i64).pow(2);
            let db = ((b.x - center.x) as i64).pow(2) + ((b.y - center.y) as i64).pow(2);
            da.cmp(&db)
                .then_with(|| a.x.cmp(&b.x))
                .then_with(|| a.y.cmp(&b.y))
        })
    };

    if !holes.is_empty() {
        pick_nearest(holes)
    } else {
        pick_nearest(&coords)
    }
}

/// 選択オブジェクト群を90°回転する (Issue #11)
/// 複数選択時（または配線等を含む場合）は選択範囲全体の中心穴ピボットを軸にグループ丸ごと回転する
pub fn rotate_selected(
    project: &mut Project,
    library: &LibraryManager,
    selection: &HashSet<EntityId>,
    cw: bool,
    pivot_override: Option<Coord>,
    holes: &[Coord],
) -> bool {
    if selection.is_empty() {
        return false;
    }
    // 単一部品のみ選択時は部品自身を基準に回転（既存操作との互換維持）
    if selection.len() == 1
        && pivot_override.is_none()
        && let Some(&EntityId::Component(uid)) = selection.iter().next()
    {
        if let Some(c) = project.components.iter_mut().find(|c| c.uid == uid) {
            if cw {
                c.rotate_cw_in_place();
            } else {
                c.rotate_ccw_in_place();
            }
            return true;
        }
        return false;
    }

    let Some(pivot) =
        pivot_override.or_else(|| selection_transform_pivot(project, library, selection, holes))
    else {
        return false;
    };
    let rot_step = if cw {
        Rotation::Deg90
    } else {
        Rotation::Deg270
    };
    let rot_pt = |p: Coord| -> Coord { pivot.add(p.sub(pivot).rotate_cw(rot_step)) };

    let mut changed = false;
    for c in &mut project.components {
        if selection.contains(&EntityId::Component(c.uid)) {
            c.pos = rot_pt(c.pos);
            if let Some(end) = c.span_end {
                c.span_end = Some(rot_pt(end));
            } else {
                c.rotation = if cw {
                    c.rotation.cw()
                } else {
                    c.rotation.ccw()
                };
            }
            c.label_offset = c.label_offset.rotate_cw(rot_step);
            changed = true;
        }
    }
    for w in &mut project.wires {
        if selection.contains(&EntityId::Wire(w.uid)) {
            for pt in &mut w.points {
                *pt = rot_pt(*pt);
            }
            changed = true;
        }
    }
    for v in &mut project.vias {
        if selection.contains(&EntityId::Via(v.uid)) {
            v.pos = rot_pt(v.pos);
            changed = true;
        }
    }
    for pc in &mut project.pattern_cuts {
        if selection.contains(&EntityId::PatternCut(pc.uid)) {
            pc.pos = rot_pt(pc.pos);
            changed = true;
        }
    }
    for t in &mut project.texts {
        if selection.contains(&EntityId::Text(t.uid)) {
            t.pos = rot_pt(t.pos);
            t.rotation = if cw {
                t.rotation.cw()
            } else {
                t.rotation.ccw()
            };
            changed = true;
        }
    }
    changed
}

/// 選択オブジェクト群を左右ミラー反転する (Issue #11)
/// 複数選択時は選択範囲全体の中心穴X軸を基準にグループ丸ごと反転する
pub fn mirror_selected_x(
    project: &mut Project,
    library: &LibraryManager,
    selection: &HashSet<EntityId>,
    pivot_x_override: Option<i32>,
    holes: &[Coord],
) -> bool {
    if selection.is_empty() {
        return false;
    }
    if selection.len() == 1
        && pivot_x_override.is_none()
        && let Some(&EntityId::Component(uid)) = selection.iter().next()
    {
        if let Some(c) = project.components.iter_mut().find(|c| c.uid == uid) {
            c.mirror_x_in_place();
            return true;
        }
        return false;
    }

    let Some(ax) = pivot_x_override
        .or_else(|| selection_transform_pivot(project, library, selection, holes).map(|p| p.x))
    else {
        return false;
    };
    let mir_pt = |p: Coord| -> Coord { Coord::new(ax - (p.x - ax), p.y) };

    let mut changed = false;
    for c in &mut project.components {
        if selection.contains(&EntityId::Component(c.uid)) {
            c.pos = mir_pt(c.pos);
            if let Some(end) = c.span_end {
                c.span_end = Some(mir_pt(end));
            } else {
                c.mirrored = !c.mirrored;
                c.rotation = c.rotation.mirror_x();
            }
            c.label_offset = c.label_offset.mirror_x();
            changed = true;
        }
    }
    for w in &mut project.wires {
        if selection.contains(&EntityId::Wire(w.uid)) {
            for pt in &mut w.points {
                *pt = mir_pt(*pt);
            }
            changed = true;
        }
    }
    for v in &mut project.vias {
        if selection.contains(&EntityId::Via(v.uid)) {
            v.pos = mir_pt(v.pos);
            changed = true;
        }
    }
    for pc in &mut project.pattern_cuts {
        if selection.contains(&EntityId::PatternCut(pc.uid)) {
            pc.pos = mir_pt(pc.pos);
            changed = true;
        }
    }
    for t in &mut project.texts {
        if selection.contains(&EntityId::Text(t.uid)) {
            t.pos = mir_pt(t.pos);
            changed = true;
        }
    }
    changed
}

/// クリップボード全体（部品・配線・ビア・カット・テキスト）をアンカー中心に90°回転する (Issue #5)
pub fn rotate_clipboard(clipboard: &mut ClipboardData, cw: bool) {
    let anchor = clipboard.anchor;
    let rot_step = if cw {
        Rotation::Deg90
    } else {
        Rotation::Deg270
    };
    let rot_pt = |p: Coord| -> Coord {
        let rel = p.sub(anchor);
        anchor.add(rel.rotate_cw(rot_step))
    };
    for c in &mut clipboard.components {
        c.pos = rot_pt(c.pos);
        if let Some(end) = c.span_end {
            c.span_end = Some(rot_pt(end));
        } else {
            c.rotation = if cw {
                c.rotation.cw()
            } else {
                c.rotation.ccw()
            };
        }
        c.label_offset = c.label_offset.rotate_cw(rot_step);
    }
    for w in &mut clipboard.wires {
        for pt in &mut w.points {
            *pt = rot_pt(*pt);
        }
    }
    for v in &mut clipboard.vias {
        v.pos = rot_pt(v.pos);
    }
    for pc in &mut clipboard.pattern_cuts {
        pc.pos = rot_pt(pc.pos);
    }
    for t in &mut clipboard.texts {
        t.pos = rot_pt(t.pos);
        t.rotation = if cw {
            t.rotation.cw()
        } else {
            t.rotation.ccw()
        };
    }
}

/// クリップボード全体の実装面を一括設定する (Issue #5)
pub fn set_clipboard_side(clipboard: &mut ClipboardData, target: crate::model::Side) {
    for c in &mut clipboard.components {
        c.side = target;
    }
    for w in &mut clipboard.wires {
        w.side = target;
    }
    for t in &mut clipboard.texts {
        t.side = target;
    }
}

/// クリップボード全体をアンカー軸で左右ミラー反転する (Issue #5)
pub fn mirror_clipboard_x(clipboard: &mut ClipboardData) {
    let ax = clipboard.anchor.x;
    let mir_pt = |p: Coord| -> Coord { Coord::new(ax - (p.x - ax), p.y) };
    for c in &mut clipboard.components {
        c.pos = mir_pt(c.pos);
        if let Some(end) = c.span_end {
            c.span_end = Some(mir_pt(end));
        } else {
            c.mirrored = !c.mirrored;
            c.rotation = c.rotation.mirror_x();
        }
        c.label_offset = c.label_offset.mirror_x();
    }
    for w in &mut clipboard.wires {
        for pt in &mut w.points {
            *pt = mir_pt(*pt);
        }
    }
    for v in &mut clipboard.vias {
        v.pos = mir_pt(v.pos);
    }
    for pc in &mut clipboard.pattern_cuts {
        pc.pos = mir_pt(pc.pos);
    }
    for t in &mut clipboard.texts {
        t.pos = mir_pt(t.pos);
    }
}

/// クリップボードデータを指定オフセットでプロジェクトへペーストし，新しい選択集合を返す
pub fn paste_clipboard(
    project: &mut Project,
    clipboard: &ClipboardData,
    offset: Coord,
) -> HashSet<EntityId> {
    let mut new_selection = HashSet::new();

    // 既存RefDesプレフィックスごとに自動再採番して重複を防ぐ
    let mut prefix_cache: HashMap<String, String> = HashMap::new();
    for c in &clipboard.components {
        let mut cloned: PlacedComponent = c.clone();
        cloned.uid = project.alloc_uid();
        cloned.translate(offset);
        let prefix: String = cloned
            .ref_des
            .chars()
            .take_while(|ch| !ch.is_ascii_digit())
            .collect();
        let new_ref = project.next_ref_des(&prefix);
        prefix_cache.insert(cloned.ref_des.clone(), new_ref.clone());
        cloned.ref_des = new_ref;
        new_selection.insert(EntityId::Component(cloned.uid));
        project.components.push(cloned);
    }

    for w in &clipboard.wires {
        let mut cloned: Wire = w.clone();
        cloned.uid = project.alloc_uid();
        cloned.translate(offset);
        new_selection.insert(EntityId::Wire(cloned.uid));
        project.wires.push(cloned);
    }

    for v in &clipboard.vias {
        let mut cloned: Via = v.clone();
        cloned.uid = project.alloc_uid();
        cloned.pos = cloned.pos.add(offset);
        new_selection.insert(EntityId::Via(cloned.uid));
        project.vias.push(cloned);
    }

    for p in &clipboard.pattern_cuts {
        let mut cloned: PatternCut = p.clone();
        cloned.uid = project.alloc_uid();
        cloned.pos = cloned.pos.add(offset);
        new_selection.insert(EntityId::PatternCut(cloned.uid));
        project.pattern_cuts.push(cloned);
    }

    for t in &clipboard.texts {
        let mut cloned: BoardText = t.clone();
        cloned.uid = project.alloc_uid();
        cloned.pos = cloned.pos.add(offset);
        new_selection.insert(EntityId::Text(cloned.uid));
        project.texts.push(cloned);
    }

    new_selection
}

// =========================================================================
// 重複配線の自動マージ・統合 (Issue #13)
// =========================================================================

fn segment_len_um(a: Coord, b: Coord) -> f64 {
    let dx = (b.x - a.x) as f64;
    let dy = (b.y - a.y) as f64;
    (dx * dx + dy * dy).sqrt()
}

fn wire_total_len_um(w: &Wire) -> f64 {
    w.points
        .windows(2)
        .map(|s| segment_len_um(s[0], s[1]))
        .sum()
}

/// 点 `p` が線分 `a-b` が載る直線上にあるか判定し，あるなら `a -> b` 方向への射影距離 (µm) を返す
fn collinear_projection_um(a: Coord, b: Coord, p: Coord) -> Option<f64> {
    let dx = (b.x - a.x) as f64;
    let dy = (b.y - a.y) as f64;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return None;
    }
    let px = (p.x - a.x) as f64;
    let py = (p.y - a.y) as f64;
    let perp = (dx * py - dy * px).abs() / len;
    if perp <= 60.0 {
        Some((dx * px + dy * py) / len)
    } else {
        None
    }
}

/// 単一配線の連続同一頂点・ゼロ長・180°折り返し自己重複を簡約化する
fn simplify_wire_points(pts: &[Coord]) -> Vec<Coord> {
    let mut out: Vec<Coord> = Vec::with_capacity(pts.len());
    for &p in pts {
        if out.last() == Some(&p) {
            continue;
        }
        out.push(p);
        // 末尾3点 a -> b -> c が同一直線上で c が b の手前へ折り返している場合は整理
        while out.len() >= 3 {
            let n = out.len();
            let a = out[n - 3];
            let b = out[n - 2];
            let c = out[n - 1];
            if a == c {
                // a -> b -> a の完全往復: 自己重複なので b, c を取り除く
                out.pop();
                out.pop();
                continue;
            }
            if let Some(tc) = collinear_projection_um(a, b, c) {
                let len_ab = segment_len_um(a, b);
                if tc >= len_ab - 10.0 {
                    // a -> b -> c が一直線前進（途中頂点 b は冗長）
                    out.remove(n - 2);
                    continue;
                } else if tc >= -10.0 && tc <= len_ab + 10.0 {
                    // c が線分 a-b 上へ戻っている折り返し: a->b だけで全区間をカバーできるため c を落とす
                    out.pop();
                    continue;
                }
            }
            break;
        }
    }
    out
}

/// 同一座標（許容 60µm 以内）か判定
fn coords_close(a: Coord, b: Coord) -> bool {
    (a.x - b.x).abs() <= 60 && (a.y - b.y).abs() <= 60
}

/// 線分 `(a, b)` から，同一直線上で重なる確定済み区間群を差し引いた残存部分線分リストと
/// 「重なりにより削られた相手配線 UID 群」を返す
fn subtract_collinear_overlaps(
    a: Coord,
    b: Coord,
    kept_segs: &[(u64, Coord, Coord)],
) -> (Vec<(Coord, Coord)>, Vec<u64>) {
    let len = segment_len_um(a, b);
    if len < 1.0 {
        return (Vec::new(), Vec::new());
    }

    // 残存区間を (t0, p0, t1, p1) で管理（正確な整数 Coord を保持して丸め誤差ゼロにする）
    let mut remains: Vec<(f64, Coord, f64, Coord)> = vec![(0.0, a, len, b)];
    let mut hit_uids: Vec<u64> = Vec::new();

    for &(k_uid, c, d) in kept_segs {
        let (Some(tc), Some(td)) = (
            collinear_projection_um(a, b, c),
            collinear_projection_um(a, b, d),
        ) else {
            continue;
        };
        let (k0, pk0, k1, pk1) = if tc <= td {
            (tc, c, td, d)
        } else {
            (td, d, tc, c)
        };
        let ov_lo = k0.max(0.0);
        let ov_hi = k1.min(len);
        if ov_hi - ov_lo <= 150.0 {
            continue;
        }

        let mut next_remains = Vec::with_capacity(remains.len() + 1);
        let mut cut_any = false;
        for (r0, pr0, r1, pr1) in remains {
            if k1 <= r0 + 150.0 || k0 >= r1 - 150.0 {
                next_remains.push((r0, pr0, r1, pr1));
                continue;
            }
            cut_any = true;
            if k0 > r0 + 150.0 {
                let end_p = if (k0 - r1).abs() <= 60.0 { pr1 } else { pk0 };
                next_remains.push((r0, pr0, k0, end_p));
            }
            if k1 < r1 - 150.0 {
                let start_p = if (k1 - r0).abs() <= 60.0 { pr0 } else { pk1 };
                next_remains.push((k1, start_p, r1, pr1));
            }
        }
        remains = next_remains;
        if cut_any && !hit_uids.contains(&k_uid) {
            hit_uids.push(k_uid);
        }
        if remains.is_empty() {
            break;
        }
    }

    let segs = remains
        .into_iter()
        .filter(|(_, p0, _, p1)| !coords_close(*p0, *p1))
        .map(|(_, p0, _, p1)| (p0, p1))
        .collect();
    (segs, hit_uids)
}

/// 連続する線分列を連結ポリライン群へ再構成する
fn rebuild_polylines_from_segments(segs: &[(Coord, Coord)]) -> Vec<Vec<Coord>> {
    let mut polylines: Vec<Vec<Coord>> = Vec::new();
    for &(s0, s1) in segs {
        if let Some(last) = polylines.last_mut()
            && last.last().is_some_and(|&ep| coords_close(ep, s0))
        {
            last.push(s1);
            continue;
        }
        polylines.push(vec![s0, s1]);
    }
    polylines
        .into_iter()
        .map(|pl| simplify_wire_points(&pl))
        .filter(|pl| pl.len() >= 2)
        .collect()
}

/// 2本の配線が同一の経路（順方向または逆方向）をたどる完全重複か判定する
fn wire_paths_identical(a: &[Coord], b: &[Coord]) -> bool {
    if a.len() != b.len() || a.len() < 2 {
        return false;
    }
    let fwd = a.iter().zip(b.iter()).all(|(p, q)| coords_close(*p, *q));
    if fwd {
        return true;
    }
    a.iter()
        .zip(b.iter().rev())
        .all(|(p, q)| coords_close(*p, *q))
}

/// 重複したスズメッキ線（裸導線）および完全同一経路の重複配線を自動で1本にマージ・整理する (Issue #13)．
/// - 同一面のスズメッキ線（`WireKind::Tinned`）同士が同一直線上で重なった場合，重複区間を除去し
///   部分重複していた配線は同一直線上で1本の配線へ自動統合する．
/// - 絶縁線（`WireKind::Enamel` / `WireKind::Jumper`）は別ネットの並走を壊さないよう，
///   全経路が完全一致する2重線のみを1本へ統合する．
/// - 選択集合 `selection` が渡された場合，消滅した配線 UID を吸収先 UID へ引き継ぐ．
///
/// 戻り値: 統合・整理によって変更された件数（0 なら変更なし）
pub fn merge_overlapping_wires(
    project: &mut Project,
    mut selection: Option<&mut HashSet<EntityId>>,
) -> usize {
    let mut changes = 0usize;
    let selected_uids: HashSet<u64> = selection
        .as_deref()
        .map(|sel| {
            sel.iter()
                .filter_map(|id| match id {
                    EntityId::Wire(u) => Some(*u),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();

    // Step 0: 全配線の自己簡約化（連続同一頂点・180°折り返し自己重複を整理）
    let before_count = project.wires.len();
    for w in &mut project.wires {
        let simp = simplify_wire_points(&w.points);
        if simp != w.points {
            w.points = simp;
            changes += 1;
        }
    }
    project.wires.retain(|w| w.points.len() >= 2);
    if project.wires.len() != before_count {
        changes += 1;
    }

    // Step 1: 絶縁線（Enamel / Jumper）の完全同一経路重複のみ統合（並走する別ネットは保持）
    let mut drop_insulated: HashMap<u64, u64> = HashMap::new();
    for i in 0..project.wires.len() {
        let wi = &project.wires[i];
        if matches!(wi.kind, WireKind::Tinned) || drop_insulated.contains_key(&wi.uid) {
            continue;
        }
        for wj in &project.wires[(i + 1)..] {
            if matches!(wj.kind, WireKind::Tinned) || drop_insulated.contains_key(&wj.uid) {
                continue;
            }
            if wi.side == wj.side
                && wi.kind == wj.kind
                && wire_paths_identical(&wi.points, &wj.points)
            {
                // 選択中の配線を優先して残す
                if selected_uids.contains(&wj.uid) && !selected_uids.contains(&wi.uid) {
                    drop_insulated.insert(wi.uid, wj.uid);
                    break;
                } else {
                    drop_insulated.insert(wj.uid, wi.uid);
                }
            }
        }
    }
    if !drop_insulated.is_empty() {
        changes += drop_insulated.len();
        project
            .wires
            .retain(|w| !drop_insulated.contains_key(&w.uid));
        if let Some(sel) = selection.as_deref_mut() {
            for (&old_u, &new_u) in &drop_insulated {
                if sel.remove(&EntityId::Wire(old_u)) {
                    sel.insert(EntityId::Wire(new_u));
                }
            }
        }
    }

    // Step 2: 同一面のスズメッキ線（裸導線）同士の重複区間を自動除去＆部分重複を1本へ統合
    for side in [Side::Top, Side::Bottom] {
        let tinned_indices: Vec<usize> = project
            .wires
            .iter()
            .enumerate()
            .filter(|(_, w)| w.side == side && matches!(w.kind, WireKind::Tinned))
            .map(|(idx, _)| idx)
            .collect();
        if tinned_indices.len() < 2 {
            continue;
        }

        // セグメント単位で優先度順に処理:
        // セグメント長降順 → 選択中優先 → 親配線の総長降順 → UID昇順
        // これにより，長い直線バス線を短い重なりL字が途中で分断するのを防ぎつつ，
        // 同長セグメント重複(Issue #13)では移動した選択中／長いL字側が1本として残る
        #[derive(Clone, Copy)]
        struct TinnedSegJob {
            wire_idx: usize,
            wire_uid: u64,
            seg_idx: usize,
            a: Coord,
            b: Coord,
            seg_len_q: i64,
            is_sel: u8,
            wire_tot_q: i64,
        }
        let mut jobs: Vec<TinnedSegJob> = Vec::new();
        for &wi in &tinned_indices {
            let w = &project.wires[wi];
            let is_sel = selected_uids.contains(&w.uid) as u8;
            let wire_tot_q = wire_total_len_um(w).round() as i64;
            for (si, seg) in w.points.windows(2).enumerate() {
                jobs.push(TinnedSegJob {
                    wire_idx: wi,
                    wire_uid: w.uid,
                    seg_idx: si,
                    a: seg[0],
                    b: seg[1],
                    seg_len_q: segment_len_um(seg[0], seg[1]).round() as i64,
                    is_sel,
                    wire_tot_q,
                });
            }
        }
        jobs.sort_by(|x, y| {
            y.seg_len_q
                .cmp(&x.seg_len_q)
                .then_with(|| y.is_sel.cmp(&x.is_sel))
                .then_with(|| y.wire_tot_q.cmp(&x.wire_tot_q))
                .then_with(|| x.wire_uid.cmp(&y.wire_uid))
                .then_with(|| x.seg_idx.cmp(&y.seg_idx))
        });

        let mut kept_segs: Vec<(u64, Coord, Coord)> = Vec::new();
        let mut per_wire_segs: HashMap<usize, Vec<Vec<(Coord, Coord)>>> = HashMap::new();
        let mut per_wire_modified: HashMap<usize, bool> = HashMap::new();
        let mut per_wire_partners: HashMap<usize, Vec<u64>> = HashMap::new();
        for &wi in &tinned_indices {
            let n_segs = project.wires[wi].points.len().saturating_sub(1);
            per_wire_segs.insert(wi, vec![Vec::new(); n_segs]);
            per_wire_modified.insert(wi, false);
            per_wire_partners.insert(wi, Vec::new());
        }

        for job in jobs {
            let (rem, hits) = subtract_collinear_overlaps(job.a, job.b, &kept_segs);
            if !hits.is_empty() {
                per_wire_modified.insert(job.wire_idx, true);
                let ps = per_wire_partners.entry(job.wire_idx).or_default();
                for h in hits {
                    if h != job.wire_uid && !ps.contains(&h) {
                        ps.push(h);
                    }
                }
            }
            for &(s0, s1) in &rem {
                kept_segs.push((job.wire_uid, s0, s1));
            }
            if let Some(slots) = per_wire_segs.get_mut(&job.wire_idx)
                && let Some(slot) = slots.get_mut(job.seg_idx)
            {
                *slot = rem;
            }
        }

        let mut to_remove_uids: HashSet<u64> = HashSet::new();
        let mut absorbed_into: HashMap<u64, u64> = HashMap::new();
        let mut trimmed_wires_partners: HashMap<u64, Vec<u64>> = HashMap::new();
        let mut split_additions: Vec<Wire> = Vec::new();

        for &idx in &tinned_indices {
            if !per_wire_modified.get(&idx).copied().unwrap_or(false) {
                continue;
            }
            changes += 1;
            let w_uid = project.wires[idx].uid;
            let w_template = project.wires[idx].clone();
            let hit_partners = per_wire_partners.remove(&idx).unwrap_or_default();
            let flat_segs: Vec<(Coord, Coord)> = per_wire_segs
                .remove(&idx)
                .unwrap_or_default()
                .into_iter()
                .flatten()
                .collect();

            let rebuilt = rebuild_polylines_from_segments(&flat_segs);
            if rebuilt.is_empty() {
                to_remove_uids.insert(w_uid);
                if let Some(&target_uid) = hit_partners.first() {
                    absorbed_into.insert(w_uid, target_uid);
                }
            } else {
                // 1本目は元の UID を維持して更新
                project.wires[idx].points = rebuilt[0].clone();
                trimmed_wires_partners.insert(w_uid, hit_partners.clone());

                // 中間重複で2本以上に分割された残りは新規配線として追加
                for extra_pts in rebuilt.into_iter().skip(1) {
                    let new_uid = project.alloc_uid();
                    trimmed_wires_partners.insert(new_uid, hit_partners.clone());
                    let mut nw = w_template.clone();
                    nw.uid = new_uid;
                    nw.points = extra_pts;
                    split_additions.push(nw);
                }
            }
        }

        if !to_remove_uids.is_empty() {
            project.wires.retain(|w| !to_remove_uids.contains(&w.uid));
        }
        if !split_additions.is_empty() {
            project.wires.extend(split_additions);
        }

        // Step 2b: 部分重複でトリミングされた配線が，相手配線と端点で同一直線に接している場合は1本へ結合
        // （例: [0..4] と [2..6] → [0..4] と [4..6] → [0..6] の1本へ自動マージ）
        let mut merged_any = true;
        while merged_any {
            merged_any = false;
            let candidates: Vec<(u64, Vec<u64>)> = trimmed_wires_partners
                .iter()
                .map(|(&u, ps)| (u, ps.clone()))
                .collect();
            'outer: for (u_sub, partners) in candidates {
                for u_main in partners {
                    if u_sub == u_main {
                        continue;
                    }
                    let Some(pos_sub) = project.wires.iter().position(|w| w.uid == u_sub) else {
                        continue;
                    };
                    let Some(pos_main) = project.wires.iter().position(|w| w.uid == u_main) else {
                        continue;
                    };
                    let w_sub = &project.wires[pos_sub];
                    let w_main = &project.wires[pos_main];
                    if w_sub.side != w_main.side
                        || w_sub.kind != w_main.kind
                        || w_sub.width_um != w_main.width_um
                        || w_sub.color_override != w_main.color_override
                        || w_sub.free_placement != w_main.free_placement
                    {
                        continue;
                    }
                    if let Some(joined) =
                        try_join_collinear_endpoints(&w_main.points, &w_sub.points)
                    {
                        project.wires[pos_main].points = joined;
                        project.wires.remove(pos_sub);
                        trimmed_wires_partners.remove(&u_sub);
                        absorbed_into.insert(u_sub, u_main);
                        changes += 1;
                        merged_any = true;
                        break 'outer;
                    }
                }
            }
        }

        if let Some(sel) = selection.as_deref_mut() {
            for (&old_u, &new_u) in &absorbed_into {
                if sel.remove(&EntityId::Wire(old_u)) {
                    // 多段吸収にも対応して最終残存 UID を辿る
                    let mut target = new_u;
                    while let Some(&next) = absorbed_into.get(&target) {
                        target = next;
                    }
                    if project.wires.iter().any(|w| w.uid == target) {
                        sel.insert(EntityId::Wire(target));
                    }
                }
            }
        }
    }

    // 選択集合に存在しない配線 UID が残らないよう最終クリーンアップ
    if let Some(sel) = selection {
        let valid: HashSet<u64> = project.wires.iter().map(|w| w.uid).collect();
        sel.retain(|id| match id {
            EntityId::Wire(u) => valid.contains(u),
            _ => true,
        });
    }

    changes
}

/// 2本のポリラインが端点同士で接し，かつ接続部の両セグメントが同一直線上（180°連続）であれば1本へ結合する
fn try_join_collinear_endpoints(a: &[Coord], b: &[Coord]) -> Option<Vec<Coord>> {
    if a.len() < 2 || b.len() < 2 {
        return None;
    }
    let a_first = a[0];
    let a_second = a[1];
    let a_prev_last = a[a.len() - 2];
    let a_last = a[a.len() - 1];

    let b_first = b[0];
    let b_second = b[1];
    let b_prev_last = b[b.len() - 2];
    let b_last = b[b.len() - 1];

    let is_straight = |p_prev: Coord, p_mid: Coord, p_next: Coord| -> bool {
        let Some(t) = collinear_projection_um(p_prev, p_mid, p_next) else {
            return false;
        };
        t >= segment_len_um(p_prev, p_mid) - 10.0
    };

    if coords_close(a_last, b_first) && is_straight(a_prev_last, a_last, b_second) {
        let mut out = a.to_vec();
        out.extend_from_slice(&b[1..]);
        return Some(simplify_wire_points(&out));
    }
    if coords_close(a_last, b_last) && is_straight(a_prev_last, a_last, b_prev_last) {
        let mut out = a.to_vec();
        out.extend(b.iter().rev().skip(1).copied());
        return Some(simplify_wire_points(&out));
    }
    if coords_close(a_first, b_last) && is_straight(b_prev_last, b_last, a_second) {
        let mut out = b.to_vec();
        out.extend_from_slice(&a[1..]);
        return Some(simplify_wire_points(&out));
    }
    if coords_close(a_first, b_first) && is_straight(b_second, b_first, a_second) {
        let mut out: Vec<Coord> = b.iter().rev().copied().collect();
        out.extend_from_slice(&a[1..]);
        return Some(simplify_wire_points(&out));
    }
    None
}
