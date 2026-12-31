use crate::app::{EditorTool, NihiPerfCadApp};
use crate::canvas::draw_component_preview;
use crate::theme::rgba_to_color32;
use egui::{Color32, Context, CornerRadius, RichText, Stroke, Ui, Vec2};
use nihiperfcad_core::command::DeleteFilter;
use nihiperfcad_core::config::ThemeMode;
use nihiperfcad_core::error::LogLevel;
use nihiperfcad_core::export::ExportOptions;
use nihiperfcad_core::i18n::tr;
use nihiperfcad_core::model::{AngleMode, EntityId, Rotation, Side, SnapMode, WireKind};
use nihiperfcad_core::netlist::DrcSeverity;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeftTab {
    Components,
    Boards,
    UnplacedNetlist,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RightTab {
    Properties,
    Layers,
    NetDrc,
    Logs,
}

pub fn show_top_bars(app: &mut NihiPerfCadApp, ctx: &Context) {
    let lang = app.settings.language;
    // 1. メニューバー
    egui::TopBottomPanel::top("top_menu_bar").show(ctx, |ui| {
        egui::menu::bar(ui, |ui| {
            ui.menu_button(tr(lang, "menu.file"), |ui| {
                if ui.button(tr(lang, "file.new")).clicked() {
                    let b = app.current_board();
                    app.request_new_project(b);
                    ui.close_menu();
                }
                if ui.button(tr(lang, "file.open")).clicked() {
                    app.request_open_project_dialog();
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        app.current_file.is_some(),
                        egui::Button::new(tr(lang, "file.reload_disk")),
                    )
                    .clicked()
                {
                    app.request_reload_from_disk();
                    ui.close_menu();
                }
                ui.menu_button(tr(lang, "file.recent"), |ui| {
                    if app.settings.recent_files.is_empty() {
                        ui.label(tr(lang, "file.no_recent"));
                    } else {
                        let list = app.settings.recent_files.clone();
                        for entry in list {
                            if ui.button(&entry).clicked() {
                                let resolved = app.roots.resolve_user_path(&entry);
                                app.request_open_project_path(resolved);
                                ui.close_menu();
                            }
                        }
                    }
                });
                ui.separator();
                if ui.button(tr(lang, "file.save")).clicked() {
                    app.save_project_current();
                    ui.close_menu();
                }
                if ui.button(tr(lang, "file.save_as")).clicked() {
                    app.save_project_as_dialog();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "file.custom_board")).clicked() {
                    app.open_custom_board_dialog();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "file.export_2d_bom")).clicked() {
                    app.open_export_dialog();
                    ui.close_menu();
                }
                if ui.button(tr(lang, "file.export_3d")).clicked() {
                    app.open_export_dialog_3d();
                    ui.close_menu();
                }
                if ui.button(tr(lang, "file.copy_clipboard")).clicked() {
                    let opts = ExportOptions {
                        view_side: app.canvas.view_side,
                        mirror_horizontal: app.canvas.mirror_horizontal,
                        ..Default::default()
                    };
                    app.copy_board_image_to_clipboard(&opts);
                    ui.close_menu();
                }
                if ui.button(tr(lang, "file.export_bom")).clicked() {
                    app.export_bom_dialog();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "file.exit")).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

            ui.menu_button(tr(lang, "menu.edit"), |ui| {
                let undo_text = match app.history.undo_label() {
                    Some(l) => format!("{}: {l} (Ctrl+Z)", tr(lang, "edit.undo")),
                    None => format!("{} (Ctrl+Z)", tr(lang, "edit.undo")),
                };
                if ui
                    .add_enabled(app.history.can_undo(), egui::Button::new(undo_text))
                    .clicked()
                {
                    app.undo();
                    ui.close_menu();
                }
                let redo_text = match app.history.redo_label() {
                    Some(l) => format!("{}: {l} (Ctrl+Y)", tr(lang, "edit.redo")),
                    None => format!("{} (Ctrl+Y)", tr(lang, "edit.redo")),
                };
                if ui
                    .add_enabled(app.history.can_redo(), egui::Button::new(redo_text))
                    .clicked()
                {
                    app.redo();
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .add_enabled(
                        !app.selection.is_empty(),
                        egui::Button::new(tr(lang, "edit.copy")),
                    )
                    .clicked()
                {
                    app.copy_selection_to_clipboard();
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        !app.clipboard.is_empty(),
                        egui::Button::new(tr(lang, "edit.paste")),
                    )
                    .clicked()
                {
                    app.start_paste_mode();
                    ui.close_menu();
                }
                let kb = app.settings.keybindings.clone();
                if ui
                    .add_enabled(
                        !app.selection.is_empty(),
                        egui::Button::new(format!(
                            "{} ({})",
                            tr(lang, "edit.duplicate"),
                            kb.duplicate
                        )),
                    )
                    .clicked()
                {
                    app.start_duplicate_mode();
                    ui.close_menu();
                }
                if ui.button(tr(lang, "edit.select_all")).clicked() {
                    app.select_all();
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .add_enabled(
                        !app.selection.is_empty(),
                        egui::Button::new(format!(
                            "{} ({})",
                            tr(lang, "edit.rotate_cw"),
                            kb.rotate_cw
                        )),
                    )
                    .clicked()
                {
                    app.rotate_action(true);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        !app.selection.is_empty(),
                        egui::Button::new(format!(
                            "{} ({})",
                            tr(lang, "edit.rotate_ccw"),
                            kb.rotate_ccw
                        )),
                    )
                    .clicked()
                {
                    app.rotate_action(false);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        !app.selection.is_empty(),
                        egui::Button::new(format!(
                            "{} ({})",
                            tr(lang, "edit.side_top"),
                            kb.set_side_top
                        )),
                    )
                    .clicked()
                {
                    app.set_side_action(Side::Top);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        !app.selection.is_empty(),
                        egui::Button::new(format!(
                            "{} ({})",
                            tr(lang, "edit.side_bottom"),
                            kb.set_side_bottom
                        )),
                    )
                    .clicked()
                {
                    app.set_side_action(Side::Bottom);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        !app.selection.is_empty(),
                        egui::Button::new(format!(
                            "{} ({})",
                            tr(lang, "edit.mirror_x"),
                            kb.mirror_x
                        )),
                    )
                    .clicked()
                {
                    app.mirror_x_action();
                    ui.close_menu();
                }
                ui.separator();
                let has_sel = !app.selection.is_empty();
                if ui
                    .add_enabled(has_sel, egui::Button::new(tr(lang, "edit.delete_selected")))
                    .clicked()
                {
                    app.delete_selection_filtered(DeleteFilter::All);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        has_sel,
                        egui::Button::new(tr(lang, "edit.delete_wires_only")),
                    )
                    .clicked()
                {
                    app.delete_selection_filtered(DeleteFilter::WiresOnly);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        has_sel,
                        egui::Button::new(tr(lang, "edit.delete_comps_only")),
                    )
                    .clicked()
                {
                    app.delete_selection_filtered(DeleteFilter::ComponentsOnly);
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        has_sel,
                        egui::Button::new(tr(lang, "edit.delete_texts_only")),
                    )
                    .clicked()
                {
                    app.delete_selection_filtered(DeleteFilter::TextsOnly);
                    ui.close_menu();
                }
            });

            ui.menu_button(tr(lang, "menu.view"), |ui| {
                let kb = app.settings.keybindings.clone();
                if ui.button(tr(lang, "view.open_3d_viewer")).clicked() {
                    app.toggle_3d_viewer();
                    ui.close_menu();
                }
                ui.separator();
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
                if ui.button(tr(lang, "view.zoom_in")).clicked() {
                    app.canvas.px_per_um = (app.canvas.px_per_um * 1.25).clamp(0.0015, 0.14);
                    ui.close_menu();
                }
                if ui.button(tr(lang, "view.zoom_out")).clicked() {
                    app.canvas.px_per_um = (app.canvas.px_per_um * 0.8).clamp(0.0015, 0.14);
                    ui.close_menu();
                }
                ui.separator();
                ui.checkbox(&mut app.settings.grid_visible, tr(lang, "view.grid"));
                ui.checkbox(&mut app.settings.show_rulers, tr(lang, "view.rulers"));
                ui.checkbox(&mut app.settings.show_ratsnest, tr(lang, "view.ratsnest"));
                ui.checkbox(
                    &mut app.settings.show_drc_markers,
                    tr(lang, "view.drc_markers"),
                );
                ui.separator();
                ui.checkbox(
                    &mut app.settings.window.left_panel_open,
                    tr(lang, "view.left_panel"),
                );
                ui.checkbox(
                    &mut app.settings.window.right_panel_open,
                    tr(lang, "view.right_panel"),
                );
                ui.separator();
                let next_theme_label = match app.settings.theme {
                    ThemeMode::Dark => tr(lang, "view.switch_light"),
                    ThemeMode::Light => tr(lang, "view.switch_dark"),
                };
                if ui.button(next_theme_label).clicked() {
                    app.settings.theme = match app.settings.theme {
                        ThemeMode::Dark => ThemeMode::Light,
                        ThemeMode::Light => ThemeMode::Dark,
                    };
                    app.save_settings_safely();
                    ui.close_menu();
                }
            });

            ui.menu_button(tr(lang, "menu.tools"), |ui| {
                let kb = app.settings.keybindings.clone();
                if ui
                    .button(format!("{} (Esc)", tr(lang, "tool.select")))
                    .clicked()
                {
                    app.cancel_current_tool();
                    ui.close_menu();
                }
                if ui
                    .button(format!(
                        "{} ({})",
                        tr(lang, "tool.palette_search"),
                        kb.component_palette
                    ))
                    .clicked()
                {
                    app.settings.window.left_panel_open = true;
                    app.left_tab = LeftTab::Components;
                    app.focus_palette_search = true;
                    ui.close_menu();
                }
                if ui
                    .button(format!("{} ({})", tr(lang, "tool.wire"), kb.wire_mode))
                    .clicked()
                {
                    app.start_wire_mode();
                    ui.close_menu();
                }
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
                    .button(format!("{} ({})", tr(lang, "tool.delete"), kb.delete_mode))
                    .clicked()
                {
                    app.tool = EditorTool::Delete;
                    ui.close_menu();
                }
                ui.separator();
                if ui
                    .button(format!("{} ({})", tr(lang, "tool.via"), kb.place_via))
                    .clicked()
                {
                    app.tool = EditorTool::PlaceVia;
                    ui.close_menu();
                }
                if ui
                    .button(format!(
                        "{} ({})",
                        tr(lang, "tool.pattern_cut"),
                        kb.place_pattern_cut
                    ))
                    .clicked()
                {
                    app.tool = EditorTool::PlacePatternCut;
                    ui.close_menu();
                }
                if ui
                    .button(format!("{} ({})", tr(lang, "tool.text"), kb.place_text))
                    .clicked()
                {
                    app.tool = EditorTool::PlaceText;
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "tool.ai_console")).clicked() {
                    app.open_agent_console_dialog();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "tool.clear_net_hl")).clicked() {
                    app.highlighted_net = None;
                    ui.close_menu();
                }
                if ui.button(tr(lang, "tool.run_drc")).clicked() {
                    app.recompute_analysis();
                    app.settings.window.right_panel_open = true;
                    app.right_tab = RightTab::NetDrc;
                    ui.close_menu();
                }
            });

            ui.menu_button(tr(lang, "menu.netlist"), |ui| {
                if ui.button(tr(lang, "net.import")).clicked() {
                    app.import_kicad_netlist_dialog();
                    ui.close_menu();
                }
                if let Some(nl) = app.project.imported_netlist.clone() {
                    if ui.button(tr(lang, "net.edit_map")).clicked() {
                        app.dialogs.netlist_map =
                            Some(crate::dialogs::NetlistMapDialogState { netlist: nl });
                        ui.close_menu();
                    }
                    if ui.button(tr(lang, "net.show_unplaced")).clicked() {
                        app.settings.window.left_panel_open = true;
                        app.left_tab = LeftTab::UnplacedNetlist;
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.button(tr(lang, "net.export")).clicked() {
                    app.export_kicad_netlist_dialog();
                    ui.close_menu();
                }
            });

            ui.menu_button(tr(lang, "menu.library"), |ui| {
                if ui.button(tr(lang, "lib.launch_editor")).clicked() {
                    app.launch_library_editor();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "lib.reload")).clicked() {
                    app.reload_libraries();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "lib.custom_comp")).clicked() {
                    app.open_custom_component_dialog();
                    ui.close_menu();
                }
                if ui.button(tr(lang, "lib.custom_board")).clicked() {
                    app.open_custom_board_dialog();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "lib.kicad_import")).clicked() {
                    app.open_kicad_import_dialog();
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "lib.how_to_create")).clicked() {
                    app.open_how_to_create_guide();
                    ui.close_menu();
                }
                if ui.button(tr(lang, "lib.open_folder")).clicked() {
                    let p = app.roots.library_dir();
                    app.open_folder_in_explorer(&p);
                    ui.close_menu();
                }
            });

            ui.menu_button(tr(lang, "menu.settings_help"), |ui| {
                if ui.button(tr(lang, "help.settings")).clicked() {
                    app.dialogs.settings_open = true;
                    ui.close_menu();
                }
                if ui.button(tr(lang, "help.open_logs")).clicked() {
                    let p = app.roots.logs_dir();
                    app.open_folder_in_explorer(&p);
                    ui.close_menu();
                }
                ui.separator();
                if ui.button(tr(lang, "help.shortcuts")).clicked() {
                    app.dialogs.shortcuts_help_open = true;
                    ui.close_menu();
                }
                if ui.button(tr(lang, "help.about")).clicked() {
                    app.dialogs.about_open = true;
                    ui.close_menu();
                }
            });

            // 右上端にダーク／ライトテーマ切替ボタンを配置
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let theme_btn = match app.settings.theme {
                    ThemeMode::Dark => tr(lang, "tb.light"),
                    ThemeMode::Light => tr(lang, "tb.dark"),
                };
                let hover_tip = match app.settings.theme {
                    ThemeMode::Dark => tr(lang, "view.switch_light"),
                    ThemeMode::Light => tr(lang, "view.switch_dark"),
                };
                if ui.button(theme_btn).on_hover_text(hover_tip).clicked() {
                    app.settings.theme = match app.settings.theme {
                        ThemeMode::Dark => ThemeMode::Light,
                        ThemeMode::Light => ThemeMode::Dark,
                    };
                    app.save_settings_safely();
                }
            });
        });
    });

    // 2. メインツールバー（画面幅に応じて自動折り返し → 狭小解像度でも崩れない）
    egui::TopBottomPanel::top("main_toolbar").show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            // Undo / Redo
            if ui
                .add_enabled(
                    app.history.can_undo(),
                    egui::Button::new(tr(lang, "tb.undo")),
                )
                .on_hover_text("Ctrl+Z")
                .clicked()
            {
                app.undo();
            }
            if ui
                .add_enabled(
                    app.history.can_redo(),
                    egui::Button::new(tr(lang, "tb.redo")),
                )
                .on_hover_text("Ctrl+Y")
                .clicked()
            {
                app.redo();
            }
            ui.separator();

            let kb = app.settings.keybindings.clone();
            // 編集ツール群
            if ui
                .selectable_label(
                    matches!(app.tool, EditorTool::Select),
                    tr(lang, "tool.select"),
                )
                .on_hover_text("Esc")
                .clicked()
            {
                app.cancel_current_tool();
            }
            if ui
                .selectable_label(
                    matches!(app.tool, EditorTool::Wire { .. }),
                    tr(lang, "tool.wire"),
                )
                .on_hover_text(&kb.wire_mode)
                .clicked()
            {
                app.start_wire_mode();
            }
            if ui
                .selectable_label(
                    matches!(app.tool, EditorTool::Move { .. }),
                    tr(lang, "tool.move"),
                )
                .on_hover_text(&kb.move_mode)
                .clicked()
            {
                app.start_move_mode(false);
            }
            if ui
                .selectable_label(
                    matches!(app.tool, EditorTool::Drag { .. }),
                    tr(lang, "tool.drag"),
                )
                .on_hover_text(&kb.drag_mode)
                .clicked()
            {
                app.start_move_mode(true);
            }
            if ui
                .selectable_label(
                    matches!(app.tool, EditorTool::Delete),
                    tr(lang, "tool.delete"),
                )
                .on_hover_text(&kb.delete_mode)
                .clicked()
            {
                app.tool = EditorTool::Delete;
            }
            if ui
                .selectable_label(
                    matches!(app.tool, EditorTool::PlaceVia),
                    tr(lang, "tool.via"),
                )
                .on_hover_text(&kb.place_via)
                .clicked()
            {
                app.tool = EditorTool::PlaceVia;
            }
            if ui
                .selectable_label(
                    matches!(app.tool, EditorTool::PlacePatternCut),
                    tr(lang, "tool.pattern_cut"),
                )
                .on_hover_text(&kb.place_pattern_cut)
                .clicked()
            {
                app.tool = EditorTool::PlacePatternCut;
            }
            if ui
                .selectable_label(
                    matches!(app.tool, EditorTool::PlaceText),
                    tr(lang, "tool.text"),
                )
                .on_hover_text(&kb.place_text)
                .clicked()
            {
                app.tool = EditorTool::PlaceText;
            }

            ui.separator();

            // 配線種別・太さセレクタ（KiCad風に線幅も常時選択・数値入力可能）
            ui.label(tr(lang, "tb.wire_label"));
            let side_btn = ui
                .button(app.active_wire_side.label(lang))
                .on_hover_text("Tab");
            if side_btn.clicked() {
                app.active_wire_side = app.active_wire_side.flip();
            }

            for kind in WireKind::ALL {
                let col = rgba_to_color32(
                    app.settings
                        .wire_colors
                        .color_for(app.active_wire_side, kind),
                );
                let active = app.active_wire_kind == kind;
                let resp = wire_swatch_button(ui, kind.short_label(lang), col, active);
                if resp.clicked() {
                    app.active_wire_kind = kind;
                    if !matches!(app.tool, EditorTool::Wire { .. }) {
                        app.start_wire_mode();
                    }
                }
            }

            // KiCad風 配線太さセレクタ (mm)
            ui.label(tr(lang, "tb.wire_width"));
            let mut w_mm = app.active_wire_width_um as f64 / 1000.0;
            if ui
                .add(
                    egui::DragValue::new(&mut w_mm)
                        .range(0.10..=3.00)
                        .speed(0.05)
                        .fixed_decimals(2)
                        .suffix("mm"),
                )
                .changed()
            {
                app.active_wire_width_um = (w_mm * 1000.0).round() as i32;
            }
            let presets = app.settings.wire_width_presets_um.clone();
            egui::ComboBox::from_id_salt("tb_wire_width_preset")
                .selected_text("▼")
                .width(34.0)
                .show_ui(ui, |ui| {
                    for p_um in presets {
                        let lbl = format!("{:.2} mm ({p_um} µm)", p_um as f64 / 1000.0);
                        ui.selectable_value(&mut app.active_wire_width_um, p_um, lbl);
                    }
                });

            // 配線モード中または部品配置モード中は「自由配置モード」トグルも表示（既定OFF＝穴のみ）
            if matches!(app.tool, EditorTool::Wire { .. }) {
                ui.toggle_value(
                    &mut app.active_wire_free_placement,
                    tr(lang, "tb.free_placement"),
                );
            } else if let EditorTool::PlaceComponent { free_placement, .. } = &mut app.tool {
                ui.toggle_value(free_placement, tr(lang, "tb.free_placement"));
            }

            ui.separator();

            // 角度・スナップ・ビュー切替・3D出力
            if ui
                .button(format!(
                    "{}:{}",
                    tr(lang, "tb.angle"),
                    app.angle_mode.label(lang)
                ))
                .clicked()
            {
                app.angle_mode = match app.angle_mode {
                    AngleMode::Snap45 => AngleMode::Snap90,
                    AngleMode::Snap90 => AngleMode::Free,
                    AngleMode::Free => AngleMode::Snap45,
                };
            }
            if ui
                .button(format!(
                    "{}:{}",
                    tr(lang, "tb.snap"),
                    app.snap_mode.label(lang)
                ))
                .on_hover_text("G")
                .clicked()
            {
                app.snap_mode = match app.snap_mode {
                    SnapMode::Pitch1x => SnapMode::PitchHalf,
                    SnapMode::PitchHalf => SnapMode::Free,
                    SnapMode::Free => SnapMode::Pitch1x,
                };
            }

            let view_btn_text = if app.canvas.mirror_horizontal {
                tr(lang, "tb.view_bottom")
            } else {
                tr(lang, "tb.view_top")
            };
            if ui
                .button(view_btn_text)
                .on_hover_text(&kb.toggle_board_view)
                .clicked()
            {
                app.toggle_board_view();
            }
            if ui
                .button(tr(lang, "tb.fit"))
                .on_hover_text("Space / Home")
                .clicked()
            {
                app.needs_initial_fit = true;
            }
            if ui
                .selectable_label(app.viewer_3d.open, tr(lang, "tb.viewer_3d"))
                .on_hover_text("Alt+3")
                .clicked()
            {
                app.toggle_3d_viewer();
            }
            if ui.button(tr(lang, "tb.export_3d")).clicked() {
                app.open_export_dialog_3d();
            }
            if ui.button(tr(lang, "tb.settings")).clicked() {
                app.dialogs.settings_open = true;
            }

            // パラメトリック部品（ピンヘッダ・ピンソケット等）配置中はツールバーで即座にピン数・列数を変更可能
            let active_param_info = if let EditorTool::PlaceComponent {
                component_id,
                param_rows,
                param_cols,
                ..
            } = &app.tool
            {
                app.library
                    .get_component(component_id)
                    .and_then(|d| d.parametric.as_ref())
                    .map(|spec| {
                        let (dr, dc) = spec.default_dims();
                        (
                            spec.allow_dual_row(),
                            param_rows.unwrap_or(dr),
                            param_cols.unwrap_or(dc),
                        )
                    })
            } else {
                None
            };
            if let Some((allow_dual, mut pr, mut pc)) = active_param_info {
                ui.separator();
                let mut changed = false;
                ui.label(
                    RichText::new(tr(lang, "tb.pin_count"))
                        .strong()
                        .color(Color32::from_rgb(56, 189, 248)),
                );
                if allow_dual {
                    changed |= ui
                        .selectable_value(&mut pr, 1, tr(lang, "tb.row_1"))
                        .changed();
                    changed |= ui
                        .selectable_value(&mut pr, 2, tr(lang, "tb.row_2"))
                        .changed();
                }
                changed |= ui
                    .add(
                        egui::DragValue::new(&mut pc)
                            .range(1..=40)
                            .prefix("× ")
                            .suffix(" pin"),
                    )
                    .changed();
                ui.label(RichText::new(format!("({}P)", pr * pc)).small().weak());
                if changed {
                    app.palette_param_rows = pr;
                    app.palette_param_cols = pc;
                    if let EditorTool::PlaceComponent {
                        param_rows,
                        param_cols,
                        ..
                    } = &mut app.tool
                    {
                        *param_rows = Some(pr);
                        *param_cols = Some(pc);
                    }
                }
            }
        });
    });
}

fn wire_swatch_button(ui: &mut Ui, label: &str, swatch: Color32, active: bool) -> egui::Response {
    let text = RichText::new(format!("■ {label}")).color(if active {
        Color32::WHITE
    } else {
        ui.visuals().text_color()
    });
    let mut btn = egui::Button::new(text);
    if active {
        btn = btn
            .fill(Color32::from_rgb(30, 64, 110))
            .stroke(Stroke::new(1.5_f32, swatch));
    } else {
        btn = btn.stroke(Stroke::new(1.0_f32, swatch));
    }
    ui.add(btn)
}

// =========================================================================
// 左パネル: 種類別部品パレット / 基板一覧 / 未配置ネットリスト部品
// =========================================================================

pub fn show_left_panel(app: &mut NihiPerfCadApp, ctx: &Context, ui: &mut Ui) {
    let lang = app.settings.language;
    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut app.left_tab,
            LeftTab::Components,
            tr(lang, "panel.components"),
        );
        ui.selectable_value(&mut app.left_tab, LeftTab::Boards, tr(lang, "panel.boards"));
        let unplaced_cnt = count_unplaced_netlist_components(app);
        let nl_label = if unplaced_cnt > 0 {
            format!("{}({unplaced_cnt})", tr(lang, "panel.unplaced"))
        } else {
            tr(lang, "panel.unplaced").to_string()
        };
        ui.selectable_value(&mut app.left_tab, LeftTab::UnplacedNetlist, nl_label);
    });
    ui.separator();

    match app.left_tab {
        LeftTab::Components => show_component_palette(app, ctx, ui),
        LeftTab::Boards => show_board_palette(app, ui),
        LeftTab::UnplacedNetlist => show_unplaced_netlist_tab(app, ui),
    }
}

fn show_component_palette(app: &mut NihiPerfCadApp, ctx: &Context, ui: &mut Ui) {
    let lang = app.settings.language;
    // 検索バー（allocate_ui_with_layout で高さを1行に固定しつつ親 SidePanel を絶対に押し広げない）
    ui.horizontal(|ui| {
        ui.label(tr(lang, "panel.search"));
        let rest_w = ui.available_width().max(80.0);
        ui.allocate_ui_with_layout(
            Vec2::new(rest_w, 22.0),
            egui::Layout::right_to_left(egui::Align::Center),
            |ui| {
                if !app.palette_search.is_empty() && ui.small_button("×").clicked() {
                    app.palette_search.clear();
                }
                let w = ui.available_width().max(50.0);
                let resp = ui.add_sized(
                    [w, 22.0],
                    egui::TextEdit::singleline(&mut app.palette_search)
                        .hint_text(tr(lang, "panel.search_hint")),
                );
                if app.focus_palette_search {
                    resp.request_focus();
                    app.focus_palette_search = false;
                }
            },
        );
    });

    ui.horizontal(|ui| {
        let kb = &app.settings.keybindings;
        ui.label(
            RichText::new(format!(
                "{}:{} | {}:R | {}/{}:Top/Bot | Alt+3:3D",
                kb.component_palette,
                tr(lang, "panel.search").trim_end_matches(':'),
                kb.rotate_cw,
                kb.set_side_top,
                kb.set_side_bottom
            ))
            .small()
            .weak(),
        );
    });
    ui.separator();

    let query = app.palette_search.trim().to_ascii_lowercase();
    let mut clicked_place_id: Option<String> = None;
    let mut toggle_fav_id: Option<String> = None;

    // プレビュー領域を下部に確保した残り領域でスクロール表示（パラメトリック選択時は入力UI分の高さを確保）
    let sel_is_parametric = app
        .selected_palette_component
        .as_deref()
        .and_then(|id| app.library.get_component(id))
        .is_some_and(|d| d.parametric.is_some());
    let bottom_reserve = if sel_is_parametric { 255.0 } else { 165.0 };
    let list_height = (ui.available_height() - bottom_reserve).max(110.0);
    egui::ScrollArea::vertical()
        .max_height(list_height)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);

            // お気に入りセクション
            let favs: Vec<String> = app.settings.favorite_components.clone();
            if query.is_empty() && !favs.is_empty() {
                egui::CollapsingHeader::new(tr(lang, "panel.favorites"))
                    .default_open(true)
                    .show(ui, |ui| {
                        for fid in &favs {
                            if let Some(def) = app.library.get_component(fid) {
                                let selected = app.selected_palette_component.as_deref()
                                    == Some(def.id.as_str());
                                let dname = def.display_name(lang);
                                let row_w = ui.available_width().max(80.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(row_w, 20.0),
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if ui.small_button("★").clicked() {
                                            toggle_fav_id = Some(def.id.clone());
                                        }
                                        let lw = ui.available_width().max(40.0);
                                        ui.allocate_ui_with_layout(
                                            Vec2::new(lw, 20.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                ui.set_max_width(lw);
                                                if ui
                                                    .selectable_label(selected, dname)
                                                    .on_hover_text(dname)
                                                    .clicked()
                                                {
                                                    clicked_place_id = Some(def.id.clone());
                                                }
                                            },
                                        );
                                    },
                                );
                            }
                        }
                    });
                ui.separator();
            }

            // 種類（カテゴリ）別一覧（選択言語で翻訳・統合）
            let by_cat = app.library.components_by_category_for_lang(lang);
            for (category, entries) in by_cat {
                let filtered: Vec<_> = entries
                    .into_iter()
                    .filter(|e| e.def.matches_search(&query, lang))
                    .collect();
                if filtered.is_empty() {
                    continue;
                }
                egui::CollapsingHeader::new(format!("{category} ({})", filtered.len()))
                    .default_open(true)
                    .show(ui, |ui| {
                        for entry in filtered {
                            let is_sel = app.selected_palette_component.as_deref()
                                == Some(entry.def.id.as_str());
                            let is_fav = app.settings.favorite_components.contains(&entry.def.id);
                            let dname = entry.def.display_name(lang);
                            let tag = if entry.def.parametric.is_some() {
                                " [N-pin]"
                            } else if entry.def.variable_span {
                                " [↔]"
                            } else {
                                ""
                            };
                            let label = format!("{dname}{tag}");
                            let row_w = ui.available_width().max(80.0);
                            ui.allocate_ui_with_layout(
                                Vec2::new(row_w, 20.0),
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let star = if is_fav { "★" } else { "☆" };
                                    if ui.small_button(star).clicked() {
                                        toggle_fav_id = Some(entry.def.id.clone());
                                    }
                                    let lw = ui.available_width().max(40.0);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(lw, 20.0),
                                        egui::Layout::left_to_right(egui::Align::Center),
                                        |ui| {
                                            ui.set_max_width(lw);
                                            if ui
                                                .selectable_label(is_sel, &label)
                                                .on_hover_text(dname)
                                                .clicked()
                                            {
                                                clicked_place_id = Some(entry.def.id.clone());
                                            }
                                        },
                                    );
                                },
                            );
                        }
                    });
            }
        });

    if let Some(fid) = toggle_fav_id {
        if let Some(pos) = app
            .settings
            .favorite_components
            .iter()
            .position(|x| x == &fid)
        {
            app.settings.favorite_components.remove(pos);
        } else {
            app.settings.favorite_components.push(fid);
        }
        app.save_settings_safely();
    }
    if let Some(cid) = clicked_place_id {
        app.start_place_component(cid, None, None);
    }

    // 選択中部品のプレビューカード
    ui.separator();
    if let Some(sel_id) = app.selected_palette_component.clone()
        && let Some(def) = app.library.get_component(&sel_id).cloned()
    {
        ui.label(RichText::new(def.display_name(lang)).strong());

        // パラメトリック部品（ピンヘッダ・ピンソケット等）の場合は任意ピン数入力UIを表示
        let preview_def = if let Some(spec) = &def.parametric {
            let max_r = if spec.allow_dual_row() { 2 } else { 1 };
            app.palette_param_rows = app.palette_param_rows.clamp(1, max_r);
            app.palette_param_cols = app.palette_param_cols.clamp(1, 40);
            let mut changed = false;

            egui::Frame::group(ui.style())
                .corner_radius(CornerRadius::same(4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if spec.allow_dual_row() {
                            changed |= ui
                                .selectable_value(
                                    &mut app.palette_param_rows,
                                    1,
                                    tr(lang, "tb.row_1"),
                                )
                                .changed();
                            changed |= ui
                                .selectable_value(
                                    &mut app.palette_param_rows,
                                    2,
                                    tr(lang, "tb.row_2"),
                                )
                                .changed();
                        }
                        ui.label(tr(lang, "tb.pin_count"));
                        changed |= ui
                            .add(
                                egui::DragValue::new(&mut app.palette_param_cols)
                                    .range(1..=40)
                                    .speed(0.2),
                            )
                            .changed();
                        ui.label(
                            RichText::new(format!(
                                "({}P)",
                                app.palette_param_rows * app.palette_param_cols
                            ))
                            .small()
                            .weak(),
                        );
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new(tr(lang, "panel.preset_pins")).small().weak());
                        for n in [2usize, 4, 6, 8, 10, 16, 20] {
                            if ui
                                .selectable_label(app.palette_param_cols == n, format!("{n}"))
                                .clicked()
                            {
                                app.palette_param_cols = n;
                                changed = true;
                            }
                        }
                    });
                });

            if changed
                && let EditorTool::PlaceComponent {
                    component_id,
                    param_rows,
                    param_cols,
                    ..
                } = &mut app.tool
                && component_id == &sel_id
            {
                *param_rows = Some(app.palette_param_rows);
                *param_cols = Some(app.palette_param_cols);
            }
            def.materialize(Some(app.palette_param_rows), Some(app.palette_param_cols))
        } else {
            std::borrow::Cow::Borrowed(&def)
        };

        let avail_w = ui.available_width();
        if let Some(tex) = app.get_component_texture(ctx, &sel_id) {
            ui.horizontal(|ui| {
                draw_component_preview(
                    ui,
                    preview_def.as_ref(),
                    Vec2::new((avail_w * 0.52).max(90.0), 74.0),
                );
                ui.add(
                    egui::Image::new(&tex).max_size(Vec2::new((avail_w * 0.42).max(60.0), 74.0)),
                );
            });
        } else {
            draw_component_preview(ui, preview_def.as_ref(), Vec2::new(avail_w, 74.0));
        }
        ui.label(
            RichText::new(format!("Pins: {} | ID: {}", preview_def.pins.len(), def.id)).small(),
        );
        let desc = def.display_description(lang);
        if !desc.is_empty() {
            ui.label(RichText::new(desc).small().weak());
        }
    }
}

fn show_board_palette(app: &mut NihiPerfCadApp, ui: &mut Ui) {
    let lang = app.settings.language;
    if ui.button(tr(lang, "panel.new_custom_board")).clicked() {
        app.open_custom_board_dialog();
    }
    ui.add_space(4.0);

    // 現在の基板の向きを回転するセクション（頻繁に使わないため基板タブ内に集約）
    let cur_board = app.current_board();
    let cur_b = cur_board.outline.bounds();
    let w_mm = cur_b.width() as f64 / 1000.0;
    let h_mm = cur_b.height() as f64 / 1000.0;
    egui::Frame::group(ui.style())
        .corner_radius(CornerRadius::same(4))
        .show(ui, |ui| {
            ui.label(RichText::new(tr(lang, "panel.board_rotate_title")).strong());
            ui.label(
                RichText::new(format!(
                    "{} ({:.1} × {:.1} mm)",
                    cur_board.display_name(lang),
                    w_mm,
                    h_mm
                ))
                .small()
                .weak(),
            );
            ui.checkbox(
                &mut app.rotate_board_with_contents,
                tr(lang, "panel.board_rotate_with_contents"),
            );
            let mode_note = if app.rotate_board_with_contents {
                tr(lang, "panel.board_rotate_note_with")
            } else {
                tr(lang, "panel.board_rotate_note_only")
            };
            ui.label(RichText::new(mode_note).small().weak());
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "panel.rotate_left_90")).clicked() {
                    app.rotate_board_action(false, 1);
                }
                if ui.button(tr(lang, "panel.rotate_right_90")).clicked() {
                    app.rotate_board_action(true, 1);
                }
                if ui.button(tr(lang, "panel.rotate_180")).clicked() {
                    app.rotate_board_action(true, 2);
                }
            });
        });

    ui.separator();
    let current_id = app.project.board_id.clone();
    let boards: Vec<_> = app.library.boards().iter().map(|b| b.def.clone()).collect();
    let mut chosen = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for b in boards {
            let is_cur = b.id == current_id;
            let bounds = b.outline.bounds();
            let frame = egui::Frame::group(ui.style()).corner_radius(CornerRadius::same(4));
            frame.show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(b.display_name(lang)).strong());
                    if is_cur {
                        ui.colored_label(Color32::from_rgb(34, 197, 94), tr(lang, "panel.in_use"));
                    }
                });
                let desc = b.display_description(lang);
                if !desc.is_empty() {
                    ui.label(RichText::new(desc).small().weak());
                }
                ui.label(
                    RichText::new(format!(
                        "{:.1} x {:.1} mm | {:.2}mm | {}",
                        bounds.width() as f64 / 1000.0,
                        bounds.height() as f64 / 1000.0,
                        b.pitch_x_um as f64 / 1000.0,
                        b.board_type.label(lang)
                    ))
                    .small(),
                );
                if !b.prewires.is_empty() {
                    ui.label(
                        RichText::new(format!("Prewires: {}", b.prewires.len()))
                            .small()
                            .color(Color32::from_rgb(245, 158, 11)),
                    );
                }
                if !is_cur && ui.small_button(tr(lang, "panel.switch_board")).clicked() {
                    chosen = Some(b);
                }
            });
            ui.add_space(4.0);
        }
    });
    if let Some(b) = chosen {
        app.switch_board_in_place(b);
    }
}

fn count_unplaced_netlist_components(app: &NihiPerfCadApp) -> usize {
    let Some(nl) = &app.project.imported_netlist else {
        return 0;
    };
    let placed: HashSet<&str> = app
        .project
        .components
        .iter()
        .map(|c| c.ref_des.as_str())
        .collect();
    nl.components
        .iter()
        .filter(|c| !placed.contains(c.ref_des.as_str()))
        .count()
}

fn show_unplaced_netlist_tab(app: &mut NihiPerfCadApp, ui: &mut Ui) {
    ui.horizontal(|ui| {
        if ui.button("KiCad .net 読込...").clicked() {
            app.import_kicad_netlist_dialog();
        }
        if let Some(nl) = app.project.imported_netlist.clone()
            && ui.button("マッピング編集").clicked()
        {
            app.dialogs.netlist_map = Some(crate::dialogs::NetlistMapDialogState { netlist: nl });
        }
    });
    ui.separator();

    let Some(nl) = app.project.imported_netlist.clone() else {
        ui.label("KiCadネットリスト (.net) は読み込まれていません．");
        ui.label(
            RichText::new("メニュー「ネットリスト → インポート」から .net を読み込むと未配置部品とラッツネストが表示されます．")
                .small()
                .weak(),
        );
        return;
    };

    let placed: HashSet<String> = app
        .project
        .components
        .iter()
        .map(|c| c.ref_des.clone())
        .collect();
    let mut to_place: Option<(String, String, String)> = None;

    egui::ScrollArea::vertical().show(ui, |ui| {
        for ic in &nl.components {
            if placed.contains(&ic.ref_des) {
                continue;
            }
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&ic.ref_des).strong());
                    ui.label(&ic.value);
                });
                if let Some(mapped) = &ic.mapped_component_id {
                    ui.label(RichText::new(format!("部品: {mapped}")).small().weak());
                    if ui.small_button("基板へ配置").clicked() {
                        to_place = Some((mapped.clone(), ic.ref_des.clone(), ic.value.clone()));
                    }
                } else {
                    ui.colored_label(
                        Color32::from_rgb(245, 158, 11),
                        "未マッピング（割当が必要）",
                    );
                }
            });
            ui.add_space(3.0);
        }
    });

    if let Some((comp_id, ref_des, val)) = to_place {
        app.start_place_component(comp_id, Some(ref_des), Some(val));
    }
}

// =========================================================================
// 右パネル: プロパティ / レイヤー / ネット・DRC / ログ・警告
// =========================================================================

pub fn show_right_panel(app: &mut NihiPerfCadApp, ui: &mut Ui) {
    let lang = app.settings.language;
    ui.horizontal(|ui| {
        ui.selectable_value(
            &mut app.right_tab,
            RightTab::Properties,
            tr(lang, "panel.properties"),
        );
        ui.selectable_value(
            &mut app.right_tab,
            RightTab::Layers,
            tr(lang, "panel.layers"),
        );
        let drc_cnt = app.analysis.drc_issues.len();
        let drc_label = if drc_cnt > 0 {
            format!("{}({drc_cnt})", tr(lang, "panel.net_drc"))
        } else {
            tr(lang, "panel.net_drc").to_string()
        };
        ui.selectable_value(&mut app.right_tab, RightTab::NetDrc, drc_label);
        let log_warn = app.logger.warning_and_error_count() + app.library.issues().len();
        let log_label = if log_warn > 0 {
            format!("{}({log_warn})", tr(lang, "panel.logs"))
        } else {
            tr(lang, "panel.logs").to_string()
        };
        ui.selectable_value(&mut app.right_tab, RightTab::Logs, log_label);
    });
    ui.separator();

    match app.right_tab {
        RightTab::Properties => show_properties_tab(app, ui),
        RightTab::Layers => show_layers_tab(app, ui),
        RightTab::NetDrc => show_net_drc_tab(app, ui),
        RightTab::Logs => show_logs_tab(app, ui),
    }
}

fn show_properties_tab(app: &mut NihiPerfCadApp, ui: &mut Ui) {
    let lang = app.settings.language;
    if app.selection.is_empty() {
        let board = app.current_board();
        ui.label(RichText::new(tr(lang, "panel.project_info")).strong());
        ui.label(format!(
            "{}: {}",
            tr(lang, "panel.boards"),
            board.display_name(lang)
        ));
        ui.label(format!(
            "{}: {} / {}: {} / {}: {}",
            tr(lang, "panel.components"),
            app.project.components.len(),
            tr(lang, "tool.wire"),
            app.project.wires.len(),
            tr(lang, "tool.via"),
            app.project.vias.len()
        ));
        ui.separator();
        ui.label(RichText::new(tr(lang, "panel.notes")).strong());
        if ui
            .add(egui::TextEdit::multiline(&mut app.project.notes).desired_rows(4))
            .changed()
        {
            app.analysis_dirty = true;
        }
        return;
    }

    if app.selection.len() > 1 {
        ui.label(
            RichText::new(format!(
                "{} ({})",
                tr(lang, "panel.multi_select"),
                app.selection.len()
            ))
            .strong(),
        );
        ui.separator();
        let kb = app.settings.keybindings.clone();
        ui.horizontal(|ui| {
            if ui
                .button(format!("{} ({})", tr(lang, "side.top"), kb.set_side_top))
                .clicked()
            {
                app.set_side_action(Side::Top);
            }
            if ui
                .button(format!(
                    "{} ({})",
                    tr(lang, "side.bottom"),
                    kb.set_side_bottom
                ))
                .clicked()
            {
                app.set_side_action(Side::Bottom);
            }
        });
        if ui
            .button(format!("{} ({})", tr(lang, "edit.rotate_cw"), kb.rotate_cw))
            .clicked()
        {
            app.rotate_action(true);
        }
        ui.horizontal(|ui| {
            if ui.small_button(tr(lang, "tb.free_placement")).clicked() {
                app.set_free_placement_for_selection(true);
            }
            if ui.small_button(tr(lang, "common.disabled")).clicked() {
                app.set_free_placement_for_selection(false);
            }
        });
        ui.separator();
        ui.label(tr(lang, "panel.batch_wire_kind"));
        ui.horizontal(|ui| {
            for kind in WireKind::ALL {
                if ui.small_button(kind.short_label(lang)).clicked() {
                    let sel = app.selection.clone();
                    app.history
                        .execute(&mut app.project, "配線種別を一括変更", |p| {
                            for w in &mut p.wires {
                                if sel.contains(&EntityId::Wire(w.uid)) {
                                    w.kind = kind;
                                }
                            }
                        });
                    app.mark_modified();
                }
            }
        });
        ui.label(tr(lang, "panel.batch_wire_width"));
        let presets = app.settings.wire_width_presets_um.clone();
        ui.horizontal_wrapped(|ui| {
            for p_um in presets {
                if ui
                    .small_button(format!("{:.2}", p_um as f64 / 1000.0))
                    .clicked()
                {
                    let sel = app.selection.clone();
                    app.history
                        .execute(&mut app.project, "配線太さを一括変更", |p| {
                            for w in &mut p.wires {
                                if sel.contains(&EntityId::Wire(w.uid)) {
                                    w.width_um = p_um;
                                }
                            }
                        });
                    app.mark_modified();
                }
            }
        });
        ui.separator();
        if ui.button(tr(lang, "edit.delete_wires_only")).clicked() {
            app.delete_selection_filtered(DeleteFilter::WiresOnly);
        }
        if ui.button(tr(lang, "edit.delete_comps_only")).clicked() {
            app.delete_selection_filtered(DeleteFilter::ComponentsOnly);
        }
        if ui.button(tr(lang, "edit.delete_texts_only")).clicked() {
            app.delete_selection_filtered(DeleteFilter::TextsOnly);
        }
        return;
    }

    let single = *app.selection.iter().next().unwrap();
    match single {
        EntityId::Component(uid) => {
            let Some(orig) = app
                .project
                .components
                .iter()
                .find(|c| c.uid == uid)
                .cloned()
            else {
                return;
            };
            let base_def = app.resolve_component_def(&orig).cloned();
            let mut edited = orig.clone();
            ui.label(
                RichText::new(format!(
                    "{} ({})",
                    tr(lang, "prop.comp_title"),
                    edited.ref_des
                ))
                .strong(),
            );
            ui.label(
                RichText::new(format!("ID: {}", edited.component_id))
                    .small()
                    .weak(),
            );
            if ui.button(tr(lang, "ctx.change_component")).clicked() {
                app.open_change_component_dialog(vec![uid]);
            }
            ui.separator();

            egui::Grid::new("comp_prop_grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tr(lang, "prop.ref_des"));
                    ui.text_edit_singleline(&mut edited.ref_des);
                    ui.end_row();

                    ui.label(tr(lang, "prop.value"));
                    ui.text_edit_singleline(&mut edited.value);
                    ui.end_row();

                    // パラメトリック部品（ピンヘッダ・ピンソケット等）は配置後も列数・ピン数を変更可能
                    if let Some(spec) = base_def.as_ref().and_then(|d| d.parametric.as_ref()) {
                        let (def_r, def_c) = spec.default_dims();
                        let old_r = edited.param_rows.unwrap_or(def_r);
                        let old_c = edited.param_cols.unwrap_or(def_c);
                        let mut cur_r = old_r;
                        let mut cur_c = old_c;
                        let mut dim_changed = false;

                        if spec.allow_dual_row() {
                            ui.label(tr(lang, "prop.rows"));
                            ui.horizontal(|ui| {
                                dim_changed |= ui
                                    .selectable_value(&mut cur_r, 1, tr(lang, "tb.row_1"))
                                    .changed();
                                dim_changed |= ui
                                    .selectable_value(&mut cur_r, 2, tr(lang, "tb.row_2"))
                                    .changed();
                            });
                            ui.end_row();
                        }

                        ui.label(tr(lang, "prop.pins_per_row"));
                        ui.horizontal(|ui| {
                            dim_changed |= ui
                                .add(egui::DragValue::new(&mut cur_c).range(1..=40).speed(0.2))
                                .changed();
                            ui.label(
                                RichText::new(format!("({}P)", cur_r * cur_c))
                                    .small()
                                    .weak(),
                            );
                        });
                        ui.end_row();

                        if dim_changed {
                            edited.param_rows = Some(cur_r);
                            edited.param_cols = Some(cur_c);
                            let old_auto = spec.default_value_for(old_r, old_c);
                            if edited.value.is_empty()
                                || edited.value == old_auto
                                || base_def
                                    .as_ref()
                                    .is_some_and(|d| edited.value == d.default_value)
                            {
                                edited.value = spec.default_value_for(cur_r, cur_c);
                            }
                        }
                    }

                    ui.label(tr(lang, "prop.side"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut edited.side, Side::Top, tr(lang, "side.top"));
                        ui.selectable_value(
                            &mut edited.side,
                            Side::Bottom,
                            tr(lang, "side.bottom"),
                        );
                    });
                    ui.end_row();

                    ui.label(tr(lang, "prop.rotation"));
                    ui.horizontal(|ui| {
                        for rot in [
                            Rotation::Deg0,
                            Rotation::Deg90,
                            Rotation::Deg180,
                            Rotation::Deg270,
                        ] {
                            ui.selectable_value(
                                &mut edited.rotation,
                                rot,
                                format!("{}°", rot.degrees()),
                            );
                        }
                    });
                    ui.end_row();

                    ui.label(tr(lang, "prop.mirrored"));
                    ui.checkbox(&mut edited.mirrored, tr(lang, "prop.flip"));
                    ui.end_row();

                    ui.label(tr(lang, "prop.free_placement"));
                    ui.checkbox(
                        &mut edited.free_placement,
                        tr(lang, "prop.free_placement_desc"),
                    );
                    ui.end_row();

                    ui.label(tr(lang, "prop.show_label"));
                    ui.checkbox(&mut edited.show_label, tr(lang, "prop.show"));
                    ui.end_row();

                    ui.label(tr(lang, "prop.notes"));
                    ui.text_edit_singleline(&mut edited.notes);
                    ui.end_row();
                });

            ui.separator();
            ui.label(
                RichText::new(format!(
                    "Pos: ({:.2} mm, {:.2} mm)",
                    edited.pos.x_mm(),
                    edited.pos.y_mm()
                ))
                .small(),
            );
            if let Some(end) = edited.span_end {
                ui.label(
                    RichText::new(format!(
                        "End: ({:.2} mm, {:.2} mm) / Span {:.2} mm",
                        end.x_mm(),
                        end.y_mm(),
                        edited.pos.distance_um(end) / 1000.0
                    ))
                    .small(),
                );
            }

            if edited != orig {
                app.history
                    .execute(&mut app.project, "部品プロパティ変更", |p| {
                        if let Some(c) = p.components.iter_mut().find(|c| c.uid == uid) {
                            *c = edited;
                        }
                    });
                app.mark_modified();
            }
        }

        EntityId::Wire(uid) => {
            let Some(orig) = app.project.wires.iter().find(|w| w.uid == uid).cloned() else {
                return;
            };
            let mut edited = orig.clone();
            ui.label(RichText::new(format!("{} (#{uid})", tr(lang, "prop.wire_title"))).strong());
            ui.separator();

            let presets = app.settings.wire_width_presets_um.clone();
            egui::Grid::new("wire_prop_grid")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tr(lang, "prop.side"));
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut edited.side, Side::Top, tr(lang, "side.top"));
                        ui.selectable_value(
                            &mut edited.side,
                            Side::Bottom,
                            tr(lang, "side.bottom"),
                        );
                    });
                    ui.end_row();

                    ui.label(tr(lang, "prop.wire_kind"));
                    ui.vertical(|ui| {
                        for kind in WireKind::ALL {
                            ui.selectable_value(&mut edited.kind, kind, kind.label(lang));
                        }
                    });
                    ui.end_row();

                    ui.label(tr(lang, "prop.wire_width_mm"));
                    ui.vertical(|ui| {
                        let mut w_mm = edited.width_um as f64 / 1000.0;
                        if ui
                            .add(
                                egui::DragValue::new(&mut w_mm)
                                    .range(0.10..=3.00)
                                    .speed(0.05)
                                    .fixed_decimals(2)
                                    .suffix(" mm"),
                            )
                            .changed()
                        {
                            edited.width_um = (w_mm * 1000.0).round() as i32;
                        }
                        ui.horizontal_wrapped(|ui| {
                            for p_um in &presets {
                                if ui
                                    .selectable_label(
                                        edited.width_um == *p_um,
                                        format!("{:.2}", *p_um as f64 / 1000.0),
                                    )
                                    .clicked()
                                {
                                    edited.width_um = *p_um;
                                }
                            }
                        });
                    });
                    ui.end_row();

                    ui.label(tr(lang, "prop.free_placement"));
                    ui.checkbox(
                        &mut edited.free_placement,
                        tr(lang, "prop.free_placement_desc"),
                    );
                    ui.end_row();

                    ui.label(tr(lang, "prop.net_name"));
                    let mut net_str = edited.net_name.clone().unwrap_or_default();
                    if ui.text_edit_singleline(&mut net_str).changed() {
                        edited.net_name = if net_str.trim().is_empty() {
                            None
                        } else {
                            Some(net_str)
                        };
                    }
                    ui.end_row();

                    ui.label(tr(lang, "prop.color_override"));
                    ui.horizontal(|ui| {
                        let mut use_custom = edited.color_override.is_some();
                        if ui.checkbox(&mut use_custom, "").changed() {
                            edited.color_override = if use_custom {
                                Some(app.settings.wire_colors.color_for(edited.side, edited.kind))
                            } else {
                                None
                            };
                        }
                        if let Some(ref mut col) = edited.color_override {
                            ui.color_edit_button_srgba_unmultiplied(col);
                        }
                    });
                    ui.end_row();
                });

            ui.separator();
            ui.label(format!("Vertices: {}", edited.points.len()));
            if edited.points.len() > 2 && ui.button(tr(lang, "prop.remove_last_vertex")).clicked() {
                edited.points.pop();
            }

            if edited != orig {
                let mut next_sel = app.selection.clone();
                app.history
                    .execute(&mut app.project, "配線プロパティ変更", |p| {
                        if let Some(w) = p.wires.iter_mut().find(|w| w.uid == uid) {
                            *w = edited;
                        }
                        nihiperfcad_core::command::merge_overlapping_wires(p, Some(&mut next_sel));
                    });
                app.selection = next_sel;
                app.mark_modified();
            }
        }

        EntityId::Text(uid) => {
            let Some(orig) = app.project.texts.iter().find(|t| t.uid == uid).cloned() else {
                return;
            };
            let mut edited = orig.clone();
            ui.label(RichText::new("テキストプロパティ").strong());
            ui.separator();
            ui.label("文字列:");
            ui.text_edit_singleline(&mut edited.text);
            ui.horizontal(|ui| {
                ui.label("面:");
                ui.selectable_value(&mut edited.side, Side::Top, "表面");
                ui.selectable_value(&mut edited.side, Side::Bottom, "裏面");
            });
            ui.horizontal(|ui| {
                ui.label("サイズ (µm):");
                ui.add(
                    egui::DragValue::new(&mut edited.size_um)
                        .range(800..=8000)
                        .speed(50),
                );
            });
            if edited != orig {
                app.history.execute(&mut app.project, "テキスト変更", |p| {
                    if let Some(t) = p.texts.iter_mut().find(|t| t.uid == uid) {
                        *t = edited;
                    }
                });
                app.mark_modified();
            }
        }

        EntityId::Via(uid) => {
            if let Some(v) = app.project.vias.iter().find(|v| v.uid == uid) {
                ui.label(RichText::new(format!("ビア (#{uid})")).strong());
                ui.label(format!(
                    "位置: ({:.2} mm, {:.2} mm)",
                    v.pos.x_mm(),
                    v.pos.y_mm()
                ));
                ui.label(format!(
                    "穴径: {:.2} mm / パッド径: {:.2} mm",
                    v.drill_um as f64 / 1000.0,
                    v.pad_um as f64 / 1000.0
                ));
            }
        }

        EntityId::PatternCut(uid) => {
            if let Some(pc) = app.project.pattern_cuts.iter().find(|p| p.uid == uid) {
                ui.label(RichText::new(format!("パターンカット (#{uid})")).strong());
                ui.label(format!("面: {}", pc.side.label_ja()));
                ui.label(format!(
                    "位置: ({:.2} mm, {:.2} mm)",
                    pc.pos.x_mm(),
                    pc.pos.y_mm()
                ));
            }
        }
    }
}

fn show_layers_tab(app: &mut NihiPerfCadApp, ui: &mut Ui) {
    let lang = app.settings.language;
    ui.label(RichText::new(tr(lang, "layer.title")).strong());
    ui.separator();
    ui.checkbox(&mut app.layers.top_components, tr(lang, "layer.top_comp"));
    ui.checkbox(
        &mut app.layers.bottom_components,
        tr(lang, "layer.bottom_comp"),
    );
    ui.checkbox(&mut app.layers.top_wires, tr(lang, "layer.top_wire"));
    ui.checkbox(&mut app.layers.bottom_wires, tr(lang, "layer.bottom_wire"));
    ui.checkbox(&mut app.layers.prewires, tr(lang, "layer.prewires"));
    ui.checkbox(&mut app.layers.pads, tr(lang, "layer.pads"));
    ui.checkbox(&mut app.layers.labels, tr(lang, "layer.labels"));
    ui.checkbox(&mut app.layers.top_images_3d, tr(lang, "layer.top_3d"));
    ui.separator();
    ui.checkbox(&mut app.settings.grid_visible, tr(lang, "view.grid"));
    ui.checkbox(&mut app.settings.show_rulers, tr(lang, "view.rulers"));
    ui.checkbox(&mut app.settings.show_ratsnest, tr(lang, "view.ratsnest"));
    ui.checkbox(
        &mut app.settings.show_drc_markers,
        tr(lang, "view.drc_markers"),
    );
    ui.separator();
    ui.label(tr(lang, "layer.inactive_opacity"));
    ui.add(egui::Slider::new(
        &mut app.settings.inactive_side_opacity,
        0.05..=1.0,
    ));
}

fn show_net_drc_tab(app: &mut NihiPerfCadApp, ui: &mut Ui) {
    let lang = app.settings.language;
    ui.horizontal(|ui| {
        if ui.button(tr(lang, "drc.recompute")).clicked() {
            app.recompute_analysis();
        }
        if app.highlighted_net.is_some() && ui.button(tr(lang, "drc.clear_hl")).clicked() {
            app.highlighted_net = None;
        }
    });
    ui.separator();

    // DRC 結果
    let err_cnt = app.analysis.error_count();
    let warn_cnt = app.analysis.warning_count();
    ui.horizontal(|ui| {
        ui.label(RichText::new(tr(lang, "drc.check")).strong());
        if err_cnt == 0 && warn_cnt == 0 {
            ui.colored_label(Color32::from_rgb(34, 197, 94), tr(lang, "drc.ok"));
        } else {
            ui.colored_label(
                Color32::from_rgb(239, 68, 68),
                format!("{} {err_cnt}", tr(lang, "drc.errors")),
            );
            ui.colored_label(
                Color32::from_rgb(245, 158, 11),
                format!("{} {warn_cnt}", tr(lang, "drc.warnings")),
            );
        }
    });

    let issues = app.analysis.drc_issues.clone();
    egui::ScrollArea::vertical()
        .id_salt("drc_list")
        .max_height(180.0)
        .show(ui, |ui| {
            for issue in &issues {
                let col = match issue.severity {
                    DrcSeverity::Error => Color32::from_rgb(239, 68, 68),
                    DrcSeverity::Warning => Color32::from_rgb(245, 158, 11),
                };
                if ui
                    .button(
                        RichText::new(format!("[{}] {}", issue.kind.label_ja(), issue.message))
                            .color(col)
                            .small(),
                    )
                    .clicked()
                {
                    app.canvas.focus_point(issue.pos);
                }
            }
        });

    ui.separator();
    ui.label(
        RichText::new(format!(
            "{} ({})",
            tr(lang, "drc.nets"),
            app.analysis.nets.len()
        ))
        .strong(),
    );

    let nets = app.analysis.nets.clone();
    let mut select_net_wires = None;
    egui::ScrollArea::vertical()
        .id_salt("net_list")
        .show(ui, |ui| {
            for (idx, net) in nets.iter().enumerate() {
                let is_hl = app.highlighted_net == Some(idx);
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(
                            is_hl,
                            format!(
                                "{} (P:{} / W:{})",
                                net.name,
                                net.pins.len(),
                                net.wire_uids.len()
                            ),
                        )
                        .clicked()
                    {
                        app.highlighted_net = if is_hl { None } else { Some(idx) };
                    }
                    if !net.wire_uids.is_empty()
                        && ui.small_button(tr(lang, "drc.select_wires")).clicked()
                    {
                        select_net_wires = Some(idx);
                    }
                });
                if is_hl && !net.pins.is_empty() {
                    let pins_str = net
                        .pins
                        .iter()
                        .map(|p| format!("{}.{}", p.ref_des, p.pin_number))
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui.label(RichText::new(format!("  Pins: {pins_str}")).small().weak());
                }
            }
        });

    if let Some(idx) = select_net_wires {
        app.select_wires_of_net(idx);
    }
}

fn show_logs_tab(app: &mut NihiPerfCadApp, ui: &mut Ui) {
    let lang = app.settings.language;
    ui.horizontal(|ui| {
        if ui.button(tr(lang, "log.copy_all")).clicked() {
            ui.ctx().copy_text(app.logger.export_all_text());
            app.status_message = "Logs copied.".to_string();
        }
        if ui.button(tr(lang, "log.open_folder")).clicked() {
            let p = app.roots.logs_dir();
            app.open_folder_in_explorer(&p);
        }
    });
    ui.separator();

    if !app.library.issues().is_empty() {
        ui.label(
            RichText::new(format!(
                "{} ({})",
                tr(lang, "log.skipped_libs"),
                app.library.issues().len()
            ))
            .strong()
            .color(Color32::from_rgb(245, 158, 11)),
        );
        for issue in app.library.issues() {
            ui.group(|ui| {
                ui.label(
                    RichText::new(format!(
                        "[{}] L{}: {}",
                        issue.kind.label_ja(),
                        issue.list_line,
                        issue.rel_path
                    ))
                    .small()
                    .strong(),
                );
                ui.label(RichText::new(&issue.reason).small());
            });
        }
        ui.separator();
    }

    ui.label(RichText::new(tr(lang, "log.exec_logs")).strong());
    egui::ScrollArea::vertical()
        .stick_to_bottom(true)
        .show(ui, |ui| {
            for entry in app.logger.entries() {
                let col = match entry.level {
                    LogLevel::Info => ui.visuals().text_color(),
                    LogLevel::Warn => Color32::from_rgb(245, 158, 11),
                    LogLevel::Error => Color32::from_rgb(239, 68, 68),
                };
                ui.label(
                    RichText::new(entry.format_line())
                        .monospace()
                        .small()
                        .color(col),
                );
            }
        });
}

// =========================================================================
// 下部ステータスバー
// =========================================================================

pub fn show_status_bar(app: &mut NihiPerfCadApp, ctx: &Context) {
    let lang = app.settings.language;
    let board = app.current_board();
    egui::TopBottomPanel::bottom("bottom_status_bar").show(ctx, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(app.tool.label(lang)).strong());
            ui.separator();

            if let Some(pos) = app.cursor_world {
                let grid_lbl = board
                    .coord_to_grid_label(pos)
                    .map(|l| format!("[{l}] "))
                    .unwrap_or_default();
                ui.monospace(format!(
                    "{grid_lbl}X:{:.2}mm Y:{:.2}mm",
                    pos.x_mm(),
                    pos.y_mm()
                ));
            } else {
                ui.monospace("X:--- Y:---");
            }
            ui.separator();
            ui.label(format!("Sel: {}", app.selection.len()));
            ui.separator();

            let err_c = app.analysis.error_count();
            let warn_c = app.analysis.warning_count();
            let drc_text = if err_c == 0 && warn_c == 0 {
                RichText::new("DRC: OK").color(Color32::from_rgb(34, 197, 94))
            } else {
                RichText::new(format!(
                    "DRC: {} {err_c} / {} {warn_c}",
                    tr(lang, "drc.errors"),
                    tr(lang, "drc.warnings")
                ))
                .color(Color32::from_rgb(239, 68, 68))
            };
            if ui.link(drc_text).clicked() {
                app.settings.window.right_panel_open = true;
                app.right_tab = RightTab::NetDrc;
            }

            if !app.library.issues().is_empty() {
                ui.separator();
                if ui
                    .link(
                        RichText::new(format!("ライブラリ警告: {} 件", app.library.issues().len()))
                            .color(Color32::from_rgb(245, 158, 11)),
                    )
                    .clicked()
                {
                    app.settings.window.right_panel_open = true;
                    app.right_tab = RightTab::Logs;
                }
            }

            ui.separator();
            ui.label(RichText::new(&app.status_message).small());
        });
    });
}
