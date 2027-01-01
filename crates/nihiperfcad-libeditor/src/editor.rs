use egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily,
    FontId, Key, Painter, PointerButton, Pos2, Rect, RichText, Sense, Shape, Stroke, StrokeKind,
    Ui, Vec2, Visuals, Window,
};
use nihiperfcad_core::COMPONENT_SCHEMA_VERSION;
use nihiperfcad_core::config::{AppSettings, RootPaths, ThemeMode};
use nihiperfcad_core::error::{AppError, AppLogger};
use nihiperfcad_core::i18n::{Language, tr};
use nihiperfcad_core::library::{
    LibraryManager, import_kicad_mod, read_kicad_sym_pins, render_wrl_top_view_png,
};
use nihiperfcad_core::model::{ComponentDef, Coord, GraphicPrimitive, PinDef, RectUm};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EditorTool {
    Select,
    AddPin,
    DrawRect,
    DrawCircle,
    DrawLine,
    AddText,
    Delete,
}

impl EditorTool {
    fn label(self, lang: Language) -> &'static str {
        let is_ja = matches!(lang, Language::Ja);
        match (self, is_ja) {
            (EditorTool::Select, true) => "選択・移動 (Esc)",
            (EditorTool::Select, false) => "Select / Move (Esc)",
            (EditorTool::AddPin, true) => "ピン追加 (P)",
            (EditorTool::AddPin, false) => "Add Pin (P)",
            (EditorTool::DrawRect, true) => "矩形 (1)",
            (EditorTool::DrawRect, false) => "Rect (1)",
            (EditorTool::DrawCircle, true) => "円 (2)",
            (EditorTool::DrawCircle, false) => "Circle (2)",
            (EditorTool::DrawLine, true) => "直線 (3)",
            (EditorTool::DrawLine, false) => "Line (3)",
            (EditorTool::AddText, true) => "文字 (T)",
            (EditorTool::AddText, false) => "Text (T)",
            (EditorTool::Delete, true) => "✂ 削除 (F5)",
            (EditorTool::Delete, false) => "✂ Delete (F5)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SelectedItem {
    Pin(usize),
    Graphic(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RightTab {
    Metadata,
    Inspector,
    TomlPreview,
}

#[derive(Debug, Clone)]
struct DragMoveState {
    item: SelectedItem,
    last_snapped: Coord,
    before: ComponentDef,
}

pub struct LibEditorApp {
    roots: RootPaths,
    settings: AppSettings,
    logger: AppLogger,
    library: LibraryManager,

    def: ComponentDef,
    category_folder: String,
    part_folder: String,
    kicad_fp_text: String,
    kicad_sym_text: String,
    pending_wrl_path: Option<PathBuf>,

    undo_stack: Vec<ComponentDef>,
    redo_stack: Vec<ComponentDef>,
    dirty: bool,

    tool: EditorTool,
    selected: Option<SelectedItem>,
    right_tab: RightTab,
    search_query: String,

    // キャンバスカメラ (µm座標)
    center_x_um: f64,
    center_y_um: f64,
    px_per_um: f64,
    grid_step_um: i32,
    needs_fit: bool,
    cursor_snapped: Option<Coord>,

    // インタラクション状態
    draw_start: Option<Coord>,
    drag_move: Option<DragMoveState>,
    draw_fill: [u8; 4],
    draw_use_fill: bool,
    draw_stroke: [u8; 4],
    draw_stroke_width_um: i32,
    draw_text_buf: String,
    draw_text_size_um: i32,

    // ダイアログ状態
    template_dialog_open: bool,
    pending_close_confirm: bool,
    allowed_to_close: bool,
    tmpl_dip_pins: usize,
    tmpl_dip_spacing_um: i32,
    tmpl_header_pins: usize,
    active_error: Option<AppError>,
    status_message: String,
    last_theme: ThemeMode,
    last_language: Language,
}

impl LibEditorApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        roots: RootPaths,
        settings: AppSettings,
        mut logger: AppLogger,
    ) -> Self {
        install_fonts_for_language(&cc.egui_ctx, settings.language);
        apply_theme(&cc.egui_ctx, settings.theme);

        let library = LibraryManager::load_from_root(&roots, &mut logger);
        let initial_def = make_dip_template("custom/new_dip8", "New DIP-8 IC", 8, 7620);
        let last_theme = settings.theme;
        let last_language = settings.language;

        Self {
            roots,
            settings,
            logger,
            library,
            def: initial_def,
            category_folder: "custom".to_string(),
            part_folder: "new_dip8".to_string(),
            kicad_fp_text: String::new(),
            kicad_sym_text: String::new(),
            pending_wrl_path: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            dirty: false,
            tool: EditorTool::Select,
            selected: None,
            right_tab: RightTab::Metadata,
            search_query: String::new(),
            center_x_um: 3810.0,
            center_y_um: 3810.0,
            px_per_um: 0.025,
            grid_step_um: 1270, // 1.27mm (0.5ピッチ) 既定で細かい外形も描きやすい
            needs_fit: true,
            cursor_snapped: None,
            draw_start: None,
            drag_move: None,
            draw_fill: [35, 41, 52, 255],
            draw_use_fill: true,
            draw_stroke: [203, 213, 225, 255],
            draw_stroke_width_um: 220,
            draw_text_buf: "+".to_string(),
            draw_text_size_um: 1200,
            template_dialog_open: false,
            pending_close_confirm: false,
            allowed_to_close: false,
            tmpl_dip_pins: 16,
            tmpl_dip_spacing_um: 7620,
            tmpl_header_pins: 6,
            active_error: None,
            status_message: "Ready. Select a component on the left or edit pins/shapes and press Ctrl+S to save.".to_string(),
            last_theme,
            last_language,
        }
    }

    fn push_undo(&mut self, before: ComponentDef) {
        if before != self.def {
            self.undo_stack.push(before);
            if self.undo_stack.len() > 200 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
            self.dirty = true;
        }
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo_stack.pop() {
            self.redo_stack.push(self.def.clone());
            self.def = prev;
            self.selected = None;
            self.dirty = true;
            self.status_message = "元に戻しました．".to_string();
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo_stack.pop() {
            self.undo_stack.push(self.def.clone());
            self.def = next;
            self.selected = None;
            self.dirty = true;
            self.status_message = "やり直しました．".to_string();
        }
    }

    fn load_component_into_editor(&mut self, id: &str) {
        if let Some(entry) = self.library.get_component_entry(id).cloned() {
            self.def = entry.def.clone();
            // rel_dir 例: "component/ic/dip8_300mil"
            let parts: Vec<&str> = entry.rel_dir.split('/').collect();
            if parts.len() >= 3 {
                self.category_folder = parts[1].to_string();
                self.part_folder = parts[2].to_string();
            } else {
                self.category_folder = "custom".to_string();
                self.part_folder = entry
                    .def
                    .id
                    .rsplit('/')
                    .next()
                    .unwrap_or("part")
                    .to_string();
            }
            self.kicad_fp_text = self.def.kicad_footprints.join(", ");
            self.kicad_sym_text = self.def.kicad_symbols.join(", ");
            self.pending_wrl_path = None;
            self.undo_stack.clear();
            self.redo_stack.clear();
            self.selected = None;
            self.dirty = false;
            self.needs_fit = true;
            self.status_message = format!("部品 '{}' を読み込みました．", self.def.name);
        }
    }

    fn sync_meta_before_save(&mut self) {
        self.def.schema_version = COMPONENT_SCHEMA_VERSION;
        self.def.kicad_footprints = self
            .kicad_fp_text
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        self.def.kicad_symbols = self
            .kicad_sym_text
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect();
        if self.def.id.trim().is_empty() {
            self.def.id = format!(
                "{}/{}",
                self.category_folder.trim(),
                self.part_folder.trim()
            );
        }
    }

    fn save_current_component(&mut self) -> bool {
        self.sync_meta_before_save();
        if self.def.pins.is_empty() && self.def.parametric.is_none() {
            self.active_error = Some(
                AppError::new(
                    "LIBED_NO_PINS",
                    "ピンが1つも配置されていません",
                    "部品ライブラリには最低1つ以上のピン定義が必要です．",
                )
                .with_hint("ツールバーの「ピン追加 (P)」でピンを配置してから保存してください．"),
            );
            return false;
        }
        if self.def.variable_span && self.def.pins.len() != 2 {
            self.active_error = Some(
                AppError::new(
                    "LIBED_SPAN_PINS",
                    "可変スパン部品は2ピンである必要があります",
                    format!("現在のピン数: {}", self.def.pins.len()),
                )
                .with_hint("可変スパン設定をオフにするか，ピンを2本に調整してください．"),
            );
            return false;
        }

        let cat = if self.category_folder.trim().is_empty() {
            "custom"
        } else {
            self.category_folder.trim()
        };
        let folder = if self.part_folder.trim().is_empty() {
            "custom_part"
        } else {
            self.part_folder.trim()
        };

        match LibraryManager::save_custom_component(&self.roots, &self.def, cat, folder) {
            Ok((rel_entry, abs_dir)) => {
                // 3D VRML が指定されていればトップビューPNG生成して再保存
                if let Some(wrl_p) = self.pending_wrl_path.clone() {
                    let png_out = abs_dir.join("top_view.png");
                    match render_wrl_top_view_png(&wrl_p, &png_out, 384, 384) {
                        Ok(_) => {
                            self.def.top_image_path = Some("top_view.png".to_string());
                            let _ = LibraryManager::save_custom_component(
                                &self.roots,
                                &self.def,
                                cat,
                                folder,
                            );
                            self.pending_wrl_path = None;
                        }
                        Err(err) => self.active_error = Some(err),
                    }
                }
                self.dirty = false;
                self.library = LibraryManager::load_from_root(&self.roots, &mut self.logger);
                self.logger
                    .info("LibEditor", format!("保存完了: {rel_entry}"));
                self.status_message = format!(
                    "保存し library/component_list.txt へ登録しました: {rel_entry}（NihiPerfCAD 本体の「ライブラリ再読み込み」で即利用できます）"
                );
                true
            }
            Err(err) => {
                self.logger.error("LibEditor", &err);
                self.active_error = Some(err);
                false
            }
        }
    }

    fn import_kicad_footprint_into_editor(&mut self) {
        let Some(mod_path) = rfd::FileDialog::new()
            .set_title("KiCad フットプリント (.kicad_mod) を読み込み")
            .add_filter("KiCad Footprint", &["kicad_mod"])
            .pick_file()
        else {
            return;
        };
        match import_kicad_mod(&mod_path, "KiCad Import") {
            Ok((mut def, _)) => {
                // 任意でシンボル(.kicad_sym)も補完可能
                if let Some(sym_p) = rfd::FileDialog::new()
                    .set_title(
                        "任意: ピン名補完用 KiCad シンボル (.kicad_sym) を選択（キャンセル可）",
                    )
                    .add_filter("KiCad Symbol", &["kicad_sym"])
                    .pick_file()
                    && let Ok(pin_map) = read_kicad_sym_pins(&sym_p)
                {
                    for pin in &mut def.pins {
                        if let Some(nm) = pin_map.get(&pin.number) {
                            pin.name = nm.clone();
                        }
                    }
                }
                // 任意で3D VRML (.wrl) を選択
                let wrl = rfd::FileDialog::new()
                    .set_title(
                        "任意: トップビュー画像生成用 3Dモデル (.wrl) を選択（キャンセル可）",
                    )
                    .add_filter("VRML 3D Model", &["wrl"])
                    .pick_file();

                let before = self.def.clone();
                self.category_folder = "kicad".to_string();
                self.part_folder = def
                    .id
                    .rsplit('/')
                    .next()
                    .unwrap_or("kicad_part")
                    .to_string();
                self.kicad_fp_text = def.kicad_footprints.join(", ");
                self.kicad_sym_text = def.kicad_symbols.join(", ");
                self.pending_wrl_path = wrl;
                self.def = def;
                self.push_undo(before);
                self.selected = None;
                self.needs_fit = true;
                self.status_message =
                    "KiCad フットプリントを読み込みました．編集後 Ctrl+S でライブラリ登録できます．"
                        .to_string();
            }
            Err(err) => {
                self.logger.error("LibEditor", &err);
                self.active_error = Some(err);
            }
        }
    }

    fn world_to_screen(&self, p: Coord, rect: Rect) -> Pos2 {
        Pos2::new(
            (rect.center().x as f64 + (p.x as f64 - self.center_x_um) * self.px_per_um) as f32,
            (rect.center().y as f64 + (p.y as f64 - self.center_y_um) * self.px_per_um) as f32,
        )
    }

    fn screen_to_world(&self, s: Pos2, rect: Rect) -> Coord {
        let wx = self.center_x_um + (s.x as f64 - rect.center().x as f64) / self.px_per_um;
        let wy = self.center_y_um + (s.y as f64 - rect.center().y as f64) / self.px_per_um;
        Coord::new(wx.round() as i32, wy.round() as i32)
    }

    fn snap(&self, c: Coord) -> Coord {
        let step = self.grid_step_um.max(50) as f64;
        Coord::new(
            ((c.x as f64 / step).round() as i32) * (step as i32),
            ((c.y as f64 / step).round() as i32) * (step as i32),
        )
    }

    fn fit_view(&mut self, rect: Rect) {
        let preview = self.def.materialize(None, None);
        let b = preview.local_bounds().expand(3500);
        let w = (b.width() as f64).max(12000.0);
        let h = (b.height() as f64).max(12000.0);
        self.center_x_um = (b.min_x as f64 + b.max_x as f64) * 0.5;
        self.center_y_um = (b.min_y as f64 + b.max_y as f64) * 0.5;
        let pw = (rect.width() as f64 - 80.0).max(120.0);
        let ph = (rect.height() as f64 - 80.0).max(120.0);
        self.px_per_um = (pw / w).min(ph / h).clamp(0.004, 0.12);
    }

    fn next_pin_number(&self) -> String {
        let max_num = self
            .def
            .pins
            .iter()
            .filter_map(|p| p.number.parse::<usize>().ok())
            .max()
            .unwrap_or(0);
        (max_num + 1).to_string()
    }

    fn handle_shortcuts(&mut self, ctx: &Context) {
        let text_focused = ctx.wants_keyboard_input();
        let mut do_undo = false;
        let mut do_redo = false;
        let mut do_save = false;
        let mut do_del = false;
        let mut next_tool: Option<EditorTool> = None;
        let mut do_fit = false;

        ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            let shift = i.modifiers.shift;
            if ctrl && !shift && i.key_pressed(Key::Z) {
                do_undo = true;
            }
            if (ctrl && i.key_pressed(Key::Y)) || (ctrl && shift && i.key_pressed(Key::Z)) {
                do_redo = true;
            }
            if ctrl && i.key_pressed(Key::S) {
                do_save = true;
            }
            if i.key_pressed(Key::Escape) {
                next_tool = Some(EditorTool::Select);
            }
            if !text_focused && !ctrl {
                if i.key_pressed(Key::P) {
                    next_tool = Some(EditorTool::AddPin);
                } else if i.key_pressed(Key::Num1) {
                    next_tool = Some(EditorTool::DrawRect);
                } else if i.key_pressed(Key::Num2) {
                    next_tool = Some(EditorTool::DrawCircle);
                } else if i.key_pressed(Key::Num3) {
                    next_tool = Some(EditorTool::DrawLine);
                } else if i.key_pressed(Key::T) {
                    next_tool = Some(EditorTool::AddText);
                } else if i.key_pressed(Key::F5) {
                    next_tool = Some(EditorTool::Delete);
                } else if i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace) {
                    do_del = true;
                } else if i.key_pressed(Key::Home) {
                    do_fit = true;
                }
            }
        });

        if do_undo {
            self.undo();
        }
        if do_redo {
            self.redo();
        }
        if do_save {
            self.save_current_component();
        }
        if let Some(t) = next_tool {
            self.tool = t;
            self.draw_start = None;
            self.drag_move = None;
        }
        if do_del {
            self.delete_selected_item();
        }
        if do_fit {
            self.needs_fit = true;
        }
    }

    fn delete_selected_item(&mut self) {
        let Some(sel) = self.selected else {
            return;
        };
        let before = self.def.clone();
        match sel {
            SelectedItem::Pin(idx) if idx < self.def.pins.len() => {
                self.def.pins.remove(idx);
            }
            SelectedItem::Graphic(idx) if idx < self.def.graphics.len() => {
                self.def.graphics.remove(idx);
            }
            _ => return,
        }
        self.selected = None;
        self.push_undo(before);
        self.status_message = "選択要素を削除しました．".to_string();
    }

    fn hit_test_item(&self, world: Coord) -> Option<SelectedItem> {
        for (idx, pin) in self.def.pins.iter().enumerate().rev() {
            if pin.pos.distance_um(world) <= (pin.pad_um as f64 * 0.65).max(850.0) {
                return Some(SelectedItem::Pin(idx));
            }
        }
        for (idx, g) in self.def.graphics.iter().enumerate().rev() {
            let hit = match g {
                GraphicPrimitive::Rect { min, max, .. } => RectUm::new(min.x, min.y, max.x, max.y)
                    .expand(350)
                    .contains(world),
                GraphicPrimitive::Circle {
                    center, radius_um, ..
                } => center.distance_um(world) <= (*radius_um as f64 + 400.0),
                GraphicPrimitive::Line { start, end, .. } => {
                    nihiperfcad_core::netlist::point_to_segment_dist(world, *start, *end) <= 500.0
                }
                GraphicPrimitive::Polyline { points, .. } => {
                    RectUm::from_points(points).expand(350).contains(world)
                }
                GraphicPrimitive::Text { pos, size_um, .. } => {
                    pos.distance_um(world) <= (*size_um as f64).max(900.0)
                }
            };
            if hit {
                return Some(SelectedItem::Graphic(idx));
            }
        }
        None
    }

    fn translate_item(&mut self, item: SelectedItem, delta: Coord) {
        if delta == Coord::ZERO {
            return;
        }
        match item {
            SelectedItem::Pin(idx) => {
                if let Some(p) = self.def.pins.get_mut(idx) {
                    p.pos = p.pos.add(delta);
                }
            }
            SelectedItem::Graphic(idx) => {
                if let Some(g) = self.def.graphics.get_mut(idx) {
                    match g {
                        GraphicPrimitive::Rect { min, max, .. } => {
                            *min = min.add(delta);
                            *max = max.add(delta);
                        }
                        GraphicPrimitive::Circle { center, .. } => {
                            *center = center.add(delta);
                        }
                        GraphicPrimitive::Line { start, end, .. } => {
                            *start = start.add(delta);
                            *end = end.add(delta);
                        }
                        GraphicPrimitive::Polyline { points, .. } => {
                            for p in points {
                                *p = p.add(delta);
                            }
                        }
                        GraphicPrimitive::Text { pos, .. } => {
                            *pos = pos.add(delta);
                        }
                    }
                }
            }
        }
    }
}

impl eframe::App for LibEditorApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allowed_to_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending_close_confirm = true;
        }

        if self.settings.theme != self.last_theme {
            apply_theme(ctx, self.settings.theme);
            self.last_theme = self.settings.theme;
        }
        if self.settings.language != self.last_language {
            install_fonts_for_language(ctx, self.settings.language);
            self.last_language = self.settings.language;
        }

        let lang = self.settings.language;
        let dirty_mark = if self.dirty { " *" } else { "" };
        ctx.send_viewport_cmd(egui::ViewportCommand::Title(format!(
            "{} - {}{dirty_mark}",
            tr(lang, "libed.title"),
            self.def.display_name(lang)
        )));

        if self.active_error.is_none() && !self.template_dialog_open && !self.pending_close_confirm
        {
            self.handle_shortcuts(ctx);
        }

        // 上部メニュー & ツールバー
        egui::TopBottomPanel::top("libed_top").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button(tr(lang, "menu.file"), |ui| {
                    if ui
                        .button("テンプレートから新規作成 / New from Template...")
                        .clicked()
                    {
                        self.template_dialog_open = true;
                        ui.close_menu();
                    }
                    if ui.button("白紙から新規作成 / New Blank").clicked() {
                        let before = self.def.clone();
                        self.def = make_blank_component();
                        self.category_folder = "custom".to_string();
                        self.part_folder = "new_part".to_string();
                        self.push_undo(before);
                        self.needs_fit = true;
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(tr(lang, "libed.save_register")).clicked() {
                        self.save_current_component();
                        ui.close_menu();
                    }
                    if ui
                        .button("KiCad (.kicad_mod / .kicad_sym / .wrl) Import...")
                        .clicked()
                    {
                        self.import_kicad_footprint_into_editor();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button(tr(lang, "common.close")).clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button(tr(lang, "menu.edit"), |ui| {
                    if ui
                        .add_enabled(
                            !self.undo_stack.is_empty(),
                            egui::Button::new(format!("{} (Ctrl+Z)", tr(lang, "edit.undo"))),
                        )
                        .clicked()
                    {
                        self.undo();
                        ui.close_menu();
                    }
                    if ui
                        .add_enabled(
                            !self.redo_stack.is_empty(),
                            egui::Button::new(format!("{} (Ctrl+Y)", tr(lang, "edit.redo"))),
                        )
                        .clicked()
                    {
                        self.redo();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui
                        .button("1番ピンを原点 (0,0) に正規化 / Normalize Pin 1")
                        .clicked()
                    {
                        if let Some(p1) = self
                            .def
                            .pins
                            .iter()
                            .find(|p| p.number == "1")
                            .or_else(|| self.def.pins.first())
                            .map(|p| p.pos)
                        {
                            let before = self.def.clone();
                            let delta = Coord::new(-p1.x, -p1.y);
                            for idx in 0..self.def.pins.len() {
                                self.translate_item(SelectedItem::Pin(idx), delta);
                            }
                            for idx in 0..self.def.graphics.len() {
                                self.translate_item(SelectedItem::Graphic(idx), delta);
                            }
                            self.push_undo(before);
                            self.needs_fit = true;
                            self.status_message = "Normalized Pin 1 to (0, 0).".to_string();
                        }
                        ui.close_menu();
                    }
                });
                ui.menu_button(tr(lang, "menu.view"), |ui| {
                    if ui
                        .button(format!("{} (Home)", tr(lang, "view.fit_view")))
                        .clicked()
                    {
                        self.needs_fit = true;
                        ui.close_menu();
                    }
                    let next_lbl = match self.settings.theme {
                        ThemeMode::Dark => tr(lang, "view.switch_light"),
                        ThemeMode::Light => tr(lang, "view.switch_dark"),
                    };
                    if ui.button(next_lbl).clicked() {
                        self.settings.theme = match self.settings.theme {
                            ThemeMode::Dark => ThemeMode::Light,
                            ThemeMode::Light => ThemeMode::Dark,
                        };
                        let _ = self.settings.save(&self.roots.setting_path());
                        ui.close_menu();
                    }
                });

                // 右上端にテーマ切替と言語セレクタを配置
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let theme_btn = match self.settings.theme {
                        ThemeMode::Dark => tr(lang, "tb.light"),
                        ThemeMode::Light => tr(lang, "tb.dark"),
                    };
                    if ui.button(theme_btn).clicked() {
                        self.settings.theme = match self.settings.theme {
                            ThemeMode::Dark => ThemeMode::Light,
                            ThemeMode::Light => ThemeMode::Dark,
                        };
                        let _ = self.settings.save(&self.roots.setting_path());
                    }
                    let prev_lang = self.settings.language;
                    egui::ComboBox::from_id_salt("libed_lang_cb")
                        .selected_text(self.settings.language.code())
                        .width(68.0)
                        .show_ui(ui, |ui| {
                            for candidate in Language::ALL {
                                ui.selectable_value(
                                    &mut self.settings.language,
                                    candidate,
                                    candidate.display_name(),
                                );
                            }
                        });
                    if self.settings.language != prev_lang {
                        let _ = self.settings.save(&self.roots.setting_path());
                    }
                });
            });

            ui.separator();
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr(lang, "libed.save_register")).clicked() {
                    self.save_current_component();
                }
                if ui.button(tr(lang, "libed.template")).clicked() {
                    self.template_dialog_open = true;
                }
                if ui.button(tr(lang, "libed.kicad_import")).clicked() {
                    self.import_kicad_footprint_into_editor();
                }
                ui.separator();
                for t in [
                    EditorTool::Select,
                    EditorTool::AddPin,
                    EditorTool::DrawRect,
                    EditorTool::DrawCircle,
                    EditorTool::DrawLine,
                    EditorTool::AddText,
                    EditorTool::Delete,
                ] {
                    if ui.selectable_label(self.tool == t, t.label(lang)).clicked() {
                        self.tool = t;
                        self.draw_start = None;
                    }
                }
                ui.separator();
                ui.label(tr(lang, "libed.grid"));
                for (lbl, um) in [
                    ("2.54mm", 2540),
                    ("1.27mm", 1270),
                    ("0.635mm", 635),
                    ("0.1mm", 100),
                ] {
                    ui.selectable_value(&mut self.grid_step_um, um, lbl);
                }
                if ui.button(tr(lang, "tb.fit")).clicked() {
                    self.needs_fit = true;
                }
            });
        });

        // 下部ステータスバー
        egui::TopBottomPanel::bottom("libed_bottom").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(self.tool.label(lang)).strong());
                ui.separator();
                if let Some(c) = self.cursor_snapped {
                    ui.monospace(format!(
                        "X:{:.2}mm ({}µm)  Y:{:.2}mm ({}µm)",
                        c.x_mm(),
                        c.x,
                        c.y_mm(),
                        c.y
                    ));
                }
                ui.separator();
                ui.label(format!(
                    "Pins: {} / Shapes: {}",
                    self.def.pins.len(),
                    self.def.graphics.len()
                ));
                ui.separator();
                ui.label(RichText::new(&self.status_message).small());
            });
        });

        // 左パネル: 既存登録部品一覧（width_range + allocate_ui_with_layout + Truncate で無限拡張を完全防止）
        egui::SidePanel::left("libed_left")
            .resizable(true)
            .default_width(245.0)
            .width_range(190.0..=380.0)
            .show(ctx, |ui| {
                ui.label(RichText::new(tr(lang, "libed.registered_parts")).strong());
                let search_row_w = ui.available_width().max(100.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(search_row_w, 24.0),
                    egui::Layout::right_to_left(egui::Align::Center),
                    |ui| {
                        if ui
                            .small_button("↻")
                            .on_hover_text(tr(lang, "lib.reload"))
                            .clicked()
                        {
                            self.library =
                                LibraryManager::load_from_root(&self.roots, &mut self.logger);
                        }
                        if !self.search_query.is_empty() && ui.small_button("×").clicked() {
                            self.search_query.clear();
                        }
                        let w = ui.available_width().max(60.0);
                        ui.add_sized(
                            [w, 22.0],
                            egui::TextEdit::singleline(&mut self.search_query)
                                .hint_text(tr(lang, "panel.search_hint")),
                        );
                    },
                );
                ui.separator();
                let q = self.search_query.trim().to_ascii_lowercase();
                let mut open_id: Option<String> = None;
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                        for (cat, entries) in self.library.components_by_category_for_lang(lang) {
                            let filtered: Vec<_> = entries
                                .into_iter()
                                .filter(|e| e.def.matches_search(&q, lang))
                                .collect();
                            if filtered.is_empty() {
                                continue;
                            }
                            egui::CollapsingHeader::new(format!("{cat} ({})", filtered.len()))
                                .default_open(true)
                                .show(ui, |ui| {
                                    for e in filtered {
                                        let is_cur = e.def.id == self.def.id;
                                        let dname = e.def.display_name(lang);
                                        if ui
                                            .selectable_label(is_cur, dname)
                                            .on_hover_text(dname)
                                            .clicked()
                                        {
                                            open_id = Some(e.def.id.clone());
                                        }
                                    }
                                });
                        }
                    });
                if let Some(id) = open_id {
                    self.load_component_into_editor(&id);
                }
            });

        // 右パネル: 部品情報 / 選択要素インスペクタ / TOMLプレビュー（width_range 明示）
        egui::SidePanel::right("libed_right")
            .resizable(true)
            .default_width(330.0)
            .width_range(260.0..=480.0)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(
                        &mut self.right_tab,
                        RightTab::Metadata,
                        tr(lang, "libed.tab_meta"),
                    );
                    ui.selectable_value(
                        &mut self.right_tab,
                        RightTab::Inspector,
                        tr(lang, "libed.tab_inspector"),
                    );
                    ui.selectable_value(&mut self.right_tab, RightTab::TomlPreview, "TOML");
                });
                ui.separator();

                match self.right_tab {
                    RightTab::Metadata => self.show_metadata_tab(ui),
                    RightTab::Inspector => self.show_inspector_tab(ui),
                    RightTab::TomlPreview => self.show_toml_tab(ui),
                }
            });

        // 中央 2D 部品キャンバス
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                self.show_editor_canvas(ctx, ui);
            });

        self.show_unsaved_close_dialog(ctx);
        self.show_template_dialog(ctx);
        self.show_error_dialog(ctx);
    }
}

impl LibEditorApp {
    fn show_metadata_tab(&mut self, ui: &mut Ui) {
        let lang = self.settings.language;
        let panel_w = ui.available_width();
        let field_w = (panel_w - 115.0).clamp(110.0, 220.0);
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let before = self.def.clone();
                egui::Grid::new("meta_grid")
                    .num_columns(2)
                    .spacing([8.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Folder (cat):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.category_folder)
                                .desired_width(field_w),
                        );
                        ui.end_row();

                        ui.label("Folder (part):");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.part_folder)
                                .desired_width(field_w),
                        );
                        ui.end_row();

                        ui.label("ID:");
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.def.id)
                                        .desired_width((field_w - 46.0).max(70.0)),
                                )
                                .changed()
                            {
                                self.dirty = true;
                            }
                            if ui
                                .small_button("Sync")
                                .on_hover_text("フォルダ名から自動設定")
                                .clicked()
                            {
                                self.def.id = format!(
                                    "{}/{}",
                                    self.category_folder.trim(),
                                    self.part_folder.trim()
                                );
                                self.dirty = true;
                            }
                        });
                        ui.end_row();

                        ui.label("Name (Base):")
                            .on_hover_text(tr(lang, "libed.name_en_hint"));
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.def.name)
                                    .desired_width(field_w),
                            )
                            .changed()
                        {
                            self.dirty = true;
                        }
                        ui.end_row();

                        ui.label("Name [ja]:")
                            .on_hover_text(tr(lang, "libed.name_ja_opt"));
                        let mut name_ja = self.def.name_i18n.get("ja").cloned().unwrap_or_default();
                        if ui
                            .add(egui::TextEdit::singleline(&mut name_ja).desired_width(field_w))
                            .changed()
                        {
                            if name_ja.trim().is_empty() {
                                self.def.name_i18n.remove("ja");
                            } else {
                                self.def.name_i18n.insert("ja".to_string(), name_ja);
                            }
                            self.dirty = true;
                        }
                        ui.end_row();

                        ui.label("Category:");
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    egui::TextEdit::singleline(&mut self.def.category)
                                        .desired_width((field_w - 38.0).max(70.0)),
                                )
                                .changed()
                            {
                                self.dirty = true;
                            }
                            egui::ComboBox::from_id_salt("libed_cat_preset")
                                .selected_text("▼")
                                .width(28.0)
                                .show_ui(ui, |ui| {
                                    for preset in [
                                        "Resistors",
                                        "Capacitors",
                                        "Diodes & LEDs",
                                        "Inductors",
                                        "Transistors & FETs",
                                        "ICs & Sockets",
                                        "Connectors & Headers",
                                        "Switches & Relays",
                                        "Power & DC-DC",
                                        "Modules & Dev Boards",
                                        "Custom",
                                        "Other",
                                    ] {
                                        if ui
                                            .selectable_label(self.def.category == preset, preset)
                                            .clicked()
                                        {
                                            self.def.category = preset.to_string();
                                            self.dirty = true;
                                        }
                                    }
                                });
                        });
                        ui.end_row();

                        ui.label("Ref Prefix:");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.def.ref_prefix)
                                    .desired_width(field_w),
                            )
                            .changed()
                        {
                            self.dirty = true;
                        }
                        ui.end_row();

                        ui.label("Value:");
                        if ui
                            .add(
                                egui::TextEdit::singleline(&mut self.def.default_value)
                                    .desired_width(field_w),
                            )
                            .changed()
                        {
                            self.dirty = true;
                        }
                        ui.end_row();

                        ui.label("KiCad FP:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.kicad_fp_text)
                                .desired_width(field_w),
                        );
                        ui.end_row();

                        ui.label("KiCad Sym:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.kicad_sym_text)
                                .desired_width(field_w),
                        );
                        ui.end_row();
                    });

                ui.label(RichText::new(tr(lang, "libed.name_en_hint")).small().weak());
                ui.label("Description:");
                let box_w = (panel_w - 20.0).max(120.0);
                ui.add(
                    egui::TextEdit::multiline(&mut self.def.description)
                        .desired_rows(2)
                        .desired_width(box_w),
                );

                ui.label("Description [ja] (optional):");
                let mut desc_ja = self
                    .def
                    .description_i18n
                    .get("ja")
                    .cloned()
                    .unwrap_or_default();
                if ui
                    .add(egui::TextEdit::singleline(&mut desc_ja).desired_width(box_w))
                    .changed()
                {
                    if desc_ja.trim().is_empty() {
                        self.def.description_i18n.remove("ja");
                    } else {
                        self.def.description_i18n.insert("ja".to_string(), desc_ja);
                    }
                }

                ui.separator();
                ui.checkbox(
                    &mut self.def.variable_span,
                    "可変スパン部品（抵抗・コンデンサ等の2端子伸縮対応）",
                );
                if self.def.variable_span {
                    egui::Grid::new("span_grid")
                        .num_columns(2)
                        .spacing([8.0, 5.0])
                        .show(ui, |ui| {
                            ui.label("既定スパン (µm):");
                            ui.add(
                                egui::DragValue::new(&mut self.def.default_span_um)
                                    .range(2540..=50800)
                                    .speed(127),
                            );
                            ui.end_row();
                            ui.label("最小スパン (µm):");
                            ui.add(
                                egui::DragValue::new(&mut self.def.min_span_um)
                                    .range(1270..=25400)
                                    .speed(127),
                            );
                            ui.end_row();
                            ui.label("ボディ長さ (µm):");
                            ui.add(
                                egui::DragValue::new(&mut self.def.span_body_length_um)
                                    .range(1500..=30000)
                                    .speed(100),
                            );
                            ui.end_row();
                            ui.label("ボディ幅 (µm):");
                            ui.add(
                                egui::DragValue::new(&mut self.def.span_body_width_um)
                                    .range(1000..=15000)
                                    .speed(100),
                            );
                            ui.end_row();
                            ui.label("ボディ色:");
                            ui.color_edit_button_srgba_unmultiplied(&mut self.def.span_body_color);
                            ui.end_row();
                            ui.label("極性帯 (カソード等):");
                            ui.horizontal(|ui| {
                                let mut has_band = self.def.polarity_band_color.is_some();
                                if ui.checkbox(&mut has_band, "").changed() {
                                    self.def.polarity_band_color = if has_band {
                                        Some([226, 232, 240, 255])
                                    } else {
                                        None
                                    };
                                }
                                if let Some(ref mut c) = self.def.polarity_band_color {
                                    ui.color_edit_button_srgba_unmultiplied(c);
                                }
                            });
                            ui.end_row();
                        });
                }

                ui.separator();
                ui.label(RichText::new("新規描画図形の既定スタイル").strong());
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.draw_use_fill, "塗り:");
                    if self.draw_use_fill {
                        ui.color_edit_button_srgba_unmultiplied(&mut self.draw_fill);
                    }
                    ui.label("枠線:");
                    ui.color_edit_button_srgba_unmultiplied(&mut self.draw_stroke);
                });
                ui.horizontal(|ui| {
                    ui.label("線幅 (µm):");
                    ui.add(
                        egui::DragValue::new(&mut self.draw_stroke_width_um)
                            .range(50..=2000)
                            .speed(20),
                    );
                });
                ui.horizontal(|ui| {
                    ui.label("配置文字:");
                    ui.add(egui::TextEdit::singleline(&mut self.draw_text_buf).desired_width(90.0));
                    ui.add(
                        egui::DragValue::new(&mut self.draw_text_size_um)
                            .range(600..=5000)
                            .speed(50),
                    );
                });

                if self.def != before {
                    self.dirty = true;
                }
            });
    }

    fn show_inspector_tab(&mut self, ui: &mut Ui) {
        let before = self.def.clone();
        if let Some(sel) = self.selected {
            match sel {
                SelectedItem::Pin(idx) if idx < self.def.pins.len() => {
                    ui.label(RichText::new(format!("選択ピン #{idx}")).strong());
                    let pin = &mut self.def.pins[idx];
                    egui::Grid::new("pin_edit_grid")
                        .num_columns(2)
                        .spacing([8.0, 5.0])
                        .show(ui, |ui| {
                            ui.label("ピン番号:");
                            ui.add(
                                egui::TextEdit::singleline(&mut pin.number).desired_width(140.0),
                            );
                            ui.end_row();
                            ui.label("ピン名:");
                            ui.add(egui::TextEdit::singleline(&mut pin.name).desired_width(140.0));
                            ui.end_row();
                            ui.label("X (µm):");
                            ui.add(egui::DragValue::new(&mut pin.pos.x).speed(127));
                            ui.end_row();
                            ui.label("Y (µm):");
                            ui.add(egui::DragValue::new(&mut pin.pos.y).speed(127));
                            ui.end_row();
                            ui.label("穴径 (µm):");
                            ui.add(
                                egui::DragValue::new(&mut pin.drill_um)
                                    .range(300..=4000)
                                    .speed(50),
                            );
                            ui.end_row();
                            ui.label("パッド径 (µm):");
                            ui.add(
                                egui::DragValue::new(&mut pin.pad_um)
                                    .range(600..=6000)
                                    .speed(50),
                            );
                            ui.end_row();
                        });
                    if ui.button("このピンを削除").clicked() {
                        self.delete_selected_item();
                        return;
                    }
                }
                SelectedItem::Graphic(idx) if idx < self.def.graphics.len() => {
                    ui.label(RichText::new(format!("選択図形 #{idx}")).strong());
                    match &mut self.def.graphics[idx] {
                        GraphicPrimitive::Rect {
                            min,
                            max,
                            fill,
                            stroke,
                            stroke_width_um,
                            corner_radius_um,
                        } => {
                            ui.horizontal(|ui| {
                                ui.label("Min:");
                                ui.add(egui::DragValue::new(&mut min.x).speed(100));
                                ui.add(egui::DragValue::new(&mut min.y).speed(100));
                            });
                            ui.horizontal(|ui| {
                                ui.label("Max:");
                                ui.add(egui::DragValue::new(&mut max.x).speed(100));
                                ui.add(egui::DragValue::new(&mut max.y).speed(100));
                            });
                            edit_opt_color(ui, "塗り色:", fill);
                            edit_opt_color(ui, "枠線色:", stroke);
                            ui.horizontal(|ui| {
                                ui.label("線幅:");
                                ui.add(egui::DragValue::new(stroke_width_um).range(50..=2000));
                                ui.label("角丸:");
                                ui.add(egui::DragValue::new(corner_radius_um).range(0..=3000));
                            });
                        }
                        GraphicPrimitive::Circle {
                            center,
                            radius_um,
                            fill,
                            stroke,
                            stroke_width_um,
                        } => {
                            ui.horizontal(|ui| {
                                ui.label("中心:");
                                ui.add(egui::DragValue::new(&mut center.x).speed(100));
                                ui.add(egui::DragValue::new(&mut center.y).speed(100));
                            });
                            ui.horizontal(|ui| {
                                ui.label("半径 (µm):");
                                ui.add(
                                    egui::DragValue::new(radius_um)
                                        .range(100..=30000)
                                        .speed(100),
                                );
                            });
                            edit_opt_color(ui, "塗り色:", fill);
                            edit_opt_color(ui, "枠線色:", stroke);
                            ui.horizontal(|ui| {
                                ui.label("線幅:");
                                ui.add(egui::DragValue::new(stroke_width_um).range(50..=2000));
                            });
                        }
                        GraphicPrimitive::Line {
                            start,
                            end,
                            stroke,
                            stroke_width_um,
                        } => {
                            ui.horizontal(|ui| {
                                ui.label("始点:");
                                ui.add(egui::DragValue::new(&mut start.x).speed(100));
                                ui.add(egui::DragValue::new(&mut start.y).speed(100));
                            });
                            ui.horizontal(|ui| {
                                ui.label("終点:");
                                ui.add(egui::DragValue::new(&mut end.x).speed(100));
                                ui.add(egui::DragValue::new(&mut end.y).speed(100));
                            });
                            ui.horizontal(|ui| {
                                ui.label("線色:");
                                ui.color_edit_button_srgba_unmultiplied(stroke);
                                ui.label("線幅:");
                                ui.add(egui::DragValue::new(stroke_width_um).range(50..=2000));
                            });
                        }
                        GraphicPrimitive::Text {
                            pos,
                            text,
                            size_um,
                            color,
                        } => {
                            ui.label("文字:");
                            ui.text_edit_singleline(text);
                            ui.horizontal(|ui| {
                                ui.label("位置:");
                                ui.add(egui::DragValue::new(&mut pos.x).speed(100));
                                ui.add(egui::DragValue::new(&mut pos.y).speed(100));
                            });
                            ui.horizontal(|ui| {
                                ui.label("サイズ:");
                                ui.add(egui::DragValue::new(size_um).range(500..=6000).speed(50));
                                ui.color_edit_button_srgba_unmultiplied(color);
                            });
                        }
                        GraphicPrimitive::Polyline { stroke, .. } => {
                            ui.horizontal(|ui| {
                                ui.label("線色:");
                                ui.color_edit_button_srgba_unmultiplied(stroke);
                            });
                        }
                    }
                    ui.horizontal(|ui| {
                        if idx > 0 && ui.small_button("背面へ").clicked() {
                            self.def.graphics.swap(idx, idx - 1);
                            self.selected = Some(SelectedItem::Graphic(idx - 1));
                        }
                        if idx + 1 < self.def.graphics.len() && ui.small_button("前面へ").clicked()
                        {
                            self.def.graphics.swap(idx, idx + 1);
                            self.selected = Some(SelectedItem::Graphic(idx + 1));
                        }
                        if ui.small_button("削除").clicked() {
                            self.delete_selected_item();
                        }
                    });
                }
                _ => {
                    self.selected = None;
                }
            }
            ui.separator();
        }

        if self.def != before {
            self.dirty = true;
        }

        // ピン・図形一覧
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                ui.label(RichText::new(format!("ピン一覧 ({})", self.def.pins.len())).strong());
                for i in 0..self.def.pins.len() {
                    let p = &self.def.pins[i];
                    let lbl = format!(
                        "Pin {} ({}) [{:.2}, {:.2} mm]",
                        p.number,
                        p.name,
                        p.pos.x_mm(),
                        p.pos.y_mm()
                    );
                    if ui
                        .selectable_label(self.selected == Some(SelectedItem::Pin(i)), lbl)
                        .clicked()
                    {
                        self.selected = Some(SelectedItem::Pin(i));
                    }
                }
                ui.separator();
                ui.label(RichText::new(format!("図形一覧 ({})", self.def.graphics.len())).strong());
                for i in 0..self.def.graphics.len() {
                    let lbl = match &self.def.graphics[i] {
                        GraphicPrimitive::Rect { .. } => format!("#{i} 矩形 (Rect)"),
                        GraphicPrimitive::Circle { .. } => format!("#{i} 円 (Circle)"),
                        GraphicPrimitive::Line { .. } => format!("#{i} 直線 (Line)"),
                        GraphicPrimitive::Polyline { .. } => format!("#{i} ポリライン"),
                        GraphicPrimitive::Text { text, .. } => format!("#{i} 文字 \"{text}\""),
                    };
                    if ui
                        .selectable_label(self.selected == Some(SelectedItem::Graphic(i)), lbl)
                        .clicked()
                    {
                        self.selected = Some(SelectedItem::Graphic(i));
                    }
                }
            });
    }

    fn show_toml_tab(&mut self, ui: &mut Ui) {
        self.sync_meta_before_save();
        let mut toml_text = toml::to_string_pretty(&self.def).unwrap_or_default();
        if ui.button("📋 component.toml をコピー").clicked() {
            ui.ctx().copy_text(toml_text.clone());
            self.status_message = "component.toml の内容をコピーしました．".to_string();
        }
        ui.separator();
        let avail_w = ui.available_width().max(120.0);
        egui::ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut toml_text)
                        .code_editor()
                        .interactive(false)
                        .desired_width(avail_w),
                );
            });
    }

    fn show_editor_canvas(&mut self, ctx: &Context, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        if self.needs_fit && rect.width() > 32.0 && rect.height() > 32.0 {
            self.fit_view(rect);
            self.needs_fit = false;
        }

        let space_down = ctx.input(|i| i.key_down(Key::Space));
        let pointer_pos = response
            .hover_pos()
            .or_else(|| ctx.input(|i| i.pointer.interact_pos()));

        // ホイールズーム + macOS トラックパッドのピンチズーム (`zoom_delta`) に対応
        if response.hovered() {
            let (sy, pinch_zoom) = ctx.input(|i| (i.raw_scroll_delta.y, i.zoom_delta()));
            let mut factor = 1.0_f64;
            if (pinch_zoom - 1.0).abs() > 0.001 {
                factor *= (pinch_zoom as f64).clamp(0.75, 1.35);
            } else if sy.abs() > 0.01 {
                factor *= (1.0 + (sy as f64) * 0.0018).clamp(0.75, 1.35);
            }
            if (factor - 1.0).abs() > 0.0005 {
                let old_w = pointer_pos.map(|p| self.screen_to_world(p, rect));
                self.px_per_um = (self.px_per_um * factor).clamp(0.003, 0.25);
                if let (Some(p), Some(ow)) = (pointer_pos, old_w) {
                    let nw = self.screen_to_world(p, rect);
                    self.center_x_um += (ow.x - nw.x) as f64;
                    self.center_y_um += (ow.y - nw.y) as f64;
                }
            }
        }

        // KiCad標準パン: 中ドラッグ / 右ドラッグ / Space+左ドラッグ
        let mid_drag = response.dragged_by(PointerButton::Middle);
        let right_drag = response.dragged_by(PointerButton::Secondary);
        let space_drag = space_down && response.dragged_by(PointerButton::Primary);
        if mid_drag || right_drag || space_drag {
            let d = response.drag_delta();
            self.center_x_um -= (d.x as f64) / self.px_per_um;
            self.center_y_um -= (d.y as f64) / self.px_per_um;
        }

        let raw_world = pointer_pos.map(|p| self.screen_to_world(p, rect));
        let snapped = raw_world.map(|w| self.snap(w));
        self.cursor_snapped = snapped;

        // インタラクション処理
        if !mid_drag && !right_drag && !space_drag {
            self.handle_canvas_input(ctx, &response, rect, pointer_pos, raw_world, snapped);
        }

        if response.hovered() {
            if mid_drag || right_drag || space_drag || self.drag_move.is_some() {
                ctx.set_cursor_icon(CursorIcon::Grabbing);
            } else if !matches!(self.tool, EditorTool::Select) {
                ctx.set_cursor_icon(CursorIcon::Crosshair);
            }
        }

        // 描画
        let painter = ui.painter_at(rect);
        let dark = matches!(self.settings.theme, ThemeMode::Dark);
        let bg = if dark {
            Color32::from_rgb(18, 22, 30)
        } else {
            Color32::from_rgb(240, 244, 249)
        };
        painter.rect_filled(rect, 0.0, bg);

        // ユニバーサル基板2.54mm穴ガイド＋現在グリッド描画
        self.draw_editor_grid(&painter, rect, dark);

        // 原点 (0, 0) 軸
        let origin_s = self.world_to_screen(Coord::ZERO, rect);
        painter.line_segment(
            [
                Pos2::new(rect.min.x, origin_s.y),
                Pos2::new(rect.max.x, origin_s.y),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(239, 68, 68, 120)),
        );
        painter.line_segment(
            [
                Pos2::new(origin_s.x, rect.min.y),
                Pos2::new(origin_s.x, rect.max.y),
            ],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(34, 197, 94, 120)),
        );

        // 可変スパンプレビュー or 通常グラフィック
        if self.def.variable_span && self.def.pins.len() >= 2 {
            let p1 = self.world_to_screen(self.def.pins[0].pos, rect);
            let p2 = self.world_to_screen(self.def.pins[1].pos, rect);
            painter.line_segment([p1, p2], Stroke::new(3.0_f32, Color32::LIGHT_GRAY));
            let dir = p2 - p1;
            let len = dir.length().max(1.0);
            let ux = dir / len;
            let uy = Vec2::new(-ux.y, ux.x);
            let mid = Pos2::new((p1.x + p2.x) * 0.5, (p1.y + p2.y) * 0.5);
            let hl = ((self.def.span_body_length_um as f64 * self.px_per_um) as f32 * 0.5)
                .min(len * 0.42);
            let hw = ((self.def.span_body_width_um as f64 * self.px_per_um) as f32 * 0.5).max(5.0);
            let pts = vec![
                mid - ux * hl - uy * hw,
                mid + ux * hl - uy * hw,
                mid + ux * hl + uy * hw,
                mid - ux * hl + uy * hw,
            ];
            painter.add(Shape::convex_polygon(
                pts,
                rgba(self.def.span_body_color),
                Stroke::new(1.4_f32, Color32::BLACK),
            ));
            if let Some(bc) = self.def.polarity_band_color {
                let bpts = vec![
                    mid + ux * (hl * 0.42) - uy * hw,
                    mid + ux * (hl * 0.78) - uy * hw,
                    mid + ux * (hl * 0.78) + uy * hw,
                    mid + ux * (hl * 0.42) + uy * hw,
                ];
                painter.add(Shape::convex_polygon(bpts, rgba(bc), Stroke::NONE));
            }
        }

        let is_param_preview = self.def.parametric.is_some() && self.def.pins.is_empty();
        let draw_def = if is_param_preview {
            self.def.materialize(None, None)
        } else {
            std::borrow::Cow::Borrowed(&self.def)
        };

        for (idx, g) in draw_def.graphics.iter().enumerate() {
            let is_sel = !is_param_preview && self.selected == Some(SelectedItem::Graphic(idx));
            self.draw_graphic(&painter, rect, g, is_sel);
        }

        // ピン描画
        for (idx, pin) in draw_def.pins.iter().enumerate() {
            let is_sel = !is_param_preview && self.selected == Some(SelectedItem::Pin(idx));
            let c = self.world_to_screen(pin.pos, rect);
            let pad_r = ((pin.pad_um as f64 * self.px_per_um) as f32 * 0.5).max(4.0);
            let hole_r = ((pin.drill_um as f64 * self.px_per_um) as f32 * 0.5).max(1.8);
            if is_sel {
                painter.circle_stroke(
                    c,
                    pad_r + 4.0,
                    Stroke::new(2.2_f32, Color32::from_rgb(56, 189, 248)),
                );
            }
            let pad_col = if pin.number == "1" {
                Color32::from_rgb(245, 158, 11)
            } else {
                Color32::from_rgb(218, 168, 86)
            };
            painter.circle(
                c,
                pad_r,
                pad_col,
                Stroke::new(1.2_f32, Color32::from_rgb(15, 23, 42)),
            );
            painter.circle_filled(c, hole_r, bg);
            let lbl = if pin.name.is_empty() || pin.name == pin.number {
                pin.number.clone()
            } else {
                format!("{}:{}", pin.number, pin.name)
            };
            painter.text(
                c + Vec2::new(0.0, -pad_r - 4.0),
                Align2::CENTER_BOTTOM,
                lbl,
                FontId::monospace(10.5),
                if dark { Color32::WHITE } else { Color32::BLACK },
            );
        }
        if is_param_preview {
            painter.text(
                rect.min + Vec2::new(12.0, 12.0),
                Align2::LEFT_TOP,
                "パラメトリック部品（NihiPerfCAD配置時に任意ピン数へ自動展開）",
                FontId::proportional(12.0),
                Color32::from_rgb(56, 189, 248),
            );
        }

        // ドラッグ描画プレビュー
        if let (Some(st), Some(cur)) = (self.draw_start, snapped) {
            let a = self.world_to_screen(st, rect);
            let b = self.world_to_screen(cur, rect);
            let preview_st = Stroke::new(1.8_f32, Color32::from_rgb(56, 189, 248));
            match self.tool {
                EditorTool::DrawRect => {
                    painter.rect_stroke(
                        Rect::from_two_pos(a, b),
                        CornerRadius::same(2),
                        preview_st,
                        StrokeKind::Outside,
                    );
                }
                EditorTool::DrawCircle => {
                    painter.circle_stroke(a, a.distance(b), preview_st);
                }
                EditorTool::DrawLine => {
                    painter.line_segment([a, b], preview_st);
                }
                _ => {}
            }
        }

        // スナップ十字＆ハサミアイコン等
        if let Some(sw) = snapped {
            let sc = self.world_to_screen(sw, rect);
            if rect.contains(sc) {
                let st = Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248));
                painter.line_segment([sc - Vec2::new(7.0, 0.0), sc + Vec2::new(7.0, 0.0)], st);
                painter.line_segment([sc - Vec2::new(0.0, 7.0), sc + Vec2::new(0.0, 7.0)], st);
            }
        }

        if response.hovered()
            && let Some(p_scr) = pointer_pos
            && matches!(self.tool, EditorTool::Delete)
        {
            draw_scissors_cursor(&painter, p_scr + Vec2::new(16.0, 16.0));
        }
    }

    fn handle_canvas_input(
        &mut self,
        ctx: &Context,
        response: &egui::Response,
        rect: Rect,
        pointer_pos: Option<Pos2>,
        raw_world: Option<Coord>,
        snapped: Option<Coord>,
    ) {
        // ドラッグ移動中の継続処理
        if let Some(mut dm) = self.drag_move.clone() {
            if let Some(sn) = snapped {
                let delta = sn.sub(dm.last_snapped);
                if delta != Coord::ZERO {
                    self.translate_item(dm.item, delta);
                    dm.last_snapped = sn;
                }
            }
            if !ctx.input(|i| i.pointer.primary_down()) {
                self.push_undo(dm.before);
                self.drag_move = None;
            } else {
                self.drag_move = Some(dm);
            }
            return;
        }

        match self.tool {
            EditorTool::Select => {
                if response.drag_started_by(PointerButton::Primary)
                    && let Some(p_scr) = ctx.input(|i| i.pointer.press_origin()).or(pointer_pos)
                {
                    let orig_w = self.screen_to_world(p_scr, rect);
                    if let Some(hit) = self.hit_test_item(orig_w) {
                        self.selected = Some(hit);
                        self.right_tab = RightTab::Inspector;
                        self.drag_move = Some(DragMoveState {
                            item: hit,
                            last_snapped: self.snap(orig_w),
                            before: self.def.clone(),
                        });
                    }
                } else if response.clicked_by(PointerButton::Primary)
                    && let Some(rw) = raw_world
                {
                    self.selected = self.hit_test_item(rw);
                    if self.selected.is_some() {
                        self.right_tab = RightTab::Inspector;
                    }
                }
            }

            EditorTool::AddPin => {
                if response.clicked_by(PointerButton::Secondary) {
                    self.tool = EditorTool::Select;
                } else if response.clicked_by(PointerButton::Primary)
                    && let Some(pos) = snapped
                {
                    let before = self.def.clone();
                    let num = self.next_pin_number();
                    self.def.pins.push(PinDef {
                        number: num.clone(),
                        name: num,
                        pos,
                        drill_um: 850,
                        pad_um: 1600,
                    });
                    self.selected = Some(SelectedItem::Pin(self.def.pins.len() - 1));
                    self.push_undo(before);
                    self.status_message = "ピンを追加しました．".to_string();
                }
            }

            EditorTool::DrawRect | EditorTool::DrawCircle | EditorTool::DrawLine => {
                if response.clicked_by(PointerButton::Secondary) {
                    self.draw_start = None;
                    self.tool = EditorTool::Select;
                } else if response.drag_started_by(PointerButton::Primary)
                    && let Some(p_scr) = ctx.input(|i| i.pointer.press_origin()).or(pointer_pos)
                {
                    self.draw_start = Some(self.snap(self.screen_to_world(p_scr, rect)));
                } else if response.drag_stopped_by(PointerButton::Primary)
                    && let (Some(st), Some(en)) = (self.draw_start.take(), snapped)
                    && st != en
                {
                    let before = self.def.clone();
                    let fill = self.draw_use_fill.then_some(self.draw_fill);
                    let prim = match self.tool {
                        EditorTool::DrawRect => GraphicPrimitive::Rect {
                            min: Coord::new(st.x.min(en.x), st.y.min(en.y)),
                            max: Coord::new(st.x.max(en.x), st.y.max(en.y)),
                            fill,
                            stroke: Some(self.draw_stroke),
                            stroke_width_um: self.draw_stroke_width_um,
                            corner_radius_um: 250,
                        },
                        EditorTool::DrawCircle => GraphicPrimitive::Circle {
                            center: st,
                            radius_um: (st.distance_um(en).round() as i32).max(200),
                            fill,
                            stroke: Some(self.draw_stroke),
                            stroke_width_um: self.draw_stroke_width_um,
                        },
                        _ => GraphicPrimitive::Line {
                            start: st,
                            end: en,
                            stroke: self.draw_stroke,
                            stroke_width_um: self.draw_stroke_width_um,
                        },
                    };
                    self.def.graphics.push(prim);
                    self.selected = Some(SelectedItem::Graphic(self.def.graphics.len() - 1));
                    self.push_undo(before);
                    self.status_message = "図形を追加しました．".to_string();
                }
            }

            EditorTool::AddText => {
                if response.clicked_by(PointerButton::Secondary) {
                    self.tool = EditorTool::Select;
                } else if response.clicked_by(PointerButton::Primary)
                    && let Some(pos) = snapped
                {
                    let before = self.def.clone();
                    self.def.graphics.push(GraphicPrimitive::Text {
                        pos,
                        text: self.draw_text_buf.clone(),
                        size_um: self.draw_text_size_um,
                        color: self.draw_stroke,
                    });
                    self.selected = Some(SelectedItem::Graphic(self.def.graphics.len() - 1));
                    self.push_undo(before);
                    self.status_message = "シルク文字を配置しました．".to_string();
                }
            }

            EditorTool::Delete => {
                if response.clicked_by(PointerButton::Secondary) {
                    self.tool = EditorTool::Select;
                } else if response.clicked_by(PointerButton::Primary)
                    && let Some(rw) = raw_world
                    && let Some(hit) = self.hit_test_item(rw)
                {
                    self.selected = Some(hit);
                    self.delete_selected_item();
                }
            }
        }
    }

    fn draw_editor_grid(&self, painter: &Painter, rect: Rect, dark: bool) {
        let step = self.grid_step_um.max(100) as f64;
        let px_step = step * self.px_per_um;
        let tl = self.screen_to_world(rect.min, rect);
        let br = self.screen_to_world(rect.max, rect);

        if px_step >= 7.0 {
            let sx = (tl.x as f64 / step).floor() as i32;
            let ex = (br.x as f64 / step).ceil() as i32;
            let sy = (tl.y as f64 / step).floor() as i32;
            let ey = (br.y as f64 / step).ceil() as i32;
            if (ex - sx) < 300 && (ey - sy) < 300 {
                let col = if dark {
                    Color32::from_rgba_unmultiplied(148, 163, 184, 24)
                } else {
                    Color32::from_rgba_unmultiplied(71, 85, 105, 32)
                };
                for ix in sx..=ex {
                    let p = self.world_to_screen(Coord::new(ix * (step as i32), 0), rect);
                    painter.line_segment(
                        [Pos2::new(p.x, rect.min.y), Pos2::new(p.x, rect.max.y)],
                        Stroke::new(1.0_f32, col),
                    );
                }
                for iy in sy..=ey {
                    let p = self.world_to_screen(Coord::new(0, iy * (step as i32)), rect);
                    painter.line_segment(
                        [Pos2::new(rect.min.x, p.y), Pos2::new(rect.max.x, p.y)],
                        Stroke::new(1.0_f32, col),
                    );
                }
            }
        }

        // 2.54mm ユニバーサル基板ランド穴ガイド（薄く表示して実寸感をつかみやすくする）
        let pitch = 2540.0;
        if pitch * self.px_per_um >= 12.0 {
            let sx = (tl.x as f64 / pitch).floor() as i32;
            let ex = (br.x as f64 / pitch).ceil() as i32;
            let sy = (tl.y as f64 / pitch).floor() as i32;
            let ey = (br.y as f64 / pitch).ceil() as i32;
            if (ex - sx) <= 45 && (ey - sy) <= 45 {
                let hole_col = if dark {
                    Color32::from_rgba_unmultiplied(218, 168, 86, 52)
                } else {
                    Color32::from_rgba_unmultiplied(160, 110, 35, 65)
                };
                let r = (450.0 * self.px_per_um) as f32;
                for ix in sx..=ex {
                    for iy in sy..=ey {
                        let c = self.world_to_screen(Coord::new(ix * 2540, iy * 2540), rect);
                        painter.circle_stroke(c, r.max(2.0), Stroke::new(1.0_f32, hole_col));
                    }
                }
            }
        }
    }

    fn draw_graphic(&self, painter: &Painter, rect: Rect, g: &GraphicPrimitive, selected: bool) {
        let sel_stroke = Stroke::new(2.2_f32, Color32::from_rgb(56, 189, 248));
        match g {
            GraphicPrimitive::Rect {
                min,
                max,
                fill,
                stroke,
                stroke_width_um,
                corner_radius_um,
            } => {
                let r = Rect::from_two_pos(
                    self.world_to_screen(*min, rect),
                    self.world_to_screen(*max, rect),
                );
                let rounding =
                    ((*corner_radius_um as f64 * self.px_per_um) as f32).clamp(0.0, 16.0);
                let st = if selected {
                    sel_stroke
                } else {
                    stroke
                        .map(|c| {
                            Stroke::new(
                                ((*stroke_width_um as f64 * self.px_per_um) as f32).max(1.0),
                                rgba(c),
                            )
                        })
                        .unwrap_or(Stroke::NONE)
                };
                painter.rect(
                    r,
                    rounding,
                    fill.map(rgba).unwrap_or(Color32::TRANSPARENT),
                    st,
                    StrokeKind::Outside,
                );
            }
            GraphicPrimitive::Circle {
                center,
                radius_um,
                fill,
                stroke,
                stroke_width_um,
            } => {
                let c = self.world_to_screen(*center, rect);
                let r = ((*radius_um as f64 * self.px_per_um) as f32).max(2.0);
                let st = if selected {
                    sel_stroke
                } else {
                    stroke
                        .map(|s| {
                            Stroke::new(
                                ((*stroke_width_um as f64 * self.px_per_um) as f32).max(1.0),
                                rgba(s),
                            )
                        })
                        .unwrap_or(Stroke::NONE)
                };
                painter.circle(c, r, fill.map(rgba).unwrap_or(Color32::TRANSPARENT), st);
            }
            GraphicPrimitive::Line {
                start,
                end,
                stroke,
                stroke_width_um,
            } => {
                let st = if selected {
                    sel_stroke
                } else {
                    Stroke::new(
                        ((*stroke_width_um as f64 * self.px_per_um) as f32).max(1.2),
                        rgba(*stroke),
                    )
                };
                painter.line_segment(
                    [
                        self.world_to_screen(*start, rect),
                        self.world_to_screen(*end, rect),
                    ],
                    st,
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
                    .map(|p| self.world_to_screen(*p, rect))
                    .collect();
                let st = if selected {
                    sel_stroke
                } else {
                    Stroke::new(
                        ((*stroke_width_um as f64 * self.px_per_um) as f32).max(1.2),
                        rgba(*stroke),
                    )
                };
                if *closed && pts.len() >= 3 {
                    painter.add(Shape::convex_polygon(
                        pts,
                        fill.map(rgba).unwrap_or(Color32::TRANSPARENT),
                        st,
                    ));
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
                let p = self.world_to_screen(*pos, rect);
                let sz = ((*size_um as f64 * self.px_per_um) as f32).clamp(8.0, 28.0);
                let col = if selected {
                    Color32::from_rgb(56, 189, 248)
                } else {
                    rgba(*color)
                };
                painter.text(
                    p,
                    Align2::CENTER_CENTER,
                    text,
                    FontId::proportional(sz),
                    col,
                );
            }
        }
    }

    fn show_template_dialog(&mut self, ctx: &Context) {
        if !self.template_dialog_open {
            return;
        }
        let mut open = self.template_dialog_open;
        let mut created: Option<(ComponentDef, String, String)> = None;

        Window::new("テンプレートから新規部品を作成")
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.label(RichText::new("1. DIP / 2列IC・モジュール").strong());
                ui.horizontal(|ui| {
                    ui.label("総ピン数:");
                    ui.add(egui::DragValue::new(&mut self.tmpl_dip_pins).range(4..=64));
                    ui.label("列間隔(µm):");
                    ui.add(egui::DragValue::new(&mut self.tmpl_dip_spacing_um).range(5080..=25400));
                    if ui.small_button("300mil").clicked() {
                        self.tmpl_dip_spacing_um = 7620;
                    }
                    if ui.small_button("600mil").clicked() {
                        self.tmpl_dip_spacing_um = 15240;
                    }
                });
                if ui.button("DIP テンプレートを生成").clicked() {
                    let n = (self.tmpl_dip_pins / 2 * 2).max(4);
                    let folder = format!("dip{n}_custom");
                    let def = make_dip_template(
                        &format!("ic/{folder}"),
                        &format!("DIP-{n} IC"),
                        n,
                        self.tmpl_dip_spacing_um,
                    );
                    created = Some((def, "ic".to_string(), folder));
                }

                ui.separator();
                ui.label(RichText::new("2. 1列ピンヘッダ / コネクタ").strong());
                ui.horizontal(|ui| {
                    ui.label("ピン数:");
                    ui.add(egui::DragValue::new(&mut self.tmpl_header_pins).range(1..=40));
                    if ui.button("ピンヘッダを生成").clicked() {
                        let n = self.tmpl_header_pins.max(1);
                        let folder = format!("pin_header_1x{n}");
                        let def = make_header_template(
                            &format!("connector/{folder}"),
                            &format!("Pin Header 1x{n}"),
                            n,
                        );
                        created = Some((def, "connector".to_string(), folder));
                    }
                });

                ui.separator();
                ui.label(
                    RichText::new("3. 可変スパン2端子部品（抵抗・コンデンサ・ダイオード）")
                        .strong(),
                );
                if ui.button("2端子 伸縮部品を生成").clicked() {
                    let folder = "axial_custom".to_string();
                    let def = make_variable_span_template(
                        &format!("custom/{folder}"),
                        "New 2-Pin Axial Part",
                    );
                    created = Some((def, "custom".to_string(), folder));
                }
            });

        if let Some((def, cat, folder)) = created {
            let before = self.def.clone();
            self.def = def;
            self.category_folder = cat;
            self.part_folder = folder;
            self.kicad_fp_text.clear();
            self.kicad_sym_text.clear();
            self.push_undo(before);
            self.selected = None;
            self.needs_fit = true;
            self.template_dialog_open = false;
            self.status_message = "テンプレートを生成しました．".to_string();
        } else {
            self.template_dialog_open = open;
        }
    }

    fn show_unsaved_close_dialog(&mut self, ctx: &Context) {
        if !self.pending_close_confirm {
            return;
        }
        let lang = self.settings.language;
        let screen_rect = ctx.screen_rect();
        egui::Area::new(egui::Id::new("libed_unsaved_backdrop"))
            .order(egui::Order::Middle)
            .fixed_pos(screen_rect.min)
            .interactable(true)
            .show(ctx, |ui| {
                ui.allocate_response(screen_rect.size(), Sense::click());
                ui.painter().rect_filled(
                    screen_rect,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(0, 0, 0, 120),
                );
            });

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.pending_close_confirm = false;
            return;
        }

        let mut open = true;
        let mut choice: Option<u8> = None;
        Window::new(tr(lang, "unsaved.title"))
            .id(egui::Id::new("libed_unsaved_confirm_dialog"))
            .order(egui::Order::Foreground)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_min_width(360.0);
                ui.add_space(4.0);
                ui.label(RichText::new(tr(lang, "unsaved.msg_close")).size(14.0));
                ui.add_space(6.0);
                ui.label(
                    RichText::new(self.def.display_name(lang).to_string())
                        .monospace()
                        .weak(),
                );
                ui.add_space(12.0);
                ui.separator();
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(tr(lang, "unsaved.save_close"))
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(2, 132, 199)),
                        )
                        .clicked()
                    {
                        choice = Some(1);
                    }
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new(tr(lang, "unsaved.dont_save"))
                                    .color(Color32::from_rgb(239, 68, 68)),
                            )
                            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(239, 68, 68))),
                        )
                        .clicked()
                    {
                        choice = Some(2);
                    }
                    if ui.button(tr(lang, "unsaved.cancel")).clicked() {
                        choice = Some(3);
                    }
                });
            });

        if !open || choice == Some(3) {
            self.pending_close_confirm = false;
            return;
        }
        match choice {
            Some(1) => {
                self.pending_close_confirm = false;
                if self.save_current_component() {
                    self.allowed_to_close = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Some(2) => {
                self.pending_close_confirm = false;
                self.allowed_to_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            _ => {}
        }
    }

    fn show_error_dialog(&mut self, ctx: &Context) {
        let Some(err) = self.active_error.clone() else {
            return;
        };
        let mut open = true;
        Window::new("⚠ エラー")
            .open(&mut open)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.colored_label(
                    Color32::from_rgb(239, 68, 68),
                    RichText::new(format!("[{}] {}", err.code, err.title)).strong(),
                );
                ui.monospace(&err.detail);
                if let Some(h) = &err.hint {
                    ui.colored_label(Color32::from_rgb(56, 189, 248), format!("ヒント: {h}"));
                }
                ui.horizontal(|ui| {
                    if ui.button("📋 エラー内容をコピー").clicked() {
                        ctx.copy_text(err.to_copy_text());
                    }
                    if ui.button("閉じる").clicked() {
                        self.active_error = None;
                    }
                });
            });
        if !open {
            self.active_error = None;
        }
    }
}

fn edit_opt_color(ui: &mut Ui, label: &str, opt: &mut Option<[u8; 4]>) {
    ui.horizontal(|ui| {
        let mut enabled = opt.is_some();
        if ui.checkbox(&mut enabled, label).changed() {
            *opt = if enabled {
                Some([203, 213, 225, 255])
            } else {
                None
            };
        }
        if let Some(col) = opt {
            ui.color_edit_button_srgba_unmultiplied(col);
        }
    });
}

fn rgba(c: [u8; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn draw_scissors_cursor(painter: &Painter, pivot: Pos2) {
    let outline = Color32::from_rgba_unmultiplied(15, 23, 42, 220);
    let ang = 0.4_f32;
    let d1 = Vec2::new(ang.cos(), -ang.sin());
    let d2 = Vec2::new(ang.cos(), ang.sin());
    let t1 = pivot + d1 * 12.0;
    let t2 = pivot + d2 * 12.0;
    let h1 = pivot - d1 * 8.0;
    let h2 = pivot - d2 * 8.0;
    painter.line_segment([h1, t1], Stroke::new(4.0_f32, outline));
    painter.line_segment([h2, t2], Stroke::new(4.0_f32, outline));
    painter.line_segment([pivot, t1], Stroke::new(2.0_f32, Color32::LIGHT_GRAY));
    painter.line_segment([pivot, t2], Stroke::new(2.0_f32, Color32::LIGHT_GRAY));
    painter.circle_stroke(
        h1,
        4.0,
        Stroke::new(2.0_f32, Color32::from_rgb(239, 68, 68)),
    );
    painter.circle_stroke(
        h2,
        4.0,
        Stroke::new(2.0_f32, Color32::from_rgb(239, 68, 68)),
    );
}

fn make_blank_component() -> ComponentDef {
    ComponentDef {
        schema_version: COMPONENT_SCHEMA_VERSION,
        id: "custom/new_part".to_string(),
        name: "New Component".to_string(),
        name_i18n: BTreeMap::new(),
        category: "Other".to_string(),
        ref_prefix: "U".to_string(),
        default_value: String::new(),
        description: String::new(),
        description_i18n: BTreeMap::new(),
        variable_span: false,
        min_span_um: 2540,
        default_span_um: 10160,
        span_body_length_um: 6000,
        span_body_width_um: 2400,
        span_body_color: [214, 184, 138, 255],
        polarity_band_color: None,
        parametric: None,
        pins: vec![PinDef {
            number: "1".to_string(),
            name: "1".to_string(),
            pos: Coord::ZERO,
            drill_um: 850,
            pad_um: 1600,
        }],
        graphics: Vec::new(),
        body_bounds: None,
        kicad_footprints: Vec::new(),
        kicad_symbols: Vec::new(),
        top_image_path: None,
    }
}

fn make_dip_template(id: &str, name: &str, total_pins: usize, row_spacing_um: i32) -> ComponentDef {
    let half = (total_pins / 2).max(2);
    let mut pins = Vec::with_capacity(half * 2);
    for i in 0..half {
        pins.push(PinDef {
            number: format!("{}", i + 1),
            name: format!("{}", i + 1),
            pos: Coord::new(0, (i as i32) * 2540),
            drill_um: 800,
            pad_um: 1500,
        });
    }
    for i in 0..half {
        let row = (half - 1 - i) as i32;
        pins.push(PinDef {
            number: format!("{}", half + i + 1),
            name: format!("{}", half + i + 1),
            pos: Coord::new(row_spacing_um, row * 2540),
            drill_um: 800,
            pad_um: 1500,
        });
    }
    let max_y = (half as i32 - 1) * 2540 + 1150;
    let graphics = vec![
        GraphicPrimitive::Rect {
            min: Coord::new(650, -1150),
            max: Coord::new(row_spacing_um - 650, max_y),
            fill: Some([30, 34, 42, 255]),
            stroke: Some([203, 213, 225, 255]),
            stroke_width_um: 220,
            corner_radius_um: 300,
        },
        GraphicPrimitive::Circle {
            center: Coord::new(row_spacing_um / 2, -1150),
            radius_um: 900,
            fill: Some([71, 85, 105, 255]),
            stroke: Some([203, 213, 225, 255]),
            stroke_width_um: 180,
        },
        GraphicPrimitive::Circle {
            center: Coord::new(1700, 100),
            radius_um: 550,
            fill: Some([248, 250, 252, 255]),
            stroke: None,
            stroke_width_um: 120,
        },
    ];
    ComponentDef {
        schema_version: COMPONENT_SCHEMA_VERSION,
        id: id.to_string(),
        name: name.to_string(),
        name_i18n: BTreeMap::new(),
        category: "ICs & Sockets".to_string(),
        ref_prefix: "U".to_string(),
        default_value: name.to_string(),
        description: format!("{total_pins}-pin DIP package"),
        description_i18n: BTreeMap::new(),
        variable_span: false,
        min_span_um: 2540,
        default_span_um: 10160,
        span_body_length_um: 6000,
        span_body_width_um: 2400,
        span_body_color: [30, 34, 42, 255],
        polarity_band_color: None,
        parametric: None,
        pins,
        graphics,
        body_bounds: None,
        kicad_footprints: Vec::new(),
        kicad_symbols: Vec::new(),
        top_image_path: None,
    }
}

fn make_header_template(id: &str, name: &str, count: usize) -> ComponentDef {
    let mut pins = Vec::with_capacity(count);
    for i in 0..count {
        pins.push(PinDef {
            number: format!("{}", i + 1),
            name: format!("{}", i + 1),
            pos: Coord::new((i as i32) * 2540, 0),
            drill_um: 1000,
            pad_um: 1700,
        });
    }
    let graphics = vec![
        GraphicPrimitive::Rect {
            min: Coord::new(-1270, -1270),
            max: Coord::new((count as i32 - 1) * 2540 + 1270, 1270),
            fill: Some([30, 34, 42, 255]),
            stroke: Some([148, 163, 184, 255]),
            stroke_width_um: 200,
            corner_radius_um: 200,
        },
        GraphicPrimitive::Rect {
            min: Coord::new(-1050, -1050),
            max: Coord::new(1050, 1050),
            fill: None,
            stroke: Some([245, 158, 11, 255]),
            stroke_width_um: 220,
            corner_radius_um: 0,
        },
    ];
    ComponentDef {
        schema_version: COMPONENT_SCHEMA_VERSION,
        id: id.to_string(),
        name: name.to_string(),
        name_i18n: BTreeMap::new(),
        category: "Connectors & Headers".to_string(),
        ref_prefix: "J".to_string(),
        default_value: format!("Conn_01x{count:02}"),
        description: format!("2.54mm pitch 1x{count} pin header"),
        description_i18n: BTreeMap::new(),
        variable_span: false,
        min_span_um: 2540,
        default_span_um: 10160,
        span_body_length_um: 6000,
        span_body_width_um: 2400,
        span_body_color: [30, 34, 42, 255],
        polarity_band_color: None,
        parametric: None,
        pins,
        graphics,
        body_bounds: None,
        kicad_footprints: Vec::new(),
        kicad_symbols: Vec::new(),
        top_image_path: None,
    }
}

fn make_variable_span_template(id: &str, name: &str) -> ComponentDef {
    ComponentDef {
        schema_version: COMPONENT_SCHEMA_VERSION,
        id: id.to_string(),
        name: name.to_string(),
        name_i18n: BTreeMap::new(),
        category: "Resistors".to_string(),
        ref_prefix: "R".to_string(),
        default_value: "10k".to_string(),
        description: "Variable-span 2-pin through-hole component".to_string(),
        description_i18n: BTreeMap::new(),
        variable_span: true,
        min_span_um: 2540,
        default_span_um: 10160,
        span_body_length_um: 6200,
        span_body_width_um: 2300,
        span_body_color: [214, 184, 138, 255],
        polarity_band_color: None,
        parametric: None,
        pins: vec![
            PinDef {
                number: "1".to_string(),
                name: "1".to_string(),
                pos: Coord::ZERO,
                drill_um: 800,
                pad_um: 1500,
            },
            PinDef {
                number: "2".to_string(),
                name: "2".to_string(),
                pos: Coord::new(10160, 0),
                drill_um: 800,
                pad_um: 1500,
            },
        ],
        graphics: Vec::new(),
        body_bounds: None,
        kicad_footprints: Vec::new(),
        kicad_symbols: Vec::new(),
        top_image_path: None,
    }
}

fn apply_theme(ctx: &Context, mode: ThemeMode) {
    let mut visuals = match mode {
        ThemeMode::Dark => {
            let mut v = Visuals::dark();
            v.panel_fill = Color32::from_rgb(26, 31, 41);
            v.window_fill = Color32::from_rgb(30, 36, 48);
            v.extreme_bg_color = Color32::from_rgb(18, 22, 30);
            v
        }
        ThemeMode::Light => {
            let mut v = Visuals::light();
            v.panel_fill = Color32::from_rgb(246, 248, 251);
            v.window_fill = Color32::from_rgb(255, 255, 255);
            v
        }
    };
    visuals.window_corner_radius = CornerRadius::same(6);
    ctx.set_visuals(visuals);
}

fn install_fonts_for_language(ctx: &Context, lang: Language) {
    let mut fonts = FontDefinitions::default();
    let candidates = nihiperfcad_core::i18n::system_font_candidates(lang);
    let mut loaded = Vec::new();
    for (name, p) in candidates {
        if let Ok(bytes) = std::fs::read(&p) {
            fonts
                .font_data
                .insert(name.clone(), Arc::new(FontData::from_owned(bytes)));
            loaded.push(name);
        }
    }
    if loaded.is_empty() {
        return;
    }
    if let Some(list) = fonts.families.get_mut(&FontFamily::Proportional) {
        for (i, nm) in loaded.iter().enumerate() {
            list.insert(i, nm.clone());
        }
    }
    if let Some(list) = fonts.families.get_mut(&FontFamily::Monospace) {
        for nm in &loaded {
            list.push(nm.clone());
        }
    }
    ctx.set_fonts(fonts);
}
