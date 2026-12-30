use crate::app::{ComponentSpanDrag, DirectDragMove, EditorTool, NihiPerfCadApp, WireVertexDrag};
use crate::theme::{CanvasPalette, rgba_to_color32, with_alpha_scale};
use egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, FontId, Key, Painter, PointerButton, Pos2,
    Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use nihiperfcad_core::command::{DeleteFilter, delete_selected, move_selected};
use nihiperfcad_core::i18n::tr;
use nihiperfcad_core::model::{
    BoardDef, BoardOutline, ComponentDef, Coord, EntityId, GraphicPrimitive, PlacedComponent,
    Project, RectUm, Rotation, Side, SnapMode, WireKind, col_index_to_letters,
};
use nihiperfcad_core::netlist::{DrcSeverity, point_to_segment_dist};

/// 2D CAD キャンバスのカメラ・表示状態
#[derive(Debug, Clone)]
pub struct CanvasView {
    pub center_x_um: f64,
    pub center_y_um: f64,
    pub px_per_um: f64,
    pub view_side: Side,
    pub mirror_horizontal: bool,
    pub last_rect: Rect,
}

impl Default for CanvasView {
    fn default() -> Self {
        Self {
            center_x_um: 36000.0,
            center_y_um: 23500.0,
            px_per_um: 0.010,
            view_side: Side::Top,
            mirror_horizontal: false,
            last_rect: Rect::from_min_size(Pos2::ZERO, Vec2::new(800.0, 600.0)),
        }
    }
}

impl CanvasView {
    pub fn fit_board(&mut self, board: &BoardDef, rect: Rect) {
        let b = board.outline.bounds();
        let w_um = (b.width() as f64).max(10000.0);
        let h_um = (b.height() as f64).max(10000.0);
        self.center_x_um = (b.min_x as f64 + b.max_x as f64) * 0.5;
        self.center_y_um = (b.min_y as f64 + b.max_y as f64) * 0.5;
        let pad_w = (rect.width() as f64 - 84.0).max(120.0);
        let pad_h = (rect.height() as f64 - 84.0).max(120.0);
        self.px_per_um = (pad_w / w_um).min(pad_h / h_um).clamp(0.001, 0.12);
    }

    pub fn focus_point(&mut self, pos: Coord) {
        self.center_x_um = pos.x as f64;
        self.center_y_um = pos.y as f64;
        self.px_per_um = self.px_per_um.max(0.016);
    }

    pub fn world_to_screen(&self, p: Coord, rect: Rect, board_bounds: RectUm) -> Pos2 {
        let wx = if self.mirror_horizontal {
            (board_bounds.min_x as f64 + board_bounds.max_x as f64) - p.x as f64
        } else {
            p.x as f64
        };
        let sx = rect.center().x as f64 + (wx - self.center_x_um) * self.px_per_um;
        let sy = rect.center().y as f64 + (p.y as f64 - self.center_y_um) * self.px_per_um;
        Pos2::new(sx as f32, sy as f32)
    }

    pub fn screen_to_world(&self, s: Pos2, rect: Rect, board_bounds: RectUm) -> Coord {
        let vx = self.center_x_um + (s.x as f64 - rect.center().x as f64) / self.px_per_um;
        let wy = self.center_y_um + (s.y as f64 - rect.center().y as f64) / self.px_per_um;
        let wx = if self.mirror_horizontal {
            (board_bounds.min_x as f64 + board_bounds.max_x as f64) - vx
        } else {
            vx
        };
        Coord::new(wx.round() as i32, wy.round() as i32)
    }

    pub fn scale_um(&self, um: i32) -> f32 {
        (um as f64 * self.px_per_um) as f32
    }
}

pub fn show_canvas(app: &mut NihiPerfCadApp, ctx: &Context, ui: &mut Ui) {
    let available = ui.available_size();
    let (rect, response) = ui.allocate_exact_size(available, Sense::click_and_drag());
    app.canvas.last_rect = rect;

    let board = app.current_board();
    let board_bounds = board.outline.bounds();
    let board_holes = board.hole_positions();

    if app.needs_initial_fit && rect.width() > 32.0 && rect.height() > 32.0 {
        app.canvas.fit_board(&board, rect);
        app.needs_initial_fit = false;
    }

    // =========================================================================
    // 1. ズーム・パン・カーソル計算
    // =========================================================================
    let space_down = ctx.input(|i| i.key_down(Key::Space));
    let pointer_pos = response
        .hover_pos()
        .or_else(|| ctx.input(|i| i.pointer.interact_pos()));

    if response.hovered() {
        let scroll_y = ctx.input(|i| i.raw_scroll_delta.y);
        if scroll_y.abs() > 0.01 {
            let factor = (1.0 + (scroll_y as f64) * 0.0018).clamp(0.75, 1.35);
            let old_world = pointer_pos
                .map(|p| app.canvas.screen_to_world(p, rect, board_bounds))
                .unwrap_or_else(|| {
                    Coord::new(app.canvas.center_x_um as i32, app.canvas.center_y_um as i32)
                });
            app.canvas.px_per_um = (app.canvas.px_per_um * factor).clamp(0.0015, 0.14);
            if let Some(p) = pointer_pos {
                let new_world = app.canvas.screen_to_world(p, rect, board_bounds);
                let dx = (old_world.x - new_world.x) as f64;
                let dy = (old_world.y - new_world.y) as f64;
                if app.canvas.mirror_horizontal {
                    app.canvas.center_x_um -= dx;
                } else {
                    app.canvas.center_x_um += dx;
                }
                app.canvas.center_y_um += dy;
            }
        }
    }

    // KiCad標準のパン操作: 中ボタンドラッグ / 右ボタンドラッグ / Space+左ドラッグ
    let middle_drag = response.dragged_by(PointerButton::Middle);
    let right_drag = response.dragged_by(PointerButton::Secondary);
    let space_drag = space_down && response.dragged_by(PointerButton::Primary);
    if middle_drag || right_drag || space_drag {
        if space_drag {
            app.space_pan_dragged = true;
        }
        let delta = response.drag_delta();
        app.canvas.center_x_um -= (delta.x as f64) / app.canvas.px_per_um;
        app.canvas.center_y_um -= (delta.y as f64) / app.canvas.px_per_um;
    }

    let raw_world = pointer_pos.map(|p| app.canvas.screen_to_world(p, rect, board_bounds));
    let snapped_world = raw_world.map(|w| board.snap_coord(w, app.snap_mode));
    app.cursor_world = snapped_world;

    // ツール・ホバー状態に応じたシステムカーソル切り替え
    let hovered_delete_target = if matches!(app.tool, EditorTool::Delete) {
        raw_world.and_then(|rw| hit_test_entity(app, rw))
    } else {
        None
    };
    let hovered_handle = if matches!(app.tool, EditorTool::Select) {
        pointer_pos.and_then(|p| {
            hit_test_span_handle(app, p, rect, board_bounds)
                .map(|_| true)
                .or_else(|| hit_test_selected_wire_vertex(app, p, rect, board_bounds).map(|_| true))
        })
    } else {
        None
    };

    if response.hovered() {
        if middle_drag
            || right_drag
            || space_drag
            || app.span_drag.is_some()
            || app.vertex_drag.is_some()
            || app.direct_drag.is_some()
        {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        } else if matches!(app.tool, EditorTool::Select) {
            if hovered_handle.is_some() {
                ctx.set_cursor_icon(CursorIcon::Grab);
            }
        } else {
            // 各種ツール実行中は十字照準＋カスタムベクタアイコンをカーソル横に常時表示
            ctx.set_cursor_icon(CursorIcon::Crosshair);
        }
    }

    // 選択モードでの右クリック時：カーソル下の部品/配線が未選択なら自動選択して即座に個別メニューを出せるようにする
    if matches!(app.tool, EditorTool::Select)
        && response.clicked_by(PointerButton::Secondary)
        && let Some(rw) = raw_world
        && let Some(hit) = hit_test_entity(app, rw)
        && !app.selection.contains(&hit)
    {
        app.selection.clear();
        app.selection.insert(hit);
    }

    // ツール操作処理
    if !middle_drag && !right_drag && !space_drag {
        handle_canvas_interaction(
            app,
            ctx,
            &response,
            rect,
            &board,
            board_bounds,
            &board_holes,
            pointer_pos,
            raw_world,
            snapped_world,
        );
    }

    // =========================================================================
    // 2. ベクタ描画
    // =========================================================================
    let painter = ui.painter_at(rect);
    let palette = CanvasPalette::for_theme_and_side(app.settings.theme, app.canvas.view_side);

    painter.rect_filled(rect, 0.0, palette.background);

    if app.settings.grid_visible {
        draw_grid(&painter, rect, &app.canvas, &board, board_bounds, &palette);
    }

    draw_board_base(&painter, rect, &app.canvas, &board, board_bounds, &palette);

    if app.settings.show_rulers {
        draw_rulers(&painter, rect, &app.canvas, &board, board_bounds, &palette);
    }

    if app.layers.prewires {
        draw_prewires(app, &painter, rect, &board, board_bounds, &palette);
    }

    if app.layers.pads {
        draw_board_holes(&painter, rect, &app.canvas, &board, board_bounds, &palette);
    }

    draw_pattern_cuts(app, &painter, rect, board_bounds);

    if app.settings.show_ratsnest {
        draw_ratsnest(app, &painter, rect, board_bounds);
    }

    draw_wires(app, &painter, rect, board_bounds);
    draw_vias(app, &painter, rect, board_bounds);
    draw_components(
        app,
        ctx,
        &painter,
        rect,
        board_bounds,
        &palette,
        pointer_pos,
    );
    draw_texts(app, &painter, rect, board_bounds);

    if app.settings.show_drc_markers {
        draw_drc_markers(app, &painter, rect, board_bounds);
    }

    // ハサミ削除モード時のホバー対象赤ハイライト
    if let Some(target) = hovered_delete_target {
        draw_delete_hover_highlight(app, &painter, rect, board_bounds, target);
    }

    draw_tool_overlays(
        app,
        &painter,
        rect,
        &board,
        board_bounds,
        &board_holes,
        raw_world,
        snapped_world,
        &palette,
    );

    // ツールごとの LTspice 風カスタムカーソルアイコンをカーソル位置に常時描画
    if response.hovered()
        && let Some(p_scr) = pointer_pos
    {
        draw_tool_cursor_icon(app, &painter, p_scr, hovered_delete_target.is_some());
    }

    // 現在の基板ビュー面バッジ（表面・裏面とも常時表示し，背景色変化と併せて一目で識別可能にする）
    {
        let lang = app.settings.language;
        let badge_pos = Pos2::new(rect.max.x - 14.0, rect.min.y + 14.0);
        let (text, bg_col, border_col) = if app.canvas.mirror_horizontal {
            (
                format!(
                    "{} [{}]",
                    tr(lang, "canvas.badge_bottom"),
                    app.settings.keybindings.toggle_board_view
                ),
                Color32::from_rgba_unmultiplied(180, 83, 9, 228),
                Color32::from_rgb(251, 191, 36),
            )
        } else {
            (
                format!(
                    "{} [{}]",
                    tr(lang, "canvas.badge_top"),
                    app.settings.keybindings.toggle_board_view
                ),
                Color32::from_rgba_unmultiplied(30, 58, 95, 205),
                Color32::from_rgb(96, 165, 250),
            )
        };
        let galley = painter.layout_no_wrap(text, FontId::proportional(12.0), Color32::WHITE);
        let box_rect = Rect::from_min_size(
            Pos2::new(badge_pos.x - galley.size().x - 16.0, badge_pos.y),
            galley.size() + Vec2::new(16.0, 8.0),
        );
        painter.rect(
            box_rect,
            CornerRadius::same(4),
            bg_col,
            Stroke::new(1.0_f32, border_col),
            StrokeKind::Outside,
        );
        painter.galley(box_rect.min + Vec2::new(8.0, 4.0), galley, Color32::WHITE);
    }

    // 右クリックコンテキストメニュー（選択ツール時のみ）
    if matches!(app.tool, EditorTool::Select) {
        response.context_menu(|ui| {
            show_canvas_context_menu(app, ui, &board_holes, raw_world, snapped_world);
        });
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_canvas_interaction(
    app: &mut NihiPerfCadApp,
    ctx: &Context,
    response: &egui::Response,
    rect: Rect,
    board: &BoardDef,
    board_bounds: RectUm,
    holes: &[Coord],
    pointer_pos: Option<Pos2>,
    raw_world: Option<Coord>,
    snapped_world: Option<Coord>,
) {
    let shift = ctx.input(|i| i.modifiers.shift);

    // 1. リード部品（可変スパン）の端ドラッグ伸縮処理（自由配置が無効なら基板の穴にのみスナップ）
    if let Some(sdrag) = app.span_drag.clone() {
        if let Some(rw) = raw_world
            && let Some(comp) = app
                .project
                .components
                .iter_mut()
                .find(|c| c.uid == sdrag.comp_uid)
        {
            let target_pt = if comp.free_placement {
                snapped_world
            } else {
                BoardDef::nearest_hole(rw, holes)
            };
            if let Some(target) = target_pt {
                let other = if sdrag.drag_start_pin {
                    comp.span_end.unwrap_or(comp.pos)
                } else {
                    comp.pos
                };
                if target != other && target.distance_um(other) >= (sdrag.min_span_um as f64 * 0.75)
                {
                    if sdrag.drag_start_pin {
                        comp.pos = target;
                    } else {
                        comp.span_end = Some(target);
                    }
                    app.analysis_dirty = true;
                }
            }
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            app.history
                .record_snapshot("リード部品を伸縮", sdrag.before_snapshot, &app.project);
            app.span_drag = None;
            app.mark_modified();
            app.status_message = "リード長さを確定しました．".to_string();
        }
        return;
    }

    // 2. 選択中の配線頂点ドラッグ処理（自由配置が無効なら基板の穴にのみスナップ）
    if let Some(vdrag) = app.vertex_drag.clone() {
        if let Some(rw) = raw_world
            && let Some(w) = app
                .project
                .wires
                .iter_mut()
                .find(|w| w.uid == vdrag.wire_uid)
        {
            let target_pt = if w.free_placement {
                snapped_world
            } else {
                BoardDef::nearest_hole(rw, holes)
            };
            if let Some(target) = target_pt
                && let Some(pt) = w.points.get_mut(vdrag.vertex_idx)
            {
                *pt = target;
                app.analysis_dirty = true;
            }
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            app.history
                .record_snapshot("配線頂点を移動", vdrag.before_snapshot, &app.project);
            app.vertex_drag = None;
            app.mark_modified();
        }
        return;
    }

    // 2.5. KiCad標準：選択モードで部品・オブジェクトを左クリックしながら直接ドラッグ移動
    // （自由配置が無効な部品・配線が含まれる場合は，すべてのピン・頂点が基板の穴に収まる位置のみ許可）
    if let Some(mut ddrag) = app.direct_drag.clone() {
        let all_free = selection_is_all_free_placement(app);
        let drag_target = if all_free {
            snapped_world
        } else {
            raw_world.map(|rw| board.snap_coord(rw, SnapMode::Pitch1x))
        };
        if let Some(target) = drag_target {
            let delta = target.sub(ddrag.last_snapped);
            if delta != Coord::ZERO {
                if all_free || app.validate_selection_move_on_holes(delta, false, holes) {
                    move_selected(&mut app.project, &app.selection, delta);
                    ddrag.last_snapped = target;
                    app.analysis_dirty = true;
                } else {
                    app.status_message =
                        "基板の穴に入らない位置です（部品/配線を右クリックで自由配置モードを有効にできます）．"
                            .to_string();
                }
            }
        }
        if !ctx.input(|i| i.pointer.primary_down()) {
            app.history
                .record_snapshot("ドラッグ移動", ddrag.before_snapshot, &app.project);
            app.direct_drag = None;
            app.mark_modified();
            app.status_message = "移動を確定しました．".to_string();
        } else {
            app.direct_drag = Some(ddrag);
        }
        return;
    }

    // 3. ツール別インタラクション
    match app.tool.clone() {
        EditorTool::Select => {
            if response.drag_started_by(PointerButton::Primary)
                && let Some(p_scr) = ctx.input(|i| i.pointer.press_origin()).or(pointer_pos)
            {
                // 優先1: リード部品（可変スパン）の端を掴んでドラッグ伸縮
                if let Some((comp_uid, drag_start_pin, min_span_um)) =
                    hit_test_span_handle(app, p_scr, rect, board_bounds)
                {
                    if !app.selection.contains(&EntityId::Component(comp_uid)) {
                        app.selection.clear();
                        app.selection.insert(EntityId::Component(comp_uid));
                    }
                    app.span_drag = Some(ComponentSpanDrag {
                        comp_uid,
                        drag_start_pin,
                        min_span_um,
                        before_snapshot: app.project.clone(),
                    });
                    app.status_message =
                        "リード端をドラッグして伸縮中（マウスを離して確定）".to_string();
                    return;
                }
                // 優先2: 選択中配線の頂点ハンドルをドラッグ移動
                if let Some((wire_uid, vertex_idx)) =
                    hit_test_selected_wire_vertex(app, p_scr, rect, board_bounds)
                {
                    app.vertex_drag = Some(WireVertexDrag {
                        wire_uid,
                        vertex_idx,
                        before_snapshot: app.project.clone(),
                    });
                    return;
                }
                // 優先3 (KiCad標準): 部品やオブジェクトの上で左ドラッグしたらそのまま直接スナップ移動
                let origin_world = app.canvas.screen_to_world(p_scr, rect, board_bounds);
                if let Some(hit) = hit_test_entity(app, origin_world) {
                    if !app.selection.contains(&hit) {
                        if !shift {
                            app.selection.clear();
                        }
                        app.selection.insert(hit);
                    }
                    let drag_snap_mode = if selection_is_all_free_placement(app) {
                        app.snap_mode
                    } else {
                        SnapMode::Pitch1x
                    };
                    let origin_snapped = board.snap_coord(origin_world, drag_snap_mode);
                    app.direct_drag = Some(DirectDragMove {
                        last_snapped: origin_snapped,
                        before_snapshot: app.project.clone(),
                    });
                    app.status_message = format!(
                        "移動中（マウスを離して確定 / {}:回転 {}:表 {}:裏 Esc:取消）",
                        app.settings.keybindings.rotate_cw,
                        app.settings.keybindings.set_side_top,
                        app.settings.keybindings.set_side_bottom
                    );
                    return;
                }
                // 空白エリアからの左ドラッグはボックス範囲選択
                app.box_select_start = Some(p_scr);
            }

            if response.drag_stopped_by(PointerButton::Primary)
                && let Some(start_scr) = app.box_select_start.take()
                && let Some(end_scr) = pointer_pos
                && start_scr.distance(end_scr) >= 6.0
            {
                let sel_rect = Rect::from_two_pos(start_scr, end_scr);
                let w1 = app.canvas.screen_to_world(sel_rect.min, rect, board_bounds);
                let w2 = app.canvas.screen_to_world(sel_rect.max, rect, board_bounds);
                let box_um = RectUm::new(w1.x, w1.y, w2.x, w2.y);
                if !shift {
                    app.selection.clear();
                }
                select_entities_in_box(app, box_um);
                app.status_message = format!("範囲選択: {} 件", app.selection.len());
            }

            if response.clicked_by(PointerButton::Primary)
                && let Some(rw) = raw_world
            {
                if let Some(hit) = hit_test_entity(app, rw) {
                    if shift {
                        if !app.selection.insert(hit) {
                            app.selection.remove(&hit);
                        }
                    } else {
                        app.selection.clear();
                        app.selection.insert(hit);
                    }
                    app.highlighted_net = find_net_at(app, hit, rw);
                    if let Some(ni) = app.highlighted_net
                        && let Some(net) = app.analysis.nets.get(ni)
                    {
                        app.status_message = format!(
                            "選択中 | ネット '{}' (ピン {} / 配線 {})",
                            net.name,
                            net.pins.len(),
                            net.wire_uids.len()
                        );
                    }
                } else if !shift {
                    app.selection.clear();
                    app.highlighted_net = None;
                }
            }
        }

        EditorTool::PlaceComponent {
            component_id,
            side,
            rotation,
            mirrored,
            drag_span_start,
            param_rows,
            param_cols,
            free_placement,
            preset_ref,
            preset_value,
        } => {
            if response.clicked_by(PointerButton::Secondary) {
                app.cancel_current_tool();
                return;
            }
            let Some(def) = app.library.get_component(&component_id).cloned() else {
                return;
            };

            if def.variable_span {
                let hole_or_snap = |rw: Coord, sw: Coord| -> Option<Coord> {
                    if free_placement {
                        Some(sw)
                    } else {
                        BoardDef::nearest_hole(rw, holes)
                    }
                };
                if response.drag_started_by(PointerButton::Primary)
                    && let (Some(rw), Some(sw)) = (raw_world, snapped_world)
                    && let Some(pos) = hole_or_snap(rw, sw)
                    && let EditorTool::PlaceComponent {
                        drag_span_start: ds,
                        ..
                    } = &mut app.tool
                {
                    *ds = Some(pos);
                }
                if response.drag_stopped_by(PointerButton::Primary)
                    && let Some(start) = drag_span_start
                    && let (Some(rw), Some(sw)) = (raw_world, snapped_world)
                    && let Some(end_cand) = hole_or_snap(rw, sw)
                {
                    let desired_end =
                        if start.distance_um(end_cand) >= (def.min_span_um as f64 * 0.75) {
                            end_cand
                        } else {
                            start.add(Coord::new(def.default_span_um, 0).rotate_cw(rotation))
                        };
                    let final_end = if free_placement {
                        Some(desired_end)
                    } else {
                        BoardDef::nearest_hole(desired_end, holes).filter(|&h| h != start)
                    };
                    if let Some(span_end) = final_end {
                        place_component_commit(
                            app,
                            &def,
                            side,
                            start,
                            rotation,
                            mirrored,
                            Some(span_end),
                            param_rows,
                            param_cols,
                            free_placement,
                            preset_ref.clone(),
                            preset_value.clone(),
                        );
                        if preset_ref.is_some() {
                            app.tool = EditorTool::Select;
                        } else if let EditorTool::PlaceComponent {
                            drag_span_start: ds,
                            ..
                        } = &mut app.tool
                        {
                            *ds = None;
                        }
                    } else {
                        app.status_message =
                            "基板の穴に両端が収まりません（ツールバー/右クリックで自由配置モード可）．"
                                .to_string();
                    }
                    return;
                }
                if response.clicked_by(PointerButton::Primary)
                    && let (Some(rw), Some(sw)) = (raw_world, snapped_world)
                    && let Some(pos) = hole_or_snap(rw, sw)
                {
                    let desired_end =
                        pos.add(Coord::new(def.default_span_um, 0).rotate_cw(rotation));
                    let final_end = if free_placement {
                        Some(desired_end)
                    } else {
                        BoardDef::nearest_hole(desired_end, holes).filter(|&h| h != pos)
                    };
                    if let Some(span_end) = final_end {
                        place_component_commit(
                            app,
                            &def,
                            side,
                            pos,
                            rotation,
                            mirrored,
                            Some(span_end),
                            param_rows,
                            param_cols,
                            free_placement,
                            preset_ref.clone(),
                            preset_value.clone(),
                        );
                        if preset_ref.is_some() {
                            app.tool = EditorTool::Select;
                        }
                    } else {
                        app.status_message =
                            "基板の穴に両端が収まりません（ツールバー/右クリックで自由配置モード可）．"
                                .to_string();
                    }
                }
            } else if response.clicked_by(PointerButton::Primary)
                && let (Some(rw), Some(sw)) = (raw_world, snapped_world)
            {
                let valid_pos = if free_placement {
                    Some(sw)
                } else {
                    let probe = PlacedComponent {
                        uid: 0,
                        component_id: def.id.clone(),
                        ref_des: def.ref_prefix.clone(),
                        value: def.default_value.clone(),
                        side,
                        pos: sw,
                        rotation,
                        mirrored,
                        span_end: None,
                        param_rows,
                        param_cols,
                        free_placement: false,
                        label_offset: Coord::ZERO,
                        show_label: false,
                        notes: String::new(),
                        snapshot: None,
                    };
                    board.snap_component_pos_to_holes(&probe, &def, rw, holes)
                };
                if let Some(pos) = valid_pos {
                    place_component_commit(
                        app,
                        &def,
                        side,
                        pos,
                        rotation,
                        mirrored,
                        None,
                        param_rows,
                        param_cols,
                        free_placement,
                        preset_ref.clone(),
                        preset_value.clone(),
                    );
                    if preset_ref.is_some() {
                        app.tool = EditorTool::Select;
                    }
                } else {
                    app.status_message =
                        "すべてのピンが基板の穴に入る位置にしか配置できません（自由配置モードを有効にすると任意位置へ配置可）．"
                            .to_string();
                }
            }
        }

        EditorTool::Wire { mut points } => {
            if response.double_clicked_by(PointerButton::Primary)
                || response.clicked_by(PointerButton::Secondary)
            {
                if points.len() >= 2 {
                    app.finish_current_wire();
                } else if !points.is_empty() {
                    app.tool = EditorTool::Wire { points: Vec::new() };
                    app.status_message = "配線入力をキャンセルしました．".to_string();
                } else {
                    app.cancel_current_tool();
                }
                return;
            }
            if response.clicked_by(PointerButton::Primary)
                && let (Some(rw), Some(snapped)) = (raw_world, snapped_world)
            {
                let next_opt = if app.active_wire_free_placement {
                    let next_pt = if let Some(&last) = points.last() {
                        let constrained =
                            Project::constrain_wire_point(last, snapped, app.angle_mode);
                        board.snap_coord(constrained, app.snap_mode)
                    } else {
                        snapped
                    };
                    Some(next_pt)
                } else {
                    BoardDef::snap_wire_point_to_hole(
                        rw,
                        points.last().copied(),
                        app.angle_mode,
                        holes,
                    )
                };
                if let Some(next_pt) = next_opt
                    && points.last() != Some(&next_pt)
                {
                    points.push(next_pt);
                    app.tool = EditorTool::Wire { points };
                }
            }
        }

        EditorTool::Move {
            anchor,
            before_snapshot,
            ..
        } => {
            if response.clicked_by(PointerButton::Secondary) {
                app.cancel_current_tool();
                return;
            }
            let move_target = if selection_is_all_free_placement(app) {
                snapped_world
            } else {
                raw_world.map(|rw| board.snap_coord(rw, SnapMode::Pitch1x))
            };
            if let Some(snapped) = move_target {
                if anchor.is_some() {
                    app.apply_interactive_move(snapped, false);
                    if response.clicked_by(PointerButton::Primary) {
                        if let Some(before) = before_snapshot {
                            app.history
                                .record_snapshot("移動 (Move)", before, &app.project);
                        }
                        app.tool = EditorTool::Select;
                        app.mark_modified();
                        app.status_message = "移動を確定しました．".to_string();
                    }
                } else if response.clicked_by(PointerButton::Primary) {
                    app.tool = EditorTool::Move {
                        anchor: Some(snapped),
                        last_applied: Some(snapped),
                        before_snapshot: Some(app.project.clone()),
                    };
                    app.status_message =
                        "移動先をクリックして確定（右クリック/Escで取消）".to_string();
                }
            }
        }

        EditorTool::Drag {
            anchor,
            before_snapshot,
            ..
        } => {
            if response.clicked_by(PointerButton::Secondary) {
                app.cancel_current_tool();
                return;
            }
            let move_target = if selection_is_all_free_placement(app) {
                snapped_world
            } else {
                raw_world.map(|rw| board.snap_coord(rw, SnapMode::Pitch1x))
            };
            if let Some(snapped) = move_target {
                if anchor.is_some() {
                    app.apply_interactive_move(snapped, true);
                    if response.clicked_by(PointerButton::Primary) {
                        if let Some(before) = before_snapshot {
                            app.history.record_snapshot(
                                "ドラッグ移動 (Drag)",
                                before,
                                &app.project,
                            );
                        }
                        app.tool = EditorTool::Select;
                        app.mark_modified();
                        app.status_message = "ドラッグ移動（配線追従）を確定しました．".to_string();
                    }
                } else if response.clicked_by(PointerButton::Primary) {
                    app.tool = EditorTool::Drag {
                        anchor: Some(snapped),
                        last_applied: Some(snapped),
                        before_snapshot: Some(app.project.clone()),
                    };
                    app.status_message =
                        "移動先をクリックして確定（接続配線が追従中・右クリック/Escで取消）"
                            .to_string();
                }
            }
        }

        EditorTool::Duplicate { clipboard } => {
            if response.clicked_by(PointerButton::Secondary) {
                app.cancel_current_tool();
                return;
            }
            if response.clicked_by(PointerButton::Primary)
                && let Some(snapped) = snapped_world
            {
                app.commit_paste_at(snapped, &clipboard);
                app.tool = EditorTool::Select;
            }
        }

        EditorTool::Delete => {
            if response.clicked_by(PointerButton::Secondary) {
                app.cancel_current_tool();
                return;
            }
            if response.clicked_by(PointerButton::Primary)
                && let Some(rw) = raw_world
                && let Some(hit) = hit_test_entity(app, rw)
            {
                let mut one = std::collections::HashSet::new();
                one.insert(hit);
                app.history.execute(&mut app.project, "ハサミ削除", |p| {
                    delete_selected(p, &one, DeleteFilter::All)
                });
                app.selection.remove(&hit);
                app.mark_modified();
                app.status_message = "オブジェクトを削除しました．".to_string();
            }
        }

        EditorTool::PlaceVia => {
            if response.clicked_by(PointerButton::Secondary) {
                app.cancel_current_tool();
            } else if response.clicked_by(PointerButton::Primary)
                && let Some(snapped) = snapped_world
            {
                app.place_via_at(snapped);
                app.status_message = "ビアを配置しました．".to_string();
            }
        }

        EditorTool::PlacePatternCut => {
            if response.clicked_by(PointerButton::Secondary) {
                app.cancel_current_tool();
            } else if response.clicked_by(PointerButton::Primary)
                && let Some(snapped) = snapped_world
            {
                app.place_pattern_cut_at(snapped);
                app.status_message = "パターンカットを配置しました．".to_string();
            }
        }

        EditorTool::PlaceText => {
            if response.clicked_by(PointerButton::Secondary) {
                app.cancel_current_tool();
            } else if response.clicked_by(PointerButton::Primary)
                && let Some(snapped) = snapped_world
            {
                app.open_text_dialog(snapped);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn place_component_commit(
    app: &mut NihiPerfCadApp,
    def: &ComponentDef,
    side: Side,
    pos: Coord,
    rotation: Rotation,
    mirrored: bool,
    span_end: Option<Coord>,
    param_rows: Option<usize>,
    param_cols: Option<usize>,
    free_placement: bool,
    preset_ref: Option<String>,
    preset_value: Option<String>,
) {
    let ref_des = preset_ref.unwrap_or_else(|| app.project.next_ref_des(&def.ref_prefix));
    let eff = def.materialize(param_rows, param_cols);
    let value = preset_value.unwrap_or_else(|| eff.default_value.clone());
    let uid = app.history.execute(
        &mut app.project,
        format!("部品 {ref_des} を配置"),
        |p| {
            let uid = p.alloc_uid();
            p.components.push(PlacedComponent {
                uid,
                component_id: def.id.clone(),
                ref_des: ref_des.clone(),
                value,
                side,
                pos,
                rotation,
                mirrored,
                span_end,
                param_rows,
                param_cols,
                free_placement,
                label_offset: Coord::ZERO,
                show_label: true,
                notes: String::new(),
                snapshot: Some(def.clone()),
            });
            uid
        },
    );
    app.selection.clear();
    app.selection.insert(EntityId::Component(uid));
    app.mark_modified();
    app.status_message = format!("部品 {ref_des} を配置しました．");
}

/// 選択中の部品・配線がすべて「自由配置モード有効」か判定する
fn selection_is_all_free_placement(app: &NihiPerfCadApp) -> bool {
    let mut has_constrained_kind = false;
    for id in &app.selection {
        match id {
            EntityId::Component(uid) => {
                has_constrained_kind = true;
                if let Some(c) = app.project.components.iter().find(|c| c.uid == *uid)
                    && !c.free_placement
                {
                    return false;
                }
            }
            EntityId::Wire(uid) => {
                has_constrained_kind = true;
                if let Some(w) = app.project.wires.iter().find(|w| w.uid == *uid)
                    && !w.free_placement
                {
                    return false;
                }
            }
            _ => {}
        }
    }
    if !has_constrained_kind {
        return true;
    }
    true
}

// =========================================================================
// ヒットテスト（リード端ハンドル・配線頂点・オブジェクト）
// =========================================================================

/// 可変スパン部品（抵抗・コンデンサ・ダイオード等）の両端ピンハンドルをヒットテストする．
/// 選択中部品を優先し，未選択部品の端を直接ドラッグ開始した場合にも対応する．
fn hit_test_span_handle(
    app: &NihiPerfCadApp,
    cursor_scr: Pos2,
    rect: Rect,
    board_bounds: RectUm,
) -> Option<(u64, bool, i32)> {
    // 1. 選択中の可変スパン部品を優先
    for comp in app.project.components.iter().rev() {
        if !app.selection.contains(&EntityId::Component(comp.uid)) {
            continue;
        }
        let Some(def) = app.resolve_component_def(comp) else {
            continue;
        };
        if !def.variable_span {
            continue;
        }
        let p1 = app.canvas.world_to_screen(comp.pos, rect, board_bounds);
        if p1.distance(cursor_scr) <= 12.0 {
            return Some((comp.uid, true, def.min_span_um));
        }
        if let Some(end) = comp.span_end {
            let p2 = app.canvas.world_to_screen(end, rect, board_bounds);
            if p2.distance(cursor_scr) <= 12.0 {
                return Some((comp.uid, false, def.min_span_um));
            }
        }
    }
    // 2. 未選択の可変スパン部品の端を直接掴んだ場合もそのまま伸縮可能にする
    for comp in app.project.components.iter().rev() {
        if comp.side != app.canvas.view_side {
            continue;
        }
        let Some(def) = app.resolve_component_def(comp) else {
            continue;
        };
        if !def.variable_span {
            continue;
        }
        let p1 = app.canvas.world_to_screen(comp.pos, rect, board_bounds);
        if p1.distance(cursor_scr) <= 9.5 {
            return Some((comp.uid, true, def.min_span_um));
        }
        if let Some(end) = comp.span_end {
            let p2 = app.canvas.world_to_screen(end, rect, board_bounds);
            if p2.distance(cursor_scr) <= 9.5 {
                return Some((comp.uid, false, def.min_span_um));
            }
        }
    }
    None
}

fn hit_test_selected_wire_vertex(
    app: &NihiPerfCadApp,
    cursor_scr: Pos2,
    rect: Rect,
    board_bounds: RectUm,
) -> Option<(u64, usize)> {
    for w in &app.project.wires {
        if !app.selection.contains(&EntityId::Wire(w.uid)) {
            continue;
        }
        for (idx, &pt) in w.points.iter().enumerate() {
            let sp = app.canvas.world_to_screen(pt, rect, board_bounds);
            if sp.distance(cursor_scr) <= 9.0 {
                return Some((w.uid, idx));
            }
        }
    }
    None
}

fn hit_test_entity(app: &NihiPerfCadApp, world: Coord) -> Option<EntityId> {
    let sides = [app.canvas.view_side, app.canvas.view_side.flip()];

    for v in app.project.vias.iter().rev() {
        if v.pos.distance_um(world) <= (v.pad_um as f64 * 0.65).max(900.0) {
            return Some(EntityId::Via(v.uid));
        }
    }
    for pc in app.project.pattern_cuts.iter().rev() {
        if pc.pos.distance_um(world) <= (pc.size_um as f64 * 0.7).max(900.0) {
            return Some(EntityId::PatternCut(pc.uid));
        }
    }

    for side in sides {
        for t in app.project.texts.iter().rev().filter(|t| t.side == side) {
            let box_t = RectUm::new(
                t.pos.x - 600,
                t.pos.y - t.size_um,
                t.pos.x + (t.text.chars().count() as i32) * (t.size_um * 6 / 10).max(1200),
                t.pos.y + 600,
            );
            if box_t.contains(world) {
                return Some(EntityId::Text(t.uid));
            }
        }

        for w in app.project.wires.iter().rev().filter(|w| w.side == side) {
            let tol = (w.width_um as f64 * 0.9).max(700.0);
            for seg in w.points.windows(2) {
                if point_to_segment_dist(world, seg[0], seg[1]) <= tol {
                    return Some(EntityId::Wire(w.uid));
                }
            }
        }

        for c in app
            .project
            .components
            .iter()
            .rev()
            .filter(|c| c.side == side)
        {
            if let Some(def) = app.resolve_component_def(c) {
                if def.variable_span
                    && let Some(end) = c.span_end
                {
                    let tol = (def.span_body_width_um as f64 * 0.65).max(1100.0);
                    if point_to_segment_dist(world, c.pos, end) <= tol {
                        return Some(EntityId::Component(c.uid));
                    }
                } else if c.world_bounds(def).expand(350).contains(world) {
                    return Some(EntityId::Component(c.uid));
                }
            }
        }
    }
    None
}

fn select_entities_in_box(app: &mut NihiPerfCadApp, box_um: RectUm) {
    for c in &app.project.components {
        if let Some(def) = app.resolve_component_def(c)
            && box_um.intersects_inclusive(c.world_bounds(def))
        {
            app.selection.insert(EntityId::Component(c.uid));
        }
    }
    for w in &app.project.wires {
        if w.points.iter().any(|p| box_um.contains(*p)) || box_um.intersects_inclusive(w.bounds()) {
            app.selection.insert(EntityId::Wire(w.uid));
        }
    }
    for v in &app.project.vias {
        if box_um.contains(v.pos) {
            app.selection.insert(EntityId::Via(v.uid));
        }
    }
    for pc in &app.project.pattern_cuts {
        if box_um.contains(pc.pos) {
            app.selection.insert(EntityId::PatternCut(pc.uid));
        }
    }
    for t in &app.project.texts {
        if box_um.contains(t.pos) {
            app.selection.insert(EntityId::Text(t.uid));
        }
    }
}

fn find_net_at(app: &NihiPerfCadApp, hit: EntityId, click_world: Coord) -> Option<usize> {
    match hit {
        EntityId::Wire(uid) => app.analysis.wire_to_net.get(&uid).copied(),
        EntityId::Via(uid) => app.analysis.via_to_net.get(&uid).copied(),
        EntityId::Component(uid) => {
            let comp = app.project.components.iter().find(|c| c.uid == uid)?;
            let def = app.resolve_component_def(comp)?;
            let closest = comp.world_pins(def).into_iter().min_by(|a, b| {
                a.2.distance_um(click_world)
                    .total_cmp(&b.2.distance_um(click_world))
            })?;
            app.analysis.pin_to_net.get(&(uid, closest.0)).copied()
        }
        _ => None,
    }
}

// =========================================================================
// 右クリックコンテキストメニュー (KiCadベース表記)
// =========================================================================

fn show_canvas_context_menu(
    app: &mut NihiPerfCadApp,
    ui: &mut Ui,
    holes: &[Coord],
    raw_world: Option<Coord>,
    snapped_world: Option<Coord>,
) {
    let lang = app.settings.language;
    let kb = app.settings.keybindings.clone();
    if !app.selection.is_empty() {
        // 選択中の部品・配線に対する「自由配置モード（有効 / 無効）」トグルを最優先表示
        let mut has_comp_or_wire = false;
        let mut any_free = false;
        let mut any_locked = false;
        for id in &app.selection {
            match id {
                EntityId::Component(uid) => {
                    if let Some(c) = app.project.components.iter().find(|c| c.uid == *uid) {
                        has_comp_or_wire = true;
                        if c.free_placement {
                            any_free = true;
                        } else {
                            any_locked = true;
                        }
                    }
                }
                EntityId::Wire(uid) => {
                    if let Some(w) = app.project.wires.iter().find(|w| w.uid == *uid) {
                        has_comp_or_wire = true;
                        if w.free_placement {
                            any_free = true;
                        } else {
                            any_locked = true;
                        }
                    }
                }
                _ => {}
            }
        }
        if has_comp_or_wire {
            if any_locked && ui.button(tr(lang, "ctx.free_placement_enable")).clicked() {
                app.set_free_placement_for_selection(true);
                ui.close_menu();
            }
            if any_free && ui.button(tr(lang, "ctx.free_placement_disable")).clicked() {
                app.set_free_placement_for_selection(false);
                ui.close_menu();
            }
            ui.separator();
        }

        if ui
            .button(format!("{} ({})", tr(lang, "edit.rotate_cw"), kb.rotate_cw))
            .clicked()
        {
            app.rotate_action(true);
            ui.close_menu();
        }
        if ui
            .button(format!(
                "{} ({})",
                tr(lang, "edit.side_top"),
                kb.set_side_top
            ))
            .clicked()
        {
            app.set_side_action(Side::Top);
            ui.close_menu();
        }
        if ui
            .button(format!(
                "{} ({})",
                tr(lang, "edit.side_bottom"),
                kb.set_side_bottom
            ))
            .clicked()
        {
            app.set_side_action(Side::Bottom);
            ui.close_menu();
        }
        if ui
            .button(format!("{} ({})", tr(lang, "edit.mirror_x"), kb.mirror_x))
            .clicked()
        {
            app.mirror_x_action();
            ui.close_menu();
        }
        ui.separator();
        if ui
            .button(format!("{} ({})", tr(lang, "tool.move"), kb.move_mode))
            .clicked()
        {
            app.start_move_mode(false);
            ui.close_menu();
        }
        if ui
            .button(format!("{} ({})", tr(lang, "tool.drag"), kb.drag_mode))
            .clicked()
        {
            app.start_move_mode(true);
            ui.close_menu();
        }
        if ui
            .button(format!("{} ({})", tr(lang, "edit.duplicate"), kb.duplicate))
            .clicked()
        {
            app.start_duplicate_mode();
            ui.close_menu();
        }
        if ui.button(tr(lang, "edit.copy")).clicked() {
            app.copy_selection_to_clipboard();
            ui.close_menu();
        }
        ui.separator();
        if let Some(net_idx) = app.highlighted_net
            && ui.button(tr(lang, "ctx.select_net_wires")).clicked()
        {
            app.select_wires_of_net(net_idx);
            ui.close_menu();
        }
        let single_wire = app.selection.iter().find_map(|id| match id {
            EntityId::Wire(u) if app.selection.len() == 1 => Some(*u),
            _ => None,
        });
        if let (Some(w_uid), Some(rw)) = (single_wire, raw_world)
            && ui.button(tr(lang, "ctx.add_wire_vertex")).clicked()
        {
            let is_free = app
                .project
                .wires
                .iter()
                .find(|w| w.uid == w_uid)
                .is_some_and(|w| w.free_placement);
            let pt_opt = if is_free {
                snapped_world
            } else {
                BoardDef::nearest_hole(rw, holes)
            };
            if let Some(pt) = pt_opt {
                app.history
                    .execute(&mut app.project, "配線頂点を追加", |p| {
                        if let Some(w) = p.wires.iter_mut().find(|w| w.uid == w_uid)
                            && w.points.len() >= 2
                        {
                            let mut best_i = 1;
                            let mut best_d = f64::INFINITY;
                            for (idx, seg) in w.points.windows(2).enumerate() {
                                let d = point_to_segment_dist(pt, seg[0], seg[1]);
                                if d < best_d {
                                    best_d = d;
                                    best_i = idx + 1;
                                }
                            }
                            w.points.insert(best_i, pt);
                        }
                    });
                app.mark_modified();
            }
            ui.close_menu();
        }
        ui.separator();
        if ui.button(tr(lang, "edit.delete_selected")).clicked() {
            app.delete_selection_filtered(DeleteFilter::All);
            ui.close_menu();
        }
        if ui.button(tr(lang, "edit.delete_wires_only")).clicked() {
            app.delete_selection_filtered(DeleteFilter::WiresOnly);
            ui.close_menu();
        }
        if ui.button(tr(lang, "edit.delete_comps_only")).clicked() {
            app.delete_selection_filtered(DeleteFilter::ComponentsOnly);
            ui.close_menu();
        }
    } else {
        if ui
            .button(format!("{} ({})", tr(lang, "ctx.start_wire"), kb.wire_mode))
            .clicked()
        {
            app.start_wire_mode();
            ui.close_menu();
        }
        if ui
            .button(format!(
                "{} ({})",
                tr(lang, "ctx.start_delete"),
                kb.delete_mode
            ))
            .clicked()
        {
            app.tool = EditorTool::Delete;
            ui.close_menu();
        }
        if !app.clipboard.is_empty() && ui.button(tr(lang, "ctx.paste_here")).clicked() {
            app.start_paste_mode();
            ui.close_menu();
        }
        if ui
            .button(format!(
                "{} ({})",
                tr(lang, "view.toggle_board_view"),
                kb.toggle_board_view
            ))
            .clicked()
        {
            app.toggle_board_view();
            ui.close_menu();
        }
        if ui
            .button(format!(
                "{} ({} / Space)",
                tr(lang, "view.fit_view"),
                kb.fit_view
            ))
            .clicked()
        {
            app.needs_initial_fit = true;
            ui.close_menu();
        }
    }
}

// =========================================================================
// ツール別 LTspice風 カスタムカーソルアイコン描画
// =========================================================================

fn draw_tool_cursor_icon(
    app: &NihiPerfCadApp,
    painter: &Painter,
    pos: Pos2,
    hovering_target: bool,
) {
    // 選択ツール時はシステムカーソルのみ（クリーン表示）
    if matches!(app.tool, EditorTool::Select) {
        return;
    }

    let origin = pos + Vec2::new(16.0, 18.0);
    let outline_bg = Color32::from_rgba_unmultiplied(15, 23, 42, 220);

    match &app.tool {
        EditorTool::Delete => {
            // LTspice風 ハサミアイコン（未選択でも即表示！ホバー対象ありで刃が少し閉じる＆赤強調）
            let open_angle = if hovering_target { 0.16_f32 } else { 0.42_f32 };
            let pivot = origin + Vec2::new(4.0, 0.0);
            let blade_len = 13.0_f32;
            let handle_len = 9.0_f32;

            let dir1 = Vec2::new(open_angle.cos(), -open_angle.sin());
            let dir2 = Vec2::new(open_angle.cos(), open_angle.sin());

            let tip1 = pivot + dir1 * blade_len;
            let tip2 = pivot + dir2 * blade_len;
            let h1 = pivot - dir1 * handle_len;
            let h2 = pivot - dir2 * handle_len;

            // 外周影で背景問わずくっきり見せる
            painter.line_segment([h1, tip1], Stroke::new(4.2_f32, outline_bg));
            painter.line_segment([h2, tip2], Stroke::new(4.2_f32, outline_bg));
            let blade_col = if hovering_target {
                Color32::from_rgb(254, 202, 202)
            } else {
                Color32::from_rgb(226, 232, 240)
            };
            painter.line_segment([pivot, tip1], Stroke::new(2.2_f32, blade_col));
            painter.line_segment([pivot, tip2], Stroke::new(2.2_f32, blade_col));

            // 持ち手リング（赤）
            let ring_col = if hovering_target {
                Color32::from_rgb(255, 55, 55)
            } else {
                Color32::from_rgb(239, 68, 68)
            };
            painter.circle_stroke(h1, 4.3, Stroke::new(3.2_f32, outline_bg));
            painter.circle_stroke(h2, 4.3, Stroke::new(3.2_f32, outline_bg));
            painter.circle_stroke(h1, 4.3, Stroke::new(2.0_f32, ring_col));
            painter.circle_stroke(h2, 4.3, Stroke::new(2.0_f32, ring_col));
            painter.circle_filled(pivot, 2.2, Color32::from_rgb(250, 204, 21));
        }

        EditorTool::Wire { .. } => {
            // 配線ペン先＋現在の面・線種カラーバッジ
            let wire_col = rgba_to_color32(
                app.settings
                    .wire_colors
                    .color_for(app.active_wire_side, app.active_wire_kind),
            );
            let p0 = origin + Vec2::new(-4.0, 4.0);
            let p1 = origin + Vec2::new(6.0, -6.0);
            painter.line_segment([p0, p1], Stroke::new(5.0_f32, outline_bg));
            painter.line_segment([p0, p1], Stroke::new(2.6_f32, wire_col));
            painter.circle_filled(p0, 3.0, Color32::WHITE);
            painter.circle_filled(p0, 1.8, wire_col);

            let badge = format!(
                "{}・{}",
                match app.active_wire_side {
                    Side::Top => "表",
                    Side::Bottom => "裏",
                },
                match app.active_wire_kind {
                    WireKind::Tinned => "スズ",
                    WireKind::Enamel => "エナメル",
                    WireKind::Jumper => "ジャンパ",
                }
            );
            draw_cursor_badge(painter, origin + Vec2::new(10.0, 4.0), &badge, wire_col);
        }

        EditorTool::Move { .. } => {
            // LTspice風「開いた手」アイコン（配線切離移動）
            draw_hand_icon(painter, origin, false);
            draw_cursor_badge(
                painter,
                origin + Vec2::new(14.0, 4.0),
                "移動",
                Color32::from_rgb(56, 189, 248),
            );
        }

        EditorTool::Drag { .. } => {
            // LTspice風「握った手（こぶし）」＋追従配線ラインアイコン
            let c = origin;
            painter.line_segment(
                [c + Vec2::new(-10.0, 6.0), c + Vec2::new(0.0, 0.0)],
                Stroke::new(3.6_f32, outline_bg),
            );
            painter.line_segment(
                [c + Vec2::new(-10.0, 6.0), c + Vec2::new(0.0, 0.0)],
                Stroke::new(1.8_f32, Color32::from_rgb(250, 204, 21)),
            );
            draw_hand_icon(painter, origin, true);
            draw_cursor_badge(
                painter,
                origin + Vec2::new(14.0, 4.0),
                "ドラッグ",
                Color32::from_rgb(250, 204, 21),
            );
        }

        EditorTool::Duplicate { .. } => {
            // コピー用 2枚カード＋緑プラス
            let r1 = Rect::from_min_size(origin + Vec2::new(-3.0, -5.0), Vec2::new(9.0, 11.0));
            let r2 = r1.translate(Vec2::new(4.0, 3.0));
            painter.rect(
                r1,
                CornerRadius::same(1),
                Color32::from_rgb(203, 213, 225),
                Stroke::new(1.2_f32, outline_bg),
                StrokeKind::Outside,
            );
            painter.rect(
                r2,
                CornerRadius::same(1),
                Color32::WHITE,
                Stroke::new(1.2_f32, outline_bg),
                StrokeKind::Outside,
            );
            let pc = r2.max;
            painter.circle_filled(pc, 4.5, Color32::from_rgb(34, 197, 94));
            painter.line_segment(
                [pc - Vec2::new(2.5, 0.0), pc + Vec2::new(2.5, 0.0)],
                Stroke::new(1.5_f32, Color32::WHITE),
            );
            painter.line_segment(
                [pc - Vec2::new(0.0, 2.5), pc + Vec2::new(0.0, 2.5)],
                Stroke::new(1.5_f32, Color32::WHITE),
            );
        }

        EditorTool::PlaceComponent {
            side,
            rotation,
            param_rows,
            param_cols,
            ..
        } => {
            // ICチップ小アイコン＋面/角度/ピン数バッジ
            let r = Rect::from_center_size(origin, Vec2::new(10.0, 12.0));
            painter.rect(
                r,
                CornerRadius::same(2),
                Color32::from_rgb(30, 41, 59),
                Stroke::new(1.4_f32, Color32::from_rgb(226, 232, 240)),
                StrokeKind::Outside,
            );
            for dy in [-3.5_f32, 0.0, 3.5] {
                painter.line_segment(
                    [
                        Pos2::new(r.min.x - 3.0, r.center().y + dy),
                        Pos2::new(r.min.x, r.center().y + dy),
                    ],
                    Stroke::new(1.4_f32, Color32::from_rgb(245, 158, 11)),
                );
                painter.line_segment(
                    [
                        Pos2::new(r.max.x, r.center().y + dy),
                        Pos2::new(r.max.x + 3.0, r.center().y + dy),
                    ],
                    Stroke::new(1.4_f32, Color32::from_rgb(245, 158, 11)),
                );
            }
            let badge = if let (Some(pr), Some(pc)) = (param_rows, param_cols) {
                format!("{} {}° {}x{}", side.label_ja(), rotation.degrees(), pr, pc)
            } else {
                format!("{} {}°", side.label_ja(), rotation.degrees())
            };
            let accent = match side {
                Side::Top => Color32::from_rgb(56, 189, 248),
                Side::Bottom => Color32::from_rgb(245, 158, 11),
            };
            draw_cursor_badge(painter, origin + Vec2::new(10.0, 4.0), &badge, accent);
        }

        EditorTool::PlaceVia => {
            painter.circle(
                origin,
                6.0,
                Color32::from_rgb(203, 213, 225),
                Stroke::new(1.6_f32, outline_bg),
            );
            painter.circle_filled(origin, 2.5, outline_bg);
            draw_cursor_badge(
                painter,
                origin + Vec2::new(10.0, 4.0),
                "ビア",
                Color32::from_rgb(203, 213, 225),
            );
        }

        EditorTool::PlacePatternCut => {
            let r = 5.5_f32;
            painter.line_segment(
                [origin + Vec2::new(-r, -r), origin + Vec2::new(r, r)],
                Stroke::new(3.8_f32, outline_bg),
            );
            painter.line_segment(
                [origin + Vec2::new(-r, r), origin + Vec2::new(r, -r)],
                Stroke::new(3.8_f32, outline_bg),
            );
            let st = Stroke::new(2.2_f32, Color32::from_rgb(239, 68, 68));
            painter.line_segment([origin + Vec2::new(-r, -r), origin + Vec2::new(r, r)], st);
            painter.line_segment([origin + Vec2::new(-r, r), origin + Vec2::new(r, -r)], st);
            draw_cursor_badge(
                painter,
                origin + Vec2::new(10.0, 4.0),
                "カット",
                Color32::from_rgb(239, 68, 68),
            );
        }

        EditorTool::PlaceText => {
            let r = Rect::from_center_size(origin, Vec2::splat(14.0));
            painter.rect(
                r,
                CornerRadius::same(2),
                outline_bg,
                Stroke::new(1.2_f32, Color32::WHITE),
                StrokeKind::Outside,
            );
            painter.text(
                origin,
                Align2::CENTER_CENTER,
                "T",
                FontId::proportional(11.0),
                Color32::WHITE,
            );
        }

        EditorTool::Select => {}
    }
}

fn draw_hand_icon(painter: &Painter, center: Pos2, closed: bool) {
    let outline = Color32::from_rgb(15, 23, 42);
    let fill = Color32::from_rgb(248, 250, 252);
    if closed {
        // 握った手（こぶし）
        let palm = Rect::from_center_size(center + Vec2::new(0.0, 1.0), Vec2::new(11.0, 9.0));
        painter.rect(
            palm,
            CornerRadius::same(3),
            fill,
            Stroke::new(1.4_f32, outline),
            StrokeKind::Outside,
        );
        for dx in [-3.0_f32, 0.0, 3.0] {
            painter.line_segment(
                [
                    Pos2::new(center.x + dx, palm.min.y + 1.0),
                    Pos2::new(center.x + dx, palm.min.y + 4.0),
                ],
                Stroke::new(1.1_f32, outline),
            );
        }
    } else {
        // 開いた手（手のひら＋指）
        let palm = Rect::from_center_size(center + Vec2::new(0.0, 3.0), Vec2::new(10.0, 7.5));
        painter.rect(
            palm,
            CornerRadius::same(3),
            fill,
            Stroke::new(1.3_f32, outline),
            StrokeKind::Outside,
        );
        for (dx, len) in [(-4.0_f32, 5.5_f32), (-1.4, 7.0), (1.4, 7.0), (4.0, 5.5)] {
            let base = Pos2::new(center.x + dx, palm.min.y);
            let tip = Pos2::new(center.x + dx, palm.min.y - len);
            painter.line_segment([base, tip], Stroke::new(3.4_f32, outline));
            painter.line_segment([base, tip], Stroke::new(1.8_f32, fill));
        }
    }
}

fn draw_cursor_badge(painter: &Painter, pos: Pos2, text: &str, accent: Color32) {
    let galley =
        painter.layout_no_wrap(text.to_string(), FontId::proportional(10.5), Color32::WHITE);
    let r = Rect::from_min_size(pos, galley.size() + Vec2::new(8.0, 4.0));
    painter.rect(
        r,
        CornerRadius::same(3),
        Color32::from_rgba_unmultiplied(15, 23, 42, 225),
        Stroke::new(1.0_f32, accent),
        StrokeKind::Outside,
    );
    painter.galley(r.min + Vec2::new(4.0, 2.0), galley, Color32::WHITE);
}

fn draw_delete_hover_highlight(
    app: &NihiPerfCadApp,
    painter: &Painter,
    rect: Rect,
    board_bounds: RectUm,
    target: EntityId,
) {
    let red = Color32::from_rgb(255, 50, 50);
    match target {
        EntityId::Component(uid) => {
            if let Some(c) = app.project.components.iter().find(|c| c.uid == uid)
                && let Some(def) = app.resolve_component_def(c)
            {
                let b = c.world_bounds(def).expand(350);
                let p1 =
                    app.canvas
                        .world_to_screen(Coord::new(b.min_x, b.min_y), rect, board_bounds);
                let p2 =
                    app.canvas
                        .world_to_screen(Coord::new(b.max_x, b.max_y), rect, board_bounds);
                painter.rect(
                    Rect::from_two_pos(p1, p2),
                    CornerRadius::same(3),
                    Color32::from_rgba_unmultiplied(239, 68, 68, 42),
                    Stroke::new(2.2_f32, red),
                    StrokeKind::Outside,
                );
            }
        }
        EntityId::Wire(uid) => {
            if let Some(w) = app.project.wires.iter().find(|w| w.uid == uid) {
                let pts: Vec<Pos2> = w
                    .points
                    .iter()
                    .map(|p| app.canvas.world_to_screen(*p, rect, board_bounds))
                    .collect();
                if pts.len() >= 2 {
                    painter.add(Shape::line(pts, Stroke::new(7.5_f32, red)));
                }
            }
        }
        EntityId::Via(uid) => {
            if let Some(v) = app.project.vias.iter().find(|v| v.uid == uid) {
                let c = app.canvas.world_to_screen(v.pos, rect, board_bounds);
                painter.circle_stroke(c, 9.0, Stroke::new(2.2_f32, red));
            }
        }
        EntityId::PatternCut(uid) => {
            if let Some(pc) = app.project.pattern_cuts.iter().find(|p| p.uid == uid) {
                let c = app.canvas.world_to_screen(pc.pos, rect, board_bounds);
                painter.circle_stroke(c, 9.0, Stroke::new(2.2_f32, red));
            }
        }
        EntityId::Text(uid) => {
            if let Some(t) = app.project.texts.iter().find(|t| t.uid == uid) {
                let c = app.canvas.world_to_screen(t.pos, rect, board_bounds);
                painter.circle_stroke(c, 9.0, Stroke::new(2.2_f32, red));
            }
        }
    }
}

// =========================================================================
// 各レイヤー描画関数
// =========================================================================

fn draw_grid(
    painter: &Painter,
    rect: Rect,
    view: &CanvasView,
    board: &BoardDef,
    board_bounds: RectUm,
    palette: &CanvasPalette,
) {
    let step_x = board.pitch_x_um.max(500) as f64;
    let step_y = board.pitch_y_um.max(500) as f64;
    let px_step = step_x * view.px_per_um;
    if px_step < 5.0 {
        return;
    }

    let origin = board.grid_origin();
    let tl = view.screen_to_world(rect.min, rect, board_bounds);
    let br = view.screen_to_world(rect.max, rect, board_bounds);
    let min_x = tl.x.min(br.x);
    let max_x = tl.x.max(br.x);
    let min_y = tl.y.min(br.y);
    let max_y = tl.y.max(br.y);

    let start_ix = ((min_x - origin.x) as f64 / step_x).floor() as i32;
    let end_ix = ((max_x - origin.x) as f64 / step_x).ceil() as i32;
    let start_iy = ((min_y - origin.y) as f64 / step_y).floor() as i32;
    let end_iy = ((max_y - origin.y) as f64 / step_y).ceil() as i32;

    if (end_ix - start_ix) > 400 || (end_iy - start_iy) > 400 {
        return;
    }

    for ix in start_ix..=end_ix {
        let wx = origin.x + ix * (step_x as i32);
        let p = view.world_to_screen(Coord::new(wx, 0), rect, board_bounds);
        let col = if ix % 5 == 0 {
            palette.grid_major
        } else {
            palette.grid_minor
        };
        painter.line_segment(
            [Pos2::new(p.x, rect.min.y), Pos2::new(p.x, rect.max.y)],
            Stroke::new(1.0_f32, col),
        );
    }
    for iy in start_iy..=end_iy {
        let wy = origin.y + iy * (step_y as i32);
        let p = view.world_to_screen(Coord::new(0, wy), rect, board_bounds);
        let col = if iy % 5 == 0 {
            palette.grid_major
        } else {
            palette.grid_minor
        };
        painter.line_segment(
            [Pos2::new(rect.min.x, p.y), Pos2::new(rect.max.x, p.y)],
            Stroke::new(1.0_f32, col),
        );
    }
}

fn draw_board_base(
    painter: &Painter,
    rect: Rect,
    view: &CanvasView,
    board: &BoardDef,
    board_bounds: RectUm,
    palette: &CanvasPalette,
) {
    let fill = rgba_to_color32(board.board_color);
    let border = Stroke::new(1.6_f32, palette.board_border);

    match &board.outline {
        BoardOutline::Rect {
            width_um,
            height_um,
            corner_radius_um,
        } => {
            let p1 = view.world_to_screen(Coord::new(0, 0), rect, board_bounds);
            let p2 = view.world_to_screen(Coord::new(*width_um, *height_um), rect, board_bounds);
            let br = Rect::from_two_pos(p1, p2);
            let rounding = view.scale_um(*corner_radius_um).clamp(0.0, 16.0);
            painter.rect_filled(
                br.translate(Vec2::new(5.0, 6.0)),
                rounding,
                palette.board_shadow,
            );
            painter.rect(br, rounding, fill, border, StrokeKind::Outside);
        }
        BoardOutline::Circle {
            center,
            diameter_um,
        } => {
            let c = view.world_to_screen(*center, rect, board_bounds);
            let r = view.scale_um(*diameter_um / 2);
            painter.circle_filled(c + Vec2::new(5.0, 6.0), r, palette.board_shadow);
            painter.circle(c, r, fill, border);
        }
        BoardOutline::Polygon { points } => {
            let pts: Vec<Pos2> = points
                .iter()
                .map(|p| view.world_to_screen(*p, rect, board_bounds))
                .collect();
            if pts.len() >= 3 {
                painter.add(Shape::convex_polygon(pts, fill, border));
            }
        }
    }

    for mh in &board.mounting_holes {
        let c = view.world_to_screen(mh.pos, rect, board_bounds);
        let r = view.scale_um(mh.diameter_um / 2).max(2.0);
        painter.circle(
            c,
            r,
            palette.background,
            Stroke::new(1.2_f32, palette.board_border),
        );
    }
}

fn draw_rulers(
    painter: &Painter,
    rect: Rect,
    view: &CanvasView,
    board: &BoardDef,
    board_bounds: RectUm,
    palette: &CanvasPalette,
) {
    let Some(grid) = board.hole_grids.first() else {
        return;
    };
    let pitch_px = view.scale_um(grid.pitch_x_um);
    if pitch_px < 6.0 {
        return;
    }
    let step = if pitch_px >= 18.0 {
        1
    } else if pitch_px >= 10.0 {
        2
    } else {
        5
    };
    let font = FontId::monospace((pitch_px * 0.45).clamp(9.0, 13.0));
    let top_y =
        view.world_to_screen(
            Coord::new(board_bounds.min_x, board_bounds.min_y),
            rect,
            board_bounds,
        )
        .y - 12.0;
    let left_x =
        view.world_to_screen(
            Coord::new(
                if view.mirror_horizontal {
                    board_bounds.max_x
                } else {
                    board_bounds.min_x
                },
                board_bounds.min_y,
            ),
            rect,
            board_bounds,
        )
        .x - 14.0;

    for c in (0..grid.cols).step_by(step) {
        let pos = Coord::new(
            grid.origin_x_um + (c as i32) * grid.pitch_x_um,
            grid.origin_y_um,
        );
        let sp = view.world_to_screen(pos, rect, board_bounds);
        painter.text(
            Pos2::new(sp.x, top_y),
            Align2::CENTER_CENTER,
            col_index_to_letters(c),
            font.clone(),
            palette.ruler_text,
        );
    }

    for r in (0..grid.rows).step_by(step) {
        let pos = Coord::new(
            grid.origin_x_um,
            grid.origin_y_um + (r as i32) * grid.pitch_y_um,
        );
        let sp = view.world_to_screen(pos, rect, board_bounds);
        painter.text(
            Pos2::new(left_x, sp.y),
            Align2::RIGHT_CENTER,
            format!("{}", r + 1),
            font.clone(),
            palette.ruler_text,
        );
    }
}

fn draw_prewires(
    app: &NihiPerfCadApp,
    painter: &Painter,
    rect: Rect,
    board: &BoardDef,
    board_bounds: RectUm,
    palette: &CanvasPalette,
) {
    let hl_net = app.highlighted_net;
    for (idx, pw) in board.prewires.iter().enumerate() {
        if pw.points.len() < 2 {
            continue;
        }
        let is_hl = hl_net
            .and_then(|n| app.analysis.nets.get(n))
            .is_some_and(|net| net.prewire_indices.contains(&idx));
        let alpha = if pw.side == app.canvas.view_side || is_hl {
            0.85
        } else {
            0.32
        };
        let col = if is_hl {
            rgba_to_color32(app.settings.wire_colors.net_highlight)
        } else {
            let [r, g, b, _] = palette.prewire_copper.to_srgba_unmultiplied();
            Color32::from_rgba_unmultiplied(r, g, b, (alpha * 255.0) as u8)
        };
        let width = app.canvas.scale_um(pw.width_um).max(2.0);
        let pts: Vec<Pos2> = pw
            .points
            .iter()
            .map(|p| app.canvas.world_to_screen(*p, rect, board_bounds))
            .collect();
        painter.add(Shape::line(pts, Stroke::new(width, col)));
    }
}

fn draw_board_holes(
    painter: &Painter,
    rect: Rect,
    view: &CanvasView,
    board: &BoardDef,
    board_bounds: RectUm,
    palette: &CanvasPalette,
) {
    let holes = board.resolved_holes();
    for h in holes {
        let c = view.world_to_screen(h.pos, rect, board_bounds);
        if !rect.expand(24.0).contains(c) {
            continue;
        }
        let pad_r = view.scale_um(h.pad_diameter_um / 2).max(1.8);
        let hole_r = view.scale_um(h.hole_diameter_um / 2).max(0.9);
        painter.circle(
            c,
            pad_r,
            palette.pad_copper,
            Stroke::new(0.8_f32, palette.pad_stroke),
        );
        painter.circle_filled(c, hole_r, palette.hole_fill);
    }
}

fn draw_pattern_cuts(app: &NihiPerfCadApp, painter: &Painter, rect: Rect, board_bounds: RectUm) {
    for pc in &app.project.pattern_cuts {
        let c = app.canvas.world_to_screen(pc.pos, rect, board_bounds);
        let r = app.canvas.scale_um(pc.size_um / 2).max(4.5);
        let selected = app.selection.contains(&EntityId::PatternCut(pc.uid));
        let col = if selected {
            rgba_to_color32(app.settings.wire_colors.selection)
        } else {
            Color32::from_rgb(239, 68, 68)
        };
        let stroke = Stroke::new(2.2_f32, col);
        painter.line_segment([c + Vec2::new(-r, -r), c + Vec2::new(r, r)], stroke);
        painter.line_segment([c + Vec2::new(-r, r), c + Vec2::new(r, -r)], stroke);
    }
}

fn draw_ratsnest(app: &NihiPerfCadApp, painter: &Painter, rect: Rect, board_bounds: RectUm) {
    let col = rgba_to_color32(app.settings.wire_colors.ratsnest);
    for line in &app.analysis.ratsnest {
        let a = app.canvas.world_to_screen(line.from, rect, board_bounds);
        let b = app.canvas.world_to_screen(line.to, rect, board_bounds);
        draw_dashed_segment(painter, a, b, 6.0, 4.0, Stroke::new(1.4_f32, col));
    }
}

fn draw_wires(app: &NihiPerfCadApp, painter: &Painter, rect: Rect, board_bounds: RectUm) {
    let sides = [app.canvas.view_side.flip(), app.canvas.view_side];
    for side in sides {
        let visible = match side {
            Side::Top => app.layers.top_wires,
            Side::Bottom => app.layers.bottom_wires,
        };
        if !visible {
            continue;
        }
        let is_active_side = side == app.canvas.view_side;
        for wire in app.project.wires.iter().filter(|w| w.side == side) {
            if wire.points.len() < 2 {
                continue;
            }
            let is_selected = app.selection.contains(&EntityId::Wire(wire.uid));
            let is_net_hl = app
                .highlighted_net
                .is_some_and(|hl| app.analysis.wire_to_net.get(&wire.uid) == Some(&hl));
            // 非アクティブ面の配線は選択中であっても透過表示し，B/F切替直後から表裏を直感的に識別可能にする
            let alpha = if is_active_side || is_net_hl {
                1.0
            } else {
                app.settings.inactive_side_opacity.clamp(0.18, 0.55)
            };
            let base_rgba = wire
                .color_override
                .unwrap_or_else(|| app.settings.wire_colors.color_for(wire.side, wire.kind));
            let col = with_alpha_scale(base_rgba, alpha);
            let width_px = match wire.kind {
                WireKind::Tinned => app.canvas.scale_um(wire.width_um).max(2.6),
                WireKind::Enamel => (app.canvas.scale_um(wire.width_um) * 0.72).max(2.0),
                WireKind::Jumper => (app.canvas.scale_um(wire.width_um) * 1.25).max(3.8),
            };

            let pts: Vec<Pos2> = wire
                .points
                .iter()
                .map(|p| app.canvas.world_to_screen(*p, rect, board_bounds))
                .collect();

            if is_selected || is_net_hl {
                let halo_rgba = if is_selected {
                    app.settings.wire_colors.selection
                } else {
                    app.settings.wire_colors.net_highlight
                };
                let halo_col = if is_active_side || is_net_hl {
                    rgba_to_color32(halo_rgba)
                } else {
                    with_alpha_scale(halo_rgba, 0.52)
                };
                painter.add(Shape::line(
                    pts.clone(),
                    Stroke::new(width_px + 4.5, halo_col),
                ));
            }

            draw_styled_wire(painter, &pts, wire.kind, width_px, col);

            if is_selected {
                for &p in &pts {
                    let hr = Rect::from_center_size(p, Vec2::splat(8.0));
                    painter.rect(
                        hr,
                        CornerRadius::same(1),
                        Color32::WHITE,
                        Stroke::new(1.4_f32, Color32::from_rgb(2, 132, 199)),
                        StrokeKind::Outside,
                    );
                }
            }
        }
    }
}

pub fn draw_styled_wire(
    painter: &Painter,
    pts: &[Pos2],
    kind: WireKind,
    width_px: f32,
    col: Color32,
) {
    match kind {
        WireKind::Tinned => {
            painter.add(Shape::line(pts.to_vec(), Stroke::new(width_px, col)));
            let core =
                Color32::from_rgba_unmultiplied(255, 255, 255, (col.a() as f32 * 0.38) as u8);
            painter.add(Shape::line(
                pts.to_vec(),
                Stroke::new((width_px * 0.28).max(0.8), core),
            ));
        }
        WireKind::Enamel => {
            let under = Color32::from_rgba_unmultiplied(
                col.r(),
                col.g(),
                col.b(),
                (col.a() as f32 * 0.45) as u8,
            );
            painter.add(Shape::line(
                pts.to_vec(),
                Stroke::new(width_px * 0.9, under),
            ));
            for seg in pts.windows(2) {
                draw_dashed_segment(
                    painter,
                    seg[0],
                    seg[1],
                    7.0,
                    4.0,
                    Stroke::new(width_px, col),
                );
            }
        }
        WireKind::Jumper => {
            let outline =
                Color32::from_rgba_unmultiplied(15, 23, 42, (col.a() as f32 * 0.65) as u8);
            painter.add(Shape::line(
                pts.to_vec(),
                Stroke::new(width_px + 1.8, outline),
            ));
            painter.add(Shape::line(pts.to_vec(), Stroke::new(width_px, col)));
        }
    }

    if let (Some(&first), Some(&last)) = (pts.first(), pts.last()) {
        let cap_r = (width_px * 0.65).max(2.6);
        painter.circle_filled(first, cap_r, col);
        painter.circle_filled(last, cap_r, col);
    }
}

fn draw_vias(app: &NihiPerfCadApp, painter: &Painter, rect: Rect, board_bounds: RectUm) {
    for via in &app.project.vias {
        let c = app.canvas.world_to_screen(via.pos, rect, board_bounds);
        let pad_r = app.canvas.scale_um(via.pad_um / 2).max(3.0);
        let hole_r = app.canvas.scale_um(via.drill_um / 2).max(1.4);
        let selected = app.selection.contains(&EntityId::Via(via.uid));
        let net_hl = app
            .highlighted_net
            .is_some_and(|hl| app.analysis.via_to_net.get(&via.uid) == Some(&hl));
        if selected || net_hl {
            let hc = if selected {
                rgba_to_color32(app.settings.wire_colors.selection)
            } else {
                rgba_to_color32(app.settings.wire_colors.net_highlight)
            };
            painter.circle_stroke(c, pad_r + 3.0, Stroke::new(2.2_f32, hc));
        }
        painter.circle(
            c,
            pad_r,
            Color32::from_rgb(203, 213, 225),
            Stroke::new(1.2_f32, Color32::from_rgb(30, 41, 59)),
        );
        painter.circle_filled(c, hole_r, Color32::from_rgb(15, 23, 42));
    }
}

fn draw_components(
    app: &mut NihiPerfCadApp,
    ctx: &Context,
    painter: &Painter,
    rect: Rect,
    board_bounds: RectUm,
    palette: &CanvasPalette,
    pointer_pos: Option<Pos2>,
) {
    let sides = [app.canvas.view_side.flip(), app.canvas.view_side];
    let comp_ids_with_idx: Vec<(usize, Side, String)> = app
        .project
        .components
        .iter()
        .enumerate()
        .map(|(i, c)| (i, c.side, c.component_id.clone()))
        .collect();

    for side in sides {
        let visible = match side {
            Side::Top => app.layers.top_components,
            Side::Bottom => app.layers.bottom_components,
        };
        if !visible {
            continue;
        }
        let is_active_side = side == app.canvas.view_side;

        for &(idx, c_side, ref cid) in &comp_ids_with_idx {
            if c_side != side {
                continue;
            }
            let tex = if app.layers.top_images_3d {
                app.get_component_texture(ctx, cid)
            } else {
                None
            };
            let comp = &app.project.components[idx];
            let Some(def) = app.resolve_component_def(comp) else {
                continue;
            };
            let selected = app.selection.contains(&EntityId::Component(comp.uid));
            // 非アクティブ面の部品は選択中でも即座に透過表示（B/F 押下直後に裏面化を視認できるようにする）
            let alpha = if is_active_side {
                0.96
            } else {
                app.settings.inactive_side_opacity.clamp(0.18, 0.55)
            };
            draw_single_component(
                app,
                painter,
                rect,
                board_bounds,
                comp,
                def,
                tex.as_ref(),
                alpha,
                selected,
                palette,
                pointer_pos,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_single_component(
    app: &NihiPerfCadApp,
    painter: &Painter,
    rect: Rect,
    board_bounds: RectUm,
    comp: &PlacedComponent,
    base_def: &ComponentDef,
    top_tex: Option<&egui::TextureHandle>,
    alpha: f32,
    selected: bool,
    palette: &CanvasPalette,
    pointer_pos: Option<Pos2>,
) {
    let view = &app.canvas;
    let eff = comp.effective_def(base_def);
    let def = eff.as_ref();
    let on_other_side = comp.side != view.view_side;

    if let Some(tex) = top_tex {
        let b = comp.world_bounds(def);
        let p1 = view.world_to_screen(Coord::new(b.min_x, b.min_y), rect, board_bounds);
        let p2 = view.world_to_screen(Coord::new(b.max_x, b.max_y), rect, board_bounds);
        let img_rect = Rect::from_two_pos(p1, p2);
        let tint = Color32::from_rgba_unmultiplied(255, 255, 255, (alpha * 230.0) as u8);
        painter.image(
            tex.id(),
            img_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            tint,
        );
    }

    if def.variable_span
        && let Some(end) = comp.span_end
    {
        let p1 = view.world_to_screen(comp.pos, rect, board_bounds);
        let p2 = view.world_to_screen(end, rect, board_bounds);
        let lead_col = with_alpha_scale([210, 218, 228, 255], alpha);
        painter.line_segment([p1, p2], Stroke::new(view.scale_um(550).max(2.0), lead_col));

        let dir = p2 - p1;
        let len = dir.length().max(1.0);
        let ux = dir / len;
        let uy = Vec2::new(-ux.y, ux.x);
        let mid = Pos2::new((p1.x + p2.x) * 0.5, (p1.y + p2.y) * 0.5);
        let half_l = (view.scale_um(def.span_body_length_um) * 0.5).min(len * 0.40);
        let half_w = (view.scale_um(def.span_body_width_um) * 0.5).max(3.5);

        let body_pts = vec![
            mid - ux * half_l - uy * half_w,
            mid + ux * half_l - uy * half_w,
            mid + ux * half_l + uy * half_w,
            mid - ux * half_l + uy * half_w,
        ];
        painter.add(Shape::convex_polygon(
            body_pts,
            with_alpha_scale(def.span_body_color, alpha),
            Stroke::new(1.2_f32, with_alpha_scale([20, 24, 34, 255], alpha)),
        ));

        if let Some(band_col) = def.polarity_band_color {
            let b0 = half_l * 0.42;
            let b1 = half_l * 0.78;
            let band_pts = vec![
                mid + ux * b0 - uy * half_w,
                mid + ux * b1 - uy * half_w,
                mid + ux * b1 + uy * half_w,
                mid + ux * b0 + uy * half_w,
            ];
            painter.add(Shape::convex_polygon(
                band_pts,
                with_alpha_scale(band_col, alpha),
                Stroke::NONE,
            ));
        }
    } else {
        for g in &def.graphics {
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
                    let pts: Vec<Pos2> = corners
                        .iter()
                        .map(|p| view.world_to_screen(*p, rect, board_bounds))
                        .collect();
                    let fill_c = fill
                        .map(|c| with_alpha_scale(c, alpha))
                        .unwrap_or(Color32::TRANSPARENT);
                    let st = stroke
                        .map(|c| {
                            Stroke::new(
                                view.scale_um(*stroke_width_um).max(1.0),
                                with_alpha_scale(c, alpha),
                            )
                        })
                        .unwrap_or(Stroke::NONE);
                    painter.add(Shape::convex_polygon(pts, fill_c, st));
                }
                GraphicPrimitive::Circle {
                    center,
                    radius_um,
                    fill,
                    stroke,
                    stroke_width_um,
                } => {
                    let c = view.world_to_screen(comp.local_to_world(*center), rect, board_bounds);
                    let r = view.scale_um(*radius_um).max(1.5);
                    let fill_c = fill
                        .map(|f| with_alpha_scale(f, alpha))
                        .unwrap_or(Color32::TRANSPARENT);
                    let st = stroke
                        .map(|s| {
                            Stroke::new(
                                view.scale_um(*stroke_width_um).max(1.0),
                                with_alpha_scale(s, alpha),
                            )
                        })
                        .unwrap_or(Stroke::NONE);
                    painter.circle(c, r, fill_c, st);
                }
                GraphicPrimitive::Line {
                    start,
                    end,
                    stroke,
                    stroke_width_um,
                } => {
                    let a = view.world_to_screen(comp.local_to_world(*start), rect, board_bounds);
                    let b = view.world_to_screen(comp.local_to_world(*end), rect, board_bounds);
                    painter.line_segment(
                        [a, b],
                        Stroke::new(
                            view.scale_um(*stroke_width_um).max(1.1),
                            with_alpha_scale(*stroke, alpha),
                        ),
                    );
                }
                GraphicPrimitive::Polyline {
                    points,
                    stroke,
                    stroke_width_um,
                    closed,
                    fill,
                } => {
                    let pts: Vec<Pos2> = points
                        .iter()
                        .map(|p| view.world_to_screen(comp.local_to_world(*p), rect, board_bounds))
                        .collect();
                    let st = Stroke::new(
                        view.scale_um(*stroke_width_um).max(1.1),
                        with_alpha_scale(*stroke, alpha),
                    );
                    if *closed && pts.len() >= 3 {
                        let fc = fill
                            .map(|f| with_alpha_scale(f, alpha))
                            .unwrap_or(Color32::TRANSPARENT);
                        painter.add(Shape::convex_polygon(pts, fc, st));
                    } else if pts.len() >= 2 {
                        painter.add(Shape::line(pts, st));
                    }
                }
                GraphicPrimitive::Text {
                    pos,
                    text,
                    size_um,
                    color,
                } => {
                    let p = view.world_to_screen(comp.local_to_world(*pos), rect, board_bounds);
                    let px = view.scale_um(*size_um).clamp(7.0, 22.0);
                    if px >= 7.5 {
                        painter.text(
                            p,
                            Align2::CENTER_CENTER,
                            text,
                            FontId::proportional(px),
                            with_alpha_scale(*color, alpha),
                        );
                    }
                }
            }
        }
    }

    // ピン描画
    let show_pin_names = view.scale_um(2540) >= 24.0;
    for (pin_num, pin_name, wpos) in comp.world_pins(def) {
        let p = view.world_to_screen(wpos, rect, board_bounds);
        let r = view.scale_um(580).clamp(2.4, 8.5);
        let pin_net_hl = app.highlighted_net.is_some_and(|hl| {
            app.analysis.pin_to_net.get(&(comp.uid, pin_num.clone())) == Some(&hl)
        });
        if pin_net_hl {
            painter.circle_stroke(
                p,
                r + 3.0,
                Stroke::new(
                    2.2_f32,
                    rgba_to_color32(app.settings.wire_colors.net_highlight),
                ),
            );
        }
        let pin_fill = if pin_num == "1" {
            with_alpha_scale([245, 158, 11, 255], alpha)
        } else {
            with_alpha_scale([226, 232, 240, 255], alpha)
        };
        painter.circle(
            p,
            r,
            pin_fill,
            Stroke::new(1.0_f32, with_alpha_scale([15, 23, 42, 255], alpha)),
        );
        if show_pin_names && !pin_name.is_empty() && pin_name != pin_num {
            painter.text(
                p + Vec2::new(0.0, -r - 5.0),
                Align2::CENTER_BOTTOM,
                pin_name,
                FontId::monospace(8.5),
                with_alpha_scale([226, 232, 240, 220], alpha),
            );
        }
    }

    // 選択枠＋リード部品の伸縮ドラッグハンドル
    if selected {
        let sel_col = rgba_to_color32(app.settings.wire_colors.selection);
        if def.variable_span
            && let Some(end) = comp.span_end
        {
            let p1 = view.world_to_screen(comp.pos, rect, board_bounds);
            let p2 = view.world_to_screen(end, rect, board_bounds);
            if on_other_side {
                draw_dashed_segment(painter, p1, p2, 5.0, 4.0, Stroke::new(1.6_f32, sel_col));
                let mid = Pos2::new((p1.x + p2.x) * 0.5, p1.y.min(p2.y) - 18.0);
                let side_tag = match comp.side {
                    Side::Top => "表実装",
                    Side::Bottom => "裏実装",
                };
                draw_cursor_badge(
                    painter,
                    mid,
                    side_tag,
                    if matches!(comp.side, Side::Bottom) {
                        Color32::from_rgb(245, 158, 11)
                    } else {
                        Color32::from_rgb(56, 189, 248)
                    },
                );
            } else {
                painter.line_segment([p1, p2], Stroke::new(1.4_f32, sel_col));
            }
            // 両端に伸縮用ドラッグハンドルを描画（ドラッグで自由伸縮！）
            for ep in [p1, p2] {
                let hovered = pointer_pos.is_some_and(|mp| mp.distance(ep) <= 12.0);
                let hr = if hovered { 7.2 } else { 5.8 };
                painter.circle(ep, hr, Color32::WHITE, Stroke::new(2.2_f32, sel_col));
            }
        } else {
            let b = comp.world_bounds(def).expand(350);
            let p1 = view.world_to_screen(Coord::new(b.min_x, b.min_y), rect, board_bounds);
            let p2 = view.world_to_screen(Coord::new(b.max_x, b.max_y), rect, board_bounds);
            let sel_rect = Rect::from_two_pos(p1, p2);
            if on_other_side {
                // 非アクティブ面の選択中は破線枠＋[裏実装]/[表実装]タグを表示し，透過状態と実装面を即座に判別可能にする
                let st = Stroke::new(1.9_f32, sel_col);
                let tl = sel_rect.min;
                let top_right = Pos2::new(sel_rect.max.x, sel_rect.min.y);
                let br = sel_rect.max;
                let bl = Pos2::new(sel_rect.min.x, sel_rect.max.y);
                draw_dashed_segment(painter, tl, top_right, 6.0, 4.0, st);
                draw_dashed_segment(painter, top_right, br, 6.0, 4.0, st);
                draw_dashed_segment(painter, br, bl, 6.0, 4.0, st);
                draw_dashed_segment(painter, bl, tl, 6.0, 4.0, st);

                let side_tag = match comp.side {
                    Side::Top => tr(app.settings.language, "canvas.tag_top"),
                    Side::Bottom => tr(app.settings.language, "canvas.tag_bottom"),
                };
                let full_tag = if comp.free_placement {
                    format!(
                        "{side_tag} / {}",
                        tr(app.settings.language, "canvas.tag_free")
                    )
                } else {
                    side_tag.to_string()
                };
                let accent = if matches!(comp.side, Side::Bottom) {
                    Color32::from_rgb(245, 158, 11)
                } else {
                    Color32::from_rgb(56, 189, 248)
                };
                draw_cursor_badge(
                    painter,
                    Pos2::new(
                        sel_rect.min.x,
                        (sel_rect.min.y - 18.0).max(rect.min.y + 4.0),
                    ),
                    &full_tag,
                    accent,
                );
            } else {
                painter.rect_stroke(
                    sel_rect,
                    CornerRadius::same(3),
                    Stroke::new(2.0_f32, sel_col),
                    StrokeKind::Outside,
                );
                if comp.free_placement {
                    draw_cursor_badge(
                        painter,
                        Pos2::new(
                            sel_rect.min.x,
                            (sel_rect.min.y - 18.0).max(rect.min.y + 4.0),
                        ),
                        tr(app.settings.language, "canvas.tag_free"),
                        Color32::from_rgb(168, 85, 247),
                    );
                }
            }
        }
    }

    // 参照記号・定数ラベル（非アクティブ面は控えめに透過させて表裏差を分かりやすくする）
    if app.layers.labels && comp.show_label {
        let center = comp.world_bounds(def).center().add(comp.label_offset);
        let lp = view.world_to_screen(center, rect, board_bounds);
        let text = if comp.value.is_empty() {
            comp.ref_des.clone()
        } else {
            format!("{} {}", comp.ref_des, comp.value)
        };
        let font_px = view.scale_um(1350).clamp(9.0, 15.0);
        if font_px >= 9.0 {
            let label_scale = if on_other_side { alpha.max(0.45) } else { 1.0 };
            let txt_col = with_alpha_scale(palette.label_text.to_srgba_unmultiplied(), label_scale);
            let bg_col = with_alpha_scale(palette.label_bg.to_srgba_unmultiplied(), label_scale);
            let galley = painter.layout_no_wrap(text, FontId::proportional(font_px), txt_col);
            let bg_rect = Rect::from_center_size(lp, galley.size() + Vec2::new(6.0, 2.0));
            painter.rect_filled(bg_rect, CornerRadius::same(2), bg_col);
            painter.galley(bg_rect.min + Vec2::new(3.0, 1.0), galley, txt_col);
        }
    }
}

fn draw_texts(app: &NihiPerfCadApp, painter: &Painter, rect: Rect, board_bounds: RectUm) {
    for t in &app.project.texts {
        let p = app.canvas.world_to_screen(t.pos, rect, board_bounds);
        let is_active = t.side == app.canvas.view_side;
        let selected = app.selection.contains(&EntityId::Text(t.uid));
        let alpha = if is_active {
            1.0
        } else {
            app.settings.inactive_side_opacity.clamp(0.18, 0.55)
        };
        let base = t.color_override.unwrap_or([248, 250, 252, 255]);
        let col = if selected {
            with_alpha_scale(app.settings.wire_colors.selection, alpha)
        } else {
            with_alpha_scale(base, alpha)
        };
        let sz = app.canvas.scale_um(t.size_um).clamp(10.0, 36.0);
        let galley = painter.layout_no_wrap(t.text.clone(), FontId::proportional(sz), col);
        let text_pos = Pos2::new(p.x, p.y - galley.size().y);
        if selected {
            let box_r = Rect::from_min_size(text_pos, galley.size()).expand(2.5);
            let sel_st = Stroke::new(1.4_f32, rgba_to_color32(app.settings.wire_colors.selection));
            if is_active {
                painter.rect_stroke(box_r, CornerRadius::same(2), sel_st, StrokeKind::Outside);
            } else {
                draw_dashed_segment(
                    painter,
                    box_r.min,
                    Pos2::new(box_r.max.x, box_r.min.y),
                    4.0,
                    3.0,
                    sel_st,
                );
                draw_dashed_segment(
                    painter,
                    Pos2::new(box_r.min.x, box_r.max.y),
                    box_r.max,
                    4.0,
                    3.0,
                    sel_st,
                );
            }
        }
        painter.galley(text_pos, galley, col);
    }
}

fn draw_drc_markers(app: &NihiPerfCadApp, painter: &Painter, rect: Rect, board_bounds: RectUm) {
    let err_col = rgba_to_color32(app.settings.wire_colors.drc_warning);
    let warn_col = Color32::from_rgb(245, 158, 11);
    for issue in &app.analysis.drc_issues {
        let c = app.canvas.world_to_screen(issue.pos, rect, board_bounds);
        let col = match issue.severity {
            DrcSeverity::Error => err_col,
            DrcSeverity::Warning => warn_col,
        };
        painter.circle(
            c,
            8.5,
            Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 60),
            Stroke::new(2.0_f32, col),
        );
        painter.text(
            c,
            Align2::CENTER_CENTER,
            "!",
            FontId::proportional(11.0),
            col,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_tool_overlays(
    app: &NihiPerfCadApp,
    painter: &Painter,
    rect: Rect,
    board: &BoardDef,
    board_bounds: RectUm,
    holes: &[Coord],
    raw_world: Option<Coord>,
    snapped_world: Option<Coord>,
    palette: &CanvasPalette,
) {
    let view = &app.canvas;
    let lang = app.settings.language;

    // リード端ドラッグ伸縮中のリアルタイム寸法表示
    if let Some(sdrag) = &app.span_drag
        && let Some(comp) = app
            .project
            .components
            .iter()
            .find(|c| c.uid == sdrag.comp_uid)
        && let Some(end) = comp.span_end
    {
        let dist_mm = comp.pos.distance_um(end) / 1000.0;
        let active_pt = if sdrag.drag_start_pin { comp.pos } else { end };
        let sp = view.world_to_screen(active_pt, rect, board_bounds);
        draw_cursor_badge(
            painter,
            sp + Vec2::new(12.0, -24.0),
            &format!("スパン: {:.2} mm ({:.1} ピッチ)", dist_mm, dist_mm / 2.54),
            palette.snap_cursor,
        );
    }

    if let (Some(start), Some(cur)) = (app.box_select_start, painter.ctx().pointer_latest_pos()) {
        let sel_r = Rect::from_two_pos(start, cur);
        painter.rect(
            sel_r,
            0.0,
            palette.box_select_fill,
            Stroke::new(1.2_f32, palette.box_select_stroke),
            StrokeKind::Outside,
        );
    }

    if let Some(sw) = snapped_world {
        let sc = view.world_to_screen(sw, rect, board_bounds);
        if rect.contains(sc) {
            let st = Stroke::new(1.1_f32, palette.snap_cursor);
            painter.line_segment([sc - Vec2::new(8.0, 0.0), sc + Vec2::new(8.0, 0.0)], st);
            painter.line_segment([sc - Vec2::new(0.0, 8.0), sc + Vec2::new(0.0, 8.0)], st);
        }
    }

    match &app.tool {
        EditorTool::PlaceComponent {
            component_id,
            side,
            rotation,
            mirrored,
            drag_span_start,
            param_rows,
            param_cols,
            free_placement,
            preset_ref,
            preset_value,
        } => {
            if let (Some(rw), Some(sw), Some(def)) = (
                raw_world,
                snapped_world,
                app.library.get_component(component_id),
            ) {
                let eff = def.materialize(*param_rows, *param_cols);
                let mut valid_on_holes = true;
                let (pos, span_end) = if def.variable_span {
                    let cur = if *free_placement {
                        sw
                    } else {
                        BoardDef::nearest_hole(rw, holes).unwrap_or(sw)
                    };
                    if let Some(st) = drag_span_start {
                        if !*free_placement && (!BoardDef::is_on_hole(cur, holes) || cur == *st) {
                            valid_on_holes = false;
                        }
                        (*st, Some(cur))
                    } else {
                        let desired_end =
                            cur.add(Coord::new(def.default_span_um, 0).rotate_cw(*rotation));
                        let end = if *free_placement {
                            desired_end
                        } else if let Some(h) =
                            BoardDef::nearest_hole(desired_end, holes).filter(|&h| h != cur)
                        {
                            h
                        } else {
                            valid_on_holes = false;
                            desired_end
                        };
                        (cur, Some(end))
                    }
                } else if *free_placement {
                    (sw, None)
                } else {
                    let probe = PlacedComponent {
                        uid: 0,
                        component_id: def.id.clone(),
                        ref_des: def.ref_prefix.clone(),
                        value: eff.default_value.clone(),
                        side: *side,
                        pos: sw,
                        rotation: *rotation,
                        mirrored: *mirrored,
                        span_end: None,
                        param_rows: *param_rows,
                        param_cols: *param_cols,
                        free_placement: false,
                        label_offset: Coord::ZERO,
                        show_label: false,
                        notes: String::new(),
                        snapshot: None,
                    };
                    if let Some(valid_p) = board.snap_component_pos_to_holes(&probe, def, rw, holes)
                    {
                        (valid_p, None)
                    } else {
                        valid_on_holes = false;
                        (sw, None)
                    }
                };
                let ghost = PlacedComponent {
                    uid: 0,
                    component_id: def.id.clone(),
                    ref_des: preset_ref.clone().unwrap_or_else(|| def.ref_prefix.clone()),
                    value: preset_value
                        .clone()
                        .unwrap_or_else(|| eff.default_value.clone()),
                    side: *side,
                    pos,
                    rotation: *rotation,
                    mirrored: *mirrored,
                    span_end,
                    param_rows: *param_rows,
                    param_cols: *param_cols,
                    free_placement: *free_placement,
                    label_offset: Coord::ZERO,
                    show_label: true,
                    notes: String::new(),
                    snapshot: None,
                };
                let ghost_alpha = if !valid_on_holes {
                    0.28
                } else if *side == view.view_side {
                    0.72
                } else {
                    0.34
                };
                draw_single_component(
                    app,
                    painter,
                    rect,
                    board_bounds,
                    &ghost,
                    def,
                    None,
                    ghost_alpha,
                    true,
                    palette,
                    None,
                );
                if !valid_on_holes {
                    let b = ghost.world_bounds(def).expand(300);
                    let p1 = view.world_to_screen(Coord::new(b.min_x, b.min_y), rect, board_bounds);
                    let p2 = view.world_to_screen(Coord::new(b.max_x, b.max_y), rect, board_bounds);
                    let r = Rect::from_two_pos(p1, p2);
                    painter.rect(
                        r,
                        CornerRadius::same(3),
                        Color32::from_rgba_unmultiplied(239, 68, 68, 48),
                        Stroke::new(2.0_f32, Color32::from_rgb(239, 68, 68)),
                        StrokeKind::Outside,
                    );
                    draw_cursor_badge(
                        painter,
                        Pos2::new(r.min.x, (r.min.y - 22.0).max(rect.min.y + 4.0)),
                        tr(lang, "canvas.blocked_holes"),
                        Color32::from_rgb(239, 68, 68),
                    );
                }
                if def.variable_span
                    && let Some(st) = drag_span_start
                {
                    let cur_end = span_end.unwrap_or(sw);
                    let dist_mm = st.distance_um(cur_end) / 1000.0;
                    let sp = view.world_to_screen(cur_end, rect, board_bounds);
                    draw_cursor_badge(
                        painter,
                        sp + Vec2::new(14.0, -24.0),
                        &format!("Span: {:.2} mm ({:.1}P)", dist_mm, dist_mm / 2.54),
                        palette.snap_cursor,
                    );
                }
            }
        }
        EditorTool::Wire { points } => {
            let mut preview_pts: Vec<Pos2> = points
                .iter()
                .map(|p| view.world_to_screen(*p, rect, board_bounds))
                .collect();
            if let (Some(rw), Some(sw)) = (raw_world, snapped_world) {
                let target_opt = if app.active_wire_free_placement {
                    let t = if let Some(&last) = points.last() {
                        board.snap_coord(
                            Project::constrain_wire_point(last, sw, app.angle_mode),
                            app.snap_mode,
                        )
                    } else {
                        sw
                    };
                    Some(t)
                } else {
                    BoardDef::snap_wire_point_to_hole(
                        rw,
                        points.last().copied(),
                        app.angle_mode,
                        holes,
                    )
                };
                if let Some(target) = target_opt {
                    let tp = view.world_to_screen(target, rect, board_bounds);
                    painter.circle_stroke(tp, 5.5, Stroke::new(1.5_f32, palette.snap_cursor));
                    preview_pts.push(tp);
                }
            }
            if preview_pts.len() >= 2 {
                let col = with_alpha_scale(
                    app.settings
                        .wire_colors
                        .color_for(app.active_wire_side, app.active_wire_kind),
                    0.85,
                );
                let width_px = view.scale_um(app.active_wire_width_um).max(2.6);
                draw_styled_wire(painter, &preview_pts, app.active_wire_kind, width_px, col);
            }
        }
        EditorTool::Duplicate { clipboard } => {
            if let Some(sw) = snapped_world {
                let delta = sw.sub(clipboard.anchor);
                for c in &clipboard.components {
                    let mut ghost = c.clone();
                    ghost.translate(delta);
                    if let Some(def) = app.resolve_component_def(&ghost) {
                        draw_single_component(
                            app,
                            painter,
                            rect,
                            board_bounds,
                            &ghost,
                            def,
                            None,
                            0.55,
                            true,
                            palette,
                            None,
                        );
                    }
                }
                for w in &clipboard.wires {
                    let pts: Vec<Pos2> = w
                        .points
                        .iter()
                        .map(|p| view.world_to_screen(p.add(delta), rect, board_bounds))
                        .collect();
                    if pts.len() >= 2 {
                        painter.add(Shape::line(
                            pts,
                            Stroke::new(
                                2.5_f32,
                                rgba_to_color32(app.settings.wire_colors.selection),
                            ),
                        ));
                    }
                }
            }
        }
        _ => {}
    }
}

fn draw_dashed_segment(
    painter: &Painter,
    a: Pos2,
    b: Pos2,
    dash_len: f32,
    gap_len: f32,
    stroke: Stroke,
) {
    let diff = b - a;
    let total = diff.length();
    if total < 0.5 {
        return;
    }
    let dir = diff / total;
    let mut dist = 0.0;
    while dist < total {
        let end = (dist + dash_len).min(total);
        painter.line_segment([a + dir * dist, a + dir * end], stroke);
        dist += dash_len + gap_len;
    }
}

pub fn draw_component_preview(ui: &mut Ui, def: &ComponentDef, size: Vec2) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(20, 26, 36));
    painter.rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0_f32, Color32::from_rgb(71, 85, 105)),
        StrokeKind::Outside,
    );

    let bounds = if def.variable_span {
        RectUm::new(
            -800,
            -(def.span_body_width_um / 2 + 1000),
            def.default_span_um + 800,
            def.span_body_width_um / 2 + 1000,
        )
    } else {
        def.local_bounds().expand(1200)
    };
    let w_um = (bounds.width() as f32).max(2540.0);
    let h_um = (bounds.height() as f32).max(2540.0);
    let scale = ((rect.width() - 16.0) / w_um).min((rect.height() - 16.0) / h_um);
    let cx = (bounds.min_x + bounds.max_x) as f32 * 0.5;
    let cy = (bounds.min_y + bounds.max_y) as f32 * 0.5;

    let to_scr = |c: Coord| -> Pos2 {
        Pos2::new(
            rect.center().x + (c.x as f32 - cx) * scale,
            rect.center().y + (c.y as f32 - cy) * scale,
        )
    };

    if def.variable_span {
        let p1 = to_scr(Coord::ZERO);
        let p2 = to_scr(Coord::new(def.default_span_um, 0));
        painter.line_segment([p1, p2], Stroke::new(2.0_f32, Color32::LIGHT_GRAY));
        let mid = Pos2::new((p1.x + p2.x) * 0.5, (p1.y + p2.y) * 0.5);
        let bw = (def.span_body_length_um as f32 * scale).min((p2.x - p1.x) * 0.78);
        let bh = (def.span_body_width_um as f32 * scale).max(6.0);
        let br = Rect::from_center_size(mid, Vec2::new(bw, bh));
        painter.rect(
            br,
            CornerRadius::same(2),
            rgba_to_color32(def.span_body_color),
            Stroke::new(1.0_f32, Color32::BLACK),
            StrokeKind::Outside,
        );
        if let Some(band) = def.polarity_band_color {
            let band_r = Rect::from_min_max(
                Pos2::new(br.max.x - bw * 0.28, br.min.y),
                Pos2::new(br.max.x - bw * 0.12, br.max.y),
            );
            painter.rect_filled(band_r, 0.0, rgba_to_color32(band));
        }
    } else {
        for g in &def.graphics {
            match g {
                GraphicPrimitive::Rect {
                    min,
                    max,
                    fill,
                    stroke,
                    ..
                } => {
                    let r = Rect::from_two_pos(to_scr(*min), to_scr(*max));
                    painter.rect(
                        r,
                        CornerRadius::same(1),
                        fill.map(rgba_to_color32).unwrap_or(Color32::TRANSPARENT),
                        stroke
                            .map(|c| Stroke::new(1.0_f32, rgba_to_color32(c)))
                            .unwrap_or(Stroke::NONE),
                        StrokeKind::Outside,
                    );
                }
                GraphicPrimitive::Circle {
                    center,
                    radius_um,
                    fill,
                    stroke,
                    ..
                } => {
                    painter.circle(
                        to_scr(*center),
                        (*radius_um as f32 * scale).max(2.0),
                        fill.map(rgba_to_color32).unwrap_or(Color32::TRANSPARENT),
                        stroke
                            .map(|c| Stroke::new(1.0_f32, rgba_to_color32(c)))
                            .unwrap_or(Stroke::NONE),
                    );
                }
                GraphicPrimitive::Line {
                    start, end, stroke, ..
                } => {
                    painter.line_segment(
                        [to_scr(*start), to_scr(*end)],
                        Stroke::new(1.2_f32, rgba_to_color32(*stroke)),
                    );
                }
                GraphicPrimitive::Polyline {
                    points,
                    stroke,
                    closed,
                    fill,
                    ..
                } => {
                    let pts: Vec<Pos2> = points.iter().map(|p| to_scr(*p)).collect();
                    let st = Stroke::new(1.1_f32, rgba_to_color32(*stroke));
                    if *closed && pts.len() >= 3 {
                        painter.add(Shape::convex_polygon(
                            pts,
                            fill.map(rgba_to_color32).unwrap_or(Color32::TRANSPARENT),
                            st,
                        ));
                    } else if pts.len() >= 2 {
                        painter.add(Shape::line(pts, st));
                    }
                }
                GraphicPrimitive::Text { .. } => {}
            }
        }
    }

    for pin in &def.pins {
        let p = to_scr(pin.pos);
        let col = if pin.number == "1" {
            Color32::from_rgb(245, 158, 11)
        } else {
            Color32::from_rgb(226, 232, 240)
        };
        painter.circle_filled(p, 2.8, col);
    }
}
