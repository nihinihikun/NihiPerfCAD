use crate::library::LibraryManager;
use crate::model::{
    BoardText, ClipboardData, Coord, EntityId, PatternCut, PlacedComponent, Project, Via, Wire,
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

/// 選択オブジェクトからコピー用クリップボードデータを作成する
pub fn copy_selected(project: &Project, selection: &HashSet<EntityId>) -> ClipboardData {
    let mut data = ClipboardData::default();
    let mut coords = Vec::new();

    for c in &project.components {
        if selection.contains(&EntityId::Component(c.uid)) {
            coords.push(c.pos);
            data.components.push(c.clone());
        }
    }
    for w in &project.wires {
        if selection.contains(&EntityId::Wire(w.uid)) {
            if let Some(first) = w.points.first() {
                coords.push(*first);
            }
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
        let min_x = coords.iter().map(|c| c.x).min().unwrap_or(0);
        let min_y = coords.iter().map(|c| c.y).min().unwrap_or(0);
        data.anchor = Coord::new(min_x, min_y);
    }
    data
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
