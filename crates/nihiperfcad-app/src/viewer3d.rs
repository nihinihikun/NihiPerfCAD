use crate::app::NihiPerfCadApp;
use egui::{
    Align2, Color32, ColorImage, Context, CornerRadius, FontId, PointerButton, Pos2, Rect,
    RichText, Sense, Stroke, TextureHandle, TextureOptions, Vec2, Window,
};
use nihiperfcad_core::config::ThemeMode;
use nihiperfcad_core::export3d::{
    Camera3D, Export3DFormat, Export3DOptions, Scene3D, build_scene_3d, render_scene_3d_rgba,
};
use nihiperfcad_core::i18n::tr;
use nihiperfcad_core::model::EntityId;
use std::collections::HashSet;

/// KiCad 風リアルタイム 3D ビューワ（Alt+3）の状態
pub struct Viewer3DState {
    pub open: bool,
    pub camera: Camera3D,
    pub options: Export3DOptions,
    scene_cache: Option<Scene3D>,
    cached_revision: u64,
    cached_hl_wires: HashSet<u64>,
    texture: Option<TextureHandle>,
    render_dirty: bool,
    needs_fit: bool,
    last_pixel_size: [usize; 2],
    was_dragging: bool,
    last_theme: Option<ThemeMode>,
}

impl Default for Viewer3DState {
    fn default() -> Self {
        Self {
            open: false,
            camera: Camera3D::default(),
            options: Export3DOptions::default(),
            scene_cache: None,
            cached_revision: u64::MAX,
            cached_hl_wires: HashSet::new(),
            texture: None,
            render_dirty: true,
            needs_fit: true,
            last_pixel_size: [0, 0],
            was_dragging: false,
            last_theme: None,
        }
    }
}

impl Viewer3DState {
    pub fn open_and_focus(&mut self) {
        self.open = true;
        self.render_dirty = true;
        if self.scene_cache.is_none() {
            self.needs_fit = true;
        }
    }

    pub fn invalidate_scene(&mut self) {
        self.cached_revision = u64::MAX;
        self.render_dirty = true;
    }
}

pub fn show_3d_viewer_window(app: &mut NihiPerfCadApp, ctx: &Context) {
    if !app.viewer_3d.open {
        return;
    }

    let lang = app.settings.language;
    let theme = app.settings.theme;
    let mut open = app.viewer_3d.open;
    let mut export_req: Option<Export3DFormat> = None;

    // 2D 側で選択中の配線・ハイライトネットを 3D ビューワへリアルタイム連動 (Issue #9)
    let mut cur_hl_wires: HashSet<u64> = HashSet::new();
    for id in &app.selection {
        if let EntityId::Wire(uid) = id {
            cur_hl_wires.insert(*uid);
        }
    }
    if let Some(net_idx) = app.highlighted_net
        && let Some(net) = app.analysis.nets.get(net_idx)
    {
        for &wuid in &net.wire_uids {
            cur_hl_wires.insert(wuid);
        }
    }

    // プロジェクトまたは選択ネットが更新されていたら 3D シーンを再構築
    let mut rebuild_scene = app.viewer_3d.scene_cache.is_none()
        || app.viewer_3d.cached_revision != app.scene_3d_revision
        || app.viewer_3d.cached_hl_wires != cur_hl_wires;
    if app.viewer_3d.last_theme != Some(theme) {
        app.viewer_3d.last_theme = Some(theme);
        app.viewer_3d.render_dirty = true;
    }

    Window::new(tr(lang, "v3d.title"))
        .open(&mut open)
        .resizable(true)
        .collapsible(true)
        .default_size([780.0, 560.0])
        .min_size([440.0, 340.0])
        .show(ctx, |ui| {
            // 1行目: カメラ視点プリセット & 直接3D出力
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr(lang, "v3d.cam_top")).clicked() {
                    app.viewer_3d.camera.yaw_deg = -90.0;
                    app.viewer_3d.camera.pitch_deg = 89.0;
                    app.viewer_3d.render_dirty = true;
                }
                if ui.button(tr(lang, "v3d.cam_bottom")).clicked() {
                    app.viewer_3d.camera.yaw_deg = -90.0;
                    app.viewer_3d.camera.pitch_deg = -89.0;
                    app.viewer_3d.render_dirty = true;
                }
                if ui.button(tr(lang, "v3d.cam_front")).clicked() {
                    app.viewer_3d.camera.yaw_deg = -90.0;
                    app.viewer_3d.camera.pitch_deg = 12.0;
                    app.viewer_3d.render_dirty = true;
                }
                if ui.button(tr(lang, "v3d.cam_iso")).clicked() {
                    app.viewer_3d.camera.yaw_deg = -58.0;
                    app.viewer_3d.camera.pitch_deg = 42.0;
                    app.viewer_3d.render_dirty = true;
                }
                if ui.button(tr(lang, "v3d.cam_reset")).clicked() {
                    app.viewer_3d.camera.yaw_deg = -62.0;
                    app.viewer_3d.camera.pitch_deg = 42.0;
                    app.viewer_3d.needs_fit = true;
                    app.viewer_3d.render_dirty = true;
                }

                ui.separator();
                ui.label(tr(lang, "v3d.export_label"));
                if ui.small_button("GLB").clicked() {
                    export_req = Some(Export3DFormat::Glb);
                }
                if ui.small_button("OBJ").clicked() {
                    export_req = Some(Export3DFormat::Obj);
                }
                if ui.small_button("STL").clicked() {
                    export_req = Some(Export3DFormat::Stl);
                }
                if ui.small_button("WRL").clicked() {
                    export_req = Some(Export3DFormat::Wrl);
                }
            });

            // 2行目: リアルタイム表示フィルタ
            let mut opts_changed = false;
            ui.horizontal_wrapped(|ui| {
                opts_changed |= ui
                    .checkbox(
                        &mut app.viewer_3d.options.include_components,
                        tr(lang, "panel.components"),
                    )
                    .changed();
                opts_changed |= ui
                    .checkbox(
                        &mut app.viewer_3d.options.include_wires,
                        tr(lang, "tool.wire"),
                    )
                    .changed();
                opts_changed |= ui
                    .checkbox(
                        &mut app.viewer_3d.options.include_pads,
                        tr(lang, "layer.pads"),
                    )
                    .changed();
                opts_changed |= ui
                    .checkbox(
                        &mut app.viewer_3d.options.include_solder_fillets,
                        tr(lang, "exp3d.include_solder"),
                    )
                    .changed();
                ui.separator();
                ui.label(tr(lang, "v3d.thickness"));
                opts_changed |= ui
                    .add(
                        egui::DragValue::new(&mut app.viewer_3d.options.board_thickness_mm)
                            .range(0.4..=5.0)
                            .speed(0.1)
                            .fixed_decimals(2)
                            .suffix("mm"),
                    )
                    .changed();
            });
            if opts_changed {
                rebuild_scene = true;
            }

            if rebuild_scene {
                let board = app.current_board();
                app.viewer_3d.options.highlighted_wire_uids = cur_hl_wires.clone();
                let scene = build_scene_3d(
                    &app.project,
                    &board,
                    &app.library,
                    &app.settings,
                    &app.viewer_3d.options,
                );
                if app.viewer_3d.needs_fit {
                    app.viewer_3d.camera.fit_scene(&scene);
                    app.viewer_3d.needs_fit = false;
                }
                app.viewer_3d.scene_cache = Some(scene);
                app.viewer_3d.cached_revision = app.scene_3d_revision;
                app.viewer_3d.cached_hl_wires = cur_hl_wires;
                app.viewer_3d.render_dirty = true;
            } else if app.viewer_3d.needs_fit
                && let Some(scene) = &app.viewer_3d.scene_cache
            {
                app.viewer_3d.camera.fit_scene(scene);
                app.viewer_3d.needs_fit = false;
                app.viewer_3d.render_dirty = true;
            }

            ui.separator();

            // ビューポート領域（下部に1行のヒントバーを確保）
            let avail = ui.available_size();
            let vp_size = Vec2::new(avail.x.max(120.0), (avail.y - 22.0).max(140.0));
            let (rect, response) = ui.allocate_exact_size(vp_size, Sense::click_and_drag());

            // カメラ操作（KiCad 3D ビューワ準拠）
            let shift = ctx.input(|i| i.modifiers.shift);
            let orbit_drag = response.dragged_by(PointerButton::Primary) && !shift;
            let pan_drag = response.dragged_by(PointerButton::Secondary)
                || response.dragged_by(PointerButton::Middle)
                || (response.dragged_by(PointerButton::Primary) && shift);
            let is_dragging = orbit_drag || pan_drag;

            if orbit_drag {
                let d = response.drag_delta();
                if d.length_sq() > 0.0 {
                    app.viewer_3d.camera.yaw_deg -= d.x * 0.48;
                    app.viewer_3d.camera.pitch_deg =
                        (app.viewer_3d.camera.pitch_deg + d.y * 0.45).clamp(-89.2, 89.2);
                    app.viewer_3d.render_dirty = true;
                }
            }
            if pan_drag {
                let d = response.drag_delta();
                if d.length_sq() > 0.0 {
                    let (_, right, up, _) = app.viewer_3d.camera.basis();
                    let scale = (app.viewer_3d.camera.distance * 0.0014).max(0.02);
                    for k in 0..3 {
                        app.viewer_3d.camera.target[k] -= right[k] * d.x * scale;
                        app.viewer_3d.camera.target[k] += up[k] * d.y * scale;
                    }
                    app.viewer_3d.render_dirty = true;
                }
            }
            if response.hovered() {
                let (scroll_y, pinch_zoom) = ctx.input(|i| (i.raw_scroll_delta.y, i.zoom_delta()));
                let mut dist_factor = 1.0_f32;
                if (pinch_zoom - 1.0).abs() > 0.001 {
                    dist_factor /= pinch_zoom.clamp(0.70, 1.35);
                } else if scroll_y.abs() > 0.01 {
                    dist_factor *= (1.0 - scroll_y * 0.0016).clamp(0.70, 1.35);
                }
                if (dist_factor - 1.0).abs() > 0.0005 {
                    app.viewer_3d.camera.distance =
                        (app.viewer_3d.camera.distance * dist_factor).clamp(12.0, 1400.0);
                    app.viewer_3d.render_dirty = true;
                }
            }

            // ドラッグ終了時はフル解像度で再描画
            if app.viewer_3d.was_dragging && !is_dragging {
                app.viewer_3d.render_dirty = true;
            }
            app.viewer_3d.was_dragging = is_dragging;

            // ターゲット解像度計算（ドラッグ中のみ低解像度で超高速回転）
            let res_scale = if is_dragging { 0.55_f32 } else { 1.0_f32 };
            let max_dim = if is_dragging { 520usize } else { 960usize };
            let raw_w = (rect.width() * res_scale).round().max(96.0) as usize;
            let raw_h = (rect.height() * res_scale).round().max(96.0) as usize;
            let aspect = raw_w as f32 / raw_h.max(1) as f32;
            let (tex_w, tex_h) = if raw_w >= raw_h && raw_w > max_dim {
                (
                    max_dim,
                    ((max_dim as f32 / aspect).round() as usize).max(64),
                )
            } else if raw_h > max_dim {
                (
                    ((max_dim as f32 * aspect).round() as usize).max(64),
                    max_dim,
                )
            } else {
                (raw_w, raw_h)
            };

            if app.viewer_3d.last_pixel_size != [tex_w, tex_h] {
                app.viewer_3d.last_pixel_size = [tex_w, tex_h];
                app.viewer_3d.render_dirty = true;
            }

            if app.viewer_3d.render_dirty
                && let Some(scene) = &app.viewer_3d.scene_cache
            {
                let (bg_top, bg_bot) = match theme {
                    ThemeMode::Dark => ([20u8, 28, 42], [11u8, 15, 24]),
                    ThemeMode::Light => ([234u8, 241, 250], [202u8, 214, 230]),
                };
                let rgba = render_scene_3d_rgba(
                    scene,
                    &app.viewer_3d.camera,
                    tex_w,
                    tex_h,
                    bg_top,
                    bg_bot,
                );
                let img = ColorImage::from_rgba_unmultiplied([tex_w, tex_h], &rgba);
                match &mut app.viewer_3d.texture {
                    Some(handle) => handle.set(img, TextureOptions::LINEAR),
                    None => {
                        app.viewer_3d.texture = Some(ctx.load_texture(
                            "nihiperfcad_3d_viewer",
                            img,
                            TextureOptions::LINEAR,
                        ));
                    }
                }
                app.viewer_3d.render_dirty = false;
            }

            // 描画済み3Dテクスチャをビューポートに貼る
            let painter = ui.painter_at(rect);
            if let Some(tex) = &app.viewer_3d.texture {
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else {
                painter.rect_filled(rect, CornerRadius::same(4), Color32::from_rgb(16, 22, 32));
            }
            painter.rect_stroke(
                rect,
                CornerRadius::same(2),
                Stroke::new(1.0_f32, ui.visuals().widgets.noninteractive.bg_stroke.color),
                egui::StrokeKind::Inside,
            );

            // 右上に XYZ 3D座標軸ギズモを描画（KiCad風）
            draw_axis_gizmo(&painter, rect, &app.viewer_3d.camera);

            // 下部ヒントバー
            let tris = app
                .viewer_3d
                .scene_cache
                .as_ref()
                .map(Scene3D::total_triangles)
                .unwrap_or(0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr(lang, "v3d.help")).small().weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!(
                            "Yaw:{:.0}° Pitch:{:.0}° Dist:{:.0}mm | {} tris",
                            app.viewer_3d.camera.yaw_deg,
                            app.viewer_3d.camera.pitch_deg,
                            app.viewer_3d.camera.distance,
                            tris
                        ))
                        .small()
                        .monospace()
                        .weak(),
                    );
                });
            });
        });

    if let Some(fmt) = export_req {
        let mut opts = app.viewer_3d.options.clone();
        opts.highlighted_wire_uids.clear();
        app.execute_3d_export(fmt, &opts);
    }

    app.viewer_3d.open = open;
}

/// ビューポート右上に現在のカメラ姿勢を示す XYZ 軸インジケータを描画
fn draw_axis_gizmo(painter: &egui::Painter, rect: Rect, camera: &Camera3D) {
    let origin = Pos2::new(rect.max.x - 42.0, rect.min.y + 42.0);
    let (_, right, up, _) = camera.basis();
    let axes = [
        ([1.0_f32, 0.0, 0.0], Color32::from_rgb(239, 68, 68), "X"),
        ([0.0_f32, 1.0, 0.0], Color32::from_rgb(34, 197, 94), "Y"),
        ([0.0_f32, 0.0, 1.0], Color32::from_rgb(56, 189, 248), "Z"),
    ];
    painter.circle_filled(
        origin,
        30.0,
        Color32::from_rgba_unmultiplied(15, 23, 42, 140),
    );
    let len = 20.0_f32;
    for (axis, col, lbl) in axes {
        let sx = axis[0] * right[0] + axis[1] * right[1] + axis[2] * right[2];
        let sy = axis[0] * up[0] + axis[1] * up[1] + axis[2] * up[2];
        let tip = Pos2::new(origin.x + sx * len, origin.y - sy * len);
        painter.line_segment([origin, tip], Stroke::new(2.0_f32, col));
        let lbl_pos = Pos2::new(origin.x + sx * (len + 7.0), origin.y - sy * (len + 7.0));
        painter.text(
            lbl_pos,
            Align2::CENTER_CENTER,
            lbl,
            FontId::monospace(10.0),
            col,
        );
    }
    painter.circle_filled(origin, 2.5, Color32::WHITE);
}
