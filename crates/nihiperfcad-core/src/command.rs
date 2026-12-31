use crate::library::LibraryManager;
use crate::model::{
    BoardText, ClipboardData, Coord, EntityId, PatternCut, PlacedComponent, Project, Rotation, Via,
    Wire,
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
    const ATTACH_TOLERANCE_UM: i32 = 250;
    for w in &mut project.wires {
        if selection.contains(&EntityId::Wire(w.uid)) {
            continue;
        }
        for pt in &mut w.points {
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
