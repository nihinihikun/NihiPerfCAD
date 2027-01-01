use nihiperfcad_core::command::{
    CommandHistory, DeleteFilter, copy_selected, delete_selected, drag_move_selected,
    paste_clipboard,
};
use nihiperfcad_core::config::{AppSettings, RootPaths, ThemeMode};
use nihiperfcad_core::error::AppLogger;
use nihiperfcad_core::export::{
    ExportOptions, export_exact_scale_pdf, export_png_file, export_svg_file,
};
use nihiperfcad_core::io::{export_bom_csv, load_project, save_project};
use nihiperfcad_core::library::{LibraryManager, import_kicad_mod, render_wrl_top_view_png};
use nihiperfcad_core::model::{
    BoardDef, BoardType, ComponentDef, Coord, EntityId, PatternCut, PinDef, PlacedComponent,
    Prewire, Project, Rotation, Side, SnapMode, Wire, WireKind,
};
use nihiperfcad_core::netlist::{
    DrcKind, analyze_project, auto_map_netlist, export_kicad_netlist, parse_kicad_netlist,
};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;

fn temp_test_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("nihiperfcad_test_{}_{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sample_resistor_def() -> ComponentDef {
    ComponentDef {
        schema_version: 1,
        id: "resistor/axial_1_4w".to_string(),
        name: "1/4W 炭素皮膜抵抗".to_string(),
        name_i18n: BTreeMap::new(),
        category: "抵抗".to_string(),
        ref_prefix: "R".to_string(),
        default_value: "10k".to_string(),
        description: "可変スパン抵抗".to_string(),
        description_i18n: BTreeMap::new(),
        variable_span: true,
        min_span_um: 2540,
        default_span_um: 10160,
        span_body_length_um: 6200,
        span_body_width_um: 2400,
        span_body_color: [0xD6, 0xB8, 0x8A, 0xFF],
        polarity_band_color: None,
        parametric: None,
        pins: vec![
            PinDef {
                number: "1".to_string(),
                name: "1".to_string(),
                pos: Coord::new(0, 0),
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
        kicad_footprints: vec!["R_Axial_DIN0207".to_string()],
        kicad_symbols: vec!["Device:R".to_string()],
        top_image_path: None,
    }
}

#[test]
fn test_directry_and_settings_roundtrip() {
    let dir = temp_test_dir("cfg");
    let (roots, created) = RootPaths::resolve_on_startup(&dir, None, None).unwrap();
    assert!(created);
    assert!(roots.directry_file().exists());

    // 2回目は既存 directry.txt を読み込む
    let (roots2, created2) = RootPaths::resolve_on_startup(&dir, None, None).unwrap();
    assert!(!created2);
    assert_eq!(roots.root_dir(), roots2.root_dir());

    // 相対パス解決とパストラバーサル拒否
    assert!(roots2.resolve_rel("library/board_list.txt").is_ok());
    assert!(roots2.resolve_rel("../escape.txt").is_err());

    // setting.txt の保存・再読込・色変更引き継ぎ
    let set_path = roots2.setting_path();
    let (mut settings, _) = AppSettings::load_or_create(&set_path).unwrap();
    settings.theme = ThemeMode::Light;
    settings.wire_colors.top_tinned = [0x11, 0x22, 0x33, 0xFF];
    settings.save(&set_path).unwrap();

    let (reloaded, _) = AppSettings::load_or_create(&set_path).unwrap();
    assert_eq!(reloaded.theme, ThemeMode::Light);
    assert_eq!(reloaded.wire_colors.top_tinned, [0x11, 0x22, 0x33, 0xFF]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_library_fail_soft_skips_broken_entries() {
    let dir = temp_test_dir("lib_failsoft");
    let roots = RootPaths::from_root(dir.clone());
    fs::create_dir_all(roots.boards_dir().join("good_board")).unwrap();
    fs::create_dir_all(roots.boards_dir().join("broken_board")).unwrap();
    fs::create_dir_all(roots.components_dir().join("resistor/good_r")).unwrap();
    fs::create_dir_all(roots.components_dir().join("resistor/bad_r")).unwrap();

    let good_board = BoardDef::create_custom(
        "good_board".to_string(),
        "正常基板".to_string(),
        10,
        8,
        2540,
        BoardType::DoubleSidedPth,
    );
    fs::write(
        roots.boards_dir().join("good_board/board.toml"),
        toml::to_string_pretty(&good_board).unwrap(),
    )
    .unwrap();
    fs::write(
        roots.boards_dir().join("broken_board/board.toml"),
        "this is = [broken toml",
    )
    .unwrap();
    fs::write(
        roots.board_list_path(),
        "# 基板リスト\nboard/good_board\nboard/broken_board\nboard/missing_board\n../illegal_path\n",
    )
    .unwrap();

    let good_comp = sample_resistor_def();
    fs::write(
        roots
            .components_dir()
            .join("resistor/good_r/component.toml"),
        toml::to_string_pretty(&good_comp).unwrap(),
    )
    .unwrap();
    // ピンが空の不正部品
    let mut bad_comp = sample_resistor_def();
    bad_comp.id = "bad_r".to_string();
    bad_comp.pins.clear();
    fs::write(
        roots.components_dir().join("resistor/bad_r/component.toml"),
        toml::to_string_pretty(&bad_comp).unwrap(),
    )
    .unwrap();
    fs::write(
        roots.component_list_path(),
        "component/resistor/good_r\ncomponent/resistor/bad_r\n",
    )
    .unwrap();

    let mut logger = AppLogger::new(Some(roots.log_file_path()));
    let lib = LibraryManager::load_from_root(&roots, &mut logger);
    assert_eq!(lib.boards().len(), 1);
    assert_eq!(lib.components().len(), 1);
    // broken_board, missing_board, illegal_path, bad_r の4件がスキップ警告になる
    assert_eq!(lib.issues().len(), 4);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_undo_redo_drag_and_wires_only_delete() {
    let board = BoardDef::create_custom(
        "b1".to_string(),
        "TestBoard".to_string(),
        12,
        10,
        2540,
        BoardType::DoubleSidedPth,
    );
    let mut lib = LibraryManager::default();
    lib.insert_board_for_test(board.clone());
    lib.insert_component_for_test(sample_resistor_def());

    let mut project = Project::new("TestProj", board.clone());
    let mut history = CommandHistory::default();

    // 部品と接続配線を配置
    let c_uid = history.execute(&mut project, "部品配置", |p| {
        let uid = p.alloc_uid();
        p.components.push(PlacedComponent {
            uid,
            component_id: "resistor/axial_1_4w".to_string(),
            ref_des: "R1".to_string(),
            value: "10k".to_string(),
            side: Side::Top,
            pos: Coord::new(2540, 2540),
            rotation: Rotation::Deg0,
            mirrored: false,
            span_end: Some(Coord::new(12700, 2540)),
            param_rows: None,
            param_cols: None,
            free_placement: false,
            label_offset: Coord::ZERO,
            show_label: true,
            notes: String::new(),
            snapshot: Some(sample_resistor_def()),
        });
        let w_uid = p.alloc_uid();
        p.wires.push(Wire {
            uid: w_uid,
            side: Side::Bottom,
            kind: WireKind::Tinned,
            points: vec![Coord::new(12700, 2540), Coord::new(12700, 7620)],
            width_um: 600,
            color_override: None,
            net_name: None,
            free_placement: false,
        });
        uid
    });
    assert!(history.is_dirty());

    // Drag移動 (F8): R1を下に2.54mm動かすと接続されていた配線始点も追従する
    let mut sel = HashSet::new();
    sel.insert(EntityId::Component(c_uid));
    history.execute(&mut project, "ドラッグ移動", |p| {
        drag_move_selected(p, &lib, &sel, Coord::new(0, 2540));
    });
    assert_eq!(project.components[0].pos, Coord::new(2540, 5080));
    assert_eq!(
        project.components[0].span_end,
        Some(Coord::new(12700, 5080))
    );
    assert_eq!(project.wires[0].points[0], Coord::new(12700, 5080));
    assert_eq!(project.wires[0].points[1], Coord::new(12700, 7620));

    // コピー＆ペーストで R2 が自動採番される
    let clip = copy_selected(&project, &sel);
    history.execute(&mut project, "ペースト", |p| {
        paste_clipboard(p, &clip, Coord::new(0, 5080));
    });
    assert_eq!(project.components.len(), 2);
    assert_eq!(project.components[1].ref_des, "R2");

    // 配線のみ削除
    let mut all_sel = HashSet::new();
    all_sel.insert(EntityId::Component(project.components[0].uid));
    all_sel.insert(EntityId::Wire(project.wires[0].uid));
    history.execute(&mut project, "配線のみ削除", |p| {
        delete_selected(p, &all_sel, DeleteFilter::WiresOnly);
    });
    assert_eq!(project.wires.len(), 0);
    assert_eq!(project.components.len(), 2);

    // Undo で復元確認
    assert!(history.undo(&mut project).is_some());
    assert_eq!(project.wires.len(), 1);
    assert!(history.redo(&mut project).is_some());
    assert_eq!(project.wires.len(), 0);

    // スナップ切替が可逆的であること
    let p_half = board.snap_coord(Coord::new(3800, 2600), SnapMode::PitchHalf);
    assert_eq!(p_half, Coord::new(3810, 2540));
}

#[test]
fn test_drc_bare_wire_short_vs_enamel_and_pattern_cut() {
    let mut board = BoardDef::create_custom(
        "b_pw".to_string(),
        "PrewireTest".to_string(),
        10,
        10,
        2540,
        BoardType::DoubleSidedPth,
    );
    // プリワイヤ（電源ライン）を追加
    board.prewires.push(Prewire {
        side: Side::Bottom,
        points: vec![
            Coord::new(2540, 2540),
            Coord::new(5080, 2540),
            Coord::new(7620, 2540),
        ],
        width_um: 800,
        label: Some("VCC".to_string()),
    });

    let mut lib = LibraryManager::default();
    lib.insert_board_for_test(board.clone());
    lib.insert_component_for_test(sample_resistor_def());

    let mut project = Project::new("DRC Test", board.clone());
    // 同面で交差する2本のスズメッキ線 → 裸線ショートエラー
    let w1 = project.alloc_uid();
    project.wires.push(Wire {
        uid: w1,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![Coord::new(5080, 10160), Coord::new(15240, 10160)],
        width_um: 600,
        color_override: None,
        net_name: Some("NET_A".to_string()),
        free_placement: false,
    });
    let w2 = project.alloc_uid();
    project.wires.push(Wire {
        uid: w2,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![Coord::new(10160, 5080), Coord::new(10160, 15240)],
        width_um: 600,
        color_override: None,
        net_name: Some("NET_B".to_string()),
        free_placement: false,
    });

    let analysis = analyze_project(&project, &board, &lib);
    assert!(
        analysis
            .drc_issues
            .iter()
            .any(|i| i.kind == DrcKind::BareWireShort),
        "スズメッキ線交差が検出されるべき"
    );

    // エナメル線へ変更すると裸線ショートは出なくなる
    project.wires[1].kind = WireKind::Enamel;
    let analysis_enamel = analyze_project(&project, &board, &lib);
    assert!(
        !analysis_enamel
            .drc_issues
            .iter()
            .any(|i| i.kind == DrcKind::BareWireShort),
        "エナメル線交差はショート警告対象外"
    );

    // パターンカットでプリワイヤが分断されることを確認
    let c1_uid = project.alloc_uid();
    project.components.push(PlacedComponent {
        uid: c1_uid,
        component_id: "resistor/axial_1_4w".to_string(),
        ref_des: "R1".to_string(),
        value: "1k".to_string(),
        side: Side::Top,
        pos: Coord::new(2540, 2540),
        rotation: Rotation::Deg0,
        mirrored: false,
        span_end: Some(Coord::new(2540, 5080)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: Some(sample_resistor_def()),
    });
    let c2_uid = project.alloc_uid();
    project.components.push(PlacedComponent {
        uid: c2_uid,
        component_id: "resistor/axial_1_4w".to_string(),
        ref_des: "R2".to_string(),
        value: "1k".to_string(),
        side: Side::Top,
        pos: Coord::new(7620, 2540),
        rotation: Rotation::Deg0,
        mirrored: false,
        span_end: Some(Coord::new(7620, 5080)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: Some(sample_resistor_def()),
    });

    let before_cut = analyze_project(&project, &board, &lib);
    assert_eq!(
        before_cut.pin_to_net.get(&(c1_uid, "1".to_string())),
        before_cut.pin_to_net.get(&(c2_uid, "1".to_string()))
    );

    let pc_uid = project.alloc_uid();
    project.pattern_cuts.push(PatternCut {
        uid: pc_uid,
        side: Side::Bottom,
        pos: Coord::new(6350, 2540),
        size_um: 1200,
    });
    let after_cut = analyze_project(&project, &board, &lib);
    assert_ne!(
        after_cut.pin_to_net.get(&(c1_uid, "1".to_string())),
        after_cut.pin_to_net.get(&(c2_uid, "1".to_string()))
    );
}

#[test]
fn test_kicad_netlist_mod_wrl_and_exports() {
    let dir = temp_test_dir("kicad_exp");
    let board = BoardDef::create_custom(
        "b_exp".to_string(),
        "ExportBoard".to_string(),
        14,
        10,
        2540,
        BoardType::DoubleSidedPth,
    );
    let mut lib = LibraryManager::default();
    lib.insert_board_for_test(board.clone());
    lib.insert_component_for_test(sample_resistor_def());

    let mut project = Project::new("KiCadRoundtrip", board.clone());
    let u1 = project.alloc_uid();
    project.components.push(PlacedComponent {
        uid: u1,
        component_id: "resistor/axial_1_4w".to_string(),
        ref_des: "R1".to_string(),
        value: "4.7k".to_string(),
        side: Side::Top,
        pos: Coord::new(5080, 5080),
        rotation: Rotation::Deg0,
        mirrored: false,
        span_end: Some(Coord::new(15240, 5080)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: "カーボン抵抗".to_string(),
        snapshot: Some(sample_resistor_def()),
    });
    let u2 = project.alloc_uid();
    project.components.push(PlacedComponent {
        uid: u2,
        component_id: "resistor/axial_1_4w".to_string(),
        ref_des: "R2".to_string(),
        value: "4.7k".to_string(),
        side: Side::Top,
        pos: Coord::new(15240, 7620),
        rotation: Rotation::Deg0,
        mirrored: false,
        span_end: Some(Coord::new(25400, 7620)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: "カーボン抵抗".to_string(),
        snapshot: Some(sample_resistor_def()),
    });
    let w_mid = project.alloc_uid();
    project.wires.push(Wire {
        uid: w_mid,
        side: Side::Bottom,
        kind: WireKind::Jumper,
        points: vec![Coord::new(15240, 5080), Coord::new(15240, 7620)],
        width_um: 600,
        color_override: None,
        net_name: Some("MID".to_string()),
        free_placement: false,
    });

    // KiCad .net エクスポート＆再インポート
    let analysis = analyze_project(&project, &board, &lib);
    let net_text = export_kicad_netlist(&project, &board, &lib, &analysis);
    let mut parsed = parse_kicad_netlist(&net_text, "test.net").unwrap();
    auto_map_netlist(&mut parsed, &lib);
    assert_eq!(parsed.components.len(), 2);
    assert_eq!(
        parsed.components[0].mapped_component_id.as_deref(),
        Some("resistor/axial_1_4w")
    );
    assert!(
        parsed
            .nets
            .iter()
            .any(|n| n.name == "MID" && n.nodes.len() == 2)
    );

    // KiCad .kicad_mod パーステスト
    let mod_path = dir.join("sample.kicad_mod");
    fs::write(
        &mod_path,
        r#"(footprint "DIP-8_W7.62mm"
            (fp_rect (start -1.0 -1.0) (end 8.62 8.62))
            (pad "1" thru_hole rect (at 0 0) (size 1.6 1.6) (drill 0.8))
            (pad "2" thru_hole oval (at 0 2.54) (size 1.6 1.6) (drill 0.8))
            (model "DIP-8.wrl")
        )"#,
    )
    .unwrap();
    let (imp_def, model_ref) = import_kicad_mod(&mod_path, "IC").unwrap();
    assert_eq!(imp_def.pins.len(), 2);
    assert_eq!(model_ref.as_deref(), Some("DIP-8.wrl"));

    // VRML .wrl 3Dトップビュー PNG生成テスト
    let wrl_path = dir.join("cube.wrl");
    let png_3d = dir.join("cube_top.png");
    fs::write(
        &wrl_path,
        r#"#VRML V2.0 utf8
        Shape {
            appearance Appearance { material Material { diffuseColor 0.2 0.5 0.8 } }
            geometry IndexedFaceSet {
                coord Coordinate { point [ -1 -1 0, 1 -1 0, 1 1 0, -1 1 0 ] }
                coordIndex [ 0 1 2 3 -1 ]
            }
        }"#,
    )
    .unwrap();
    render_wrl_top_view_png(&wrl_path, &png_3d, 128, 128).unwrap();
    assert!(png_3d.exists());

    // .npass / BOM / SVG / PNG / PDF 出力テスト
    let npass_path = dir.join("sample.npass");
    save_project(&npass_path, &project).unwrap();
    let (loaded_proj, _) = load_project(&npass_path).unwrap();
    assert_eq!(loaded_proj.components.len(), 2);

    let bom_path = dir.join("bom.csv");
    export_bom_csv(&bom_path, &project, &lib).unwrap();
    assert!(fs::read_to_string(&bom_path).unwrap().contains("R1 R2"));

    let settings = AppSettings::default();
    let opts = ExportOptions::default();
    let svg_path = dir.join("board.svg");
    let png_path = dir.join("board.png");
    let pdf_path = dir.join("board.pdf");
    export_svg_file(&svg_path, &project, &board, &lib, &settings, &opts).unwrap();
    export_png_file(&png_path, &project, &board, &lib, &settings, &opts).unwrap();
    export_exact_scale_pdf(&pdf_path, &project, &board, &lib, &settings, &opts).unwrap();
    assert!(svg_path.exists());
    assert!(png_path.exists());
    assert!(fs::read(&pdf_path).unwrap().starts_with(b"%PDF-1.4"));

    // 「表面と裏面」同時出力 & 4辺の裏返し軸 (Right / Left / Bottom / Top) の SVG / PNG / 1:1 PDF 検証
    use nihiperfcad_core::export::{
        BoardFlipEdge, ExportSideMode, render_raster_image, render_svg,
    };
    let single_svg = render_svg(&project, &board, &lib, &settings, &opts);
    assert!(!single_svg.contains("Fold Axis"));

    for edge in BoardFlipEdge::ALL {
        let both_opts = ExportOptions {
            side_mode: ExportSideMode::TopAndBottom,
            flip_edge: edge,
            dpi: 150,
            ..Default::default()
        };
        let svg_both = render_svg(&project, &board, &lib, &settings, &both_opts);
        assert!(svg_both.contains("Top (Component Side)"));
        assert!(svg_both.contains(edge.fold_axis_label_en()));
        let (bw, bh, _, png_bytes) =
            render_raster_image(&project, &board, &lib, &settings, &both_opts).unwrap();
        assert!(!png_bytes.is_empty());
        if edge.is_horizontal_layout() {
            assert!(
                bw > bh,
                "横並び表裏出力は横長になるべき: {edge:?} {bw}x{bh}"
            );
            assert!(svg_both.contains("H-Mirror"));
        } else {
            assert!(
                bh > bw,
                "縦並び表裏出力は縦長になるべき: {edge:?} {bw}x{bh}"
            );
            assert!(svg_both.contains("V-Mirror"));
        }
        let pdf_both = dir.join(format!("both_{}.pdf", edge.filename_tag()));
        export_exact_scale_pdf(&pdf_both, &project, &board, &lib, &settings, &both_opts).unwrap();
        let pdf_data = fs::read(&pdf_both).unwrap();
        assert!(pdf_data.starts_with(b"%PDF-1.4"));
        let pdf_txt = String::from_utf8_lossy(&pdf_data);
        assert!(pdf_txt.contains("Top & Bottom"));
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_workspace_sample_library_loads_cleanly() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let roots = RootPaths::from_root(workspace_root);
    let mut logger = AppLogger::new(None);
    let lib = LibraryManager::load_from_root(&roots, &mut logger);
    assert!(
        lib.issues().is_empty(),
        "標準ライブラリにエラー/警告がありました: {:?}",
        lib.issues()
    );
    assert_eq!(lib.boards().len(), 18);
    assert_eq!(lib.components().len(), 147);

    // 全147部品すべてが有効なピン・境界を持ち，英語・日本語で正常表示できることを一括検証
    for entry in lib.components() {
        let eff = entry.def.materialize(None, None);
        assert!(
            !eff.pins.is_empty(),
            "ピンが空の部品があります: {}",
            entry.def.id
        );
        assert!(
            !entry
                .def
                .display_name(nihiperfcad_core::i18n::Language::En)
                .is_empty(),
            "英語名が空です: {}",
            entry.def.id
        );
        assert!(
            !entry
                .def
                .display_name(nihiperfcad_core::i18n::Language::Ja)
                .is_empty(),
            "日本語名が空です: {}",
            entry.def.id
        );
    }
}

#[test]
fn test_parametric_connector_and_board_rotation() {
    use nihiperfcad_core::agent_api::{HeadlessSession, parse_agent_commands_json};

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let roots = RootPaths::from_root(workspace_root);
    let mut logger = AppLogger::new(None);
    let lib = LibraryManager::load_from_root(&roots, &mut logger);

    // 1. パラメトリック部品（ピンヘッダ・ピンソケット）の任意ピン数展開を検証
    let header_def = lib.get_component("connector/pin_header").unwrap();
    let socket_def = lib.get_component("connector/pin_socket").unwrap();
    assert!(header_def.parametric.is_some());
    assert!(socket_def.parametric.is_some());

    let h_1x10 = header_def.materialize(Some(1), Some(10));
    assert_eq!(h_1x10.pins.len(), 10);
    assert_eq!(h_1x10.pins[9].number, "10");
    assert_eq!(h_1x10.pins[9].pos, Coord::new(9 * 2540, 0));
    assert_eq!(h_1x10.default_value, "PinHeader_1x10");

    let s_2x5 = socket_def.materialize(Some(2), Some(5));
    assert_eq!(s_2x5.pins.len(), 10);
    // 2列ジグザグ番号順: (0,0)=1, (0,2540)=2, (2540,0)=3, (2540,2540)=4 ...
    assert_eq!(s_2x5.pins[0].number, "1");
    assert_eq!(s_2x5.pins[0].pos, Coord::new(0, 0));
    assert_eq!(s_2x5.pins[1].number, "2");
    assert_eq!(s_2x5.pins[1].pos, Coord::new(0, 2540));
    assert_eq!(s_2x5.pins[2].number, "3");
    assert_eq!(s_2x5.pins[2].pos, Coord::new(2540, 0));
    assert_eq!(s_2x5.default_value, "PinSocket_2x05");

    // 2. 基板回転（部品・配線連動あり / なし）を検証
    let board_c = lib.get_board("akizuki_ae_c_th").unwrap().clone();
    let orig_bounds = board_c.outline.bounds();
    assert_eq!(orig_bounds.width(), 72000);
    assert_eq!(orig_bounds.height(), 47000);

    let mut proj_with = Project::new("RotWith", board_c.clone());
    let uid1 = proj_with.alloc_uid();
    proj_with.components.push(PlacedComponent {
        uid: uid1,
        component_id: "connector/pin_header".to_string(),
        ref_des: "J1".to_string(),
        value: "PinHeader_1x06".to_string(),
        side: Side::Top,
        pos: Coord::new(10000, 12000),
        rotation: Rotation::Deg0,
        mirrored: false,
        span_end: None,
        param_rows: Some(1),
        param_cols: Some(6),
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: Some(header_def.clone()),
    });
    let w_uid = proj_with.alloc_uid();
    proj_with.wires.push(Wire {
        uid: w_uid,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![Coord::new(10000, 12000), Coord::new(10000, 17080)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });

    // 右90°回転（部品・配線も一緒に回転）
    proj_with.rotate_board(&board_c, true, true);
    let rot_board = proj_with.board_snapshot.as_ref().unwrap();
    let rot_bounds = rot_board.outline.bounds();
    assert_eq!(rot_bounds.width(), 47000);
    assert_eq!(rot_bounds.height(), 72000);
    // 右90°変換: (x, y) -> (H - y, x) = (47000 - 12000, 10000) = (35000, 10000)
    assert_eq!(proj_with.components[0].pos, Coord::new(35000, 10000));
    assert_eq!(proj_with.components[0].rotation, Rotation::Deg90);
    assert_eq!(proj_with.wires[0].points[0], Coord::new(35000, 10000));
    assert_eq!(proj_with.wires[0].points[1], Coord::new(29920, 10000));

    // 基板のみ回転（部品・配線座標は不変）
    let mut proj_only = Project::new("RotOnly", board_c.clone());
    let uid2 = proj_only.alloc_uid();
    proj_only.components.push(PlacedComponent {
        uid: uid2,
        component_id: "connector/pin_socket".to_string(),
        ref_des: "J2".to_string(),
        value: "PinSocket_2x03".to_string(),
        side: Side::Top,
        pos: Coord::new(10000, 12000),
        rotation: Rotation::Deg0,
        mirrored: false,
        span_end: None,
        param_rows: Some(2),
        param_cols: Some(3),
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: Some(socket_def.clone()),
    });
    proj_only.rotate_board(&board_c, true, false);
    let rot_only_bounds = proj_only.board_snapshot.as_ref().unwrap().outline.bounds();
    assert_eq!(rot_only_bounds.width(), 47000);
    assert_eq!(rot_only_bounds.height(), 72000);
    assert_eq!(proj_only.components[0].pos, Coord::new(10000, 12000));
    assert_eq!(proj_only.components[0].rotation, Rotation::Deg0);

    // 3. BOM出力でピン数違いが別行に集計されること＆AI API の rows/cols と rotate_board を検証
    let out_dir = temp_test_dir("param_rot");
    let bom_path = out_dir.join("bom.csv");
    let mut session = HeadlessSession::open(roots).unwrap();
    let script = r#"[
        { "op": "new_project", "name": "param_test", "board_id": "akizuki_ae_c_th" },
        { "op": "place_component", "component_id": "connector/pin_header", "pos": { "grid": "C3" }, "ref_des": "J1", "rows": 1, "cols": 8 },
        { "op": "place_component", "component_id": "connector/pin_socket", "pos": { "grid": "C6" }, "ref_des": "J2", "rows": 2, "cols": 5 },
        { "op": "add_wire", "side": "bottom", "kind": "tinned", "points": [{ "pin": "J1.8" }, { "pin": "J2.10" }], "net_name": "LINK" },
        { "op": "rotate_board", "cw": true, "rotate_contents": true },
        { "op": "analyze" }
    ]"#;
    let cmds = parse_agent_commands_json(script).unwrap();
    let report = session.execute_batch(cmds, true);
    assert!(
        report.ok,
        "AIパラメトリック＆基板回転失敗: {:?}",
        report.steps
    );
    assert_eq!(session.project.components[0].param_cols, Some(8));
    assert_eq!(session.project.components[1].param_rows, Some(2));
    assert_eq!(session.project.components[1].param_cols, Some(5));
    // 回転後もピン間配線が同一ネット LINK として維持されること
    let analyze_step = report.steps.iter().find(|s| s.op == "analyze").unwrap();
    let nets = analyze_step.data.as_ref().unwrap()["nets"]
        .as_array()
        .unwrap();
    assert!(
        nets.iter()
            .any(|n| n["name"] == "LINK" && n["pins"].as_array().unwrap().len() == 2),
        "基板回転後も J1.8 と J2.10 のネット接続が保たれるべき"
    );
    export_bom_csv(&bom_path, &session.project, &session.library).unwrap();
    let bom_txt = fs::read_to_string(&bom_path).unwrap();
    assert!(bom_txt.contains("1x8"));
    assert!(bom_txt.contains("2x5"));

    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn test_hole_placement_constraint_free_mode_3d_exports_and_i18n() {
    use nihiperfcad_core::agent_api::{HeadlessSession, parse_agent_commands_json};
    use nihiperfcad_core::export3d::{Export3DFormat, Export3DOptions, export_3d_file};
    use nihiperfcad_core::i18n::{ALL_KEYS, Language, tr};

    // 1. 全翻訳キーが 8 言語すべてで空でないことを検証
    for &lang in &Language::ALL {
        assert!(!lang.display_name().is_empty());
        for &key in ALL_KEYS {
            let text = tr(lang, key);
            assert!(
                !text.is_empty() && text != key,
                "翻訳欠落: lang={lang:?}, key={key}"
            );
        }
    }

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let roots = RootPaths::from_root(workspace_root);
    let mut logger = AppLogger::new(None);
    let lib = LibraryManager::load_from_root(&roots, &mut logger);
    let board = lib.get_board("akizuki_ae_c_th").unwrap().clone();
    let holes = board.hole_positions();
    let dip8 = lib.get_component("ic/dip8_300mil").unwrap().clone();

    // 2. 基板穴制約と個別自由配置モードの検証
    let valid_hole = holes[40];
    let off_hole = valid_hole.offset(1270, 1270); // 穴と穴の中間（1/2ピッチずれ）
    let mut comp = PlacedComponent {
        uid: 1,
        component_id: dip8.id.clone(),
        ref_des: "U1".to_string(),
        value: "NE555".to_string(),
        side: Side::Top,
        pos: off_hole,
        rotation: Rotation::Deg0,
        mirrored: false,
        span_end: None,
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: Some(dip8.clone()),
    };
    // デフォルト（free_placement=false）では穴の中間位置は不可
    assert!(!BoardDef::validate_component_on_holes(&comp, &dip8, &holes));
    // スナップ関数は近傍の有効な穴位置（全ピンが穴に収まる位置）を返す
    let snapped_pos = board
        .snap_component_pos_to_holes(&comp, &dip8, off_hole, &holes)
        .expect("近傍に有効な穴配置があるはず");
    comp.pos = snapped_pos;
    assert!(BoardDef::validate_component_on_holes(&comp, &dip8, &holes));
    // 基板外の極端な座標はスナップ候補なし（配置不可）
    assert!(
        board
            .snap_component_pos_to_holes(&comp, &dip8, Coord::new(-50000, -50000), &holes)
            .is_none()
    );
    // 自由配置モードを有効にすると穴の中間位置でも許可される
    comp.pos = off_hole;
    comp.free_placement = true;
    assert!(BoardDef::validate_component_on_holes(&comp, &dip8, &holes));

    // 配線も同様にデフォルトは穴のみ・自由配置ONで穴間許可
    let mut wire = Wire {
        uid: 2,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![valid_hole, off_hole],
        width_um: 1000, // 個別太さ 1.00mm
        color_override: None,
        net_name: None,
        free_placement: false,
    };
    assert!(!BoardDef::validate_wire_on_holes(&wire, &holes));
    wire.free_placement = true;
    assert!(BoardDef::validate_wire_on_holes(&wire, &holes));

    // 3. 3Dモデル4形式 (GLB / OBJ+MTL / STL / VRML) 出力＆配線個別太さ反映を検証
    let out_dir = temp_test_dir("export3d");
    let glb_path = out_dir.join("board.glb");
    let obj_path = out_dir.join("board.obj");
    let stl_path = out_dir.join("board.stl");
    let wrl_path = out_dir.join("board.wrl");

    let mut session = HeadlessSession::open(roots).unwrap();
    let script = format!(
        r#"[
            {{ "op": "new_project", "name": "demo3d", "board_id": "akizuki_ae_c_th" }},
            {{ "op": "place_component", "component_id": "ic/dip8_300mil", "pos": {{ "grid": "G5" }}, "ref_des": "U1" }},
            {{ "op": "place_component", "component_id": "resistor/axial_1_4w", "pos": {{ "grid": "C5" }}, "span_end": {{ "grid": "F5" }}, "ref_des": "R1" }},
            {{ "op": "place_component", "component_id": "connector/pin_header", "pos": {{ "grid": "C2" }}, "ref_des": "J1", "rows": 1, "cols": 5 }},
            {{ "op": "place_component", "component_id": "connector/pin_socket", "pos": {{ "grid": "M2" }}, "ref_des": "J2", "rows": 2, "cols": 3 }},
            {{ "op": "add_wire", "side": "bottom", "kind": "tinned", "width_um": 1200, "points": [{{ "pin": "R1.2" }}, {{ "pin": "U1.1" }}] }},
            {{ "op": "add_wire", "side": "top", "kind": "jumper", "width_um": 800, "points": [{{ "pin": "J1.1" }}, {{ "pin": "U1.8" }}] }},
            {{ "op": "export_3d", "path": "{}", "format": "glb" }}
        ]"#,
        glb_path.display().to_string().replace('\\', "\\\\")
    );
    let cmds = parse_agent_commands_json(&script).unwrap();
    let report = session.execute_batch(cmds, true);
    assert!(report.ok, "3D出力AIバッチ失敗: {:?}", report.steps);
    assert_eq!(session.project.wires[0].width_um, 1200);
    assert_eq!(session.project.wires[1].width_um, 800);

    // GLB マジックヘッダ ("glTF" + version 2) 検証
    let glb_bytes = fs::read(&glb_path).unwrap();
    assert!(glb_bytes.len() > 1000);
    assert_eq!(&glb_bytes[0..4], b"glTF");
    assert_eq!(u32::from_le_bytes(glb_bytes[4..8].try_into().unwrap()), 2);

    // OBJ+MTL / Binary STL / VRML も出力検証
    let b_cur = session.current_board();
    let opts3d = Export3DOptions::default();
    let obj_tris = export_3d_file(
        &obj_path,
        Export3DFormat::Obj,
        &session.project,
        &b_cur,
        &session.library,
        &session.settings,
        &opts3d,
    )
    .unwrap();
    let stl_tris = export_3d_file(
        &stl_path,
        Export3DFormat::Stl,
        &session.project,
        &b_cur,
        &session.library,
        &session.settings,
        &opts3d,
    )
    .unwrap();
    let wrl_tris = export_3d_file(
        &wrl_path,
        Export3DFormat::Wrl,
        &session.project,
        &b_cur,
        &session.library,
        &session.settings,
        &opts3d,
    )
    .unwrap();
    assert!(obj_tris > 1000 && obj_tris == stl_tris && stl_tris == wrl_tris);
    assert!(obj_path.with_extension("mtl").exists());
    let stl_bytes = fs::read(&stl_path).unwrap();
    assert_eq!(stl_bytes.len(), 84 + stl_tris * 50);
    assert!(
        fs::read_to_string(&wrl_path)
            .unwrap()
            .starts_with("#VRML V2.0")
    );

    // 言語設定の setting.txt 保存・復元検証
    let set_path = out_dir.join("setting.txt");
    let cfg = AppSettings {
        language: Language::ZhCn,
        default_wire_width_um: 800,
        ..Default::default()
    };
    cfg.save(&set_path).unwrap();
    let (reloaded_cfg, _) = AppSettings::load_or_create(&set_path).unwrap();
    assert_eq!(reloaded_cfg.language, Language::ZhCn);
    assert_eq!(reloaded_cfg.default_wire_width_um, 800);

    // インストール環境想定：同梱ライブラリからユーザーデータディレクトリへの初回展開＋再読込検証
    let user_seed_root = out_dir.join("seeded_user_root");
    let bundled_lib = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("library");
    let seeded = RootPaths::seed_library_from_bundled(&bundled_lib, &user_seed_root).unwrap();
    assert!(seeded);
    assert!(user_seed_root.join("library/board_list.txt").exists());
    assert!(user_seed_root.join("library/component_list.txt").exists());
    // 2回目は既存ユーザーライブラリを上書きしないこと
    let seeded_again = RootPaths::seed_library_from_bundled(&bundled_lib, &user_seed_root).unwrap();
    assert!(!seeded_again);

    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn test_ai_headless_agent_api_grid_pin_and_batch_workflow() {
    use nihiperfcad_core::agent_api::{HeadlessSession, parse_agent_commands_json};

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let out_dir = temp_test_dir("ai_api");
    let proj_path = out_dir.join("ai_built.npass");
    let svg_path = out_dir.join("ai_built.svg");

    let roots = RootPaths::from_root(workspace_root);
    let mut session = HeadlessSession::open(roots).unwrap();

    let script = format!(
        r#"[
            {{ "op": "new_project", "name": "ai_demo", "board_id": "akizuki_ae_c_th" }},
            {{ "op": "place_component", "component_id": "ic/dip8_300mil", "pos": {{ "grid": "G5" }}, "ref_des": "U1", "value": "NE555" }},
            {{ "op": "place_component", "component_id": "resistor/axial_1_4w", "pos": {{ "grid": "C5" }}, "span_end": {{ "grid": "F5" }}, "ref_des": "R1", "value": "10k" }},
            {{ "op": "update_component", "ref_des": "R1", "side": "bottom", "span_end": {{ "grid": "E5" }} }},
            {{ "op": "add_wire", "side": "bottom", "kind": "tinned", "points": [{{ "pin": "R1.2" }}, {{ "pin": "U1.1" }}], "net_name": "TRIG" }},
            {{ "op": "add_via", "pos": {{ "offset": {{ "from": {{ "pin": "U1.8" }}, "dx_pitch": 1, "dy_pitch": 0 }} }} }},
            {{ "op": "analyze" }},
            {{ "op": "save_project", "path": "{}" }},
            {{ "op": "export_svg", "path": "{}", "view_side": "bottom", "mirror_horizontal": true }}
        ]"#,
        proj_path.display().to_string().replace('\\', "\\\\"),
        svg_path.display().to_string().replace('\\', "\\\\")
    );

    let cmds = parse_agent_commands_json(&script).unwrap();
    let report = session.execute_batch(cmds, true);
    assert!(report.ok, "AIバッチ実行失敗: {:?}", report.steps);
    assert_eq!(report.drc_errors, 0);
    assert_eq!(session.project.components.len(), 2);
    assert_eq!(session.project.components[1].side, Side::Bottom);
    assert!(proj_path.exists());
    assert!(svg_path.exists());

    // R1.2 と U1.1 が同じネット "TRIG" に繋がっていることを検証
    let analyze_step = report.steps.iter().find(|s| s.op == "analyze").unwrap();
    let nets = analyze_step.data.as_ref().unwrap()["nets"]
        .as_array()
        .unwrap();
    assert!(
        nets.iter()
            .any(|n| { n["name"] == "TRIG" && n["pins"].as_array().unwrap().len() == 2 }),
        "ピン参照配線がネット TRIG として解析されるべき"
    );

    let _ = fs::remove_dir_all(&out_dir);
}

#[test]
fn test_3d_viewer_renderer_and_multilang_library() {
    use nihiperfcad_core::export3d::{
        Camera3D, Export3DOptions, build_scene_3d, render_scene_3d_rgba,
    };
    use nihiperfcad_core::i18n::Language;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let roots = RootPaths::from_root(workspace_root);
    let mut logger = AppLogger::new(None);
    let mut lib = LibraryManager::load_from_root(&roots, &mut logger);

    // 1. 代表ライブラリ全17件が英語ベース＋多言語表示に対応していることを検証
    for b in lib.boards() {
        assert!(
            b.def.display_name(Language::En).is_ascii(),
            "基板ベース名は英語ベース推奨: {}",
            b.def.display_name(Language::En)
        );
        assert_ne!(
            b.def.display_name(Language::Ja),
            b.def.display_name(Language::En)
        );
        assert_ne!(
            b.def.display_name(Language::ZhCn),
            b.def.display_name(Language::En)
        );
    }
    for c in lib.components() {
        assert!(
            c.def.display_name(Language::En).is_ascii(),
            "部品ベース名は英語ベース推奨: {}",
            c.def.display_name(Language::En)
        );
        assert!(c.def.matches_search("pin", Language::En) || !c.def.id.contains("pin_"));
    }

    // 2. 日本語単独のユーザー自作部品（name_i18n空・category="抵抗"）も英語部品と同一カテゴリに統合され表示できること
    let base_res_cnt = lib
        .components_by_category_for_lang(Language::En)
        .get("Resistors")
        .map_or(0, Vec::len);
    let mut jp_user_part = sample_resistor_def();
    jp_user_part.id = "custom/jp_only_res".to_string();
    jp_user_part.name = "俺の自作抵抗".to_string();
    jp_user_part.category = "抵抗".to_string();
    lib.insert_component_for_test(jp_user_part);

    let cats_en = lib.components_by_category_for_lang(Language::En);
    let res_en = cats_en
        .get("Resistors")
        .expect("英語UIで日本語カテゴリ '抵抗' も 'Resistors' へ統合されるべき");
    assert_eq!(res_en.len(), base_res_cnt + 1);
    let jp_entry = lib.get_component("custom/jp_only_res").unwrap();
    assert_eq!(jp_entry.display_name(Language::En), "俺の自作抵抗");
    assert_eq!(jp_entry.display_name(Language::Ja), "俺の自作抵抗");
    assert!(jp_entry.matches_search("自作", Language::En));

    // 3. 3D ビューワのソフトウェア Z-バッファレンダラが基板・部品・配線を正常描画すること
    let board = lib.get_board("akizuki_ae_c_th").unwrap().clone();
    let mut project = Project::new("Viewer3DTest", board.clone());
    let uid1 = project.alloc_uid();
    let dip8 = lib.get_component("ic/dip8_300mil").unwrap().clone();
    project.components.push(PlacedComponent {
        uid: uid1,
        component_id: dip8.id.clone(),
        ref_des: "U1".to_string(),
        value: "NE555".to_string(),
        side: Side::Top,
        pos: Coord::new(22030, 14610),
        rotation: Rotation::Deg0,
        mirrored: false,
        span_end: None,
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: Some(dip8),
    });
    let w_uid = project.alloc_uid();
    project.wires.push(Wire {
        uid: w_uid,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![Coord::new(22030, 14610), Coord::new(34730, 14610)],
        width_um: 1000,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let w_enamel = project.alloc_uid();
    project.wires.push(Wire {
        uid: w_enamel,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![Coord::new(22030, 17150), Coord::new(34730, 17150)],
        width_um: 800,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let w_jumper = project.alloc_uid();
    let custom_jumper_col = [16, 185, 129, 255];
    project.wires.push(Wire {
        uid: w_jumper,
        side: Side::Top,
        kind: WireKind::Jumper,
        points: vec![Coord::new(22030, 19690), Coord::new(34730, 19690)],
        width_um: 900,
        color_override: Some(custom_jumper_col),
        net_name: None,
        free_placement: false,
    });

    let settings = AppSettings::default();
    let scene = build_scene_3d(
        &project,
        &board,
        &lib,
        &settings,
        &Export3DOptions::default(),
    );
    assert!(scene.total_triangles() > 200);
    // 3D配線色の検証: スズメッキ線=銀色，エナメル線=銅色，ジャンパ線=個別色/設定色
    assert!(
        scene
            .groups
            .iter()
            .any(|g| g.rgba == [214, 222, 232, 255] && g.metallic > 0.85),
        "スズメッキ線は3Dで銀色メタリックになるべき"
    );
    assert!(
        scene
            .groups
            .iter()
            .any(|g| g.rgba == [202, 114, 54, 255] && g.metallic > 0.75),
        "エナメル線は3Dで銅色メタリックになるべき"
    );
    assert!(
        scene.groups.iter().any(|g| g.rgba == custom_jumper_col),
        "ジャンパ線は3Dでそれぞれの設定色/個別色になるべき"
    );

    let bg = [10u8, 12, 16];
    let mut cam = Camera3D::default();
    cam.fit_scene(&scene);

    for (yaw, pitch) in [(-62.0, 42.0), (-90.0, 89.0), (-90.0, -89.0)] {
        cam.yaw_deg = yaw;
        cam.pitch_deg = pitch;
        let buf = render_scene_3d_rgba(&scene, &cam, 240, 180, bg, bg);
        assert_eq!(buf.len(), 240 * 180 * 4);
        let non_bg = buf
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|px| px[0] != bg[0] || px[1] != bg[1] || px[2] != bg[2])
            .count();
        assert!(
            non_bg > 4000,
            "3Dビューワの描画ピクセルが少なすぎます (yaw={yaw}, pitch={pitch}, non_bg={non_bg})"
        );
    }
}

#[test]
fn test_command_history_dirty_tracking_across_undo_branch() {
    let board = BoardDef::create_custom(
        "test_board".to_string(),
        "Test Board".to_string(),
        10,
        10,
        2540,
        BoardType::DoubleSidedPth,
    );
    let mut proj = Project::new("dirty_test", board);
    let mut hist = CommandHistory::default();
    assert!(!hist.is_dirty());

    // 1回目の編集 -> 未保存
    hist.execute(&mut proj, "rename1", |p| p.name = "v1".to_string());
    assert!(hist.is_dirty());

    // 保存 -> クリーン
    hist.mark_saved();
    assert!(!hist.is_dirty());

    // Undo で保存前の状態へ戻ると未保存扱い
    assert!(hist.undo(&mut proj).is_some());
    assert!(hist.is_dirty());

    // Redo で保存地点へ戻れば再びクリーン
    assert!(hist.redo(&mut proj).is_some());
    assert!(!hist.is_dirty());

    // Undo した後に別分岐の編集をした場合，revision が一致しても未保存のままであること
    assert!(hist.undo(&mut proj).is_some());
    hist.execute(&mut proj, "rename2", |p| p.name = "v2_branch".to_string());
    assert!(hist.is_dirty());

    // 保存すればクリーンに戻る
    hist.mark_saved();
    assert!(!hist.is_dirty());
}

#[test]
fn test_issues_2_3_5_7_8_9_visual_and_wire_editing() {
    use nihiperfcad_core::command::{
        copy_selected, delete_wire_segment, delete_wire_vertex, rotate_clipboard,
    };
    use nihiperfcad_core::export3d::{Export3DOptions, build_scene_3d};
    use nihiperfcad_core::visual::{
        ceramic_cap_marking, compute_wire_layout_2d, compute_wire_z_levels_3d,
        is_ceramic_capacitor, is_vertical_axial, resistor_color_bands,
    };

    // Issue #7: 抵抗カラーコード（4本帯・5本帯・0Ω・欧州略記）
    let b10k = resistor_color_bands("10k").unwrap();
    assert_eq!(b10k.len(), 4); // 茶・黒・橙・金
    assert_eq!(b10k[0], [139, 69, 19, 255]);
    assert_eq!(b10k[1], [24, 24, 28, 255]);
    assert_eq!(b10k[2], [249, 115, 22, 255]);
    assert_eq!(b10k[3], [212, 175, 55, 255]);

    let b4k7 = resistor_color_bands("4k7").unwrap();
    assert_eq!(b4k7.len(), 4);
    assert_eq!(b4k7[0], [250, 204, 21, 255]); // 黄
    assert_eq!(b4k7[1], [147, 51, 234, 255]); // 紫
    assert_eq!(b4k7[2], [220, 38, 38, 255]); // 赤

    let b1pct = resistor_color_bands("10k 1%").unwrap();
    assert_eq!(b1pct.len(), 5); // 茶・黒・黒・赤・茶
    assert_eq!(b1pct[4], [139, 69, 19, 255]);

    let b0 = resistor_color_bands("0R").unwrap();
    assert_eq!(b0.len(), 1); // 黒1本帯

    // Issue #3: セラコンマーキング変換 & 青セラコン判定
    assert_eq!(ceramic_cap_marking("0.1uF"), "104");
    assert_eq!(ceramic_cap_marking("100nF"), "104");
    assert_eq!(ceramic_cap_marking("22pF"), "22");

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let roots = RootPaths::from_root(workspace_root);
    let mut logger = AppLogger::new(None);
    let lib = LibraryManager::load_from_root(&roots, &mut logger);
    let res_def = lib.get_component("resistor/axial_1_4w").unwrap();
    let cer_def = lib.get_component("capacitor/ceramic_5mm").unwrap();
    assert!(is_ceramic_capacitor(cer_def));

    // Issue #2: 1ピッチ(2.54mm)は縦置き，3ピッチ(7.62mm)は横置き
    assert!(is_vertical_axial(
        res_def,
        Coord::new(0, 0),
        Coord::new(2540, 0)
    ));
    assert!(!is_vertical_axial(
        res_def,
        Coord::new(0, 0),
        Coord::new(7620, 0)
    ));

    // Issue #8: 配線の中間セグメント削除で2本へ分割，頂点削除で直線化
    let board = lib.get_board("akizuki_ae_c_th").unwrap().clone();
    let mut proj = Project::new("wire_edit", board.clone());
    let w_uid = proj.alloc_uid();
    proj.wires.push(Wire {
        uid: w_uid,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![
            Coord::new(0, 0),
            Coord::new(2540, 0),
            Coord::new(5080, 0),
            Coord::new(7620, 0),
        ],
        width_um: 600,
        color_override: None,
        net_name: Some("N1".to_string()),
        free_placement: false,
    });
    assert!(delete_wire_segment(&mut proj, w_uid, 1));
    assert_eq!(proj.wires.len(), 2);
    assert_eq!(proj.wires[0].points.len(), 2);
    assert_eq!(proj.wires[1].points.len(), 2);

    let w2 = proj.alloc_uid();
    proj.wires.push(Wire {
        uid: w2,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![
            Coord::new(0, 2540),
            Coord::new(2540, 2540),
            Coord::new(5080, 2540),
        ],
        width_um: 500,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    assert!(delete_wire_vertex(&mut proj, w2, 1));
    assert_eq!(
        proj.wires.iter().find(|w| w.uid == w2).unwrap().points,
        vec![Coord::new(0, 2540), Coord::new(5080, 2540)]
    );

    // Issue #5: 選択範囲のコピー＆クリップボード全体90度回転
    let mut sel = HashSet::new();
    sel.insert(EntityId::Wire(proj.wires[0].uid));
    let mut clip = copy_selected(&proj, &sel);
    let before_pts = clip.wires[0].points.clone();
    rotate_clipboard(&mut clip, true);
    assert_ne!(clip.wires[0].points, before_pts);

    // Issue #9: エナメル線同士の交差グラフ彩色（別Zレベル割り当て）＆2Dハロー＆重複レーンずらし
    let mut cross_proj = Project::new("enamel_cross", board.clone());
    let e1 = cross_proj.alloc_uid();
    let e2 = cross_proj.alloc_uid();
    let e3 = cross_proj.alloc_uid();
    cross_proj.wires.push(Wire {
        uid: e1,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![Coord::new(4250, 9530), Coord::new(19490, 9530)],
        width_um: 550,
        color_override: None,
        net_name: Some("A".to_string()),
        free_placement: false,
    });
    cross_proj.wires.push(Wire {
        uid: e2,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![Coord::new(11870, 4450), Coord::new(11870, 14610)],
        width_um: 550,
        color_override: None,
        net_name: Some("B".to_string()),
        free_placement: false,
    });
    // e1と水平重複するe3
    cross_proj.wires.push(Wire {
        uid: e3,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![Coord::new(6790, 9530), Coord::new(16950, 9530)],
        width_um: 550,
        color_override: None,
        net_name: Some("C".to_string()),
        free_placement: false,
    });

    let levels = compute_wire_z_levels_3d(&cross_proj.wires);
    assert_ne!(
        levels[&e1], levels[&e2],
        "交差するエナメル線同士は別Zレベルに分離されるべき"
    );
    assert_ne!(
        levels[&e1], levels[&e3],
        "重複するエナメル線同士も別Zレベルに分離されるべき"
    );

    let settings = AppSettings::default();
    let layout_2d = compute_wire_layout_2d(&cross_proj.wires, &settings);
    assert!(
        !layout_2d.needs_halo.is_empty(),
        "交差配線にハローが設定されるべき"
    );
    assert!(
        layout_2d.display_points[&e1].len() > 2 && layout_2d.display_points[&e3].len() > 2,
        "同一直線上で重複する2本の配線は描画時にレーンずらしオフセットが付与されるべき"
    );

    // 3D 選択ネットハイライト付きビルドも正常に生成されること
    let mut opts3d = Export3DOptions::default();
    opts3d.highlighted_wire_uids.insert(e1);
    let scene = build_scene_3d(&cross_proj, &board, &lib, &settings, &opts3d);
    assert!(scene.total_triangles() > 200);
}

#[test]
fn test_issues_11_and_12_group_rotation_mirror_and_jst_3d() {
    use nihiperfcad_core::command::{
        mirror_selected_x, rotate_selected, selection_transform_pivot,
    };
    use nihiperfcad_core::export3d::{Export3DOptions, build_scene_3d};
    use nihiperfcad_core::model::{BoardDef, Via};

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let roots = RootPaths::from_root(workspace_root);
    let mut logger = AppLogger::new(None);
    let lib = LibraryManager::load_from_root(&roots, &mut logger);
    let board = lib
        .get_board("akizuki_ae_c_th")
        .expect("board should exist")
        .clone();
    let holes = board.hole_positions();
    let g = &board.hole_grids[0];
    let hole = |col: i32, row: i32| -> Coord {
        Coord::new(
            g.origin_x_um + col * g.pitch_x_um,
            g.origin_y_um + row * g.pitch_y_um,
        )
    };

    // Issue #11 再現構成: 3部品（縦1P, 横2P, 縦1P）＋接続配線＋ビア
    let mut proj = Project::new("group_rot", board.clone());
    let c1_uid = proj.alloc_uid();
    proj.components.push(PlacedComponent {
        uid: c1_uid,
        component_id: "capacitor/ceramic_5mm".to_string(),
        ref_des: "C1".to_string(),
        value: "1000pF".to_string(),
        pos: hole(10, 6),
        rotation: Rotation::Deg0,
        side: Side::Top,
        mirrored: false,
        span_end: Some(hole(10, 7)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: None,
    });
    let c2_uid = proj.alloc_uid();
    proj.components.push(PlacedComponent {
        uid: c2_uid,
        component_id: "capacitor/ceramic_5mm".to_string(),
        ref_des: "C4".to_string(),
        value: "0.1uF".to_string(),
        pos: hole(11, 6),
        rotation: Rotation::Deg0,
        side: Side::Top,
        mirrored: false,
        span_end: Some(hole(13, 6)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: None,
    });
    let r1_uid = proj.alloc_uid();
    proj.components.push(PlacedComponent {
        uid: r1_uid,
        component_id: "resistor/axial_1_4w".to_string(),
        ref_des: "R11".to_string(),
        value: "47k".to_string(),
        pos: hole(14, 6),
        rotation: Rotation::Deg0,
        side: Side::Top,
        mirrored: false,
        span_end: Some(hole(14, 7)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: None,
    });
    let w1_uid = proj.alloc_uid();
    proj.wires.push(Wire {
        uid: w1_uid,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(10, 6), hole(11, 6)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let v1_uid = proj.alloc_uid();
    proj.vias.push(Via {
        uid: v1_uid,
        pos: hole(13, 6),
        drill_um: 900,
        pad_um: 1700,
    });

    let mut sel = HashSet::new();
    sel.insert(EntityId::Component(c1_uid));
    sel.insert(EntityId::Component(c2_uid));
    sel.insert(EntityId::Component(r1_uid));
    sel.insert(EntityId::Wire(w1_uid));
    sel.insert(EntityId::Via(v1_uid));

    let before_c1_pos = proj.components[0].pos;
    let before_c2_pos = proj.components[1].pos;
    let before_r1_pos = proj.components[2].pos;
    let rel_c1_to_r1_before = before_r1_pos.sub(before_c1_pos);

    let pivot = selection_transform_pivot(&proj, &lib, &sel, &holes).expect("pivot");
    assert!(holes.contains(&pivot), "ピボットは基板の穴上にあるべき");

    assert!(rotate_selected(
        &mut proj,
        &lib,
        &sel,
        true,
        Some(pivot),
        &holes
    ));

    // 全選択部品・配線が穴に収まり，相対位置ベクトルも90°回転していること
    for c in &proj.components {
        let def = lib.get_component(&c.component_id).unwrap();
        assert!(
            BoardDef::validate_component_on_holes(c, def, &holes),
            "回転後の部品 {} が基板穴上にあるべき",
            c.ref_des
        );
    }
    assert!(BoardDef::validate_wire_on_holes(&proj.wires[0], &holes));

    let rel_c1_to_r1_after = proj.components[2].pos.sub(proj.components[0].pos);
    assert_eq!(
        rel_c1_to_r1_after,
        rel_c1_to_r1_before.rotate_cw(Rotation::Deg90),
        "選択範囲まるごと90°回転し，部品間の相対配置が保持されるべき"
    );
    // 配線端点もC1とC2の新しいピン位置に一致し続けること
    assert_eq!(proj.wires[0].points[0], proj.components[0].pos);
    assert_eq!(proj.wires[0].points[1], proj.components[1].pos);
    assert_eq!(proj.vias[0].pos, proj.components[1].span_end.unwrap());

    // 残り3回（計4回）回転で完全一致に戻ること
    for _ in 0..3 {
        assert!(rotate_selected(
            &mut proj,
            &lib,
            &sel,
            true,
            Some(pivot),
            &holes
        ));
    }
    assert_eq!(proj.components[0].pos, before_c1_pos);
    assert_eq!(proj.components[1].pos, before_c2_pos);
    assert_eq!(proj.components[2].pos, before_r1_pos);

    // 90°回転済み固定部品（JST XH 横型）に対する左右ミラー反転の厳密ワールド座標一致検証
    let mut mproj = Project::new("mirror_test", board.clone());
    let j_uid = mproj.alloc_uid();
    mproj.components.push(PlacedComponent {
        uid: j_uid,
        component_id: "connector/jst_xh_3p_ra".to_string(),
        ref_des: "J1".to_string(),
        value: "JST_XH_3P_RA".to_string(),
        pos: hole(10, 6),
        rotation: Rotation::Deg90,
        side: Side::Top,
        mirrored: false,
        span_end: None,
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: None,
    });
    let mw_uid = mproj.alloc_uid();
    mproj.wires.push(Wire {
        uid: mw_uid,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(10, 6), hole(10, 8)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let mut msel = HashSet::new();
    msel.insert(EntityId::Component(j_uid));
    msel.insert(EntityId::Wire(mw_uid));

    let jdef = lib.get_component("connector/jst_xh_3p_ra").unwrap();
    let pins_before: Vec<Coord> = mproj.components[0]
        .world_pins(jdef)
        .into_iter()
        .map(|(_, _, p)| p)
        .collect();
    let ax = hole(12, 6).x;
    assert!(mirror_selected_x(&mut mproj, &lib, &msel, Some(ax), &holes));
    let pins_after: Vec<Coord> = mproj.components[0]
        .world_pins(jdef)
        .into_iter()
        .map(|(_, _, p)| p)
        .collect();
    for (pb, pa) in pins_before.iter().zip(pins_after.iter()) {
        assert_eq!(
            *pa,
            Coord::new(2 * ax - pb.x, pb.y),
            "90°回転済み部品の左右ミラー反転はワールドX反転と厳密一致すべき"
        );
    }

    // Issue #12: JST XH / XA（縦型・横型）および L字ピンヘッダの専用3Dモデル生成検証
    let settings = AppSettings::default();
    let opts_comp_only = Export3DOptions {
        include_wires: false,
        include_solder_fillets: false,
        ..Default::default()
    };

    let empty_proj = Project::new("empty", board.clone());
    let base_tris =
        build_scene_3d(&empty_proj, &board, &lib, &settings, &opts_comp_only).total_triangles();

    let mut xh_ra_proj = Project::new("xh_ra_only", board.clone());
    let uid_ra = xh_ra_proj.alloc_uid();
    xh_ra_proj.components.push(PlacedComponent {
        uid: uid_ra,
        component_id: "connector/jst_xh_3p_ra".to_string(),
        ref_des: "J1".to_string(),
        value: "JST_XH_3P_RA".to_string(),
        pos: hole(6, 5),
        rotation: Rotation::Deg0,
        side: Side::Top,
        mirrored: false,
        span_end: None,
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: None,
    });
    let scene_ra = build_scene_3d(&xh_ra_proj, &board, &lib, &settings, &opts_comp_only);
    let added_tris = scene_ra.total_triangles().saturating_sub(base_tris);
    // 豆腐フォールバック(約36 tris)ではなく，中空シュラウド＋スリット＋L字ピン＋先端テーパ形状を持つこと
    assert!(
        added_tris > 220,
        "横型JST XHの3Dモデルが専用精密メッシュとして生成されるべき (added={added_tris})"
    );
    // 全高が実寸(5.75mm + 板厚半分0.8mm = 約6.55mm)付近に収まること
    assert!(
        scene_ra.bounds_max[2] > 5.8 && scene_ra.bounds_max[2] < 7.5,
        "横型JST XHの高さが実寸準拠であるべき (z_max={})",
        scene_ra.bounds_max[2]
    );
}

#[test]
fn test_issue_13_wire_overlap_auto_merge_and_enamel_preservation() {
    use nihiperfcad_core::command::merge_overlapping_wires;
    use nihiperfcad_core::visual::compute_wire_layout_2d;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let roots = RootPaths::from_root(workspace_root);
    let mut logger = AppLogger::new(None);
    let lib = LibraryManager::load_from_root(&roots, &mut logger);
    let board = lib.get_board("akizuki_ae_c_th").unwrap().clone();
    let g = &board.hole_grids[0];
    let hole = |col: i32, row: i32| -> Coord {
        Coord::new(
            g.origin_x_um + col * g.pitch_x_um,
            g.origin_y_um + row * g.pitch_y_um,
        )
    };

    // 1. Issue #13 再現: 縦1ピッチのスズメッキ線Aに，移動してきたL字スズメッキ線Bの縦区間が完全重複
    let mut proj = Project::new("issue13_case1", board.clone());
    let wa = proj.alloc_uid();
    proj.wires.push(Wire {
        uid: wa,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(8, 3), hole(8, 4)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let wb = proj.alloc_uid();
    proj.wires.push(Wire {
        uid: wb,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(4, 4), hole(8, 4), hole(8, 3)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let mut sel = HashSet::new();
    sel.insert(EntityId::Wire(wb));
    let changes = merge_overlapping_wires(&mut proj, Some(&mut sel));
    assert!(changes > 0);
    assert_eq!(
        proj.wires.len(),
        1,
        "重複したスズメッキ線AはL字配線Bに自動統合されて1本になるべき"
    );
    assert_eq!(proj.wires[0].uid, wb);
    assert!(sel.contains(&EntityId::Wire(wb)));

    // 2. 部分重複する2本の同一直線スズメッキ線 [2..6] と [4..8] → 1本の [2..8] へ自動結合
    let mut proj2 = Project::new("issue13_partial", board.clone());
    let p1 = proj2.alloc_uid();
    proj2.wires.push(Wire {
        uid: p1,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(2, 5), hole(6, 5)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let p2 = proj2.alloc_uid();
    proj2.wires.push(Wire {
        uid: p2,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(4, 5), hole(8, 5)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let mut sel2 = HashSet::new();
    sel2.insert(EntityId::Wire(p2));
    assert!(merge_overlapping_wires(&mut proj2, Some(&mut sel2)) > 0);
    assert_eq!(
        proj2.wires.len(),
        1,
        "部分重複する同一直線スズメッキ線は1本へ統合されるべき"
    );
    let mut xs: Vec<i32> = proj2.wires[0].points.iter().map(|c| c.x).collect();
    xs.sort_unstable();
    assert_eq!(xs, vec![hole(2, 5).x, hole(8, 5).x]);
    assert!(
        sel2.contains(&EntityId::Wire(proj2.wires[0].uid)),
        "吸収された選択配線は統合先UIDへ引き継がれるべき"
    );

    // 3. 長い縦スズメッキ線 [8,2..8,6] に L字 [4,4 -> 8,4 -> 8,3] が重複 → 重複1ピッチだけ削れてT字に整理
    let mut proj3 = Project::new("issue13_t_join", board.clone());
    let long_u = proj3.alloc_uid();
    proj3.wires.push(Wire {
        uid: long_u,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(8, 2), hole(8, 6)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let l_u = proj3.alloc_uid();
    proj3.wires.push(Wire {
        uid: l_u,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(4, 4), hole(8, 4), hole(8, 3)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    assert!(merge_overlapping_wires(&mut proj3, None) > 0);
    assert_eq!(proj3.wires.len(), 2);
    let l_wire = proj3.wires.iter().find(|w| w.uid == l_u).unwrap();
    assert_eq!(
        l_wire.points,
        vec![hole(4, 4), hole(8, 4)],
        "長い縦線と重なっていた1ピッチだけ除去されてT字になるべき"
    );

    // 4. 重要: 部分重複する別ネットのエナメル線同士は勝手にマージされず保持されること (Issue #9との両立)
    let mut proj4 = Project::new("issue13_enamel_safe", board.clone());
    let e1 = proj4.alloc_uid();
    proj4.wires.push(Wire {
        uid: e1,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![hole(2, 8), hole(10, 8)],
        width_um: 550,
        color_override: None,
        net_name: Some("NET_A".to_string()),
        free_placement: false,
    });
    let e2 = proj4.alloc_uid();
    proj4.wires.push(Wire {
        uid: e2,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![hole(4, 8), hole(8, 8), hole(8, 12)],
        width_um: 550,
        color_override: None,
        net_name: Some("NET_B".to_string()),
        free_placement: false,
    });
    assert_eq!(merge_overlapping_wires(&mut proj4, None), 0);
    assert_eq!(
        proj4.wires.len(),
        2,
        "絶縁された別ネットのエナメル線並走はマージせず2本とも保持されるべき"
    );
    // また，もしドラッグ途中などでスズメッキ線同士が一時重複しても2Dレーンずらしで二重線にならないこと
    let mut proj5 = Project::new("tinned_no_double_lane", board.clone());
    let t1 = proj5.alloc_uid();
    let t2 = proj5.alloc_uid();
    proj5.wires.push(Wire {
        uid: t1,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(8, 3), hole(8, 4)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    proj5.wires.push(Wire {
        uid: t2,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(4, 4), hole(8, 4), hole(8, 3)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    let layout = compute_wire_layout_2d(&proj5.wires, &AppSettings::default());
    assert_eq!(
        layout.display_points[&t1],
        vec![hole(8, 3), hole(8, 4)],
        "スズメッキ線同士の重複は二重線レーンずらししないべき"
    );
}

#[test]
fn test_issue_16_insulated_wire_waypoints_and_isolation() {
    use nihiperfcad_core::command::drag_move_selected;
    use nihiperfcad_core::model::{AngleMode, BoardDef, SnapMode};
    use nihiperfcad_core::visual::compute_wire_layout_2d;

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let roots = RootPaths::from_root(workspace_root);
    let mut logger = AppLogger::new(None);
    let lib = LibraryManager::load_from_root(&roots, &mut logger);
    let board = lib.get_board("akizuki_ae_c_th").unwrap().clone();
    let holes = board.hole_positions();
    let g = &board.hole_grids[0];
    let hole = |col: i32, row: i32| -> Coord {
        Coord::new(
            g.origin_x_um + col * g.pitch_x_um,
            g.origin_y_um + row * g.pitch_y_um,
        )
    };

    // 1. エナメル線の途中曲げ頂点が別部品のピン・別スズメッキ線の上にあっても導通しないこと
    let mut proj = Project::new("issue16_iso", board.clone());
    // R1: (2,2) - (2,5)（エナメル線始点側）
    let r1_uid = proj.alloc_uid();
    proj.components.push(PlacedComponent {
        uid: r1_uid,
        component_id: "resistor/axial_1_4w".to_string(),
        ref_des: "R1".to_string(),
        value: "10k".to_string(),
        pos: hole(2, 2),
        rotation: Rotation::Deg0,
        side: Side::Top,
        mirrored: false,
        span_end: Some(hole(2, 5)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: None,
    });
    // R2: (6,2) - (6,4)（エナメル線途中曲げ点の真下にある別部品！）
    let r2_uid = proj.alloc_uid();
    proj.components.push(PlacedComponent {
        uid: r2_uid,
        component_id: "resistor/axial_1_4w".to_string(),
        ref_des: "R2".to_string(),
        value: "4.7k".to_string(),
        pos: hole(6, 2),
        rotation: Rotation::Deg0,
        side: Side::Top,
        mirrored: false,
        span_end: Some(hole(6, 4)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: None,
    });
    // R3: (10,6) - (10,9)（エナメル線終点側）
    let r3_uid = proj.alloc_uid();
    proj.components.push(PlacedComponent {
        uid: r3_uid,
        component_id: "resistor/axial_1_4w".to_string(),
        ref_des: "R3".to_string(),
        value: "1k".to_string(),
        pos: hole(10, 6),
        rotation: Rotation::Deg0,
        side: Side::Top,
        mirrored: false,
        span_end: Some(hole(10, 9)),
        param_rows: None,
        param_cols: None,
        free_placement: false,
        label_offset: Coord::ZERO,
        show_label: true,
        notes: String::new(),
        snapshot: None,
    });
    // 別ネットのスズメッキ線が (6,2) を通過している
    let bare_uid = proj.alloc_uid();
    proj.wires.push(Wire {
        uid: bare_uid,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(5, 2), hole(7, 2)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    });
    // エナメル線: R1.1 (2,2) -> 曲げ点 (6,2)[R2.1＆スズメッキ線の上！] -> 曲げ点 (6,6) -> R3.1 (10,6)
    let enamel_uid = proj.alloc_uid();
    proj.wires.push(Wire {
        uid: enamel_uid,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![hole(2, 2), hole(6, 2), hole(6, 6), hole(10, 6)],
        width_um: 550,
        color_override: None,
        net_name: None,
        free_placement: false,
    });

    let analysis = analyze_project(&proj, &board, &lib);
    let net_r1_p1 = analysis.pin_to_net[&(r1_uid, "1".to_string())];
    let net_r3_p1 = analysis.pin_to_net[&(r3_uid, "1".to_string())];
    let net_r2_p1 = analysis.pin_to_net[&(r2_uid, "1".to_string())];
    let net_bare = analysis.wire_to_net[&bare_uid];
    assert_eq!(
        net_r1_p1, net_r3_p1,
        "エナメル線の始点と終点は導通しているべき"
    );
    assert_ne!(
        net_r1_p1, net_r2_p1,
        "エナメル線の途中曲げ頂点の真下にあるR2のピンとは導通してはいけない"
    );
    assert_ne!(
        net_r1_p1, net_bare,
        "エナメル線の途中曲げ頂点と下を通るスズメッキ線とは導通してはいけない"
    );
    assert_eq!(
        net_r2_p1, net_bare,
        "裸のスズメッキ線は通過上のR2.1ピンと正常に導通しているべき"
    );

    // 2. ジャンクションドットがエナメル線の途中曲げ頂点に出ないこと
    let layout = compute_wire_layout_2d(&proj.wires, &AppSettings::default());
    assert!(
        !layout
            .junctions
            .iter()
            .any(|&(_, p, _)| p.distance_um(hole(6, 2)) < 200.0),
        "絶縁されたエナメル線曲げ頂点にジャンクションドットが出てはいけない"
    );

    // 3. 部品ドラッグ追従: 無関係なR2をドラッグしてもエナメル線途中頂点 (6,2) が引っ張られないこと
    let mut sel_r2 = HashSet::new();
    sel_r2.insert(EntityId::Component(r2_uid));
    drag_move_selected(&mut proj, &lib, &sel_r2, Coord::new(0, 2540));
    let enamel_after_r2 = proj.wires.iter().find(|w| w.uid == enamel_uid).unwrap();
    assert_eq!(
        enamel_after_r2.points[1],
        hole(6, 2),
        "接続していないR2のドラッグでエナメル線途中曲げ頂点が引っ張られてはいけない"
    );
    // 一方，始点に繋がるR1をドラッグしたときは始点のみ正常追従すること
    let mut sel_r1 = HashSet::new();
    sel_r1.insert(EntityId::Component(r1_uid));
    drag_move_selected(&mut proj, &lib, &sel_r1, Coord::new(0, 2540));
    let enamel_after_r1 = proj.wires.iter().find(|w| w.uid == enamel_uid).unwrap();
    assert_eq!(
        enamel_after_r1.points[0],
        hole(2, 3),
        "始点に繋がるR1のドラッグでは始点が正常に追従するべき"
    );

    // 4. 案Aの穴制約検証: 被覆線は両端が穴上なら途中曲げ経由点が穴の間(1/2ピッチ)でも許可される
    let mid_between_holes = Coord::new(
        hole(5, 2).x + g.pitch_x_um / 2,
        hole(5, 2).y + g.pitch_y_um / 2,
    );
    assert!(!BoardDef::is_on_hole(mid_between_holes, &holes));
    let enamel_half_pitch = Wire {
        uid: 9001,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![hole(2, 2), mid_between_holes, hole(10, 6)],
        width_um: 550,
        color_override: None,
        net_name: None,
        free_placement: false,
    };
    assert!(
        BoardDef::validate_wire_on_holes(&enamel_half_pitch, &holes),
        "案A: エナメル線は始点・終点が穴上であれば途中曲げ点が穴の間でも有効であるべき"
    );
    let enamel_bad_end = Wire {
        uid: 9002,
        side: Side::Bottom,
        kind: WireKind::Enamel,
        points: vec![hole(2, 2), mid_between_holes],
        width_um: 550,
        color_override: None,
        net_name: None,
        free_placement: false,
    };
    assert!(
        !BoardDef::validate_wire_on_holes(&enamel_bad_end, &holes),
        "案A: エナメル線の終点が穴の間にある場合は無効（穴制約違反）であるべき"
    );
    let bare_half_pitch = Wire {
        uid: 9003,
        side: Side::Bottom,
        kind: WireKind::Tinned,
        points: vec![hole(2, 2), mid_between_holes, hole(10, 6)],
        width_um: 600,
        color_override: None,
        net_name: None,
        free_placement: false,
    };
    assert!(
        !BoardDef::validate_wire_on_holes(&bare_half_pitch, &holes),
        "裸のスズメッキ線は従来通り途中頂点も穴上でなければ無効であるべき"
    );

    // 5. snap_insulated_wire_point が Pitch1x 設定でも 1/2 ピッチの中間点へスナップできること
    let snapped_mid = board.snap_insulated_wire_point(
        Coord::new(mid_between_holes.x + 80, mid_between_holes.y - 60),
        None,
        AngleMode::Free,
        SnapMode::Pitch1x,
    );
    assert_eq!(snapped_mid, mid_between_holes);
}

#[test]
fn test_validate_library_path_board_and_component() {
    use nihiperfcad_core::library::validate_library_path;

    let tmp = std::env::temp_dir().join("nihiperfcad_validate_lib_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    // 1. 正常なコミュニティ部品（author / license フィールド付き）
    let comp_dir = tmp.join("good_comp");
    fs::create_dir_all(&comp_dir).unwrap();
    fs::write(
        comp_dir.join("component.toml"),
        r#"
schema_version = 1
id = "sensor/test_bme280"
name = "BME280 Breakout"
category = "Modules & Dev Boards"
ref_prefix = "U"
default_value = "BME280"
description = "Test sensor"
author = "tester"
license = "MIT"

[[pins]]
number = "1"
pos = { x = 0, y = 0 }

[[pins]]
number = "2"
pos = { x = 2540, y = 0 }

[[graphics]]
kind = "rect"
min = { x = -1000, y = -1000 }
max = { x = 3540, y = 3000 }
fill = [30, 64, 175, 255]
"#,
    )
    .unwrap();
    let rep_ok = validate_library_path(&comp_dir);
    assert!(rep_ok.ok, "正常な部品は合格すべき: {:?}", rep_ok.errors);

    // 2. ピン座標が重複している異常部品 → 不合格
    let bad_pin_dir = tmp.join("dup_pin_comp");
    fs::create_dir_all(&bad_pin_dir).unwrap();
    fs::write(
        bad_pin_dir.join("component.toml"),
        r#"
schema_version = 1
id = "sensor/bad_dup"
name = "Bad Dup"
category = "Other"

[[pins]]
number = "1"
pos = { x = 0, y = 0 }

[[pins]]
number = "2"
pos = { x = 0, y = 0 }
"#,
    )
    .unwrap();
    let rep_bad = validate_library_path(&bad_pin_dir);
    assert!(!rep_bad.ok, "ピン座標重複の部品は不合格であるべき");

    // 3. 壊れた prewires.side を持つ基板 → パースエラーで不合格
    let bad_board_dir = tmp.join("bad_board");
    fs::create_dir_all(&bad_board_dir).unwrap();
    fs::write(
        bad_board_dir.join("board.toml"),
        r#"
schema_version = 1
id = "bad_b"
name = "Bad Board"

[outline]
shape = "rect"
width_um = 20000
height_um = 20000

[[hole_grids]]
origin_x_um = 2540
origin_y_um = 2540
cols = 5
rows = 5
pitch_x_um = 2540
pitch_y_um = 2540

[[prewires]]
side = "front"
points = [{ x = 2540, y = 2540 }, { x = 5080, y = 2540 }]
"#,
    )
    .unwrap();
    let rep_bb = validate_library_path(&bad_board_dir);
    assert!(!rep_bb.ok, "不正な prewires.side はパース失敗すべき");

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_issue_18_export_dual_layout_and_bottom_flip_options() {
    use nihiperfcad_core::export::{
        BottomFlipMode, DualSideLayout, ExportSideMode, render_raster_image, render_svg,
    };

    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let roots = RootPaths::from_root(workspace_root);
    let mut logger = AppLogger::new(None);
    let lib = LibraryManager::load_from_root(&roots, &mut logger);
    let board = lib.get_board("akizuki_ae_c_th").unwrap().clone();
    let g = &board.hole_grids[0];
    let hole = |col: i32, row: i32| -> Coord {
        Coord::new(
            g.origin_x_um + col * g.pitch_x_um,
            g.origin_y_um + row * g.pitch_y_um,
        )
    };

    let mut proj = Project::new("issue18_export", board.clone());
    // 左上角 (A1 = hole(0,0)) に表面テキストと裏面テキストを配置して厳密座標を検証
    let t_top = proj.alloc_uid();
    proj.texts.push(nihiperfcad_core::model::BoardText {
        uid: t_top,
        side: Side::Top,
        pos: hole(0, 0),
        text: "TOP_A1_MARK".to_string(),
        size_um: 2000,
        rotation: Rotation::Deg0,
        color_override: None,
    });
    let t_bot = proj.alloc_uid();
    proj.texts.push(nihiperfcad_core::model::BoardText {
        uid: t_bot,
        side: Side::Bottom,
        pos: hole(0, 0),
        text: "BOT_A1_MARK".to_string(),
        size_um: 2000,
        rotation: Rotation::Deg0,
        color_override: None,
    });

    let settings = AppSettings::default();
    let tmp = std::env::temp_dir().join("nihiperfcad_issue18_export_test");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    // 1. 全 16 通り (DualSideLayout 4種 × BottomFlipMode 4種) の SVG・PDF 出力検証
    for layout in DualSideLayout::ALL {
        for flip in BottomFlipMode::ALL {
            let mut opts = ExportOptions {
                side_mode: ExportSideMode::TopAndBottom,
                dpi: 96,
                ..Default::default()
            };
            opts.set_dual_preset(layout, flip);
            assert_eq!(opts.resolved_dual_layout(), layout);
            assert_eq!(opts.resolved_bottom_flip(), flip);

            let svg = render_svg(&proj, &board, &lib, &settings, &opts);
            assert!(svg.contains("<svg"), "SVG出力が有効であるべき");
            assert!(
                svg.contains(flip.panel_header_en()),
                "裏面ヘッダが含まれるべき: {layout:?} {flip:?}"
            );
            assert!(
                svg.contains(opts.dual_guide_label_en()),
                "中央ガイドラベルが含まれるべき: {layout:?} {flip:?}"
            );

            let pdf_path = tmp.join(format!("{}.pdf", opts.filename_suffix()));
            export_exact_scale_pdf(&pdf_path, &proj, &board, &lib, &settings, &opts).unwrap();
            let pdf_bytes = fs::read(&pdf_path).unwrap();
            assert!(pdf_bytes.starts_with(b"%PDF-1.4"));
            let pdf_str = String::from_utf8_lossy(&pdf_bytes);
            assert!(pdf_str.contains("(A) Tj"));
            assert!(pdf_str.contains("(1) Tj"));
        }
    }

    // 2. 「表も裏も左上が左上に来る」(BottomFlipMode::None + TopLeftBottomRight) の座標検証
    let mut same_opts = ExportOptions {
        side_mode: ExportSideMode::TopAndBottom,
        show_opposite_side: false,
        panel_gap_mm: 14.0,
        margin_mm: 6.0,
        dpi: 96,
        ..Default::default()
    };
    same_opts.set_dual_preset(DualSideLayout::TopLeftBottomRight, BottomFlipMode::None);
    let svg_same = render_svg(&proj, &board, &lib, &settings, &same_opts);

    // show_opposite_side = false のため表裏のテキストはそれぞれ対象面のみ 1 回描画される
    assert_eq!(svg_same.matches("TOP_A1_MARK").count(), 1);
    assert_eq!(svg_same.matches("BOT_A1_MARK").count(), 1);

    let parse_xy = |svg: &str, marker: &str| -> (f64, f64) {
        let line = svg.lines().find(|l| l.contains(marker)).unwrap();
        let x_start = line.find("x=\"").unwrap() + 3;
        let x_end = line[x_start..].find('"').unwrap() + x_start;
        let y_start = line.find("y=\"").unwrap() + 3;
        let y_end = line[y_start..].find('"').unwrap() + y_start;
        (
            line[x_start..x_end].parse::<f64>().unwrap(),
            line[y_start..y_end].parse::<f64>().unwrap(),
        )
    };
    let (tx, ty) = parse_xy(&svg_same, "TOP_A1_MARK");
    let (bx, by) = parse_xy(&svg_same, "BOT_A1_MARK");
    let board_w_mm = board.outline.bounds().width() as f64 / 1000.0;
    let board_h_mm = board.outline.bounds().height() as f64 / 1000.0;
    assert!(
        (ty - by).abs() < 0.01,
        "反転なし(左上一致)では表裏のA1のY座標が一致すべき (ty={ty}, by={by})"
    );
    assert!(
        ((bx - tx) - (board_w_mm + 14.0)).abs() < 0.01,
        "反転なし(左上一致)では表裏のA1のX差がパネルオフセットと一致すべき (dx={}, expected={})",
        bx - tx,
        board_w_mm + 14.0
    );

    // 3. 180°反転 (BottomFlipMode::Rotate180) では左上が右下に写像されることを検証
    let mut rot180_opts = same_opts.clone();
    rot180_opts.set_dual_preset(
        DualSideLayout::TopLeftBottomRight,
        BottomFlipMode::Rotate180,
    );
    let svg_180 = render_svg(&proj, &board, &lib, &settings, &rot180_opts);
    let (tx2, ty2) = parse_xy(&svg_180, "TOP_A1_MARK");
    let (bx2, by2) = parse_xy(&svg_180, "BOT_A1_MARK");
    assert!(
        by2 > ty2 + board_h_mm * 0.5,
        "180°反転では裏面A1が下側(右下)に来るべき (ty2={ty2}, by2={by2})"
    );
    assert!(
        bx2 > tx2 + board_w_mm + 14.0 + board_w_mm * 0.5,
        "180°反転では裏面A1が右側(右下)に来るべき (tx2={tx2}, bx2={bx2})"
    );

    // 4. ラスタ PNG 生成も左上一致モードで正常に成功すること
    let (w, h, rgba, png) =
        render_raster_image(&proj, &board, &lib, &settings, &same_opts).unwrap();
    assert!(w > h && !rgba.is_empty() && png.starts_with(b"\x89PNG"));

    let _ = fs::remove_dir_all(&tmp);
}

#[test]
fn test_issue_20_macos_app_bundle_and_fake_cwd_library_collision() {
    let tmp = std::env::temp_dir().join(format!(
        "nihiperfcad_issue20_macos_test_{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();

    let fake_user_data = tmp.join("UserData").join("NihiPerfCAD");

    // 1. ポータブル exe_dir と，macOS の `/Library` や `~/Library` のような空の `library/` を持つ cwd の組み合わせ
    //    （board_list.txt / component_list.txt が無い単なる `library/` フォルダに誤爆してはならない）
    let fake_root_cwd = tmp.join("fake_root");
    fs::create_dir_all(fake_root_cwd.join("library")).unwrap();
    let portable_exe = tmp.join("portable_dir");
    fs::create_dir_all(&portable_exe).unwrap();

    let (roots_portable, created) = RootPaths::resolve_on_startup_with_user_dir(
        &portable_exe,
        Some(&fake_root_cwd),
        None,
        Some(&fake_user_data),
    )
    .unwrap();
    assert!(created);
    assert_eq!(
        roots_portable.directry_file().parent().unwrap(),
        portable_exe.as_path(),
        "中身が空の cwd/library (macOS /Library 相当) に誤爆せず exe_dir を使うべき"
    );
    assert!(
        !fake_root_cwd.join("directry.txt").exists(),
        "偽 cwd/library 側へ directry.txt を作成してはならない"
    );

    // 2. 開発実行 (`cargo run`): exe_dir には library が無く，cwd に本物の library/board_list.txt 等がある場合
    let dev_cwd = tmp.join("dev_workspace");
    fs::create_dir_all(dev_cwd.join("library")).unwrap();
    fs::write(dev_cwd.join("library").join("board_list.txt"), "").unwrap();
    fs::write(dev_cwd.join("library").join("component_list.txt"), "").unwrap();
    let target_debug_exe = tmp.join("target_debug");
    fs::create_dir_all(&target_debug_exe).unwrap();

    let (roots_dev, _) = RootPaths::resolve_on_startup_with_user_dir(
        &target_debug_exe,
        Some(&dev_cwd),
        None,
        Some(&fake_user_data),
    )
    .unwrap();
    assert_eq!(
        roots_dev.directry_file().parent().unwrap(),
        dev_cwd.as_path(),
        "有効な NihiPerfCAD library を持つ開発ワークスペース cwd は正しく選ばれるべき"
    );

    // 3. Issue #20 本体再現: macOS `.app/Contents/MacOS` から `cwd = fake_root_cwd` (空の library/ あり) で起動
    //    -> cwd にも .app 内にも directry.txt を作らず，必ず user_data_dir を使用し，Resources/library を自動展開する！
    let app_macos_exe = tmp.join("NihiPerfCAD.app").join("Contents").join("MacOS");
    let app_res_lib = tmp
        .join("NihiPerfCAD.app")
        .join("Contents")
        .join("Resources")
        .join("library");
    fs::create_dir_all(&app_macos_exe).unwrap();
    fs::create_dir_all(&app_res_lib).unwrap();
    fs::write(app_res_lib.join("board_list.txt"), "# seeded\n").unwrap();
    fs::write(app_res_lib.join("component_list.txt"), "# seeded\n").unwrap();

    let (roots_app, created_app) = RootPaths::resolve_on_startup_with_user_dir(
        &app_macos_exe,
        Some(&fake_root_cwd),
        None,
        Some(&fake_user_data),
    )
    .unwrap();
    assert!(created_app);
    assert!(
        !fake_root_cwd.join("directry.txt").exists(),
        ".app 起動時に cwd(/) へ directry.txt を作ってはならない"
    );
    assert!(
        !app_macos_exe.join("directry.txt").exists(),
        ".app バンドル内 (Contents/MacOS) へ directry.txt を作ってはならない"
    );
    assert_eq!(
        roots_app.directry_file().parent().unwrap(),
        fake_user_data.as_path(),
        ".app バンドル起動時は必ずユーザーデータディレクトリへ解決されるべき"
    );
    assert!(
        fake_user_data
            .join("library")
            .join("board_list.txt")
            .is_file(),
        ".app/Contents/Resources/library がユーザーデータ領域へ自動展開されるべき"
    );

    // 4. Unix/macOS 実機 CI 上では本物の `/` を cwd にしてさらに直接検証
    #[cfg(unix)]
    {
        let real_root_user_data = tmp.join("UserDataRealRoot").join("NihiPerfCAD");
        let (roots_real, _) = RootPaths::resolve_on_startup_with_user_dir(
            &app_macos_exe,
            Some(std::path::Path::new("/")),
            None,
            Some(&real_root_user_data),
        )
        .unwrap();
        assert_eq!(
            roots_real.directry_file().parent().unwrap(),
            real_root_user_data.as_path()
        );
        assert!(real_root_user_data.join("directry.txt").is_file());
    }

    let _ = fs::remove_dir_all(&tmp);
}
