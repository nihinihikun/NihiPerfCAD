use crate::app::NihiPerfCadApp;
use crate::panels::LeftTab;
use crate::shortcuts::capture_pressed_shortcut;
use egui::{Color32, Context, RichText, Stroke, Window};
use nihiperfcad_core::COMPONENT_SCHEMA_VERSION;
use nihiperfcad_core::agent_api::agent_api_schema_doc;
use nihiperfcad_core::config::{KeyBindings, ThemeMode, WireColorSettings};
use nihiperfcad_core::error::AppError;
use nihiperfcad_core::export::{
    BoardFlipEdge, BottomFlipMode, DualSideLayout, ExportOptions, ExportSideMode,
};
use nihiperfcad_core::export3d::{Export3DFormat, Export3DOptions};
use nihiperfcad_core::i18n::{Language, tr};
use nihiperfcad_core::library::{
    LibraryManager, import_kicad_mod, read_kicad_sym_pins, render_wrl_top_view_png,
};
use nihiperfcad_core::model::{
    AngleMode, BoardDef, BoardType, ComponentDef, Coord, GraphicPrimitive, ImportedNetlist, PinDef,
    Side, WireKind,
};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub enum PendingUnsavedAction {
    CloseApp,
    NewProject(Box<BoardDef>),
    OpenProjectDialog,
    OpenProjectPath(PathBuf),
    ReloadFromDisk,
}

#[derive(Debug, Default)]
pub struct DialogState {
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    /// ゲーム風キー割り当て変更で現在キー入力待ちになっているアクションID
    pub capturing_key_action: Option<String>,
    pub pending_unsaved: Option<PendingUnsavedAction>,
    pub change_component: Option<ChangeComponentDialogState>,
    pub custom_board: Option<CustomBoardDialogState>,
    pub custom_component: Option<CustomComponentDialogState>,
    pub kicad_import: Option<KicadImportDialogState>,
    pub netlist_map: Option<NetlistMapDialogState>,
    pub export: Option<ExportDialogState>,
    pub text_input: Option<TextDialogState>,
    pub agent_console: Option<AgentConsoleDialogState>,
    pub shortcuts_help_open: bool,
    pub about_open: bool,
}

#[derive(Debug, Clone)]
pub struct ChangeComponentDialogState {
    pub target_uids: Vec<u64>,
    pub search: String,
    pub selected_comp_id: String,
    pub keep_value: bool,
}

#[derive(Debug, Clone, Default)]
pub struct AgentConsoleDialogState {
    pub input_json: String,
    pub output_json: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    ColorsAndTheme,
    Editing,
    Keybindings,
    Paths,
}

#[derive(Debug, Clone)]
pub struct CustomBoardDialogState {
    pub id: String,
    pub name: String,
    pub cols: usize,
    pub rows: usize,
    pub pitch_um: i32,
    pub board_type: BoardType,
    pub save_to_library: bool,
    pub apply_as_new_project: bool,
}

impl Default for CustomBoardDialogState {
    fn default() -> Self {
        Self {
            id: "custom_board_01".to_string(),
            name: "Custom Board 20x15".to_string(),
            cols: 20,
            rows: 15,
            pitch_um: 2540,
            board_type: BoardType::DoubleSidedPth,
            save_to_library: true,
            apply_as_new_project: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CustomCompTemplate {
    VariableSpan2Pin,
    DipDualRow,
    SingleRowHeader,
}

#[derive(Debug, Clone)]
pub struct CustomComponentDialogState {
    pub folder_name: String,
    pub name: String,
    pub name_ja: String,
    pub category: String,
    pub ref_prefix: String,
    pub default_value: String,
    pub template: CustomCompTemplate,
    pub pin_count: usize,
    pub pitch_um: i32,
    pub row_spacing_um: i32,
    pub body_color: [u8; 4],
}

impl Default for CustomComponentDialogState {
    fn default() -> Self {
        Self {
            folder_name: "my_part_01".to_string(),
            name: "Custom DIP-14 IC".to_string(),
            name_ja: String::new(),
            category: "ICs & Sockets".to_string(),
            ref_prefix: "U".to_string(),
            default_value: "74HC00".to_string(),
            template: CustomCompTemplate::DipDualRow,
            pin_count: 14,
            pitch_um: 2540,
            row_spacing_um: 7620,
            body_color: [35, 39, 48, 255],
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct KicadImportDialogState {
    pub mod_path: Option<PathBuf>,
    pub sym_path: Option<PathBuf>,
    pub wrl_path: Option<PathBuf>,
    pub category: String,
    pub custom_name: String,
}

#[derive(Debug, Clone)]
pub struct NetlistMapDialogState {
    pub netlist: ImportedNetlist,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportTab {
    #[default]
    TwoD,
    ThreeD,
}

#[derive(Debug, Clone)]
pub struct ExportDialogState {
    pub tab: ExportTab,
    pub options: ExportOptions,
    pub options_3d: Export3DOptions,
}

#[derive(Debug, Clone)]
pub struct TextDialogState {
    pub pos: Coord,
    pub text: String,
    pub size_um: i32,
}

pub fn show_dialogs(app: &mut NihiPerfCadApp, ctx: &Context) {
    show_unsaved_confirm_dialog(app, ctx);
    show_change_component_dialog(app, ctx);
    show_error_dialog(app, ctx);
    show_settings_dialog(app, ctx);
    show_custom_board_dialog(app, ctx);
    show_custom_component_dialog(app, ctx);
    show_kicad_import_dialog(app, ctx);
    show_netlist_map_dialog(app, ctx);
    show_export_dialog(app, ctx);
    show_text_dialog(app, ctx);
    show_agent_console_dialog(app, ctx);
    show_shortcuts_help_dialog(app, ctx);
    show_about_dialog(app, ctx);
}

/// 未保存変更の保存確認モーダルダイアログ（終了・新規・開く・再読み込み共通）
fn show_unsaved_confirm_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(pending) = app.dialogs.pending_unsaved.clone() else {
        return;
    };
    let lang = app.settings.language;
    let is_close = matches!(pending, PendingUnsavedAction::CloseApp);

    // 背面クリックを抑止する半透明モーダル暗幕
    let screen_rect = ctx.screen_rect();
    egui::Area::new(egui::Id::new("unsaved_modal_backdrop"))
        .order(egui::Order::Middle)
        .fixed_pos(screen_rect.min)
        .interactable(true)
        .show(ctx, |ui| {
            ui.allocate_response(screen_rect.size(), egui::Sense::click());
            ui.painter().rect_filled(
                screen_rect,
                egui::CornerRadius::ZERO,
                Color32::from_rgba_unmultiplied(0, 0, 0, 120),
            );
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.dialogs.pending_unsaved = None;
        return;
    }

    let mut open = true;
    let mut choice: Option<u8> = None; // 1=save, 2=dont_save, 3=cancel
    Window::new(tr(lang, "unsaved.title"))
        .id(egui::Id::new("unsaved_confirm_dialog"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_min_width(380.0);
            ui.add_space(4.0);
            let msg = if is_close {
                tr(lang, "unsaved.msg_close")
            } else {
                tr(lang, "unsaved.msg_continue")
            };
            ui.label(RichText::new(msg).size(14.0));
            ui.add_space(6.0);
            let file_label = app
                .current_file
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| app.project.name.clone());
            ui.label(RichText::new(file_label).monospace().weak());
            ui.add_space(12.0);
            ui.separator();
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let save_label = if is_close {
                    tr(lang, "unsaved.save_close")
                } else {
                    tr(lang, "unsaved.save_continue")
                };
                if ui
                    .add(
                        egui::Button::new(RichText::new(save_label).strong().color(Color32::WHITE))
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
        app.dialogs.pending_unsaved = None;
        return;
    }

    match choice {
        Some(1) => {
            app.dialogs.pending_unsaved = None;
            if matches!(app.tool, crate::app::EditorTool::Wire { .. }) {
                app.finish_current_wire();
            }
            if app.save_project_current() {
                app.execute_pending_unsaved_action(ctx, pending);
            }
        }
        Some(2) => {
            app.dialogs.pending_unsaved = None;
            app.execute_pending_unsaved_action(ctx, pending);
        }
        _ => {}
    }
}

/// 構造化エラーダイアログ（コピーボタン付き・握りつぶし防止）
fn show_error_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(err) = app.active_error.clone() else {
        return;
    };
    let mut open = true;
    Window::new("⚠ エラーが発生しました")
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(500.0)
        .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.colored_label(
                Color32::from_rgb(239, 68, 68),
                RichText::new(format!("[{}] {}", err.code, err.title)).strong(),
            );
            ui.separator();
            ui.label("詳細:");
            egui::ScrollArea::vertical()
                .max_height(150.0)
                .show(ui, |ui| {
                    ui.monospace(&err.detail);
                });
            if let Some(p) = &err.path {
                ui.label(format!("対象パス: {}", p.display()));
            }
            if let Some(line) = err.line {
                ui.label(format!("行番号: {line}"));
            }
            if let Some(hint) = &err.hint {
                ui.separator();
                ui.colored_label(
                    Color32::from_rgb(56, 189, 248),
                    format!("対処ヒント: {hint}"),
                );
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("📋 エラー内容をコピー").clicked() {
                    ctx.copy_text(err.to_copy_text());
                    app.status_message = "エラー詳細をクリップボードへコピーしました．".to_string();
                }
                if ui.button("logs フォルダを開く").clicked() {
                    let p = app.roots.logs_dir();
                    app.open_folder_in_explorer(&p);
                }
                if ui.button("閉じる").clicked() {
                    app.active_error = None;
                }
            });
        });
    if !open {
        app.active_error = None;
    }
}

/// 環境設定ダイアログ（言語・テーマ・6種配線色・編集設定・キーバインド・基準パス）
fn show_settings_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    if !app.dialogs.settings_open {
        return;
    }
    let lang = app.settings.language;
    let mut open = app.dialogs.settings_open;
    let mut should_save = false;
    let mut should_close = false;

    Window::new(tr(lang, "set.title"))
        .open(&mut open)
        .resizable(true)
        .default_width(560.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(
                    &mut app.dialogs.settings_tab,
                    SettingsTab::ColorsAndTheme,
                    tr(lang, "set.tab_appearance"),
                );
                ui.selectable_value(
                    &mut app.dialogs.settings_tab,
                    SettingsTab::Editing,
                    tr(lang, "set.tab_editing"),
                );
                ui.selectable_value(
                    &mut app.dialogs.settings_tab,
                    SettingsTab::Keybindings,
                    tr(lang, "set.tab_keys"),
                );
                ui.selectable_value(
                    &mut app.dialogs.settings_tab,
                    SettingsTab::Paths,
                    tr(lang, "set.tab_paths"),
                );
            });
            ui.separator();

            match app.dialogs.settings_tab {
                SettingsTab::ColorsAndTheme => {
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "set.language"));
                        egui::ComboBox::from_id_salt("lang_selector_cb")
                            .selected_text(app.settings.language.display_name())
                            .width(240.0)
                            .show_ui(ui, |ui| {
                                for candidate in Language::ALL {
                                    ui.selectable_value(
                                        &mut app.settings.language,
                                        candidate,
                                        candidate.display_name(),
                                    );
                                }
                            });
                    });
                    ui.label(RichText::new(tr(lang, "set.language_note")).small().weak());
                    ui.separator();

                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "set.theme"));
                        ui.selectable_value(
                            &mut app.settings.theme,
                            ThemeMode::Dark,
                            tr(lang, "set.theme_dark"),
                        );
                        ui.selectable_value(
                            &mut app.settings.theme,
                            ThemeMode::Light,
                            tr(lang, "set.theme_light"),
                        );
                    });
                    ui.separator();
                    ui.label(RichText::new(tr(lang, "set.wire_colors_title")).strong());

                    egui::Grid::new("wire_colors_grid")
                        .num_columns(3)
                        .spacing([14.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("");
                            ui.label(RichText::new(tr(lang, "side.top")).strong());
                            ui.label(RichText::new(tr(lang, "side.bottom")).strong());
                            ui.end_row();

                            for kind in WireKind::ALL {
                                ui.label(kind.label(lang));
                                ui.color_edit_button_srgba_unmultiplied(
                                    app.settings.wire_colors.color_mut_for(Side::Top, kind),
                                );
                                ui.color_edit_button_srgba_unmultiplied(
                                    app.settings.wire_colors.color_mut_for(Side::Bottom, kind),
                                );
                                ui.end_row();
                            }
                        });

                    ui.separator();
                    ui.label(RichText::new(tr(lang, "set.highlight_colors_title")).strong());
                    egui::Grid::new("ui_colors_grid")
                        .num_columns(2)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label("Selection:");
                            ui.color_edit_button_srgba_unmultiplied(
                                &mut app.settings.wire_colors.selection,
                            );
                            ui.end_row();
                            ui.label("Net Highlight:");
                            ui.color_edit_button_srgba_unmultiplied(
                                &mut app.settings.wire_colors.net_highlight,
                            );
                            ui.end_row();
                            ui.label("Ratsnest:");
                            ui.color_edit_button_srgba_unmultiplied(
                                &mut app.settings.wire_colors.ratsnest,
                            );
                            ui.end_row();
                            ui.label("DRC Warning:");
                            ui.color_edit_button_srgba_unmultiplied(
                                &mut app.settings.wire_colors.drc_warning,
                            );
                            ui.end_row();
                        });

                    if ui.button(tr(lang, "set.reset_colors")).clicked() {
                        app.settings.wire_colors = WireColorSettings::default_clean();
                    }
                }

                SettingsTab::Editing => {
                    egui::Grid::new("edit_set_grid")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(tr(lang, "set.default_wire_width"));
                            let mut w_mm = app.settings.default_wire_width_um as f64 / 1000.0;
                            ui.horizontal(|ui| {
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
                                    let um = (w_mm * 1000.0).round() as i32;
                                    app.settings.default_wire_width_um = um;
                                    app.active_wire_width_um = um;
                                }
                                for preset_um in [250, 400, 600, 800, 1000] {
                                    if ui
                                        .small_button(format!("{:.2}", preset_um as f64 / 1000.0))
                                        .clicked()
                                    {
                                        app.settings.default_wire_width_um = preset_um;
                                        app.active_wire_width_um = preset_um;
                                    }
                                }
                            });
                            ui.end_row();

                            ui.label(tr(lang, "set.default_angle"));
                            ui.horizontal(|ui| {
                                ui.selectable_value(
                                    &mut app.angle_mode,
                                    AngleMode::Snap45,
                                    AngleMode::Snap45.label(lang),
                                );
                                ui.selectable_value(
                                    &mut app.angle_mode,
                                    AngleMode::Snap90,
                                    AngleMode::Snap90.label(lang),
                                );
                                ui.selectable_value(
                                    &mut app.angle_mode,
                                    AngleMode::Free,
                                    AngleMode::Free.label(lang),
                                );
                            });
                            ui.end_row();

                            ui.label(tr(lang, "set.autosave_interval"));
                            ui.add(
                                egui::DragValue::new(&mut app.settings.autosave_interval_secs)
                                    .range(15..=3600)
                                    .speed(10),
                            );
                            ui.end_row();

                            ui.label(tr(lang, "layer.inactive_opacity"));
                            ui.add(egui::Slider::new(
                                &mut app.settings.inactive_side_opacity,
                                0.05..=1.0,
                            ));
                            ui.end_row();
                        });
                }

                SettingsTab::Keybindings => {
                    // キー入力待機中であれば押下キーを自動キャプチャ（ゲーム風キーコンフィグ）
                    if let Some(target_id) = app.dialogs.capturing_key_action.clone()
                        && let Some(captured) = ctx.input(capture_pressed_shortcut)
                    {
                        if let Some(new_spec) = captured {
                            for (id, _, slot) in app.settings.keybindings.entries_mut() {
                                if id == target_id {
                                    *slot = new_spec.clone();
                                    break;
                                }
                            }
                            app.status_message = format!("キー割り当てを変更しました: {new_spec}");
                        }
                        app.dialogs.capturing_key_action = None;
                    }

                    // 重複キーの検出マップ
                    let mut counts: HashMap<String, usize> = HashMap::new();
                    for (_, _, val) in app.settings.keybindings.entries() {
                        let norm = val.trim().to_ascii_lowercase();
                        if !norm.is_empty() {
                            *counts.entry(norm).or_insert(0) += 1;
                        }
                    }

                    ui.label(
                        RichText::new(
                            "変更したい操作のキーボタンをクリックし，割り当てたいキー（Ctrl/Shift/Alt併用可）を押してください．Escでキャンセルできます．",
                        )
                        .small(),
                    );
                    if app.dialogs.capturing_key_action.is_some() {
                        ui.colored_label(
                            Color32::from_rgb(56, 189, 248),
                            RichText::new(
                                "⌨ キー入力待機中... 割り当てたいキーを押してください（Escで取消）",
                            )
                            .strong(),
                        );
                    }
                    ui.add_space(4.0);

                    let mut next_capture = app.dialogs.capturing_key_action.clone();
                    egui::ScrollArea::vertical()
                        .max_height(300.0)
                        .show(ui, |ui| {
                            egui::Grid::new("kb_game_grid")
                                .num_columns(4)
                                .striped(true)
                                .spacing([10.0, 5.0])
                                .show(ui, |ui| {
                                    ui.label(RichText::new("操作").strong());
                                    ui.label(RichText::new("割り当てキー (クリックで変更)").strong());
                                    ui.label("");
                                    ui.label("");
                                    ui.end_row();

                                    for (id, label, slot) in app.settings.keybindings.entries_mut() {
                                        ui.label(label);

                                        let is_waiting = next_capture.as_deref() == Some(id);
                                        let btn_label = if is_waiting {
                                            "⌨ キーを押してください...".to_string()
                                        } else if slot.trim().is_empty() {
                                            "(未割り当て)".to_string()
                                        } else {
                                            slot.clone()
                                        };

                                        let mut btn = egui::Button::new(
                                            RichText::new(btn_label).monospace().color(
                                                if is_waiting {
                                                    Color32::WHITE
                                                } else {
                                                    ui.visuals().text_color()
                                                },
                                            ),
                                        )
                                        .min_size(egui::vec2(170.0, 24.0));

                                        if is_waiting {
                                            btn = btn
                                                .fill(Color32::from_rgb(2, 132, 199))
                                                .stroke(Stroke::new(
                                                    1.5_f32,
                                                    Color32::from_rgb(125, 211, 252),
                                                ));
                                        }

                                        if ui.add(btn).clicked() {
                                            if is_waiting {
                                                next_capture = None;
                                            } else {
                                                next_capture = Some(id.to_string());
                                            }
                                        }

                                        if ui
                                            .small_button("×")
                                            .on_hover_text("割り当てを解除")
                                            .clicked()
                                        {
                                            slot.clear();
                                            if is_waiting {
                                                next_capture = None;
                                            }
                                        }

                                        let norm = slot.trim().to_ascii_lowercase();
                                        if !norm.is_empty()
                                            && counts.get(&norm).copied().unwrap_or(0) > 1
                                        {
                                            ui.colored_label(
                                                Color32::from_rgb(245, 158, 11),
                                                "⚠ 重複",
                                            );
                                        } else {
                                            ui.label("");
                                        }
                                        ui.end_row();
                                    }
                                });
                        });
                    app.dialogs.capturing_key_action = next_capture;

                    ui.add_space(4.0);
                    if ui.button(tr(lang, "set.reset_keys")).clicked() {
                        app.settings.keybindings = KeyBindings::default();
                        app.dialogs.capturing_key_action = None;
                    }
                }

                SettingsTab::Paths => {
                    ui.label(
                        RichText::new("directry.txt + Relative Path Resolution").strong(),
                    );
                    ui.separator();
                    ui.label(format!(
                        "directry.txt: {}",
                        app.roots.directry_file().display()
                    ));
                    ui.label(format!(
                        "Root Dir: {}",
                        app.roots.root_dir().display()
                    ));
                    ui.label("Settings: setting.txt");
                    ui.label("Board List: library/board_list.txt");
                    ui.label("Component List: library/component_list.txt");
                    ui.label("Logs: logs/nihiperfcad.log");
                    ui.separator();
                    if ui.button(tr(lang, "set.open_root")).clicked() {
                        let root = app.roots.root_dir().to_path_buf();
                        app.open_folder_in_explorer(&root);
                    }
                }
            }

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button(tr(lang, "set.save_close")).clicked() {
                    should_save = true;
                    should_close = true;
                }
                if ui.button(tr(lang, "common.cancel")).clicked() {
                    should_close = true;
                }
            });
        });

    if should_save {
        app.save_settings_safely();
        app.status_message = "環境設定を setting.txt へ保存しました．".to_string();
    }
    if should_close || !open {
        app.dialogs.settings_open = false;
        app.dialogs.capturing_key_action = None;
    }
}

/// カスタム基板作成ダイアログ
fn show_custom_board_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(mut st) = app.dialogs.custom_board.clone() else {
        return;
    };
    let mut open = true;
    let mut create = false;
    let mut cancel = false;

    Window::new("カスタム基板を作成")
        .open(&mut open)
        .collapsible(false)
        .show(ctx, |ui| {
            egui::Grid::new("custom_board_grid")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label("基板ID (半角英数):");
                    ui.text_edit_singleline(&mut st.id);
                    ui.end_row();

                    ui.label("表示名:");
                    ui.text_edit_singleline(&mut st.name);
                    ui.end_row();

                    ui.label("横穴数 (Cols):");
                    ui.add(egui::DragValue::new(&mut st.cols).range(2..=120));
                    ui.end_row();

                    ui.label("縦穴数 (Rows):");
                    ui.add(egui::DragValue::new(&mut st.rows).range(2..=120));
                    ui.end_row();

                    ui.label("ピッチ (µm):");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::DragValue::new(&mut st.pitch_um)
                                .range(500..=10000)
                                .speed(10),
                        );
                        if ui.small_button("2.54mm").clicked() {
                            st.pitch_um = 2540;
                        }
                        if ui.small_button("1.27mm").clicked() {
                            st.pitch_um = 1270;
                        }
                        if ui.small_button("2.0mm").clicked() {
                            st.pitch_um = 2000;
                        }
                    });
                    ui.end_row();

                    ui.label("基板タイプ:");
                    ui.horizontal(|ui| {
                        ui.selectable_value(&mut st.board_type, BoardType::SingleSided, "片面");
                        ui.selectable_value(
                            &mut st.board_type,
                            BoardType::DoubleSidedPth,
                            "両面PTH",
                        );
                        ui.selectable_value(
                            &mut st.board_type,
                            BoardType::DoubleSidedNonPth,
                            "両面Non-PTH",
                        );
                    });
                    ui.end_row();
                });

            ui.checkbox(
                &mut st.save_to_library,
                "library/board/ へ保存し board_list.txt に自動追記する",
            );
            ui.checkbox(
                &mut st.apply_as_new_project,
                "新規プロジェクトとして開く（オフなら現在プロジェクトの基板のみ変更）",
            );
            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("作成して適用").clicked() {
                    create = true;
                }
                if ui.button("キャンセル").clicked() {
                    cancel = true;
                }
            });
        });

    if create {
        let board = BoardDef::create_custom(
            st.id.clone(),
            st.name.clone(),
            st.cols,
            st.rows,
            st.pitch_um,
            st.board_type,
        );
        if st.save_to_library {
            match LibraryManager::save_custom_board(&app.roots, &board, &st.id) {
                Ok(_) => app.reload_libraries(),
                Err(err) => app.report_error("Library", err),
            }
        }
        if st.apply_as_new_project {
            app.new_project_with_board(board);
        } else {
            app.switch_board_in_place(board);
        }
        app.dialogs.custom_board = None;
    } else if !open || cancel {
        app.dialogs.custom_board = None;
    } else {
        app.dialogs.custom_board = Some(st);
    }
}

/// カスタム部品簡易作成ダイアログ
fn show_custom_component_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(mut st) = app.dialogs.custom_component.clone() else {
        return;
    };
    let mut open = true;
    let mut create = false;
    let mut cancel = false;

    Window::new("カスタム部品を作成 (library/component/ 登録)")
        .open(&mut open)
        .collapsible(false)
        .show(ctx, |ui| {
            egui::Grid::new("custom_comp_grid")
                .num_columns(2)
                .spacing([10.0, 6.0])
                .show(ui, |ui| {
                    ui.label("フォルダ名 (半角):");
                    ui.text_edit_singleline(&mut st.folder_name);
                    ui.end_row();

                    ui.label("基本表示名 (英語推奨・日本語可):");
                    ui.text_edit_singleline(&mut st.name);
                    ui.end_row();

                    ui.label("日本語表示名 (任意):");
                    ui.text_edit_singleline(&mut st.name_ja);
                    ui.end_row();

                    ui.label("種類 (カテゴリ / 英語推奨):");
                    ui.text_edit_singleline(&mut st.category);
                    ui.end_row();

                    ui.label("参照記号プレフィックス:");
                    ui.text_edit_singleline(&mut st.ref_prefix);
                    ui.end_row();

                    ui.label("既定値 (Value):");
                    ui.text_edit_singleline(&mut st.default_value);
                    ui.end_row();

                    ui.label("形状テンプレート:");
                    ui.horizontal(|ui| {
                        ui.selectable_value(
                            &mut st.template,
                            CustomCompTemplate::DipDualRow,
                            "DIP (2列)",
                        );
                        ui.selectable_value(
                            &mut st.template,
                            CustomCompTemplate::SingleRowHeader,
                            "1列ピンヘッダ",
                        );
                        ui.selectable_value(
                            &mut st.template,
                            CustomCompTemplate::VariableSpan2Pin,
                            "2端子伸縮",
                        );
                    });
                    ui.end_row();

                    if !matches!(st.template, CustomCompTemplate::VariableSpan2Pin) {
                        ui.label("総ピン数:");
                        ui.add(egui::DragValue::new(&mut st.pin_count).range(2..=64));
                        ui.end_row();
                    }

                    ui.label("ピンピッチ (µm):");
                    ui.add(
                        egui::DragValue::new(&mut st.pitch_um)
                            .range(1000..=5080)
                            .speed(10),
                    );
                    ui.end_row();

                    if matches!(st.template, CustomCompTemplate::DipDualRow) {
                        ui.label("列間隔 (µm):");
                        ui.horizontal(|ui| {
                            ui.add(
                                egui::DragValue::new(&mut st.row_spacing_um).range(2540..=25400),
                            );
                            if ui.small_button("300mil").clicked() {
                                st.row_spacing_um = 7620;
                            }
                            if ui.small_button("600mil").clicked() {
                                st.row_spacing_um = 15240;
                            }
                        });
                        ui.end_row();
                    }

                    ui.label("ボディ色:");
                    ui.color_edit_button_srgba_unmultiplied(&mut st.body_color);
                    ui.end_row();
                });

            ui.separator();
            ui.horizontal(|ui| {
                if ui.button("作成してライブラリ登録").clicked() {
                    create = true;
                }
                if ui.button("キャンセル").clicked() {
                    cancel = true;
                }
            });
        });

    if create {
        let def = build_custom_component_def(&st);
        let id = def.id.clone();
        match LibraryManager::save_custom_component(&app.roots, &def, "custom", &st.folder_name) {
            Ok(_) => {
                app.reload_libraries();
                app.start_place_component(id, None, None);
                app.status_message =
                    format!("カスタム部品 '{}' をライブラリ登録しました．", st.name);
            }
            Err(err) => app.report_error("Library", err),
        }
        app.dialogs.custom_component = None;
    } else if !open || cancel {
        app.dialogs.custom_component = None;
    } else {
        app.dialogs.custom_component = Some(st);
    }
}

fn build_custom_component_def(st: &CustomComponentDialogState) -> ComponentDef {
    let mut pins = Vec::new();
    let mut graphics = Vec::new();
    let mut variable_span = false;

    match st.template {
        CustomCompTemplate::VariableSpan2Pin => {
            variable_span = true;
            pins.push(PinDef {
                number: "1".to_string(),
                name: "1".to_string(),
                pos: Coord::ZERO,
                drill_um: 800,
                pad_um: 1500,
            });
            pins.push(PinDef {
                number: "2".to_string(),
                name: "2".to_string(),
                pos: Coord::new(st.pitch_um * 4, 0),
                drill_um: 800,
                pad_um: 1500,
            });
        }
        CustomCompTemplate::SingleRowHeader => {
            let n = st.pin_count.max(1);
            for i in 0..n {
                pins.push(PinDef {
                    number: format!("{}", i + 1),
                    name: format!("{}", i + 1),
                    pos: Coord::new((i as i32) * st.pitch_um, 0),
                    drill_um: 950,
                    pad_um: 1650,
                });
            }
            let half = st.pitch_um / 2;
            graphics.push(GraphicPrimitive::Rect {
                min: Coord::new(-half, -half),
                max: Coord::new((n as i32 - 1) * st.pitch_um + half, half),
                fill: Some(st.body_color),
                stroke: Some([203, 213, 225, 255]),
                stroke_width_um: 200,
                corner_radius_um: 200,
            });
        }
        CustomCompTemplate::DipDualRow => {
            let half_n = (st.pin_count.max(2) / 2).max(1);
            for i in 0..half_n {
                pins.push(PinDef {
                    number: format!("{}", i + 1),
                    name: format!("{}", i + 1),
                    pos: Coord::new(0, (i as i32) * st.pitch_um),
                    drill_um: 800,
                    pad_um: 1500,
                });
            }
            for i in 0..half_n {
                let row = (half_n - 1 - i) as i32;
                pins.push(PinDef {
                    number: format!("{}", half_n + i + 1),
                    name: format!("{}", half_n + i + 1),
                    pos: Coord::new(st.row_spacing_um, row * st.pitch_um),
                    drill_um: 800,
                    pad_um: 1500,
                });
            }
            let max_y = (half_n as i32 - 1) * st.pitch_um + st.pitch_um / 2;
            graphics.push(GraphicPrimitive::Rect {
                min: Coord::new(600, -st.pitch_um / 2),
                max: Coord::new(st.row_spacing_um - 600, max_y),
                fill: Some(st.body_color),
                stroke: Some([203, 213, 225, 255]),
                stroke_width_um: 220,
                corner_radius_um: 300,
            });
            graphics.push(GraphicPrimitive::Circle {
                center: Coord::new(1600, 100),
                radius_um: 500,
                fill: Some([248, 250, 252, 255]),
                stroke: None,
                stroke_width_um: 100,
            });
        }
    }

    let mut name_i18n = BTreeMap::new();
    if !st.name_ja.trim().is_empty() {
        name_i18n.insert("ja".to_string(), st.name_ja.trim().to_string());
    }

    ComponentDef {
        schema_version: COMPONENT_SCHEMA_VERSION,
        id: format!("custom/{}", st.folder_name),
        name: st.name.clone(),
        name_i18n,
        category: st.category.clone(),
        ref_prefix: st.ref_prefix.clone(),
        default_value: st.default_value.clone(),
        description: "Custom component created in GUI".to_string(),
        description_i18n: BTreeMap::new(),
        variable_span,
        min_span_um: st.pitch_um,
        default_span_um: st.pitch_um * 4,
        span_body_length_um: 6000,
        span_body_width_um: 2400,
        span_body_color: st.body_color,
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

/// KiCad フットプリント (.kicad_mod) / シンボル (.kicad_sym) / 3D (.wrl) インポートダイアログ
fn show_kicad_import_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(mut st) = app.dialogs.kicad_import.clone() else {
        return;
    };
    let mut open = true;
    let mut run_import = false;
    let mut cancel = false;

    Window::new("KiCad ライブラリ取込 (.kicad_mod / .kicad_sym / 3D .wrl)")
        .open(&mut open)
        .collapsible(false)
        .default_width(500.0)
        .show(ctx, |ui| {
            ui.label("KiCad フットプリントを NihiPerfCAD 部品ライブラリへ変換登録します．3D (.wrl) を指定するとトップビュー2D実体画像を自動生成します．");
            ui.separator();

            ui.horizontal(|ui| {
                ui.label("フットプリント (.kicad_mod) [必須]:");
                if ui.button("選択...").clicked()
                    && let Some(p) = rfd::FileDialog::new()
                        .add_filter("KiCad Footprint", &["kicad_mod"])
                        .pick_file()
                {
                    if st.custom_name.is_empty()
                        && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                    {
                        st.custom_name = stem.to_string();
                    }
                    st.mod_path = Some(p);
                }
            });
            if let Some(p) = &st.mod_path {
                ui.monospace(p.display().to_string());
            }

            ui.horizontal(|ui| {
                ui.label("シンボル (.kicad_sym) [任意・ピン名補完]:");
                if ui.button("選択...").clicked() {
                    st.sym_path = rfd::FileDialog::new()
                        .add_filter("KiCad Symbol", &["kicad_sym"])
                        .pick_file();
                }
            });
            if let Some(p) = &st.sym_path {
                ui.monospace(p.display().to_string());
            }

            ui.horizontal(|ui| {
                ui.label("3Dモデル (.wrl) [任意・トップビュー画像生成]:");
                if ui.button("選択...").clicked() {
                    st.wrl_path = rfd::FileDialog::new()
                        .add_filter("VRML 3D Model", &["wrl"])
                        .pick_file();
                }
            });
            if let Some(p) = &st.wrl_path {
                ui.monospace(p.display().to_string());
            }

            ui.separator();
            ui.horizontal(|ui| {
                ui.label("部品名:");
                ui.text_edit_singleline(&mut st.custom_name);
            });
            ui.horizontal(|ui| {
                ui.label("登録カテゴリ:");
                if st.category.is_empty() {
                    st.category = "KiCad Import".to_string();
                }
                ui.text_edit_singleline(&mut st.category);
            });

            ui.separator();
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(st.mod_path.is_some(), egui::Button::new("変換してライブラリ登録"))
                    .clicked()
                {
                    run_import = true;
                }
                if ui.button("キャンセル").clicked() {
                    cancel = true;
                }
            });
        });

    if run_import {
        if let Some(mod_p) = &st.mod_path {
            match import_kicad_mod(mod_p, &st.category) {
                Ok((mut def, _model_hint)) => {
                    if !st.custom_name.trim().is_empty() {
                        def.name = st.custom_name.trim().to_string();
                    }
                    // シンボルがあればピン名を補完
                    if let Some(sym_p) = &st.sym_path {
                        match read_kicad_sym_pins(sym_p) {
                            Ok(pin_names) => {
                                for pin in &mut def.pins {
                                    if let Some(nm) = pin_names.get(&pin.number) {
                                        pin.name = nm.clone();
                                    }
                                }
                            }
                            Err(err) => app.report_error("KiCad", err),
                        }
                    }

                    let folder_name = def
                        .id
                        .rsplit('/')
                        .next()
                        .unwrap_or("kicad_part")
                        .to_string();
                    match LibraryManager::save_custom_component(
                        &app.roots,
                        &def,
                        "kicad",
                        &folder_name,
                    ) {
                        Ok((_, abs_dir)) => {
                            // 3Dモデル(.wrl)が指定されていればトップビューPNG生成して component.toml 更新
                            if let Some(wrl_p) = &st.wrl_path {
                                let png_path = abs_dir.join("top_view.png");
                                match render_wrl_top_view_png(wrl_p, &png_path, 384, 384) {
                                    Ok(_) => {
                                        def.top_image_path = Some("top_view.png".to_string());
                                        let _ = LibraryManager::save_custom_component(
                                            &app.roots,
                                            &def,
                                            "kicad",
                                            &folder_name,
                                        );
                                    }
                                    Err(err) => app.report_error("KiCad3D", err),
                                }
                            }
                            let cid = def.id.clone();
                            app.reload_libraries();
                            app.start_place_component(cid, None, None);
                            app.status_message =
                                format!("KiCad部品 '{}' をライブラリ登録しました．", def.name);
                        }
                        Err(err) => app.report_error("KiCad", err),
                    }
                }
                Err(err) => app.report_error("KiCad", err),
            }
        }
        app.dialogs.kicad_import = None;
    } else if !open || cancel {
        app.dialogs.kicad_import = None;
    } else {
        app.dialogs.kicad_import = Some(st);
    }
}

/// KiCad ネットリスト部品マッピングダイアログ
fn show_netlist_map_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(mut st) = app.dialogs.netlist_map.clone() else {
        return;
    };
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;
    let lang = app.settings.language;
    let available_comps: Vec<(String, String)> = app
        .library
        .components()
        .iter()
        .map(|c| {
            (
                c.def.id.clone(),
                format!(
                    "{} ({})",
                    c.def.display_name(lang),
                    c.def.display_category(lang)
                ),
            )
        })
        .collect();

    Window::new(format!(
        "KiCad ネットリスト部品マッピング ({})",
        st.netlist.source_name
    ))
    .open(&mut open)
    .resizable(true)
    .default_width(620.0)
    .show(ctx, |ui| {
        ui.label(format!(
            "検出部品: {} 件 / ネット数: {} 件（各部品をNihiPerfCADライブラリに割り当ててください）",
            st.netlist.components.len(),
            st.netlist.nets.len()
        ));
        ui.separator();

        egui::ScrollArea::vertical()
            .max_height(320.0)
            .show(ui, |ui| {
                egui::Grid::new("netmap_grid")
                    .num_columns(4)
                    .striped(true)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Ref").strong());
                        ui.label(RichText::new("Value").strong());
                        ui.label(RichText::new("KiCad Footprint").strong());
                        ui.label(RichText::new("NihiPerfCAD 部品割当").strong());
                        ui.end_row();

                        for (idx, ic) in st.netlist.components.iter_mut().enumerate() {
                            ui.label(&ic.ref_des);
                            ui.label(&ic.value);
                            ui.label(RichText::new(&ic.footprint).small());
                            let current_text = ic
                                .mapped_component_id
                                .as_deref()
                                .unwrap_or("(未割当)")
                                .to_string();
                            egui::ComboBox::from_id_salt(format!("netmap_cb_{idx}"))
                                .selected_text(current_text)
                                .width(220.0)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(
                                        &mut ic.mapped_component_id,
                                        None,
                                        "(未割当)",
                                    );
                                    for (cid, label) in &available_comps {
                                        ui.selectable_value(
                                            &mut ic.mapped_component_id,
                                            Some(cid.clone()),
                                            label,
                                        );
                                    }
                                });
                            ui.end_row();
                        }
                    });
            });

        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("適用して未配置リストを開く").clicked() {
                apply = true;
            }
            if ui.button("キャンセル").clicked() {
                cancel = true;
            }
        });
    });

    if apply {
        let nl = st.netlist;
        app.history
            .execute(&mut app.project, "KiCadネットリストを適用", |p| {
                p.imported_netlist = Some(nl);
            });
        app.settings.window.left_panel_open = true;
        app.left_tab = LeftTab::UnplacedNetlist;
        app.mark_modified();
        app.status_message =
            "ネットリストを適用しました．左パネルの「未配置」タブから部品を配置できます．"
                .to_string();
        app.dialogs.netlist_map = None;
    } else if !open || cancel {
        app.dialogs.netlist_map = None;
    } else {
        app.dialogs.netlist_map = Some(st);
    }
}

/// 画像 (PNG / SVG) ・実寸1:1 PDF・3Dモデル (GLB / OBJ / STL / WRL)・BOM出力ダイアログ
fn show_export_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(mut st) = app.dialogs.export.clone() else {
        return;
    };
    let lang = app.settings.language;
    let mut open = true;
    let mut action_2d: Option<&'static str> = None;
    let mut action_3d: Option<Export3DFormat> = None;

    Window::new(tr(lang, "exp.title"))
        .open(&mut open)
        .collapsible(false)
        .default_width(530.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut st.tab, ExportTab::TwoD, tr(lang, "exp.tab_2d"));
                ui.selectable_value(&mut st.tab, ExportTab::ThreeD, tr(lang, "exp.tab_3d"));
            });
            ui.separator();

            match st.tab {
                ExportTab::TwoD => {
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "exp.side"));
                        if ui
                            .selectable_label(
                                st.options.side_mode == ExportSideMode::TopOnly,
                                tr(lang, "side.top"),
                            )
                            .clicked()
                        {
                            st.options.side_mode = ExportSideMode::TopOnly;
                            st.options.view_side = Side::Top;
                            st.options.mirror_horizontal = false;
                            st.options.mirror_vertical = false;
                        }
                        if ui
                            .selectable_label(
                                st.options.side_mode == ExportSideMode::BottomOnly,
                                tr(lang, "side.bottom"),
                            )
                            .clicked()
                        {
                            st.options.side_mode = ExportSideMode::BottomOnly;
                            st.options.view_side = Side::Bottom;
                            if !st.options.mirror_horizontal && !st.options.mirror_vertical {
                                st.options.mirror_horizontal = true;
                            }
                        }
                        if ui
                            .selectable_label(
                                st.options.side_mode == ExportSideMode::TopAndBottom,
                                tr(lang, "exp.both_sides"),
                            )
                            .clicked()
                        {
                            st.options.side_mode = ExportSideMode::TopAndBottom;
                        }
                    });

                    if st.options.side_mode == ExportSideMode::TopAndBottom {
                        let cur_layout = st.options.resolved_dual_layout();
                        let cur_flip = st.options.resolved_bottom_flip();
                        ui.add_space(4.0);
                        ui.group(|ui| {
                            ui.label(RichText::new(tr(lang, "exp.flip_edge_title")).strong());

                            // クイックプリセット（物理4軸＋左上一致＋180°反転をワンクリック選択）
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(tr(lang, "exp.presets")).small());
                                let presets: [(DualSideLayout, BottomFlipMode, &str); 8] = [
                                    (
                                        DualSideLayout::TopLeftBottomRight,
                                        BottomFlipMode::MirrorHorizontal,
                                        "exp.preset_right",
                                    ),
                                    (
                                        DualSideLayout::BottomLeftTopRight,
                                        BottomFlipMode::MirrorHorizontal,
                                        "exp.preset_left",
                                    ),
                                    (
                                        DualSideLayout::TopOverBottom,
                                        BottomFlipMode::MirrorVertical,
                                        "exp.preset_bottom",
                                    ),
                                    (
                                        DualSideLayout::BottomOverTop,
                                        BottomFlipMode::MirrorVertical,
                                        "exp.preset_top",
                                    ),
                                    (
                                        DualSideLayout::TopLeftBottomRight,
                                        BottomFlipMode::None,
                                        "exp.preset_lr_same",
                                    ),
                                    (
                                        DualSideLayout::TopOverBottom,
                                        BottomFlipMode::None,
                                        "exp.preset_tb_same",
                                    ),
                                    (
                                        DualSideLayout::TopLeftBottomRight,
                                        BottomFlipMode::Rotate180,
                                        "exp.preset_lr_180",
                                    ),
                                    (
                                        DualSideLayout::TopOverBottom,
                                        BottomFlipMode::Rotate180,
                                        "exp.preset_tb_180",
                                    ),
                                ];
                                for (pl, pf, key) in presets {
                                    let active = cur_layout == pl && cur_flip == pf;
                                    if ui.selectable_label(active, tr(lang, key)).clicked() {
                                        st.options.set_dual_preset(pl, pf);
                                    }
                                }
                            });

                            ui.separator();

                            let mut next_layout = st.options.resolved_dual_layout();
                            let mut next_flip = st.options.resolved_bottom_flip();
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(tr(lang, "exp.dual_layout_title"))
                                            .small()
                                            .strong(),
                                    );
                                    ui.radio_value(
                                        &mut next_layout,
                                        DualSideLayout::TopLeftBottomRight,
                                        tr(lang, "exp.layout_lr"),
                                    );
                                    ui.radio_value(
                                        &mut next_layout,
                                        DualSideLayout::BottomLeftTopRight,
                                        tr(lang, "exp.layout_rl"),
                                    );
                                    ui.radio_value(
                                        &mut next_layout,
                                        DualSideLayout::TopOverBottom,
                                        tr(lang, "exp.layout_tb"),
                                    );
                                    ui.radio_value(
                                        &mut next_layout,
                                        DualSideLayout::BottomOverTop,
                                        tr(lang, "exp.layout_bt"),
                                    );

                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(tr(lang, "exp.bottom_flip_title"))
                                            .small()
                                            .strong(),
                                    );
                                    ui.radio_value(
                                        &mut next_flip,
                                        BottomFlipMode::None,
                                        tr(lang, "exp.bflip_none"),
                                    );
                                    ui.radio_value(
                                        &mut next_flip,
                                        BottomFlipMode::MirrorHorizontal,
                                        tr(lang, "exp.bflip_h"),
                                    );
                                    ui.radio_value(
                                        &mut next_flip,
                                        BottomFlipMode::MirrorVertical,
                                        tr(lang, "exp.bflip_v"),
                                    );
                                    ui.radio_value(
                                        &mut next_flip,
                                        BottomFlipMode::Rotate180,
                                        tr(lang, "exp.bflip_180"),
                                    );
                                });
                                ui.add_space(8.0);
                                ui.vertical_centered(|ui| {
                                    draw_dual_export_mini_preview(ui, next_layout, next_flip, lang);
                                    let badge_key = if BoardFlipEdge::from_layout_and_flip(
                                        next_layout,
                                        next_flip,
                                    )
                                    .is_some()
                                    {
                                        "exp.preview_fold"
                                    } else {
                                        match next_flip {
                                            BottomFlipMode::None => "exp.preview_same",
                                            BottomFlipMode::Rotate180 => "exp.preview_180",
                                            _ => "exp.preview_custom",
                                        }
                                    };
                                    ui.label(RichText::new(tr(lang, badge_key)).small().weak());
                                });
                            });
                            if next_layout != st.options.resolved_dual_layout()
                                || next_flip != st.options.resolved_bottom_flip()
                            {
                                st.options.set_dual_preset(next_layout, next_flip);
                            }

                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                ui.label(tr(lang, "exp.panel_gap"));
                                ui.add(
                                    egui::DragValue::new(&mut st.options.panel_gap_mm)
                                        .range(8.0..=40.0)
                                        .speed(0.5)
                                        .fixed_decimals(1)
                                        .suffix(" mm"),
                                );
                            });
                        });
                        ui.add_space(4.0);
                    } else {
                        let single_side = if st.options.side_mode == ExportSideMode::BottomOnly {
                            Side::Bottom
                        } else {
                            Side::Top
                        };
                        ui.add_space(4.0);
                        ui.group(|ui| {
                            ui.label(RichText::new(tr(lang, "exp.single_orient_title")).strong());
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.checkbox(
                                        &mut st.options.mirror_horizontal,
                                        tr(lang, "exp.mirror"),
                                    );
                                    ui.checkbox(
                                        &mut st.options.mirror_vertical,
                                        tr(lang, "exp.mirror_v"),
                                    );
                                });
                                ui.add_space(8.0);
                                draw_single_export_mini_preview(
                                    ui,
                                    single_side,
                                    st.options.mirror_horizontal,
                                    st.options.mirror_vertical,
                                    lang,
                                );
                            });
                        });
                        ui.add_space(4.0);
                    }

                    ui.checkbox(&mut st.options.show_wires, tr(lang, "exp.show_wires"));
                    ui.checkbox(&mut st.options.show_components, tr(lang, "exp.show_comps"));
                    ui.checkbox(
                        &mut st.options.show_opposite_side,
                        tr(lang, "exp.show_opposite"),
                    );
                    ui.checkbox(&mut st.options.show_labels, tr(lang, "exp.show_labels"));
                    ui.checkbox(&mut st.options.show_rulers, tr(lang, "exp.show_rulers"));
                    ui.checkbox(&mut st.options.white_background, tr(lang, "exp.white_bg"));
                    ui.checkbox(&mut st.options.pdf_a4_centered, tr(lang, "exp.pdf_a4"));
                    ui.horizontal(|ui| {
                        ui.label(tr(lang, "exp.dpi"));
                        ui.add(egui::DragValue::new(&mut st.options.dpi).range(96..=600));
                    });

                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr(lang, "exp.btn_png")).clicked() {
                            action_2d = Some("png");
                        }
                        if ui.button(tr(lang, "exp.btn_svg")).clicked() {
                            action_2d = Some("svg");
                        }
                        if ui.button(tr(lang, "exp.btn_pdf")).clicked() {
                            action_2d = Some("pdf");
                        }
                        if ui.button(tr(lang, "exp.btn_clipboard")).clicked() {
                            action_2d = Some("clipboard");
                        }
                        if ui.button(tr(lang, "exp.btn_bom")).clicked() {
                            action_2d = Some("bom");
                        }
                    });
                }

                ExportTab::ThreeD => {
                    ui.label(RichText::new(tr(lang, "exp3d.desc")).small());
                    ui.separator();
                    egui::Grid::new("exp3d_opts_grid")
                        .num_columns(2)
                        .spacing([12.0, 6.0])
                        .show(ui, |ui| {
                            ui.label(tr(lang, "exp3d.board_thickness"));
                            ui.add(
                                egui::DragValue::new(&mut st.options_3d.board_thickness_mm)
                                    .range(0.4..=5.0)
                                    .speed(0.1)
                                    .fixed_decimals(2)
                                    .suffix(" mm"),
                            );
                            ui.end_row();

                            ui.label(tr(lang, "exp3d.height_scale"));
                            ui.add(
                                egui::DragValue::new(&mut st.options_3d.component_height_scale)
                                    .range(0.3..=2.5)
                                    .speed(0.05)
                                    .fixed_decimals(2)
                                    .suffix("x"),
                            );
                            ui.end_row();
                        });
                    ui.checkbox(
                        &mut st.options_3d.include_components,
                        tr(lang, "exp3d.include_comps"),
                    );
                    ui.checkbox(
                        &mut st.options_3d.include_wires,
                        tr(lang, "exp3d.include_wires"),
                    );
                    ui.checkbox(
                        &mut st.options_3d.include_pads,
                        tr(lang, "exp3d.include_pads"),
                    );
                    ui.checkbox(
                        &mut st.options_3d.include_solder_fillets,
                        tr(lang, "exp3d.include_solder"),
                    );

                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(tr(lang, "exp3d.btn_glb")).clicked() {
                            action_3d = Some(Export3DFormat::Glb);
                        }
                        if ui.button(tr(lang, "exp3d.btn_obj")).clicked() {
                            action_3d = Some(Export3DFormat::Obj);
                        }
                        if ui.button(tr(lang, "exp3d.btn_stl")).clicked() {
                            action_3d = Some(Export3DFormat::Stl);
                        }
                        if ui.button(tr(lang, "exp3d.btn_wrl")).clicked() {
                            action_3d = Some(Export3DFormat::Wrl);
                        }
                    });
                }
            }
        });

    if let Some(act) = action_2d {
        match act {
            "png" | "svg" | "pdf" => app.execute_image_or_pdf_export(act, &st.options),
            "clipboard" => app.copy_board_image_to_clipboard(&st.options),
            "bom" => app.export_bom_dialog(),
            _ => {}
        }
    }
    if let Some(fmt) = action_3d {
        app.execute_3d_export(fmt, &st.options_3d);
    }
    if !open {
        app.dialogs.export = None;
    } else {
        app.dialogs.export = Some(st);
    }
}

/// 「表面と裏面」出力時の配置と裏面の向き（基準角 A1 黄色ドットの位置＋折り返し軸／区切り線）を示すミニ図解
fn draw_dual_export_mini_preview(
    ui: &mut egui::Ui,
    layout: DualSideLayout,
    flip: BottomFlipMode,
    lang: Language,
) {
    let desired = egui::vec2(124.0, 92.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter();
    let bg = ui.visuals().extreme_bg_color;
    let border = ui.visuals().widgets.noninteractive.bg_stroke;
    painter.rect_filled(rect, 4.0, bg);
    painter.rect_stroke(rect, 4.0, border, egui::StrokeKind::Inside);

    let top_fill = Color32::from_rgb(30, 108, 70);
    let bot_fill = Color32::from_rgb(44, 86, 118);
    let fold_col = Color32::from_rgb(245, 158, 11);
    let sep_col = Color32::from_rgb(148, 163, 184);
    let dot_col = Color32::from_rgb(250, 204, 21);
    let top_txt = tr(lang, "side.top");
    let bot_txt = tr(lang, "side.bottom");
    let font = egui::FontId::proportional(10.5);

    let draw_board = |r: egui::Rect, is_top: bool, mx: bool, my: bool| {
        painter.rect_filled(r, 2.0, if is_top { top_fill } else { bot_fill });
        painter.rect_stroke(
            r,
            2.0,
            Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)),
            egui::StrokeKind::Inside,
        );
        // 基準ピン（左上角 A1）の変換後位置を示す黄色ドット
        let dx = if mx { r.max.x - 6.0 } else { r.min.x + 6.0 };
        let dy = if my { r.max.y - 6.0 } else { r.min.y + 6.0 };
        painter.circle_filled(egui::pos2(dx, dy), 3.1, dot_col);
        painter.circle_stroke(
            egui::pos2(dx, dy),
            3.1,
            Stroke::new(0.8_f32, Color32::from_rgb(15, 23, 42)),
        );
        painter.text(
            r.center(),
            egui::Align2::CENTER_CENTER,
            if is_top { top_txt } else { bot_txt },
            font.clone(),
            Color32::WHITE,
        );
    };

    let (bm_x, bm_y) = flip.mirrors();
    let is_physical_fold = BoardFlipEdge::from_layout_and_flip(layout, flip).is_some();

    if layout.is_horizontal() {
        let bw = 47.0;
        let bh = 66.0;
        let y0 = rect.center().y - bh * 0.5;
        let left_r =
            egui::Rect::from_min_size(egui::pos2(rect.min.x + 7.0, y0), egui::vec2(bw, bh));
        let right_r =
            egui::Rect::from_min_size(egui::pos2(rect.max.x - 7.0 - bw, y0), egui::vec2(bw, bh));
        if layout.top_comes_first() {
            draw_board(left_r, true, false, false);
            draw_board(right_r, false, bm_x, bm_y);
        } else {
            draw_board(left_r, false, bm_x, bm_y);
            draw_board(right_r, true, false, false);
        }
        let fx = rect.center().x;
        if is_physical_fold {
            painter.line_segment(
                [
                    egui::pos2(fx, rect.min.y + 6.0),
                    egui::pos2(fx, rect.max.y - 6.0),
                ],
                Stroke::new(2.2_f32, fold_col),
            );
        } else {
            let mut y = rect.min.y + 8.0;
            while y + 4.0 < rect.max.y - 6.0 {
                painter.line_segment(
                    [
                        egui::pos2(fx, y),
                        egui::pos2(fx, (y + 5.0).min(rect.max.y - 6.0)),
                    ],
                    Stroke::new(1.2_f32, sep_col),
                );
                y += 9.0;
            }
        }
    } else {
        let bw = 82.0;
        let bh = 31.0;
        let x0 = rect.center().x - bw * 0.5;
        let top_r = egui::Rect::from_min_size(egui::pos2(x0, rect.min.y + 7.0), egui::vec2(bw, bh));
        let bot_r =
            egui::Rect::from_min_size(egui::pos2(x0, rect.max.y - 7.0 - bh), egui::vec2(bw, bh));
        if layout.top_comes_first() {
            draw_board(top_r, true, false, false);
            draw_board(bot_r, false, bm_x, bm_y);
        } else {
            draw_board(top_r, false, bm_x, bm_y);
            draw_board(bot_r, true, false, false);
        }
        let fy = rect.center().y;
        if is_physical_fold {
            painter.line_segment(
                [
                    egui::pos2(rect.min.x + 8.0, fy),
                    egui::pos2(rect.max.x - 8.0, fy),
                ],
                Stroke::new(2.2_f32, fold_col),
            );
        } else {
            let mut x = rect.min.x + 10.0;
            while x + 4.0 < rect.max.x - 8.0 {
                painter.line_segment(
                    [
                        egui::pos2(x, fy),
                        egui::pos2((x + 6.0).min(rect.max.x - 8.0), fy),
                    ],
                    Stroke::new(1.2_f32, sep_col),
                );
                x += 10.0;
            }
        }
    }
}

/// 単面出力（表面 / 裏面）時の基準角 A1 の位置を直感的に示すミニ図解
fn draw_single_export_mini_preview(
    ui: &mut egui::Ui,
    side: Side,
    mirror_x: bool,
    mirror_y: bool,
    lang: Language,
) {
    let desired = egui::vec2(78.0, 52.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let painter = ui.painter();
    let bg = ui.visuals().extreme_bg_color;
    let border = ui.visuals().widgets.noninteractive.bg_stroke;
    painter.rect_filled(rect, 4.0, bg);
    painter.rect_stroke(rect, 4.0, border, egui::StrokeKind::Inside);

    let board_r = rect.shrink2(egui::vec2(9.0, 7.0));
    let is_top = matches!(side, Side::Top);
    let fill = if is_top {
        Color32::from_rgb(30, 108, 70)
    } else {
        Color32::from_rgb(44, 86, 118)
    };
    painter.rect_filled(board_r, 2.0, fill);
    painter.rect_stroke(
        board_r,
        2.0,
        Stroke::new(1.0_f32, Color32::from_rgb(203, 213, 225)),
        egui::StrokeKind::Inside,
    );
    let dx = if mirror_x {
        board_r.max.x - 6.0
    } else {
        board_r.min.x + 6.0
    };
    let dy = if mirror_y {
        board_r.max.y - 6.0
    } else {
        board_r.min.y + 6.0
    };
    painter.circle_filled(egui::pos2(dx, dy), 3.0, Color32::from_rgb(250, 204, 21));
    painter.circle_stroke(
        egui::pos2(dx, dy),
        3.0,
        Stroke::new(0.8_f32, Color32::from_rgb(15, 23, 42)),
    );
    painter.text(
        board_r.center(),
        egui::Align2::CENTER_CENTER,
        if is_top {
            tr(lang, "side.top")
        } else {
            tr(lang, "side.bottom")
        },
        egui::FontId::proportional(10.5),
        Color32::WHITE,
    );
}

/// テキスト注釈入力ダイアログ
fn show_text_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(mut st) = app.dialogs.text_input.clone() else {
        return;
    };
    let mut open = true;
    let mut commit = false;
    let mut cancel = false;

    Window::new("テキスト注釈を配置")
        .open(&mut open)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.label("文字列:");
            let resp = ui.text_edit_singleline(&mut st.text);
            if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                commit = true;
            }
            ui.horizontal(|ui| {
                ui.label("文字サイズ (µm):");
                ui.add(
                    egui::DragValue::new(&mut st.size_um)
                        .range(1000..=8000)
                        .speed(50),
                );
            });
            ui.horizontal(|ui| {
                if ui.button("配置").clicked() {
                    commit = true;
                }
                if ui.button("キャンセル").clicked() {
                    cancel = true;
                }
            });
        });

    if commit {
        app.place_text_at(st.pos, st.text, st.size_um);
        app.dialogs.text_input = None;
    } else if !open || cancel {
        app.dialogs.text_input = None;
    } else {
        app.dialogs.text_input = Some(st);
    }
}

/// AI・自動化向け JSON コマンド実行コンソール
fn show_agent_console_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(mut st) = app.dialogs.agent_console.clone() else {
        return;
    };
    let mut open = true;
    let mut do_run = false;
    let mut do_dump = false;
    let mut do_schema = false;

    Window::new("🤖 AI / JSONコマンド実行コンソール (ヘッドレスAPI)")
        .open(&mut open)
        .resizable(true)
        .default_width(680.0)
        .default_height(480.0)
        .show(ctx, |ui| {
            ui.label(
                "同じJSONコマンド体系を CLI (`nihiperfcad-cli.exe`) と GUI の双方から実行できます（Undo対応）．",
            );
            ui.horizontal_wrapped(|ui| {
                if ui.button("▶ JSONコマンドを実行").clicked() {
                    do_run = true;
                }
                if ui.button("現在プロジェクトをJSONダンプ").clicked() {
                    do_dump = true;
                }
                if ui.button("コマンド仕様・サンプルを表示").clicked() {
                    do_schema = true;
                }
                if !st.output_json.is_empty() && ui.button("出力JSONをコピー").clicked() {
                    ctx.copy_text(st.output_json.clone());
                    app.status_message = "出力JSONをクリップボードへコピーしました．".to_string();
                }
            });
            ui.separator();

            ui.label(RichText::new("入力コマンド (JSONオブジェクト または 配列):").strong());
            egui::ScrollArea::vertical()
                .id_salt("ai_in_scroll")
                .max_height(180.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut st.input_json)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(9),
                    );
                });

            ui.separator();
            ui.label(RichText::new("実行結果 / 状態ダンプ (JSON):").strong());
            egui::ScrollArea::vertical()
                .id_salt("ai_out_scroll")
                .max_height(180.0)
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut st.output_json)
                            .code_editor()
                            .desired_width(f32::INFINITY)
                            .desired_rows(9),
                    );
                });
        });

    if do_run {
        st.output_json = app.run_agent_json_commands(&st.input_json);
    }
    if do_dump {
        st.output_json = app.dump_project_for_ai_json();
    }
    if do_schema {
        st.output_json = serde_json::to_string_pretty(&agent_api_schema_doc()).unwrap_or_default();
    }

    if !open {
        app.dialogs.agent_console = None;
    } else {
        app.dialogs.agent_console = Some(st);
    }
}

fn show_shortcuts_help_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    if !app.dialogs.shortcuts_help_open {
        return;
    }
    let mut open = app.dialogs.shortcuts_help_open;
    let kb = app.settings.keybindings.clone();
    Window::new("キーボードショートカット一覧 (KiCadベース・設定画面でゲーム式変更可)")
        .open(&mut open)
        .resizable(true)
        .default_width(520.0)
        .show(ctx, |ui| {
            egui::Grid::new("sc_help_grid")
                .num_columns(2)
                .striped(true)
                .spacing([14.0, 5.0])
                .show(ui, |ui| {
                    for (_, desc, key_str) in kb.entries() {
                        ui.monospace(if key_str.is_empty() {
                            "(未設定)"
                        } else {
                            key_str
                        });
                        ui.label(desc);
                        ui.end_row();
                    }
                    let fixed = [
                        ("Alt+3", "3Dビューワを開く / 閉じる (KiCad互換)"),
                        (
                            "Tab / 1・2・3",
                            "配線モード中の面切替 / スズメッキ・エナメル・ジャンパ切替",
                        ),
                        (
                            "リード端を左ドラッグ",
                            "抵抗・コンデンサ等の可変スパン部品を自由に伸縮",
                        ),
                        (
                            "Space / Space+ドラッグ",
                            "基板全体フィット / キャンバスパン（中ボタンドラッグも可）",
                        ),
                        ("Ctrl+Z / Ctrl+Y", "Undo / Redo"),
                        ("Ctrl+C / Ctrl+V", "コピー / 貼り付け"),
                        ("Ctrl+S / Ctrl+O", "保存 / 開く"),
                        ("Delete", "選択項目を削除"),
                        ("Esc / 右クリック", "ツール解除・現在配線の確定"),
                    ];
                    for (k, desc) in fixed {
                        ui.monospace(k);
                        ui.label(desc);
                        ui.end_row();
                    }
                });
            ui.separator();
            if ui.button("⚙ キー割り当てを変更する...").clicked() {
                app.dialogs.settings_open = true;
                app.dialogs.settings_tab = SettingsTab::Keybindings;
            }
        });
    app.dialogs.shortcuts_help_open = open;
}

fn show_about_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    if !app.dialogs.about_open {
        return;
    }
    let mut open = app.dialogs.about_open;
    Window::new("NihiPerfCAD について")
        .open(&mut open)
        .collapsible(false)
        .show(ctx, |ui| {
            ui.heading(format!("NihiPerfCAD v{}", nihiperfcad_core::APP_VERSION));
            ui.label("Rust製 クロスプラットフォーム ユニバーサル基板配置・配線 CAD エディタ");
            ui.separator();
            ui.label(format!("基準ルート (directry.txt): {}", app.roots.root_dir().display()));
            ui.label(format!(
                "読込済みライブラリ: 基板 {} 種 / 部品 {} 種",
                app.library.boards().len(),
                app.library.components().len()
            ));
            ui.separator();
            if ui.button("テスト用エラーダイアログ表示（動作確認）").clicked() {
                app.active_error = Some(
                    AppError::new(
                        "TEST_DIAG",
                        "エラー通知機能の動作確認メッセージ",
                        "これはエラー通知・ログ記録・コピー機能のテスト表示です．実際の不具合ではありません．",
                    )
                    .with_hint("「エラー内容をコピー」ボタンで詳細テキストをコピーできます．"),
                );
            }
        });
    app.dialogs.about_open = open;
}

/// 配置済み部品を別ライブラリ部品へ差し替えるダイアログ (Issue #4)
fn show_change_component_dialog(app: &mut NihiPerfCadApp, ctx: &Context) {
    let Some(mut st) = app.dialogs.change_component.clone() else {
        return;
    };
    let lang = app.settings.language;
    let mut open = true;
    let mut apply = false;
    let mut cancel = false;

    Window::new(tr(lang, "dlg.change_comp_title"))
        .id(egui::Id::new("change_component_dialog"))
        .open(&mut open)
        .collapsible(false)
        .resizable(true)
        .default_width(480.0)
        .default_height(460.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(tr(lang, "palette.search"));
                ui.add(
                    egui::TextEdit::singleline(&mut st.search)
                        .hint_text(tr(lang, "palette.search_hint"))
                        .desired_width(ui.available_width()),
                );
            });
            ui.checkbox(&mut st.keep_value, tr(lang, "dlg.change_comp_keep_value"));
            ui.separator();

            let q = st.search.trim().to_ascii_lowercase();
            let mut grouped: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
            for c in app.library.components() {
                let dname = c.def.display_name(lang);
                let cat_label = c.def.display_category(lang);
                if !q.is_empty()
                    && !dname.to_ascii_lowercase().contains(&q)
                    && !c.def.name.to_ascii_lowercase().contains(&q)
                    && !c.def.id.to_ascii_lowercase().contains(&q)
                    && !cat_label.to_ascii_lowercase().contains(&q)
                {
                    continue;
                }
                grouped
                    .entry(cat_label)
                    .or_default()
                    .push((c.def.id.clone(), dname.to_string()));
            }

            egui::ScrollArea::vertical()
                .id_salt("change_comp_scroll")
                .max_height(250.0)
                .show(ui, |ui| {
                    for (cat, items) in &grouped {
                        egui::CollapsingHeader::new(format!("{cat} ({})", items.len()))
                            .default_open(!q.is_empty() || grouped.len() <= 3)
                            .show(ui, |ui| {
                                for (cid, dname) in items {
                                    let sel = st.selected_comp_id == *cid;
                                    let resp = ui.selectable_label(sel, dname);
                                    if resp.clicked() {
                                        st.selected_comp_id = cid.clone();
                                    }
                                    if resp.double_clicked() {
                                        st.selected_comp_id = cid.clone();
                                        apply = true;
                                    }
                                }
                            });
                    }
                });

            ui.separator();
            if let Some(def) = app.library.get_component(&st.selected_comp_id) {
                ui.horizontal(|ui| {
                    crate::canvas::draw_component_preview(ui, def, egui::Vec2::new(108.0, 56.0));
                    ui.vertical(|ui| {
                        ui.label(RichText::new(def.display_name(lang)).strong());
                        ui.label(
                            RichText::new(format!("ID: {} | Pins: {}", def.id, def.pins.len()))
                                .small()
                                .weak(),
                        );
                        ui.label(RichText::new(def.display_description(lang)).small());
                    });
                });
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let can_apply = app.library.get_component(&st.selected_comp_id).is_some();
                if ui
                    .add_enabled(
                        can_apply,
                        egui::Button::new(
                            RichText::new(tr(lang, "dlg.change_comp_apply"))
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(Color32::from_rgb(2, 132, 199)),
                    )
                    .clicked()
                {
                    apply = true;
                }
                if ui.button(tr(lang, "common.cancel")).clicked() {
                    cancel = true;
                }
            });
        });

    if apply {
        app.apply_change_component(&st.target_uids, &st.selected_comp_id, st.keep_value);
        app.dialogs.change_component = None;
    } else if !open || cancel {
        app.dialogs.change_component = None;
    } else {
        app.dialogs.change_component = Some(st);
    }
}
