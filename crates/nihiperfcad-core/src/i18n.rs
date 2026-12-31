use serde::{Deserialize, Serialize};

/// サポートするUI表示言語（デフォルト: 日本語）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Ja,
    En,
    ZhCn,
    ZhTw,
    Ko,
    De,
    Fr,
    Es,
}

impl Language {
    pub const ALL: [Language; 8] = [
        Language::Ja,
        Language::En,
        Language::ZhCn,
        Language::ZhTw,
        Language::Ko,
        Language::De,
        Language::Fr,
        Language::Es,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Language::Ja => "ja",
            Language::En => "en",
            Language::ZhCn => "zh-CN",
            Language::ZhTw => "zh-TW",
            Language::Ko => "ko",
            Language::De => "de",
            Language::Fr => "fr",
            Language::Es => "es",
        }
    }

    /// 設定ドロップダウンで他言語へ誤切替しても迷わず戻せるよう自称名＋英語表記を返す
    pub fn display_name(self) -> &'static str {
        match self {
            Language::Ja => "日本語 (Japanese)",
            Language::En => "English",
            Language::ZhCn => "简体中文 (Chinese Simplified)",
            Language::ZhTw => "繁體中文 (Chinese Traditional)",
            Language::Ko => "한국어 (Korean)",
            Language::De => "Deutsch (German)",
            Language::Fr => "Français (French)",
            Language::Es => "Español (Spanish)",
        }
    }
}

macro_rules! define_translations {
    (
        $(
            $key:literal => [ $ja:literal, $en:literal, $zh_cn:literal, $zh_tw:literal, $ko:literal, $de:literal, $fr:literal, $es:literal ]
        ),* $(,)?
    ) => {
        /// 単体テストで8言語すべての翻訳欠落がないことを検証するための全キー一覧
        pub const ALL_KEYS: &[&str] = &[ $( $key ),* ];

        /// 指定言語の翻訳テキストを返す（未定義キーはキー文字列をそのまま返す）
        pub fn tr(lang: Language, key: &'static str) -> &'static str {
            match key {
                $(
                    $key => match lang {
                        Language::Ja => $ja,
                        Language::En => $en,
                        Language::ZhCn => $zh_cn,
                        Language::ZhTw => $zh_tw,
                        Language::Ko => $ko,
                        Language::De => $de,
                        Language::Fr => $fr,
                        Language::Es => $es,
                    },
                )*
                _ => key,
            }
        }
    };
}

define_translations! {
    // 共通・Enum ラベル
    "side.top" => ["表面", "Top", "顶面", "頂面", "윗면", "Oberseite", "Dessus", "Superior"],
    "side.bottom" => ["裏面", "Bottom", "底面", "底面", "아랫면", "Unterseite", "Dessous", "Inferior"],
    "wire.tinned" => ["スズメッキ線", "Tinned Wire", "镀锡线", "鍍錫線", "주석도금선", "Verzinnter Draht", "Fil étamé", "Alambre estañado"],
    "wire.enamel" => ["エナメル線", "Enamel Wire", "漆包线", "漆包線", "에나멜선", "Kupferlackdraht", "Fil émaillé", "Alambre esmaltado"],
    "wire.jumper" => ["ジャンパ線", "Jumper Wire", "跳线", "跳線", "점퍼선", "Brückendraht", "Fil cavalier", "Cable puente"],
    "wire.tinned_short" => ["スズ", "Tinned", "镀锡", "鍍錫", "주석", "Zinn", "Étamé", "Estañ."],
    "wire.enamel_short" => ["エナメル", "Enamel", "漆包", "漆包", "에나멜", "Lack", "Émail", "Esmalt."],
    "wire.jumper_short" => ["ジャンパ", "Jumper", "跳线", "跳線", "점퍼", "Brücke", "Cavalier", "Puente"],
    "angle.45" => ["45°/90°", "45°/90°", "45°/90°", "45°/90°", "45°/90°", "45°/90°", "45°/90°", "45°/90°"],
    "angle.90" => ["90°のみ", "90° Only", "仅90°", "僅90°", "90°만", "Nur 90°", "90° seul", "Solo 90°"],
    "angle.free" => ["自由角度", "Free", "自由角度", "自由角度", "자유 각도", "Frei", "Libre", "Libre"],
    "snap.1x" => ["1xピッチ", "1x Pitch", "1倍间距", "1倍間距", "1x 피치", "1x Raster", "Pas 1x", "Paso 1x"],
    "snap.half" => ["1/2ピッチ", "1/2 Pitch", "1/2间距", "1/2間距", "1/2 피치", "1/2 Raster", "Pas 1/2", "Paso 1/2"],
    "snap.free" => ["フリー", "Free", "自由", "自由", "자유", "Frei", "Libre", "Libre"],
    "board.single" => ["片面基板", "Single-Sided", "单面板", "單面板", "단면 기판", "Einseitig", "Simple face", "Una cara"],
    "board.double_pth" => ["両面スルーホール", "Double-Sided PTH", "双面通孔板", "雙面貫孔板", "양면 스루홀", "Doppelseitig PTH", "Double face PTH", "Doble cara PTH"],
    "board.double_non_pth" => ["両面ノンスルーホール", "Double-Sided Non-PTH", "双面非通孔板", "雙面非貫孔板", "양면 논스루홀", "Doppelseitig ohne PTH", "Double face sans PTH", "Doble cara sin PTH"],
    "common.enabled" => ["有効", "Enabled", "启用", "啟用", "활성화", "Aktiviert", "Activé", "Activado"],
    "common.disabled" => ["無効", "Disabled", "禁用", "停用", "비활성화", "Deaktiviert", "Désactivé", "Desactivado"],
    "common.close" => ["閉じる", "Close", "关闭", "關閉", "닫기", "Schließen", "Fermer", "Cerrar"],
    "common.cancel" => ["キャンセル", "Cancel", "取消", "取消", "취소", "Abbrechen", "Annuler", "Cancelar"],
    "common.apply" => ["適用", "Apply", "应用", "套用", "적용", "Anwenden", "Appliquer", "Aplicar"],

    // メニューバー
    "menu.file" => ["ファイル(F)", "File(F)", "文件(F)", "檔案(F)", "파일(F)", "Datei(F)", "Fichier(F)", "Archivo(F)"],
    "menu.edit" => ["編集(E)", "Edit(E)", "编辑(E)", "編輯(E)", "편집(E)", "Bearbeiten(E)", "Édition(E)", "Editar(E)"],
    "menu.view" => ["表示(V)", "View(V)", "视图(V)", "檢視(V)", "보기(V)", "Ansicht(V)", "Affichage(V)", "Ver(V)"],
    "menu.tools" => ["配置・ツール(T)", "Place / Tools(T)", "放置与工具(T)", "放置與工具(T)", "배치/도구(T)", "Werkzeuge(T)", "Outils(T)", "Herramientas(T)"],
    "menu.netlist" => ["ネットリスト(N)", "Netlist(N)", "网表(N)", "網表(N)", "넷리스트(N)", "Netzliste(N)", "Netlist(N)", "Lista de redes(N)"],
    "menu.library" => ["ライブラリ(L)", "Library(L)", "元件库(L)", "元件庫(L)", "라이브러리(L)", "Bibliothek(L)", "Bibliothèque(L)", "Biblioteca(L)"],
    "menu.settings_help" => ["設定・ヘルプ(H)", "Settings / Help(H)", "设置与帮助(H)", "設定與說明(H)", "설정/도움말(H)", "Einstell. / Hilfe(H)", "Paramètres / Aide(H)", "Ajustes / Ayuda(H)"],

    // ファイルメニュー
    "file.new" => ["新規プロジェクト (Ctrl+N)", "New Project (Ctrl+N)", "新建项目 (Ctrl+N)", "新增專案 (Ctrl+N)", "새 프로젝트 (Ctrl+N)", "Neues Projekt (Ctrl+N)", "Nouveau projet (Ctrl+N)", "Nuevo proyecto (Ctrl+N)"],
    "file.open" => ["開く (.npcad / .npass)... (Ctrl+O)", "Open (.npcad / .npass)... (Ctrl+O)", "打开 (.npcad / .npass)... (Ctrl+O)", "開啟 (.npcad / .npass)... (Ctrl+O)", "열기 (.npcad / .npass)... (Ctrl+O)", "Öffnen (.npcad / .npass)... (Ctrl+O)", "Ouvrir (.npcad / .npass)... (Ctrl+O)", "Abrir (.npcad / .npass)... (Ctrl+O)"],
    "file.reload_disk" => ["ディスクから再読み込み (AI/外部編集の反映)", "Reload from Disk (Sync External/AI Edits)", "从磁盘重新加载 (同步外部/AI编辑)", "從磁碟重新載入 (同步外部/AI編輯)", "디스크에서 다시 불러오기 (외부/AI 편집 반영)", "Von Festplatte neu laden", "Recharger depuis le disque", "Recargar desde disco"],
    "file.recent" => ["最近開いたファイル", "Recent Files", "最近打开的文件", "最近開啟的檔案", "최근 파일", "Zuletzt geöffnet", "Fichiers récents", "Archivos recientes"],
    "file.no_recent" => ["履歴なし", "No recent files", "无历史记录", "無歷史紀錄", "기록 없음", "Keine Einträge", "Aucun historique", "Sin historial"],
    "file.save" => ["保存 (Ctrl+S)", "Save (Ctrl+S)", "保存 (Ctrl+S)", "儲存 (Ctrl+S)", "저장 (Ctrl+S)", "Speichern (Ctrl+S)", "Enregistrer (Ctrl+S)", "Guardar (Ctrl+S)"],
    "file.save_as" => ["名前を付けて保存... (Ctrl+Shift+S)", "Save As... (Ctrl+Shift+S)", "另存为... (Ctrl+Shift+S)", "另存新檔... (Ctrl+Shift+S)", "다른 이름으로 저장... (Ctrl+Shift+S)", "Speichern unter... (Ctrl+Shift+S)", "Enregistrer sous... (Ctrl+Shift+S)", "Guardar como... (Ctrl+Shift+S)"],
    "file.custom_board" => ["カスタム基板を作成 / 基板変更...", "Create Custom Board / Change Board...", "创建自定义板 / 更换电路板...", "建立自訂板 / 更換電路板...", "사용자 기판 생성 / 기판 변경...", "Eigene Platine / Platine wechseln...", "Carte personnalisée / Changer...", "Crear placa / Cambiar placa..."],
    "file.export_2d_bom" => ["画像・実寸PDF・3D・BOM出力...", "Export Image / 1:1 PDF / 3D / BOM...", "导出图像 / 1:1 PDF / 3D / BOM...", "匯出影像 / 1:1 PDF / 3D / BOM...", "이미지 / 1:1 PDF / 3D / BOM 내보내기...", "Exportieren (Bild / PDF / 3D / BOM)...", "Exporter (Image / PDF / 3D / BOM)...", "Exportar (Imagen / PDF / 3D / BOM)..."],
    "file.export_3d" => ["🧊 3Dモデル出力 (.glb / .obj / .stl / .wrl)...", "🧊 Export 3D Model (.glb / .obj / .stl / .wrl)...", "🧊 导出3D模型 (.glb / .obj / .stl / .wrl)...", "🧊 匯出3D模型 (.glb / .obj / .stl / .wrl)...", "🧊 3D 모델 내보내기 (.glb / .obj / .stl / .wrl)...", "🧊 3D-Modell exportieren (.glb / .obj / .stl / .wrl)...", "🧊 Exporter modèle 3D (.glb / .obj / .stl / .wrl)...", "🧊 Exportar modelo 3D (.glb / .obj / .stl / .wrl)..."],
    "file.copy_clipboard" => ["現在ビューをクリップボードへ高解像度コピー", "Copy High-Res View to Clipboard", "复制高清视图到剪贴板", "複製高解析度檢視到剪貼簿", "현재 화면 고해상도 클립보드 복사", "Hochauflösende Ansicht kopieren", "Copier la vue HD dans le presse-papiers", "Copiar vista HD al portapapeles"],
    "file.export_bom" => ["BOM (部品表 CSV) を出力...", "Export BOM (CSV)...", "导出 BOM (元件表 CSV)...", "匯出 BOM (零件表 CSV)...", "BOM (부품 목록 CSV) 내보내기...", "Stückliste (BOM CSV) exportieren...", "Exporter nomenclature (BOM CSV)...", "Exportar lista de materiales (BOM CSV)..."],
    "file.exit" => ["終了", "Exit", "退出", "結束", "종료", "Beenden", "Quitter", "Salir"],

    // 編集メニュー
    "edit.undo" => ["元に戻す", "Undo", "撤销", "復原", "실행 취소", "Rückgängig", "Annuler", "Deshacer"],
    "edit.redo" => ["やり直す", "Redo", "重做", "重做", "다시 실행", "Wiederholen", "Rétablir", "Rehacer"],
    "edit.copy" => ["コピー (Ctrl+C)", "Copy (Ctrl+C)", "复制 (Ctrl+C)", "複製 (Ctrl+C)", "복사 (Ctrl+C)", "Kopieren (Ctrl+C)", "Copier (Ctrl+C)", "Copiar (Ctrl+C)"],
    "edit.paste" => ["貼り付け (Ctrl+V)", "Paste (Ctrl+V)", "粘贴 (Ctrl+V)", "貼上 (Ctrl+V)", "붙여넣기 (Ctrl+V)", "Einfügen (Ctrl+V)", "Coller (Ctrl+V)", "Pegar (Ctrl+V)"],
    "edit.duplicate" => ["複製", "Duplicate", "复制副本", "建立副本", "복제", "Duplizieren", "Dupliquer", "Duplicar"],
    "edit.select_all" => ["すべて選択 (Ctrl+A)", "Select All (Ctrl+A)", "全选 (Ctrl+A)", "全選 (Ctrl+A)", "모두 선택 (Ctrl+A)", "Alles auswählen (Ctrl+A)", "Tout sélectionner (Ctrl+A)", "Seleccionar todo (Ctrl+A)"],
    "edit.rotate_cw" => ["右90°回転", "Rotate 90° CW", "顺时针旋转90°", "順時針旋轉90°", "시계방향 90° 회전", "90° im Uhrzeigersinn drehen", "Pivoter 90° horaire", "Rotar 90° horario"],
    "edit.rotate_ccw" => ["左90°回転", "Rotate 90° CCW", "逆时针旋转90°", "逆時針旋轉90°", "반시계방향 90° 회전", "90° gegen Uhrzeigersinn drehen", "Pivoter 90° antihoraire", "Rotar 90° antihorario"],
    "edit.side_top" => ["表面実装 (Top) にする", "Place on Top Side", "设为顶面安装 (Top)", "設為頂面安裝 (Top)", "윗면(Top) 실장으로 설정", "Auf Oberseite platzieren", "Placer sur la face dessus", "Colocar en cara superior"],
    "edit.side_bottom" => ["裏面実装 (Bottom) にする", "Place on Bottom Side", "设为底面安装 (Bottom)", "設為底面安裝 (Bottom)", "아랫면(Bottom) 실장으로 설정", "Auf Unterseite platzieren", "Placer sur la face dessous", "Colocar en cara inferior"],
    "edit.mirror_x" => ["左右ミラー反転", "Mirror Horizontally", "水平镜像翻转", "水平鏡像翻轉", "좌우 대칭 반전", "Horizontal spiegeln", "Miroir horizontal", "Espejo horizontal"],
    "edit.delete_selected" => ["選択を削除 (Delete)", "Delete Selected (Delete)", "删除所选 (Delete)", "刪除所選 (Delete)", "선택 항목 삭제 (Delete)", "Auswahl löschen (Entf)", "Supprimer la sélection (Suppr)", "Eliminar selección (Supr)"],
    "edit.delete_wires_only" => ["選択範囲の配線のみ削除", "Delete Wires Only in Selection", "仅删除选区内的走线", "僅刪除選區內的走線", "선택 영역의 배선만 삭제", "Nur Drähte in Auswahl löschen", "Supprimer seulement les fils", "Eliminar solo cables seleccionados"],
    "edit.delete_comps_only" => ["選択範囲の部品のみ削除", "Delete Components Only in Selection", "仅删除选区内的元件", "僅刪除選區內的元件", "선택 영역의 부품만 삭제", "Nur Bauteile in Auswahl löschen", "Supprimer seulement les composants", "Eliminar solo componentes seleccionados"],
    "edit.delete_texts_only" => ["選択範囲のテキストのみ削除", "Delete Texts Only in Selection", "仅删除选区内的文本", "僅刪除選區內的文字", "선택 영역의 텍스트만 삭제", "Nur Texte in Auswahl löschen", "Supprimer seulement les textes", "Eliminar solo textos seleccionados"],

    // 表示メニュー
    "view.toggle_board_view" => ["基板表裏ビュー切替・ミラー", "Flip Board View (Top / Bottom Mirror)", "切换电路板正反面视图(镜像)", "切換電路板正反面檢視(鏡像)", "기판 앞뒷면 뷰 전환 (미러)", "Platinenansicht wenden (Spiegel)", "Basculer vue dessus/dessous", "Alternar vista superior/inferior"],
    "view.fit_view" => ["全体表示 / フィット", "Fit Board to View", "适应窗口显示", "符合視窗顯示", "전체 화면 맞춤", "Ansicht einpassen", "Ajuster à la vue", "Ajustar a la vista"],
    "view.zoom_in" => ["ズームイン", "Zoom In", "放大", "放大", "확대", "Vergrößern", "Zoom avant", "Acercar"],
    "view.zoom_out" => ["ズームアウト", "Zoom Out", "缩小", "縮小", "축소", "Verkleinern", "Zoom arrière", "Alejar"],
    "view.grid" => ["グリッド表示", "Show Grid", "显示网格", "顯示格線", "그리드 표시", "Raster anzeigen", "Afficher la grille", "Mostrar cuadrícula"],
    "view.rulers" => ["座標ルーラー表示", "Show Coordinate Rulers", "显示坐标标尺", "顯示座標尺規", "좌표 눈금자 표시", "Koordinatenlineale anzeigen", "Afficher les règles", "Mostrar reglas"],
    "view.ratsnest" => ["ラッツネスト表示", "Show Ratsnest", "显示飞线", "顯示飛線", "래츠네스트 표시", "Luftlinien anzeigen", "Afficher le chevelu", "Mostrar líneas guía"],
    "view.drc_markers" => ["DRC警告マーカー表示", "Show DRC Markers", "显示DRC警告标记", "顯示DRC警告標記", "DRC 경고 마커 표시", "DRC-Marker anzeigen", "Afficher marqueurs DRC", "Mostrar marcadores DRC"],
    "view.left_panel" => ["左パネル（部品・基板）", "Left Panel (Parts / Boards)", "左侧面板（元件/电路板）", "左側面板（元件/電路板）", "왼쪽 패널 (부품/기판)", "Linkes Panel (Bauteile/Platinen)", "Panneau gauche (Composants)", "Panel izquierdo (Componentes)"],
    "view.right_panel" => ["右パネル（属性・DRC）", "Right Panel (Props / DRC)", "右侧面板（属性/DRC）", "右側面板（屬性/DRC）", "오른쪽 패널 (속성/DRC)", "Rechtes Panel (Eigensch./DRC)", "Panneau droit (Propriétés)", "Panel derecho (Propiedades)"],
    "view.switch_light" => ["ライトテーマへ切替", "Switch to Light Theme", "切换至浅色主题", "切換至淺色主題", "라이트 테마로 전환", "Zum hellen Design wechseln", "Passer au thème clair", "Cambiar a tema claro"],
    "view.switch_dark" => ["ダークテーマへ切替", "Switch to Dark Theme", "切换至深色主题", "切換至深色主題", "다크 테마로 전환", "Zum dunklen Design wechseln", "Passer au thème sombre", "Cambiar a tema oscuro"],

    // ツール名・メニュー
    "tool.select" => ["選択", "Select", "选择", "選擇", "선택", "Auswahl", "Sélect.", "Selec."],
    "tool.place_component" => ["部品配置", "Place Part", "放置元件", "放置元件", "부품 배치", "Platzieren", "Placer", "Colocar"],
    "tool.wire" => ["配線", "Wire", "走线", "走線", "배선", "Draht", "Fil", "Cable"],
    "tool.move" => ["移動", "Move", "移动", "移動", "이동", "Verschieben", "Déplacer", "Mover"],
    "tool.drag" => ["ドラッグ", "Drag", "拖动", "拖動", "드래그", "Ziehen", "Glisser", "Arrastrar"],
    "tool.duplicate" => ["複製・貼付", "Duplicate / Paste", "复制/粘贴", "複製/貼上", "복제/붙여넣기", "Duplizieren", "Dupliquer", "Duplicar"],
    "tool.delete" => ["✂ 削除", "✂ Delete", "✂ 删除", "✂ 刪除", "✂ 삭제", "✂ Löschen", "✂ Suppr.", "✂ Borrar"],
    "tool.via" => ["ビア", "Via", "过孔", "貫孔", "비아", "Via", "Via", "Vía"],
    "tool.pattern_cut" => ["カット", "Cut", "切断", "切斷", "패턴컷", "Schnitt", "Coupe", "Corte"],
    "tool.text" => ["文字", "Text", "文字", "文字", "텍스트", "Text", "Texte", "Texto"],
    "tool.palette_search" => ["部品パレット検索", "Search Component Palette", "搜索元件库", "搜尋元件庫", "부품 팔레트 검색", "Bauteilsuche", "Rechercher composant", "Buscar componente"],
    "tool.ai_console" => ["🤖 AI / JSONコマンド実行コンソール...", "🤖 AI / JSON Command Console...", "🤖 AI / JSON 命令控制台...", "🤖 AI / JSON 指令主控台...", "🤖 AI / JSON 명령 콘솔...", "🤖 AI / JSON-Befehlskonsole...", "🤖 Console de commandes AI / JSON...", "🤖 Consola de comandos AI / JSON..."],
    "tool.clear_net_hl" => ["ネットハイライト解除", "Clear Net Highlight", "清除网络高亮", "清除網路高亮", "넷 하이라이트 해제", "Netzhervorhebung aufheben", "Effacer surbrillance réseau", "Quitar resaltado de red"],
    "tool.run_drc" => ["接続解析・DRCを再実行", "Re-run Net Analysis & DRC", "重新运行连接分析与DRC", "重新執行連線分析與DRC", "연결 해석 및 DRC 재실행", "Netzanalyse & DRC ausführen", "Relancer analyse & DRC", "Ejecutar análisis y DRC"],

    // ツールバー
    "tb.undo" => ["↶ 戻す", "↶ Undo", "↶ 撤销", "↶ 復原", "↶ 실행취소", "↶ Zurück", "↶ Annuler", "↶ Deshacer"],
    "tb.redo" => ["↷ やり直し", "↷ Redo", "↷ 重做", "↷ 重做", "↷ 다시실행", "↷ Vorwärts", "↷ Rétablir", "↷ Rehacer"],
    "tb.wire_label" => ["配線:", "Wire:", "走线:", "走線:", "배선:", "Draht:", "Fil:", "Cable:"],
    "tb.wire_width" => ["太さ:", "Width:", "线宽:", "線寬:", "굵기:", "Breite:", "Larg.:", "Grosor:"],
    "tb.angle" => ["角度", "Angle", "角度", "角度", "각도", "Winkel", "Angle", "Ángulo"],
    "tb.snap" => ["スナップ", "Snap", "吸附", "吸附", "스냅", "Raster", "Grille", "Ajuste"],
    "tb.view_top" => ["📋 基板:表面ビュー", "📋 Board: Top View", "📋 视图: 顶面", "📋 檢視: 頂面", "📋 기판: 윗면 뷰", "📋 Ansicht: Oben", "📋 Vue: Dessus", "📋 Vista: Superior"],
    "tb.view_bottom" => ["🔄 基板:裏面ミラー", "🔄 Board: Bottom Mirror", "🔄 视图: 底面镜像", "🔄 檢視: 底面鏡像", "🔄 기판: 아랫면 미러", "🔄 Ansicht: Unten Spieg.", "🔄 Vue: Dessous Mir.", "🔄 Vista: Inf. Espejo"],
    "tb.fit" => ["全体", "Fit", "适应", "適應", "맞춤", "Einpassen", "Ajuster", "Ajustar"],
    "tb.light" => ["☀ ライト", "☀ Light", "☀ 浅色", "☀ 淺色", "☀ 라이트", "☀ Hell", "☀ Clair", "☀ Claro"],
    "tb.dark" => ["🌙 ダーク", "🌙 Dark", "🌙 深色", "🌙 深色", "🌙 다크", "🌙 Dunkel", "🌙 Sombre", "🌙 Oscuro"],
    "tb.settings" => ["⚙ 設定", "⚙ Settings", "⚙ 设置", "⚙ 設定", "⚙ 설정", "⚙ Einstell.", "⚙ Param.", "⚙ Ajustes"],
    "tb.pin_count" => ["ピン数:", "Pins:", "引脚数:", "腳位數:", "핀 수:", "Pins:", "Broches:", "Pines:"],
    "tb.row_1" => ["1列", "1-Row", "单排", "單排", "1열", "1-reihig", "1 rang", "1 fila"],
    "tb.row_2" => ["2列", "2-Row", "双排", "雙排", "2열", "2-reihig", "2 rangs", "2 filas"],
    "tb.free_placement" => ["自由配置", "Free Place", "自由放置", "自由放置", "자유 배치", "Frei platz.", "Pl. libre", "Pos. libre"],
    "tb.export_3d" => ["🧊 3D出力", "🧊 3D Export", "🧊 3D导出", "🧊 3D匯出", "🧊 3D 출력", "🧊 3D-Exp.", "🧊 Exp. 3D", "🧊 Exp. 3D"],

    // ネットリスト・ライブラリ・ヘルプメニュー
    "net.import" => ["KiCad ネットリスト (.net) をインポート...", "Import KiCad Netlist (.net)...", "导入 KiCad 网表 (.net)...", "匯入 KiCad 網表 (.net)...", "KiCad 넷리스트 (.net) 가져오기...", "KiCad-Netzliste (.net) importieren...", "Importer netlist KiCad (.net)...", "Importar netlist KiCad (.net)..."],
    "net.edit_map" => ["読込済みネットリストのマッピング編集...", "Edit Netlist Component Mapping...", "编辑网表元件映射...", "編輯網表元件對應...", "넷리스트 부품 매핑 편집...", "Netzlisten-Zuordnung bearbeiten...", "Modifier mappage netlist...", "Editar mapeo de netlist..."],
    "net.show_unplaced" => ["未配置部品リストを表示", "Show Unplaced Parts", "显示未放置元件列表", "顯示未放置元件清單", "미배치 부품 목록 보기", "Unplatzierte Bauteile zeigen", "Voir composants non placés", "Ver componentes sin colocar"],
    "net.export" => ["KiCad 互換ネットリスト (.net) をエクスポート...", "Export KiCad-Compatible Netlist (.net)...", "导出 KiCad 兼容网表 (.net)...", "匯出 KiCad 相容網表 (.net)...", "KiCad 호환 넷리스트 (.net) 내보내기...", "KiCad-Netzliste (.net) exportieren...", "Exporter netlist KiCad (.net)...", "Exportar netlist KiCad (.net)..."],
    "lib.launch_editor" => ["🎨 部品ライブラリ作成ソフト (NihiPerfCAD-LibEditor) を起動", "🎨 Launch Component Library Editor (NihiPerfCAD-LibEditor)", "🎨 启动元件库编辑器 (NihiPerfCAD-LibEditor)", "🎨 啟動元件庫編輯器 (NihiPerfCAD-LibEditor)", "🎨 부품 라이브러리 편집기 실행 (NihiPerfCAD-LibEditor)", "🎨 Bauteil-Bibliothekseditor starten", "🎨 Lancer l'éditeur de bibliothèque", "🎨 Abrir editor de bibliotecas"],
    "lib.reload" => ["ライブラリを再読み込み", "Reload Libraries", "重新加载元件库", "重新載入元件庫", "라이브러리 다시 불러오기", "Bibliotheken neu laden", "Recharger bibliothèques", "Recargar bibliotecas"],
    "lib.custom_comp" => ["カスタム部品を作成...", "Create Custom Component...", "创建自定义元件...", "建立自訂元件...", "사용자 부품 생성...", "Eigenes Bauteil erstellen...", "Créer composant personnalisé...", "Crear componente personalizado..."],
    "lib.custom_board" => ["カスタム基板を作成...", "Create Custom Board...", "创建自定义电路板...", "建立自訂電路板...", "사용자 기판 생성...", "Eigene Platine erstellen...", "Créer carte personnalisée...", "Crear placa personalizada..."],
    "lib.kicad_import" => ["KiCad フットプリント(.kicad_mod) / 3D(.wrl) 取込...", "Import KiCad Footprint (.kicad_mod) / 3D (.wrl)...", "导入 KiCad 封装 (.kicad_mod) / 3D (.wrl)...", "匯入 KiCad 封裝 (.kicad_mod) / 3D (.wrl)...", "KiCad 풋프린트(.kicad_mod) / 3D(.wrl) 가져오기...", "KiCad-Footprint (.kicad_mod) / 3D (.wrl) importieren...", "Importer empreinte KiCad (.kicad_mod) / 3D...", "Importar huella KiCad (.kicad_mod) / 3D..."],
    "lib.how_to_create" => ["ライブラリ作成ガイド (HOW_TO_CREATE.md) を開く", "Open Library Guide (HOW_TO_CREATE.md)", "打开库创建指南 (HOW_TO_CREATE.md)", "開啟庫建立指南 (HOW_TO_CREATE.md)", "라이브러리 작성 가이드 열기", "Bibliotheks-Anleitung öffnen", "Ouvrir guide bibliothèque", "Abrir guía de bibliotecas"],
    "lib.open_folder" => ["library フォルダをエクスプローラで開く", "Open library Folder in Explorer", "在资源管理器中打开 library 文件夹", "在檔案總管中開啟 library 資料夾", "탐색기에서 library 폴더 열기", "Bibliotheksordner öffnen", "Ouvrir dossier library", "Abrir carpeta library"],
    "help.settings" => ["環境設定（言語・テーマ・配線色・キー・パス）...", "Settings (Language / Theme / Colors / Keys)...", "偏好设置（语言/主题/颜色/快捷键）...", "環境設定（語言/主題/顏色/快捷鍵）...", "환경 설정 (언어/테마/색상/단축키)...", "Einstellungen (Sprache/Design/Farben/Tasten)...", "Paramètres (Langue/Thème/Couleurs/Touches)...", "Ajustes (Idioma/Tema/Colores/Teclas)..."],
    "help.open_logs" => ["logs フォルダを開く", "Open logs Folder", "打开 logs 文件夹", "開啟 logs 資料夾", "logs 폴더 열기", "Protokollordner öffnen", "Ouvrir dossier logs", "Abrir carpeta logs"],
    "help.shortcuts" => ["ショートカット一覧 (KiCadベース操作ガイド)", "Keyboard Shortcuts (KiCad-style Guide)", "快捷键列表 (KiCad风格操作指南)", "快捷鍵清單 (KiCad風格操作指南)", "단축키 목록 (KiCad 기반 조작 가이드)", "Tastenkürzel-Übersicht", "Raccourcis clavier", "Atajos de teclado"],
    "help.about" => ["NihiPerfCAD について", "About NihiPerfCAD", "关于 NihiPerfCAD", "關於 NihiPerfCAD", "NihiPerfCAD 정보", "Über NihiPerfCAD", "À propos de NihiPerfCAD", "Acerca de NihiPerfCAD"],

    // パネル見出し・タブ
    "panel.components" => ["部品", "Parts", "元件", "元件", "부품", "Bauteile", "Composants", "Piezas"],
    "panel.boards" => ["基板", "Boards", "电路板", "電路板", "기판", "Platinen", "Cartes", "Placas"],
    "panel.unplaced" => ["未配置", "Unplaced", "未放置", "未放置", "미배치", "Offen", "Non placés", "Sin colocar"],
    "panel.properties" => ["属性", "Props", "属性", "屬性", "속성", "Eigensch.", "Propr.", "Prop."],
    "panel.layers" => ["表示", "Layers", "图层", "圖層", "표시", "Ebenen", "Calques", "Capas"],
    "panel.net_drc" => ["ネット/DRC", "Net/DRC", "网络/DRC", "網路/DRC", "넷/DRC", "Netz/DRC", "Réseaux/DRC", "Red/DRC"],
    "panel.logs" => ["ログ", "Logs", "日志", "日誌", "로그", "Logs", "Journaux", "Registros"],
    "panel.search" => ["検索:", "Search:", "搜索:", "搜尋:", "검색:", "Suche:", "Rech.:", "Buscar:"],
    "panel.search_hint" => ["部品名・種類・ID...", "Name, category, ID...", "名称、类别、ID...", "名稱、類別、ID...", "부품명, 분류, ID...", "Name, Kategorie, ID...", "Nom, catégorie, ID...", "Nombre, categoría, ID..."],
    "panel.favorites" => ["★ お気に入り", "★ Favorites", "★ 收藏", "★ 收藏", "★ 즐겨찾기", "★ Favoriten", "★ Favoris", "★ Favoritos"],
    "panel.preset_pins" => ["定番:", "Common:", "常用:", "常用:", "자주 씀:", "Üblich:", "Courants:", "Comunes:"],
    "panel.new_custom_board" => ["+ カスタム基板を新規作成...", "+ Create Custom Board...", "+ 新建自定义电路板...", "+ 新增自訂電路板...", "+ 새 사용자 기판 생성...", "+ Neue eigene Platine...", "+ Nouvelle carte perso...", "+ Nueva placa personal..."],
    "panel.board_rotate_title" => ["現在の基板の向きを回転", "Rotate Current Board", "旋转当前电路板方向", "旋轉目前電路板方向", "현재 기판 방향 회전", "Aktuelle Platine drehen", "Pivoter la carte actuelle", "Rotar placa actual"],
    "panel.board_rotate_with_contents" => ["部品・配線も一緒に回転する", "Also rotate components & wires", "同时旋转元件与走线", "同時旋轉元件與走線", "부품과 배선도 함께 회전", "Bauteile & Drähte mitdrehen", "Pivoter aussi composants & fils", "Rotar también piezas y cables"],
    "panel.board_rotate_note_with" => ["配置済みの部品・配線・ビア・文字も基板ごと回転します．", "All placed parts, wires, vias, and texts rotate with the board.", "已放置的元件、走线、过孔和文字将随电路板一起旋转。", "已放置的元件、走線、貫孔與文字將隨電路板一起旋轉。", "배치된 부품, 배선, 비아, 텍스트도 기판과 함께 회전합니다.", "Alle platzierten Elemente drehen sich mit der Platine.", "Tous les éléments pivotent avec la carte.", "Todos los elementos rotan junto con la placa."],
    "panel.board_rotate_note_only" => ["基板の向きだけ回転し，部品・配線は元の位置のまま残ります．", "Only the board rotates; placed parts and wires stay at their coordinates.", "仅旋转电路板，元件和走线保持原坐标不变。", "僅旋轉電路板，元件與走線保持原座標不變。", "기판 방향만 회전하고 부품과 배선은 원래 좌표에 남습니다.", "Nur die Platine dreht sich; Elemente bleiben an Ort und Stelle.", "Seule la carte pivote ; les éléments ne bougent pas.", "Solo rota la placa; los elementos mantienen su posición."],
    "panel.rotate_left_90" => ["↺ 左90°", "↺ 90° CCW", "↺ 左转90°", "↺ 左轉90°", "↺ 좌90°", "↺ 90° L", "↺ 90° G", "↺ 90° Izq"],
    "panel.rotate_right_90" => ["↻ 右90°", "↻ 90° CW", "↻ 右转90°", "↻ 右轉90°", "↻ 우90°", "↻ 90° R", "↻ 90° D", "↻ 90° Der"],
    "panel.rotate_180" => ["🔄 180°", "🔄 180°", "🔄 180°", "🔄 180°", "🔄 180°", "🔄 180°", "🔄 180°", "🔄 180°"],
    "panel.in_use" => ["使用中", "Active", "使用中", "使用中", "사용 중", "Aktiv", "Actif", "En uso"],
    "panel.switch_board" => ["この基板へ切り替え", "Switch to This Board", "切换到此电路板", "切換至此電路板", "이 기판으로 전환", "Zu dieser Platine wechseln", "Utiliser cette carte", "Cambiar a esta placa"],
    "panel.project_info" => ["プロジェクト・基板情報", "Project & Board Info", "项目与电路板信息", "專案與電路板資訊", "프로젝트 및 기판 정보", "Projekt- & Platineninfo", "Infos projet & carte", "Info proyecto y placa"],
    "panel.notes" => ["メモ", "Notes", "备注", "備註", "메모", "Notizen", "Notes", "Notas"],
    "panel.multi_select" => ["複数選択中", "Multiple Selected", "已多选", "已多選", "다중 선택됨", "Mehrfachauswahl", "Sélection multiple", "Selección múltiple"],
    "panel.batch_wire_kind" => ["選択配線の種別を一括変更:", "Batch Change Wire Type:", "批量修改所选走线类型:", "批次修改所選走線類型:", "선택 배선 종류 일괄 변경:", "Drahtart gesamt ändern:", "Changer type des fils:", "Cambiar tipo de cables:"],
    "panel.batch_wire_width" => ["選択配線の太さを一括変更 (mm):", "Batch Change Wire Width (mm):", "批量修改所选走线宽度 (mm):", "批次修改所選走線寬度 (mm):", "선택 배선 굵기 일괄 변경 (mm):", "Drahtbreite gesamt ändern (mm):", "Changer largeur des fils (mm):", "Cambiar grosor de cables (mm):"],

    // プロパティ
    "prop.comp_title" => ["部品プロパティ", "Component Properties", "元件属性", "元件屬性", "부품 속성", "Bauteileigenschaften", "Propriétés composant", "Propiedades de pieza"],
    "prop.wire_title" => ["配線プロパティ", "Wire Properties", "走线属性", "走線屬性", "배선 속성", "Drahteigenschaften", "Propriétés du fil", "Propiedades de cable"],
    "prop.text_title" => ["テキストプロパティ", "Text Properties", "文本属性", "文字屬性", "텍스트 속성", "Texteigenschaften", "Propriétés du texte", "Propiedades de texto"],
    "prop.via_title" => ["ビア", "Via", "过孔", "貫孔", "비아", "Via", "Via", "Vía"],
    "prop.cut_title" => ["パターンカット", "Pattern Cut", "铜箔切断", "銅箔切斷", "패턴 컷", "Leiterbahnschnitt", "Coupure de piste", "Corte de pista"],
    "prop.ref_des" => ["参照記号:", "Reference:", "位号:", "位號:", "참조 기호:", "Referenz:", "Référence:", "Referencia:"],
    "prop.value" => ["定数・型番:", "Value:", "数值/型号:", "數值/型號:", "값/형번:", "Wert:", "Valeur:", "Valor:"],
    "prop.rows" => ["列数:", "Rows:", "排数:", "排數:", "열 수:", "Reihen:", "Rangées:", "Filas:"],
    "prop.pins_per_row" => ["ピン数 / 列:", "Pins / Row:", "每排引脚数:", "每排腳位數:", "열당 핀 수:", "Pins / Reihe:", "Broches / rang:", "Pines / fila:"],
    "prop.side" => ["配置面:", "Side:", "安装面:", "安裝面:", "배치면:", "Seite:", "Face:", "Cara:"],
    "prop.rotation" => ["向き:", "Rotation:", "旋转:", "旋轉:", "회전:", "Drehung:", "Rotation:", "Rotación:"],
    "prop.mirrored" => ["左右ミラー:", "Mirror X:", "水平镜像:", "水平鏡像:", "좌우 반전:", "Spiegeln:", "Miroir:", "Espejo:"],
    "prop.flip" => ["反転", "Flip", "翻转", "翻轉", "반전", "Spiegeln", "Inverser", "Voltear"],
    "prop.show_label" => ["ラベル表示:", "Show Label:", "显示标签:", "顯示標籤:", "라벨 표시:", "Beschriftung:", "Étiquette:", "Etiqueta:"],
    "prop.show" => ["表示", "Show", "显示", "顯示", "표시", "Anzeigen", "Afficher", "Mostrar"],
    "prop.notes" => ["備考:", "Notes:", "备注:", "備註:", "비고:", "Notizen:", "Notes:", "Notas:"],
    "prop.free_placement" => ["自由配置モード:", "Free Placement:", "自由放置模式:", "自由放置模式:", "자유 배치 모드:", "Freie Platzierung:", "Placement libre:", "Posición libre:"],
    "prop.free_placement_desc" => ["有効 (穴の間にも配置可)", "Enabled (Allow off-hole)", "启用 (允许放于孔间)", "啟用 (允許放於孔間)", "활성 (구멍 사이 배치 허용)", "Aktiv (Zwischen Löchern)", "Activé (Hors trous)", "Activado (Entre agujeros)"],
    "prop.wire_kind" => ["配線種別:", "Wire Type:", "走线类型:", "走線類型:", "배선 종류:", "Drahtart:", "Type de fil:", "Tipo de cable:"],
    "prop.wire_width_mm" => ["線幅 (mm):", "Width (mm):", "线宽 (mm):", "線寬 (mm):", "선 굵기 (mm):", "Breite (mm):", "Largeur (mm):", "Grosor (mm):"],
    "prop.net_name" => ["ネット名:", "Net Name:", "网络名:", "網路名:", "넷 이름:", "Netzname:", "Nom réseau:", "Nombre red:"],
    "prop.color_override" => ["個別色上書き:", "Custom Color:", "自定义颜色:", "自訂顏色:", "개별 색상:", "Eigene Farbe:", "Couleur perso:", "Color propio:"],
    "prop.remove_last_vertex" => ["末尾の頂点を1つ削除", "Remove Last Vertex", "删除最后一个顶点", "刪除最後一個頂點", "마지막 정점 삭제", "Letzten Punkt entfernen", "Suppr. dernier sommet", "Quitar último vértice"],

    // キャンバス・コンテキストメニュー
    "ctx.free_placement_enable" => ["自由配置モードを有効にする（穴の間にも配置可）", "Enable Free Placement Mode (Allow Off-Hole)", "启用自由放置模式（允许放于孔间）", "啟用自由放置模式（允許放於孔間）", "자유 배치 모드 활성화 (구멍 사이 배치 허용)", "Freie Platzierung aktivieren (Zwischen Löchern)", "Activer placement libre (hors trous)", "Activar posición libre (entre agujeros)"],
    "ctx.free_placement_disable" => ["自由配置モードを無効にする（基板の穴のみ）", "Disable Free Placement Mode (Board Holes Only)", "禁用自由放置模式（仅限电路板孔位）", "停用自由放置模式（僅限電路板孔位）", "자유 배치 모드 비활성화 (기판 구멍에만 배치)", "Freie Platzierung deaktivieren (Nur Löcher)", "Désactiver placement libre (trous uniquement)", "Desactivar posición libre (solo agujeros)"],
    "ctx.select_net_wires" => ["このネットの配線を一括選択", "Select All Wires in This Net", "选中该网络的所有走线", "選取此網路的所有走線", "이 넷의 배선 모두 선택", "Alle Drähte dieses Netzes wählen", "Sélectionner tous les fils du réseau", "Seleccionar cables de esta red"],
    "ctx.add_wire_vertex" => ["この位置に配線頂点を追加", "Insert Wire Vertex Here", "在此位置添加走线顶点", "在此位置新增走線頂點", "이 위치에 배선 정점 추가", "Drahtpunkt hier einfügen", "Insérer sommet ici", "Insertar vértice aquí"],
    "ctx.start_wire" => ["配線モードを開始", "Start Wire Tool", "开始走线模式", "開始走線模式", "배선 모드 시작", "Draht-Werkzeug starten", "Démarrer outil fil", "Iniciar herramienta cable"],
    "ctx.start_delete" => ["削除・ハサミモード", "Delete / Scissors Tool", "删除（剪刀）模式", "刪除（剪刀）模式", "삭제(가위) 모드", "Löschen (Schere)", "Outil suppression (ciseaux)", "Modo borrar (tijeras)"],
    "ctx.paste_here" => ["ここに貼り付け (Ctrl+V)", "Paste Here (Ctrl+V)", "粘贴到此处 (Ctrl+V)", "貼上到此處 (Ctrl+V)", "여기에 붙여넣기 (Ctrl+V)", "Hier einfügen (Ctrl+V)", "Coller ici (Ctrl+V)", "Pegar aquí (Ctrl+V)"],
    "canvas.badge_top" => ["基板表面ビュー（部品面）", "Top View (Component Side)", "顶面视图（元件面）", "頂面檢視（元件面）", "기판 윗면 뷰 (부품면)", "Oberseite (Bauteilseite)", "Vue dessus (Composants)", "Vista superior (Componentes)"],
    "canvas.badge_bottom" => ["基板裏面ビュー（ハンダ付け用・左右ミラー）", "Bottom View (Solder Side - Mirrored)", "底面视图（焊接面・左右镜像）", "底面檢視（焊接面・左右鏡像）", "기판 아랫면 뷰 (납땜면・좌우 미러)", "Unterseite (Lötseite - Gespiegelt)", "Vue dessous (Soudure - Miroir)", "Vista inferior (Soldadura - Espejo)"],
    "canvas.tag_top" => ["表実装", "Top", "顶面", "頂面", "윗면", "Oben", "Dessus", "Sup."],
    "canvas.tag_bottom" => ["裏実装", "Bottom", "底面", "底面", "아랫면", "Unten", "Dessous", "Inf."],
    "canvas.tag_free" => ["自由配置", "Free", "自由", "自由", "자유", "Frei", "Libre", "Libre"],
    "canvas.blocked_holes" => ["× 穴に合いません（右クリックで自由配置可）", "× Pins not on board holes", "× 引脚未对准板孔", "× 腳位未對準板孔", "× 핀이 기판 구멍에 맞지 않음", "× Pins passen nicht auf Löcher", "× Broches hors trous", "× Pines fuera de agujeros"],

    // レイヤー・DRC・ログ
    "layer.title" => ["レイヤー表示設定", "Layer Visibility", "图层显示设置", "圖層顯示設定", "레이어 표시 설정", "Ebenensichtbarkeit", "Visibilité des calques", "Visibilidad de capas"],
    "layer.top_comp" => ["表面 部品", "Top Components", "顶面元件", "頂面元件", "윗면 부품", "Bauteile Oben", "Composants dessus", "Componentes sup."],
    "layer.bottom_comp" => ["裏面 部品", "Bottom Components", "底面元件", "底面元件", "아랫면 부품", "Bauteile Unten", "Composants dessous", "Componentes inf."],
    "layer.top_wire" => ["表面 配線", "Top Wires", "顶面走线", "頂面走線", "윗면 배선", "Drähte Oben", "Fils dessus", "Cables sup."],
    "layer.bottom_wire" => ["裏面 配線", "Bottom Wires", "底面走线", "底面走線", "아랫면 배선", "Drähte Unten", "Fils dessous", "Cables inf."],
    "layer.prewires" => ["基板プリワイヤ (電源バス等)", "Board Prewires (Power Bus)", "电路板预连铜箔 (电源总线等)", "電路板預連銅箔 (電源匯流排等)", "기판 프리와이어 (전원 버스 등)", "Platinen-Vorverdrahtung", "Pistes intégrées", "Pistas preintegradas"],
    "layer.pads" => ["ランド・穴", "Pads & Holes", "焊盘与孔", "焊墊與孔", "랜드 및 구멍", "Pads & Löcher", "Pastilles & trous", "Pads y agujeros"],
    "layer.labels" => ["参照記号・定数ラベル", "Reference / Value Labels", "位号与数值标签", "位號與數值標籤", "참조 기호/값 라벨", "Beschriftungen", "Étiquettes", "Etiquetas"],
    "layer.top_3d" => ["3D生成トップビュー画像", "3D-Generated Top Images", "3D生成的俯视图", "3D產生的俯視圖", "3D 생성 탑뷰 이미지", "3D-Draufsichtbilder", "Images dessus 3D", "Imágenes 3D sup."],
    "layer.inactive_opacity" => ["非アクティブ面の透過度:", "Inactive Side Opacity:", "非当前面透明度:", "非目前面透明度:", "비활성 면 투명도:", "Transparenz Gegenseite:", "Opacité face inactive:", "Opacidad cara inactiva:"],
    "drc.recompute" => ["DRC / ネット再計算", "Re-run DRC / Nets", "重新计算 DRC/网络", "重新計算 DRC/網路", "DRC / 넷 재계산", "DRC / Netze prüfen", "Recalculer DRC/Réseaux", "Recalcular DRC/Redes"],
    "drc.clear_hl" => ["強調解除", "Clear Highlight", "取消高亮", "取消高亮", "강조 해제", "Aufheben", "Effacer", "Limpiar"],
    "drc.check" => ["DRCチェック:", "DRC Check:", "DRC检查:", "DRC檢查:", "DRC 검사:", "DRC-Prüfung:", "Contrôle DRC:", "Comprobación DRC:"],
    "drc.ok" => ["問題なし (0件)", "No issues (0)", "无问题 (0)", "無問題 (0)", "문제 없음 (0건)", "Keine Fehler (0)", "Aucun problème (0)", "Sin errores (0)"],
    "drc.errors" => ["エラー", "Errors", "错误", "錯誤", "오류", "Fehler", "Erreurs", "Errores"],
    "drc.warnings" => ["警告", "Warnings", "警告", "警告", "경고", "Warnungen", "Avert.", "Avisos"],
    "drc.nets" => ["抽出ネット一覧", "Extracted Nets", "已提取网络列表", "已擷取網路清單", "추출된 넷 목록", "Erkannte Netze", "Réseaux extraits", "Redes extraídas"],
    "drc.select_wires" => ["配線選択", "Select Wires", "选走线", "選走線", "배선 선택", "Drähte w.", "Sél. fils", "Sel. cables"],
    "log.copy_all" => ["ログ全文をコピー", "Copy All Logs", "复制全部日志", "複製全部日誌", "로그 전체 복사", "Alle Logs kopieren", "Copier les journaux", "Copiar registros"],
    "log.open_folder" => ["logs フォルダを開く", "Open logs Folder", "打开 logs 文件夹", "開啟 logs 資料夾", "logs 폴더 열기", "Logs-Ordner öffnen", "Ouvrir dossier logs", "Abrir carpeta logs"],
    "log.skipped_libs" => ["スキップされたライブラリ", "Skipped Libraries", "已跳过的库", "已略過的庫", "건너뛴 라이브러리", "Übersprungene Bibliotheken", "Bibliothèques ignorées", "Bibliotecas omitidas"],
    "log.exec_logs" => ["実行ログ", "Runtime Logs", "运行日志", "執行日誌", "실행 로그", "Laufzeitprotokoll", "Journal d'exécution", "Registro de ejecución"],

    // 環境設定ダイアログ
    "set.title" => ["⚙ 環境設定 (setting.txt)", "⚙ Settings (setting.txt)", "⚙ 偏好设置 (setting.txt)", "⚙ 環境設定 (setting.txt)", "⚙ 환경 설정 (setting.txt)", "⚙ Einstellungen (setting.txt)", "⚙ Paramètres (setting.txt)", "⚙ Ajustes (setting.txt)"],
    "set.tab_appearance" => ["言語・外観・配線色", "Language / Theme / Colors", "语言/外观/颜色", "語言/外觀/顏色", "언어/테마/색상", "Sprache/Design/Farben", "Langue/Thème/Couleurs", "Idioma/Tema/Colores"],
    "set.tab_editing" => ["編集・配線太さ・保存", "Editing / Wire Width / Save", "编辑/线宽/保存", "編輯/線寬/儲存", "편집/선 굵기/저장", "Bearbeitung/Breite/Speich.", "Édition/Largeur/Sauv.", "Edición/Grosor/Guardar"],
    "set.tab_keys" => ["キーボード操作", "Keybindings", "快捷键设置", "快捷鍵設定", "단축키 설정", "Tastenkürzel", "Raccourcis", "Teclas"],
    "set.tab_paths" => ["パス管理", "Paths", "路径管理", "路徑管理", "경로 관리", "Pfade", "Chemins", "Rutas"],
    "set.language" => ["表示言語 (Language):", "Language:", "界面语言 (Language):", "介面語言 (Language):", "표시 언어 (Language):", "Sprache (Language):", "Langue (Language):", "Idioma (Language):"],
    "set.language_note" => ["※ 日本語・英語以外の翻訳は自動生成を含み，不自然な表現がある場合があります．", "Note: Translations other than Japanese/English may contain inaccuracies.", "注：除日语和英语外，其他语言的翻译可能存在不准确之处。", "註：除日語與英語外，其他語言的翻譯可能存在不準確之處。", "※ 일본어/영어 외의 번역에는 부자연스러운 표현이 포함될 수 있습니다.", "Hinweis: Übersetzungen außer Japanisch/Englisch können Ungenauigkeiten enthalten.", "Remarque : Les traductions hors japonais/anglais peuvent contenir des imprécisions.", "Nota: Las traducciones fuera de japonés/inglés pueden contener imprecisiones."],
    "set.theme" => ["UIテーマ:", "UI Theme:", "界面主题:", "介面主題:", "UI 테마:", "Design:", "Thème:", "Tema:"],
    "set.theme_dark" => ["ダークテーマ", "Dark Theme", "深色主题", "深色主題", "다크 테마", "Dunkel", "Sombre", "Oscuro"],
    "set.theme_light" => ["ライトテーマ", "Light Theme", "浅色主题", "淺色主題", "라이트 테마", "Hell", "Clair", "Claro"],
    "set.wire_colors_title" => ["配線色設定（表裏 × 3種類 ＝ 計6種）", "Wire Colors (Top / Bottom × 3 Types)", "走线颜色设置（顶面/底面 × 3种）", "走線顏色設定（頂面/底面 × 3種）", "배선 색상 설정 (앞/뒷면 × 3종)", "Drahtfarben (Oben/Unten × 3 Arten)", "Couleurs des fils (Dessus/Dessous × 3)", "Colores de cables (Sup./Inf. × 3)"],
    "set.highlight_colors_title" => ["ハイライト・警告配色", "Highlight & Warning Colors", "高亮与警告颜色", "高亮與警告顏色", "하이라이트 및 경고 색상", "Hervorhebungs- & Warnfarben", "Couleurs de surbrillance & alertes", "Colores de resaltado y aviso"],
    "set.reset_colors" => ["配色を初期値に戻す", "Reset Colors to Default", "恢复默认配色", "恢復預設配色", "색상 기본값 복원", "Farben zurücksetzen", "Réinitialiser couleurs", "Restablecer colores"],
    "set.default_wire_width" => ["デフォルト配線太さ (mm):", "Default Wire Width (mm):", "默认走线宽度 (mm):", "預設走線寬度 (mm):", "기본 배선 굵기 (mm):", "Standard-Drahtbreite (mm):", "Largeur de fil par défaut (mm):", "Grosor de cable por defecto (mm):"],
    "set.default_angle" => ["デフォルト配線角度:", "Default Wire Angle:", "默认走线角度:", "預設走線角度:", "기본 배선 각도:", "Standard-Drahtwinkel:", "Angle de fil par défaut:", "Ángulo de cable por defecto:"],
    "set.autosave_interval" => ["自動バックアップ間隔 (秒):", "Autosave Interval (sec):", "自动备份间隔 (秒):", "自動備份間隔 (秒):", "자동 백업 간격 (초):", "Autosave-Intervall (Sek.):", "Intervalle sauvegarde auto (s):", "Intervalo autoguardado (seg):"],
    "set.save_close" => ["保存して閉じる", "Save & Close", "保存并关闭", "儲存並關閉", "저장 후 닫기", "Speichern & Schließen", "Enregistrer & fermer", "Guardar y cerrar"],
    "set.reset_keys" => ["KiCadベース初期値に戻す", "Reset to KiCad Defaults", "恢复 KiCad 默认快捷键", "恢復 KiCad 預設快捷鍵", "KiCad 기본값으로 복원", "Auf KiCad-Standard zurücksetzen", "Réinitialiser (défauts KiCad)", "Restablecer valores KiCad"],
    "set.open_root" => ["基準ルートをエクスプローラで開く", "Open Root Folder in Explorer", "在资源管理器中打开根目录", "在檔案總管中開啟根目錄", "탐색기에서 기준 루트 열기", "Stammordner öffnen", "Ouvrir le dossier racine", "Abrir carpeta raíz"],

    // 出力ダイアログ (2D / 3D / BOM)
    "exp.title" => ["出力（2D画像 / 実寸PDF / 3Dモデル / BOM）", "Export (2D Image / 1:1 PDF / 3D Model / BOM)", "导出（2D图像 / 1:1 PDF / 3D模型 / BOM）", "匯出（2D影像 / 1:1 PDF / 3D模型 / BOM）", "내보내기 (2D 이미지 / 1:1 PDF / 3D 모델 / BOM)", "Exportieren (2D / 1:1 PDF / 3D-Modell / BOM)", "Exporter (Image 2D / PDF 1:1 / Modèle 3D / BOM)", "Exportar (Imagen 2D / PDF 1:1 / Modelo 3D / BOM)"],
    "exp.tab_2d" => ["2D画像・実寸PDF・BOM", "2D Image / 1:1 PDF / BOM", "2D图像 / 1:1 PDF / BOM", "2D影像 / 1:1 PDF / BOM", "2D 이미지 / 1:1 PDF / BOM", "2D Bild / 1:1 PDF / BOM", "Image 2D / PDF 1:1 / BOM", "Imagen 2D / PDF 1:1 / BOM"],
    "exp.tab_3d" => ["🧊 3Dモデル出力 (GLB / OBJ / STL / WRL)", "🧊 3D Model Export (GLB / OBJ / STL / WRL)", "🧊 3D模型导出 (GLB / OBJ / STL / WRL)", "🧊 3D模型匯出 (GLB / OBJ / STL / WRL)", "🧊 3D 모델 출력 (GLB / OBJ / STL / WRL)", "🧊 3D-Modell-Export (GLB/OBJ/STL/WRL)", "🧊 Export Modèle 3D (GLB/OBJ/STL/WRL)", "🧊 Exportar Modelo 3D (GLB/OBJ/STL/WRL)"],
    "exp.side" => ["出力基準面:", "View Side:", "输出基准面:", "輸出基準面:", "출력 기준면:", "Ansichtsseite:", "Face de vue:", "Cara de vista:"],
    "exp.both_sides" => ["表面と裏面", "Top & Bottom", "顶面与底面", "頂面與底面", "앞면과 뒷면", "Ober- & Unterseite", "Dessus & Dessous", "Superior e Inferior"],
    "exp.flip_edge_title" => ["表裏の配置・裏面の向き:", "Dual-Side Layout & Bottom Orientation:", "正反面布局与底面方向:", "正反面配置與底面方向:", "앞/뒷면 배치 및 뒷면 방향:", "Zweiseitiges Layout & Unterseite:", "Disposition & orientation dessous :", "Diseño y orientación inferior:"],
    "exp.presets" => ["クイックプリセット:", "Quick Presets:", "快速预设:", "快速預設:", "빠른 프리셋:", "Schnellauswahl:", "Préréglages :", "Preajustes:"],
    "exp.preset_right" => ["右辺軸", "Right Axis", "右边轴", "右邊軸", "오른쪽 축", "Rechts-Achse", "Axe droit", "Eje derecho"],
    "exp.preset_left" => ["左辺軸", "Left Axis", "左边轴", "左邊軸", "왼쪽 축", "Links-Achse", "Axe gauche", "Eje izquierdo"],
    "exp.preset_bottom" => ["下辺軸", "Bottom Axis", "下边轴", "下邊軸", "아래쪽 축", "Unten-Achse", "Axe bas", "Eje inferior"],
    "exp.preset_top" => ["上辺軸", "Top Axis", "上边轴", "上邊軸", "위쪽 축", "Oben-Achse", "Axe haut", "Eje superior"],
    "exp.preset_lr_same" => ["横・左上一致", "H · Same TL", "横·左上对齐", "橫·左上對齊", "가로·좌상일치", "H · Gleich", "H · Même HG", "H · Igual SI"],
    "exp.preset_tb_same" => ["縦・左上一致", "V · Same TL", "纵·左上对齐", "縱·左上對齊", "세로·좌상일치", "V · Gleich", "V · Même HG", "V · Igual SI"],
    "exp.preset_lr_180" => ["横・180°反転", "H · 180°", "横·180°翻转", "橫·180°翻轉", "가로·180°", "H · 180°", "H · 180°", "H · 180°"],
    "exp.preset_tb_180" => ["縦・180°反転", "V · 180°", "纵·180°翻转", "縱·180°翻轉", "세로·180°", "V · 180°", "V · 180°", "V · 180°"],
    "exp.dual_layout_title" => ["並べ方 (配置):", "Panel Arrangement:", "排列方式:", "排列方式:", "배치 방식:", "Anordnung:", "Disposition :", "Disposición:"],
    "exp.layout_lr" => ["横並び (左:表面 / 右:裏面)", "Horizontal (Left: Top / Right: Bottom)", "横向 (左:顶面 / 右:底面)", "橫向 (左:頂面 / 右:底面)", "가로 (좌:앞면 / 우:뒷면)", "Horizontal (Links: Oben / Rechts: Unten)", "Horizontal (G: Dessus / D: Dessous)", "Horizontal (Izq: Sup / Der: Inf)"],
    "exp.layout_rl" => ["横並び (左:裏面 / 右:表面)", "Horizontal (Left: Bottom / Right: Top)", "横向 (左:底面 / 右:顶面)", "橫向 (左:底面 / 右:頂面)", "가로 (좌:뒷면 / 우:앞면)", "Horizontal (Links: Unten / Rechts: Oben)", "Horizontal (G: Dessous / D: Dessus)", "Horizontal (Izq: Inf / Der: Sup)"],
    "exp.layout_tb" => ["縦並び (上:表面 / 下:裏面)", "Vertical (Top: Top / Bottom: Bottom)", "纵向 (上:顶面 / 下:底面)", "縱向 (上:頂面 / 下:底面)", "세로 (상:앞면 / 하:뒷면)", "Vertikal (Oben: Oben / Unten: Unten)", "Vertical (Haut: Dessus / Bas: Dessous)", "Vertical (Arr: Sup / Abj: Inf)"],
    "exp.layout_bt" => ["縦並び (上:裏面 / 下:表面)", "Vertical (Top: Bottom / Bottom: Top)", "纵向 (上:底面 / 下:顶面)", "縱向 (上:底面 / 下:頂面)", "세로 (상:뒷면 / 하:앞면)", "Vertikal (Oben: Unten / Unten: Oben)", "Vertical (Haut: Dessous / Bas: Dessus)", "Vertical (Arr: Inf / Abj: Sup)"],
    "exp.bottom_flip_title" => ["裏面の向き (基準角 A1 の位置):", "Bottom Orientation (Corner A1):", "底面方向 (基准角 A1 位置):", "底面方向 (基準角 A1 位置):", "뒷면 방향 (기준 모서리 A1):", "Ausrichtung Unterseite (Ecke A1):", "Orientation dessous (Coin A1) :", "Orientación inferior (Esquina A1):"],
    "exp.bflip_none" => ["反転なし (表と同じ・左上→左上)", "No Mirror (Same as Top: TL → TL)", "不翻转 (与顶面同向·左上→左上)", "不翻轉 (與頂面同向·左上→左上)", "반전 없음 (앞면과 동일·좌상→좌상)", "Nicht gespiegelt (wie Oben: OL → OL)", "Sans miroir (identique : HG → HG)", "Sin espejo (igual que Sup: SI → SI)"],
    "exp.bflip_h" => ["左右反転 (左右辺軸・左上→右上)", "Mirror H (Left/Right Flip: TL → TR)", "水平镜像 (左右边翻转·左上→右上)", "水平鏡像 (左右邊翻轉·左上→右上)", "좌우 반전 (좌우 변 축·좌상→우상)", "Horizontal spiegeln (OL → OR)", "Miroir horizontal (HG → HD)", "Espejo horizontal (SI → SD)"],
    "exp.bflip_v" => ["上下反転 (上下辺軸・左上→左下)", "Mirror V (Top/Bottom Flip: TL → BL)", "垂直镜像 (上下边翻转·左上→左下)", "垂直鏡像 (上下邊翻轉·左上→左下)", "상하 반전 (상하 변 축·좌상→좌하)", "Vertikal spiegeln (OL → UL)", "Miroir vertical (HG → BG)", "Espejo vertical (SI → II)"],
    "exp.bflip_180" => ["180°反転 (左右＋上下反転・左上→右下)", "180° Flip (H+V Mirror: TL → BR)", "180°旋转 (水平+垂直翻转·左上→右下)", "180°旋轉 (水平+垂直翻轉·左上→右下)", "180° 반전 (좌우+상하 반전·좌상→우하)", "180° gedreht (H+V Spiegel: OL → UR)", "Rotation 180° (miroir H+V : HG → BD)", "Giro 180° (espejo H+V: SI → ID)"],
    "exp.preview_fold" => ["物理折り返し軸", "Physical Fold Axis", "物理翻转轴", "物理翻轉軸", "물리 접기 축", "Faltachse", "Axe de pliage", "Eje de pliegue"],
    "exp.preview_same" => ["表裏とも左上基準", "Same TL Origin", "正反左上对齐", "正反左上對齊", "앞/뒤 좌상 일치", "Gleicher Ursprung", "Origine HG identique", "Mismo origen SI"],
    "exp.preview_180" => ["裏面 180° 反転", "Bottom 180°", "底面 180° 翻转", "底面 180° 翻轉", "뒷면 180° 반전", "Unten 180°", "Dessous 180°", "Inferior 180°"],
    "exp.preview_custom" => ["カスタム向き", "Custom Mirror", "自定义方向", "自訂方向", "사용자 지정", "Benutzerdef.", "Personnalisé", "Personalizado"],
    "exp.single_orient_title" => ["出力面の向き・反転:", "Orientation / Mirror:", "输出面方向与镜像:", "輸出面方向與鏡像:", "출력면 방향 / 반전:", "Ausrichtung / Spiegelung:", "Orientation / Miroir :", "Orientación / Espejo:"],
    "exp.flip_right" => ["右辺を軸 (左:表 / 右:裏・左右反転)", "Right Edge (Left: Top / Right: Bottom H-Mirror)", "右侧边轴 (左:顶面 / 右:底面水平镜像)", "右側邊軸 (左:頂面 / 右:底面水平鏡像)", "오른쪽 변 축 (좌:앞 / 우:뒤 좌우반전)", "Rechte Kante (Links: Oben / Rechts: Unten H-Spiegel)", "Bord droit (G: Dessus / D: Dessous miroir H)", "Borde derecho (Izq: Sup / Der: Inf espejo H)"],
    "exp.flip_left" => ["左辺を軸 (左:裏・左右反転 / 右:表)", "Left Edge (Left: Bottom H-Mirror / Right: Top)", "左侧边轴 (左:底面水平镜像 / 右:顶面)", "左側邊軸 (左:底面水平鏡像 / 右:頂面)", "왼쪽 변 축 (좌:뒤 좌우반전 / 우:앞)", "Linke Kante (Links: Unten H-Spiegel / Rechts: Oben)", "Bord gauche (G: Dessous miroir H / D: Dessus)", "Borde izquierdo (Izq: Inf espejo H / Der: Sup)"],
    "exp.flip_bottom" => ["下辺を軸 (上:表 / 下:裏・上下反転)", "Bottom Edge (Top: Top / Bottom: Bottom V-Mirror)", "下侧边轴 (上:顶面 / 下:底面垂直镜像)", "下側邊軸 (上:頂面 / 下:底面垂直鏡像)", "아래쪽 변 축 (상:앞 / 하:뒤 상하반전)", "Untere Kante (Oben: Oben / Unten: Unten V-Spiegel)", "Bord bas (Haut: Dessus / Bas: Dessous miroir V)", "Borde inferior (Arr: Sup / Abj: Inf espejo V)"],
    "exp.flip_top" => ["上辺を軸 (上:裏・上下反転 / 下:表)", "Top Edge (Top: Bottom V-Mirror / Bottom: Top)", "上侧边轴 (上:底面垂直镜像 / 下:顶面)", "上側邊軸 (上:底面垂直鏡像 / 下:頂面)", "위쪽 변 축 (상:뒤 상하반전 / 하:앞)", "Obere Kante (Oben: Unten V-Spiegel / Unten: Oben)", "Bord haut (Haut: Dessous miroir V / Bas: Dessus)", "Borde superior (Arr: Inf espejo V / Abj: Sup)"],
    "exp.panel_gap" => ["表裏の間隔 (mm):", "Panel Gap (mm):", "正反面间距 (mm):", "正反面間距 (mm):", "앞/뒤 간격 (mm):", "Abstand (mm):", "Espacement (mm):", "Separación (mm):"],
    "exp.show_opposite" => ["反対面を薄く透かして表示", "Show Opposite Side Translucent", "半透明显示另一面", "半透明顯示另一面", "반대면 반투명 표시", "Gegenseite durchscheinend anzeigen", "Afficher l'autre face en transparence", "Mostrar cara opuesta translúcida"],
    "exp.mirror" => ["左右ミラー反転（左右辺を軸に裏返し）", "Mirror Horizontally (Flip Left/Right Edge)", "水平镜像翻转（左右边轴翻转）", "水平鏡像翻轉（左右邊軸翻轉）", "좌우 미러 반전 (좌우 변 축)", "Horizontal spiegeln (Lötseite)", "Miroir horizontal (Vue soudure)", "Espejo horizontal (Soldadura)"],
    "exp.mirror_v" => ["上下ミラー反転（上下辺を軸に裏返し）", "Mirror Vertically (Flip Top/Bottom Edge)", "垂直镜像翻转（上下边轴翻转）", "垂直鏡像翻轉（上下邊軸翻轉）", "상하 미러 반전 (상하 변 축)", "Vertikal spiegeln (Obere/Untere Kante)", "Miroir vertical (Axe haut/bas)", "Espejo vertical (Eje superior/inferior)"],
    "exp.show_wires" => ["配線を表示", "Show Wires", "显示走线", "顯示走線", "배선 표시", "Drähte anzeigen", "Afficher les fils", "Mostrar cables"],
    "exp.show_comps" => ["部品を表示", "Show Components", "显示元件", "顯示元件", "부품 표시", "Bauteile anzeigen", "Afficher les composants", "Mostrar componentes"],
    "exp.show_labels" => ["参照記号・定数ラベルを表示", "Show Ref / Value Labels", "显示位号与数值标签", "顯示位號與數值標籤", "참조 기호/값 라벨 표시", "Beschriftungen anzeigen", "Afficher les étiquettes", "Mostrar etiquetas"],
    "exp.show_rulers" => ["座標ルーラーを表示", "Show Coordinate Rulers", "显示坐标标尺", "顯示座標尺規", "좌표 눈금자 표시", "Lineale anzeigen", "Afficher les règles", "Mostrar reglas"],
    "exp.white_bg" => ["白背景で出力（印刷向け）", "White Background (Print Friendly)", "白色背景输出（适合打印）", "白色背景輸出（適合列印）", "흰색 배경으로 출력 (인쇄용)", "Weißer Hintergrund (Druck)", "Fond blanc (Impression)", "Fondo blanco (Impresión)"],
    "exp.pdf_a4" => ["PDF: A4中央に実寸(1:1)配置", "PDF: Center 1:1 Scale on A4", "PDF: A4纸居中1:1原尺寸", "PDF: A4紙置中1:1原尺寸", "PDF: A4 중앙에 실물 크기(1:1) 배치", "PDF: 1:1 Maßstab auf A4 zentriert", "PDF : Échelle 1:1 centrée sur A4", "PDF: Escala 1:1 centrada en A4"],
    "exp.dpi" => ["PNG解像度 (DPI):", "PNG Resolution (DPI):", "PNG分辨率 (DPI):", "PNG解析度 (DPI):", "PNG 해상도 (DPI):", "PNG-Auflösung (DPI):", "Résolution PNG (DPI):", "Resolución PNG (DPI):"],
    "exp.btn_png" => ["PNG画像出力...", "Export PNG...", "导出 PNG...", "匯出 PNG...", "PNG 출력...", "PNG exportieren...", "Exporter PNG...", "Exportar PNG..."],
    "exp.btn_svg" => ["SVGベクタ出力...", "Export SVG...", "导出 SVG...", "匯出 SVG...", "SVG 출력...", "SVG exportieren...", "Exporter SVG...", "Exportar SVG..."],
    "exp.btn_pdf" => ["実寸(1:1) PDF出力...", "Export 1:1 PDF...", "导出 1:1 PDF...", "匯出 1:1 PDF...", "실물(1:1) PDF 출력...", "1:1 PDF exportieren...", "Exporter PDF 1:1...", "Exportar PDF 1:1..."],
    "exp.btn_clipboard" => ["クリップボードへコピー", "Copy to Clipboard", "复制到剪贴板", "複製到剪貼簿", "클립보드 복사", "In Zwischenablage", "Copier presse-papiers", "Copiar portapapeles"],
    "exp.btn_bom" => ["BOM (CSV) 出力...", "Export BOM (CSV)...", "导出 BOM (CSV)...", "匯出 BOM (CSV)...", "BOM (CSV) 출력...", "BOM (CSV) export...", "Exporter BOM (CSV)...", "Exportar BOM (CSV)..."],
    "exp3d.desc" => ["基板・銅箔ランド・電子部品・立体配線（各配線の個別太さを実寸反映）を3Dモデルとして出力します．", "Exports board, copper pads, components, and 3D wires (using each wire's individual width in mm).", "将电路板、焊盘、电子元件和立体走线（精确反映每条走线的独立线宽）导出为3D模型。", "將電路板、焊墊、電子元件與立體走線（精確反映每條走線的獨立線寬）匯出為3D模型。", "기판, 동박 랜드, 전자부품, 입체 배선(각 배선의 개별 굵기 실치수 반영)을 3D 모델로 내보냅니다.", "Exportiert Platine, Pads, Bauteile und 3D-Drähte (mit individueller Drahtbreite in mm).", "Exporte carte, pastilles, composants et fils 3D (avec la largeur exacte de chaque fil).", "Exporta placa, pads, componentes y cables 3D (con el grosor individual de cada cable)."],
    "exp3d.board_thickness" => ["基板厚み (mm):", "Board Thickness (mm):", "电路板厚度 (mm):", "電路板厚度 (mm):", "기판 두께 (mm):", "Platinendicke (mm):", "Épaisseur carte (mm):", "Grosor placa (mm):"],
    "exp3d.include_comps" => ["部品を3Dモデル化する", "Include 3D Components", "包含3D元件模型", "包含3D元件模型", "부품 3D 모델 포함", "3D-Bauteile einschließen", "Inclure composants 3D", "Incluir componentes 3D"],
    "exp3d.include_wires" => ["配線を3Dモデル化する（個別太さを厳密反映）", "Include 3D Wires (Exact Individual Width)", "包含3D走线模型（精确反映独立线宽）", "包含3D走線模型（精確反映獨立線寬）", "배선 3D 모델 포함 (개별 굵기 엄밀 반영)", "3D-Drähte einschließen (Exakte Breite)", "Inclure fils 3D (Largeur exacte)", "Incluir cables 3D (Grosor exacto)"],
    "exp3d.include_pads" => ["銅箔ランド・プリワイヤを含める", "Include Copper Pads & Prewires", "包含铜箔焊盘与预连线", "包含銅箔焊墊與預連線", "동박 랜드 및 프리와이어 포함", "Kupferpads & Vorverdrahtung", "Inclure pastilles & pistes", "Incluir pads y pistas"],
    "exp3d.include_solder" => ["半田フィレットを含める", "Include Solder Fillets", "包含焊点圆角", "包含焊點圓角", "납땜 필렛 포함", "Lötstellen (Fillets) einschließen", "Inclure congés de soudure", "Incluir soldaduras"],
    "exp3d.height_scale" => ["部品高さ倍率:", "Component Height Scale:", "元件高度比例:", "元件高度比例:", "부품 높이 배율:", "Bauteilhöhen-Faktor:", "Échelle hauteur:", "Escala de altura:"],
    "exp3d.btn_glb" => ["GLB 出力 (.glb / フルカラー推奨)", "Export GLB (.glb / Full Color)", "导出 GLB (.glb / 推荐全彩)", "匯出 GLB (.glb / 推薦全彩)", "GLB 내보내기 (.glb / 풀컬러 권장)", "GLB exportieren (.glb / Farbe)", "Exporter GLB (.glb / Couleur)", "Exportar GLB (.glb / Color)"],
    "exp3d.btn_obj" => ["OBJ+MTL 出力 (.obj / 色付きCAD)", "Export OBJ+MTL (.obj / Colored)", "导出 OBJ+MTL (.obj / 带材质)", "匯出 OBJ+MTL (.obj / 帶材質)", "OBJ+MTL 내보내기 (.obj / 색상 CAD)", "OBJ+MTL exportieren (.obj)", "Exporter OBJ+MTL (.obj)", "Exportar OBJ+MTL (.obj)"],
    "exp3d.btn_stl" => ["STL 出力 (.stl / 機械CAD・3Dプリント)", "Export Binary STL (.stl / MCAD)", "导出 STL (.stl / 机械CAD・3D打印)", "匯出 STL (.stl / 機械CAD・3D列印)", "STL 내보내기 (.stl / 기구CAD・3D프린트)", "STL exportieren (.stl / MCAD)", "Exporter STL (.stl / CAO/3D)", "Exportar STL (.stl / CAD/3D)"],
    "exp3d.btn_wrl" => ["VRML 出力 (.wrl / KiCad互換)", "Export VRML (.wrl / KiCad)", "导出 VRML (.wrl / KiCad兼容)", "匯出 VRML (.wrl / KiCad相容)", "VRML 내보내기 (.wrl / KiCad 호환)", "VRML exportieren (.wrl / KiCad)", "Exporter VRML (.wrl / KiCad)", "Exportar VRML (.wrl / KiCad)"],

    // 3D ビューワ (KiCad Alt+3 相当)
    "view.open_3d_viewer" => ["🧊 3Dビューワを開く (Alt+3)", "🧊 Open 3D Viewer (Alt+3)", "🧊 打开 3D 视图器 (Alt+3)", "🧊 開啟 3D 檢視器 (Alt+3)", "🧊 3D 뷰어 열기 (Alt+3)", "🧊 3D-Betrachter öffnen (Alt+3)", "🧊 Ouvrir la vue 3D (Alt+3)", "🧊 Abrir visor 3D (Alt+3)"],
    "tb.viewer_3d" => ["🧊 3Dビューワ", "🧊 3D Viewer", "🧊 3D视图", "🧊 3D檢視", "🧊 3D 뷰어", "🧊 3D-Ansicht", "🧊 Vue 3D", "🧊 Visor 3D"],
    "v3d.title" => ["🧊 NihiPerfCAD 3Dビューワ (Alt+3)", "🧊 NihiPerfCAD 3D Viewer (Alt+3)", "🧊 NihiPerfCAD 3D 视图器 (Alt+3)", "🧊 NihiPerfCAD 3D 檢視器 (Alt+3)", "🧊 NihiPerfCAD 3D 뷰어 (Alt+3)", "🧊 NihiPerfCAD 3D-Betrachter (Alt+3)", "🧊 NihiPerfCAD Vue 3D (Alt+3)", "🧊 NihiPerfCAD Visor 3D (Alt+3)"],
    "v3d.cam_top" => ["上面", "Top", "顶视", "頂視", "윗면", "Oben", "Dessus", "Superior"],
    "v3d.cam_bottom" => ["下面(裏)", "Bottom", "底视", "底視", "아랫면", "Unten", "Dessous", "Inferior"],
    "v3d.cam_front" => ["正面", "Front", "正视", "正視", "정면", "Vorne", "Face", "Frontal"],
    "v3d.cam_iso" => ["斜め(Iso)", "Iso", "等轴测", "等軸測", "등각", "Iso", "Iso", "Iso"],
    "v3d.cam_reset" => ["リセット", "Reset", "重置", "重設", "초기화", "Zurücksetzen", "Réinit.", "Reiniciar"],
    "v3d.help" => ["左ドラッグ:回転 / 右・中ドラッグ:パン / ホイール:ズーム", "Left-drag: Orbit / Right or Mid-drag: Pan / Wheel: Zoom", "左键拖动:旋转 / 右中键拖动:平移 / 滚轮:缩放", "左鍵拖曳:旋轉 / 右中鍵拖曳:平移 / 滾輪:縮放", "왼쪽 드래그:회전 / 우·중 드래그:이동 / 휠:확대·축소", "Links: Drehen / Rechts·Mitte: Schieben / Rad: Zoom", "Clic G: Pivoter / D·M: Pan / Molette: Zoom", "Izq: Rotar / Der·Med: Mover / Rueda: Zoom"],
    "v3d.thickness" => ["板厚:", "Thick:", "板厚:", "板厚:", "두께:", "Dicke:", "Épais.:", "Grosor:"],
    "v3d.export_label" => ["出力:", "Export:", "导出:", "匯出:", "출력:", "Export:", "Exp.:", "Exp.:"],

    // ライブラリエディタ共通
    "libed.title" => ["NihiPerfCAD 部品ライブラリエディタ", "NihiPerfCAD Component Library Editor", "NihiPerfCAD 元件库编辑器", "NihiPerfCAD 元件庫編輯器", "NihiPerfCAD 부품 라이브러리 편집기", "NihiPerfCAD Bauteil-Editor", "NihiPerfCAD Éditeur de composants", "NihiPerfCAD Editor de componentes"],
    "libed.registered_parts" => ["登録済み部品ライブラリ", "Registered Components", "已注册元件库", "已註冊元件庫", "등록된 부품 라이브러리", "Registrierte Bauteile", "Composants enregistrés", "Componentes registrados"],
    "libed.tab_meta" => ["部品情報", "Metadata", "元件信息", "元件資訊", "부품 정보", "Metadaten", "Infos", "Metadatos"],
    "libed.tab_inspector" => ["ピン・図形", "Pins / Shapes", "引脚/图形", "腳位/圖形", "핀/도형", "Pins/Formen", "Broches/Formes", "Pines/Formas"],
    "libed.save_register" => ["💾 保存・登録 (Ctrl+S)", "💾 Save & Register (Ctrl+S)", "💾 保存并注册 (Ctrl+S)", "💾 儲存並註冊 (Ctrl+S)", "💾 저장/등록 (Ctrl+S)", "💾 Speichern (Ctrl+S)", "💾 Enregistrer (Ctrl+S)", "💾 Guardar (Ctrl+S)"],
    "libed.template" => ["📐 テンプレート", "📐 Template", "📐 模板", "📐 範本", "📐 템플릿", "📐 Vorlage", "📐 Modèle", "📐 Plantilla"],
    "libed.kicad_import" => ["📥 KiCad取込", "📥 KiCad Import", "📥 导入KiCad", "📥 匯入KiCad", "📥 KiCad 가져오기", "📥 KiCad Import", "📥 Import KiCad", "📥 Importar KiCad"],
    "libed.grid" => ["グリッド:", "Grid:", "网格:", "格線:", "그리드:", "Raster:", "Grille:", "Rejilla:"],
    "libed.name_en_hint" => ["基本表示名 (英語推奨・日本語も可):", "Base Name (English recommended; JP OK):", "基本名称 (推荐英文，也可用中文/日文):", "基本名稱 (推薦英文，也可用中文/日文):", "기본 이름 (영문 권장, 한국어/일본어 가능):", "Basisname (Englisch empfohlen):", "Nom de base (Anglais recommandé):", "Nombre base (Inglés recomendado):"],
    "libed.name_ja_opt" => ["日本語表示名 (任意):", "Japanese Name (optional):", "日语显示名 (可选):", "日語顯示名 (可選):", "일본어 표시명 (선택):", "Japanischer Name (optional):", "Nom japonais (optionnel):", "Nombre japonés (opcional):"],

    // 未保存変更の確認ダイアログ
    "unsaved.title" => ["⚠ 未保存の変更があります", "⚠ Unsaved Changes", "⚠ 有未保存的更改", "⚠ 有未儲存的變更", "⚠ 저장되지 않은 변경 사항", "⚠ Ungespeicherte Änderungen", "⚠ Modifications non enregistrées", "⚠ Cambios sin guardar"],
    "unsaved.msg_close" => ["現在の変更はまだ保存されていません．終了する前に保存しますか？", "You have unsaved changes. Do you want to save before closing?", "当前更改尚未保存，退出前是否保存？", "目前的變更尚未儲存，結束前是否儲存？", "저장되지 않은 변경 사항이 있습니다. 종료하기 전에 저장하시겠습니까?", "Es gibt ungespeicherte Änderungen. Vor dem Schließen speichern?", "Vous avez des modifications non enregistrées. Enregistrer avant de quitter ?", "Hay cambios sin guardar. ¿Desea guardar antes de cerrar?"],
    "unsaved.msg_continue" => ["現在の変更はまだ保存されていません．続行する前に保存しますか？", "You have unsaved changes. Do you want to save before continuing?", "当前更改尚未保存，继续前是否保存？", "目前的變更尚未儲存，繼續前是否儲存？", "저장되지 않은 변경 사항이 있습니다. 계속하기 전에 저장하시겠습니까?", "Es gibt ungespeicherte Änderungen. Vor dem Fortfahren speichern?", "Vous avez des modifications non enregistrées. Enregistrer avant de continuer ?", "Hay cambios sin guardar. ¿Desea guardar antes de continuar?"],
    "unsaved.save_close" => ["💾 保存して終了", "💾 Save & Close", "💾 保存并退出", "💾 儲存並結束", "💾 저장 후 종료", "💾 Speichern & Beenden", "💾 Enregistrer et quitter", "💾 Guardar y cerrar"],
    "unsaved.save_continue" => ["💾 保存して続行", "💾 Save & Continue", "💾 保存并继续", "💾 儲存並繼續", "💾 저장 후 계속", "💾 Speichern & Fortfahren", "💾 Enregistrer et continuer", "💾 Guardar y continuar"],
    "unsaved.dont_save" => ["保存しない", "Don't Save", "不保存", "不儲存", "저장 안 함", "Nicht speichern", "Ne pas enregistrer", "No guardar"],
    "unsaved.cancel" => ["キャンセル", "Cancel", "取消", "取消", "취소", "Abbrechen", "Annuler", "Cancelar"],

    // 部品変更・長押し選択・配線部分削除 (Issue #4, #6, #8)
    "ctx.change_component" => ["🔄 部品を変更する...", "🔄 Change Component...", "🔄 更换元件...", "🔄 更換元件...", "🔄 부품 변경...", "🔄 Bauteil ändern...", "🔄 Changer de composant...", "🔄 Cambiar componente..."],
    "ctx.delete_wire_segment" => ["✂ この区間だけ削除", "✂ Delete This Segment Only", "✂ 仅删除此线段", "✂ 僅刪除此線段", "✂ 이 구간만 삭제", "✂ Nur dieses Segment löschen", "✂ Supprimer ce segment", "✂ Eliminar solo este segmento"],
    "ctx.delete_wire_vertex" => ["頂点を削除（直線化）", "Remove Vertex (Straighten)", "删除此顶点（拉直）", "刪除此頂點（拉直）", "꼭짓점 삭제 (직선화)", "Knotenpunkt entfernen", "Supprimer le sommet", "Eliminar vértice"],
    "dlg.change_comp_title" => ["🔄 部品を変更する", "🔄 Change Component", "🔄 更换元件", "🔄 更換元件", "🔄 부품 변경", "🔄 Bauteil ändern", "🔄 Changer de composant", "🔄 Cambiar componente"],
    "dlg.change_comp_apply" => ["この部品へ変更", "Replace Component", "替换为该元件", "替換為此元件", "이 부품으로 변경", "Bauteil ersetzen", "Remplacer", "Reemplazar"],
    "dlg.change_comp_keep_value" => ["現在の定数 (Value) を維持する", "Keep current Value", "保留当前参数值 (Value)", "保留目前數值 (Value)", "현재 값(Value) 유지", "Aktuellen Wert beibehalten", "Conserver la valeur", "Mantener valor actual"],
    "dlg.select_other_title" => ["重なりオブジェクトを選択", "Select Object", "选择重叠对象", "選擇重疊物件", "겹친 개체 선택", "Objekt auswählen", "Sélectionner un objet", "Seleccionar objeto"],
}

/// 標準カテゴリ名（英語ベース／日本語表記の両方）を選択中言語へ翻訳する．
/// ユーザー独自のカスタムカテゴリ名はそのまま返す．
pub fn translate_category(lang: Language, raw: &str) -> String {
    let key = raw.trim();
    let canonical = match key {
        "Resistors" | "抵抗" => Some("cat.resistors"),
        "Capacitors" | "コンデンサ" => Some("cat.capacitors"),
        "Diodes & LEDs" | "ダイオード・LED" => Some("cat.diodes"),
        "Inductors" | "コイル・その他" | "コイル・インダクタ" => {
            Some("cat.inductors")
        }
        "Transistors & FETs" | "トランジスタ・FET" => Some("cat.transistors"),
        "ICs & Sockets" | "IC・ソケット" => Some("cat.ics"),
        "Connectors & Headers" | "コネクタ・端子" => Some("cat.connectors"),
        "Switches & Relays" | "スイッチ・リレー" => Some("cat.switches"),
        "Power & DC-DC" | "電源・DC/DC" => Some("cat.power"),
        "Modules & Dev Boards" | "モジュール・開発ボード" => Some("cat.modules"),
        "KiCad Import" | "KiCadインポート" => Some("cat.kicad"),
        "Custom" | "カスタム" => Some("cat.custom"),
        "Other" | "その他" => Some("cat.other"),
        _ => None,
    };
    let Some(c) = canonical else {
        return key.to_string();
    };
    let translated = match (c, lang) {
        ("cat.resistors", Language::Ja) => "抵抗",
        ("cat.resistors", Language::En) => "Resistors",
        ("cat.resistors", Language::ZhCn) => "电阻",
        ("cat.resistors", Language::ZhTw) => "電阻",
        ("cat.resistors", Language::Ko) => "저항",
        ("cat.resistors", Language::De) => "Widerstände",
        ("cat.resistors", Language::Fr) => "Résistances",
        ("cat.resistors", Language::Es) => "Resistencias",

        ("cat.capacitors", Language::Ja) => "コンデンサ",
        ("cat.capacitors", Language::En) => "Capacitors",
        ("cat.capacitors", Language::ZhCn) => "电容",
        ("cat.capacitors", Language::ZhTw) => "電容",
        ("cat.capacitors", Language::Ko) => "커패시터",
        ("cat.capacitors", Language::De) => "Kondensatoren",
        ("cat.capacitors", Language::Fr) => "Condensateurs",
        ("cat.capacitors", Language::Es) => "Condensadores",

        ("cat.diodes", Language::Ja) => "ダイオード・LED",
        ("cat.diodes", Language::En) => "Diodes & LEDs",
        ("cat.diodes", Language::ZhCn) => "二极管与LED",
        ("cat.diodes", Language::ZhTw) => "二極體與LED",
        ("cat.diodes", Language::Ko) => "다이오드·LED",
        ("cat.diodes", Language::De) => "Dioden & LEDs",
        ("cat.diodes", Language::Fr) => "Diodes & LED",
        ("cat.diodes", Language::Es) => "Diodos y LED",

        ("cat.inductors", Language::Ja) => "コイル・インダクタ",
        ("cat.inductors", Language::En) => "Inductors",
        ("cat.inductors", Language::ZhCn) => "电感",
        ("cat.inductors", Language::ZhTw) => "電感",
        ("cat.inductors", Language::Ko) => "인덕터",
        ("cat.inductors", Language::De) => "Induktivitäten",
        ("cat.inductors", Language::Fr) => "Inductances",
        ("cat.inductors", Language::Es) => "Inductores",

        ("cat.transistors", Language::Ja) => "トランジスタ・FET",
        ("cat.transistors", Language::En) => "Transistors & FETs",
        ("cat.transistors", Language::ZhCn) => "晶体管与FET",
        ("cat.transistors", Language::ZhTw) => "電晶體與FET",
        ("cat.transistors", Language::Ko) => "트랜지스터·FET",
        ("cat.transistors", Language::De) => "Transistoren & FETs",
        ("cat.transistors", Language::Fr) => "Transistors & FET",
        ("cat.transistors", Language::Es) => "Transistores y FET",

        ("cat.ics", Language::Ja) => "IC・ソケット",
        ("cat.ics", Language::En) => "ICs & Sockets",
        ("cat.ics", Language::ZhCn) => "IC与插座",
        ("cat.ics", Language::ZhTw) => "IC與插座",
        ("cat.ics", Language::Ko) => "IC·소켓",
        ("cat.ics", Language::De) => "ICs & Sockel",
        ("cat.ics", Language::Fr) => "CI & Supports",
        ("cat.ics", Language::Es) => "CI y Zócalos",

        ("cat.connectors", Language::Ja) => "コネクタ・端子",
        ("cat.connectors", Language::En) => "Connectors & Headers",
        ("cat.connectors", Language::ZhCn) => "连接器与排针",
        ("cat.connectors", Language::ZhTw) => "連接器與排針",
        ("cat.connectors", Language::Ko) => "커넥터·단자",
        ("cat.connectors", Language::De) => "Steckverbinder",
        ("cat.connectors", Language::Fr) => "Connecteurs",
        ("cat.connectors", Language::Es) => "Conectores",

        ("cat.switches", Language::Ja) => "スイッチ・リレー",
        ("cat.switches", Language::En) => "Switches & Relays",
        ("cat.switches", Language::ZhCn) => "开关与继电器",
        ("cat.switches", Language::ZhTw) => "開關與繼電器",
        ("cat.switches", Language::Ko) => "스위치·릴레이",
        ("cat.switches", Language::De) => "Schalter & Relais",
        ("cat.switches", Language::Fr) => "Interrupteurs & Relais",
        ("cat.switches", Language::Es) => "Interruptores y Relés",

        ("cat.power", Language::Ja) => "電源・DC/DC",
        ("cat.power", Language::En) => "Power & DC-DC",
        ("cat.power", Language::ZhCn) => "电源与DC-DC",
        ("cat.power", Language::ZhTw) => "電源與DC-DC",
        ("cat.power", Language::Ko) => "전원·DC-DC",
        ("cat.power", Language::De) => "Netzteile & DC-DC",
        ("cat.power", Language::Fr) => "Alimentation & DC-DC",
        ("cat.power", Language::Es) => "Energía y DC-DC",

        ("cat.modules", Language::Ja) => "モジュール・開発ボード",
        ("cat.modules", Language::En) => "Modules & Dev Boards",
        ("cat.modules", Language::ZhCn) => "模块与开发板",
        ("cat.modules", Language::ZhTw) => "模組與開發板",
        ("cat.modules", Language::Ko) => "모듈·개발보드",
        ("cat.modules", Language::De) => "Module & Dev-Boards",
        ("cat.modules", Language::Fr) => "Modules & Cartes",
        ("cat.modules", Language::Es) => "Módulos y Placas",

        ("cat.kicad", Language::Ja) => "KiCadインポート",
        ("cat.kicad", Language::En) => "KiCad Import",
        ("cat.kicad", Language::ZhCn) => "KiCad导入",
        ("cat.kicad", Language::ZhTw) => "KiCad匯入",
        ("cat.kicad", Language::Ko) => "KiCad 가져오기",
        ("cat.kicad", Language::De) => "KiCad-Import",
        ("cat.kicad", Language::Fr) => "Import KiCad",
        ("cat.kicad", Language::Es) => "Importación KiCad",

        ("cat.custom", Language::Ja) => "カスタム",
        ("cat.custom", Language::En) => "Custom",
        ("cat.custom", Language::ZhCn) => "自定义",
        ("cat.custom", Language::ZhTw) => "自訂",
        ("cat.custom", Language::Ko) => "사용자 정의",
        ("cat.custom", Language::De) => "Benutzerdefiniert",
        ("cat.custom", Language::Fr) => "Personnalisé",
        ("cat.custom", Language::Es) => "Personalizado",

        ("cat.other", Language::Ja) => "その他",
        ("cat.other", Language::En) => "Other",
        ("cat.other", Language::ZhCn) => "其他",
        ("cat.other", Language::ZhTw) => "其他",
        ("cat.other", Language::Ko) => "기타",
        ("cat.other", Language::De) => "Sonstiges",
        ("cat.other", Language::Fr) => "Autres",
        ("cat.other", Language::Es) => "Otros",

        _ => key,
    };
    translated.to_string()
}

/// Windows / macOS / Linux 各OSのシステムフォント候補を言語優先順で返す（マルチスクリプト混在表示対応）
pub fn system_font_candidates(lang: Language) -> Vec<(String, std::path::PathBuf)> {
    use std::path::PathBuf;

    let mut out: Vec<(String, PathBuf)> = Vec::new();
    let mut push_unique = |name: &str, path: PathBuf| {
        if path.exists() && !out.iter().any(|(_, p)| p == &path) {
            out.push((name.to_string(), path));
        }
    };

    #[cfg(target_os = "windows")]
    {
        let font_dir = std::env::var_os("WINDIR")
            .map(|w| PathBuf::from(w).join("Fonts"))
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows\Fonts"));
        let ordered: &[(&str, &str)] = match lang {
            Language::Ja => &[
                ("YuGothM", "YuGothM.ttc"),
                ("Meiryo", "meiryo.ttc"),
                ("MSYaHei", "msyh.ttc"),
                ("MSJhengHei", "msjh.ttc"),
                ("MalgunGothic", "malgun.ttf"),
                ("MSGothic", "msgothic.ttc"),
            ],
            Language::ZhCn => &[
                ("MSYaHei", "msyh.ttc"),
                ("SimHei", "simhei.ttf"),
                ("YuGothM", "YuGothM.ttc"),
                ("MSJhengHei", "msjh.ttc"),
                ("MalgunGothic", "malgun.ttf"),
            ],
            Language::ZhTw => &[
                ("MSJhengHei", "msjh.ttc"),
                ("MSYaHei", "msyh.ttc"),
                ("YuGothM", "YuGothM.ttc"),
                ("MalgunGothic", "malgun.ttf"),
            ],
            Language::Ko => &[
                ("MalgunGothic", "malgun.ttf"),
                ("YuGothM", "YuGothM.ttc"),
                ("MSYaHei", "msyh.ttc"),
                ("MSJhengHei", "msjh.ttc"),
            ],
            Language::En | Language::De | Language::Fr | Language::Es => &[
                ("SegoeUI", "segoeui.ttf"),
                ("YuGothM", "YuGothM.ttc"),
                ("MSYaHei", "msyh.ttc"),
                ("MSJhengHei", "msjh.ttc"),
                ("MalgunGothic", "malgun.ttf"),
            ],
        };
        for &(name, file) in ordered {
            push_unique(name, font_dir.join(file));
        }
    }

    #[cfg(target_os = "macos")]
    {
        let ja_fonts: &[(&str, &str)] = &[
            (
                "HiraginoKakuGothic",
                "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc",
            ),
            (
                "HiraginoSansGB",
                "/System/Library/Fonts/Hiragino Sans GB.ttc",
            ),
            (
                "HiraginoKakuW3",
                "/System/Library/Fonts/Hiragino Kaku Gothic ProN W3.otf",
            ),
        ];
        let zh_fonts: &[(&str, &str)] = &[
            ("PingFang", "/System/Library/Fonts/PingFang.ttc"),
            ("STHeitiMedium", "/System/Library/Fonts/STHeiti Medium.ttc"),
            ("STHeitiLight", "/System/Library/Fonts/STHeiti Light.ttc"),
        ];
        let ko_fonts: &[(&str, &str)] = &[(
            "AppleSDGothicNeo",
            "/System/Library/Fonts/AppleSDGothicNeo.ttc",
        )];
        let latin_fonts: &[(&str, &str)] = &[
            ("SFNS", "/System/Library/Fonts/SFNS.ttf"),
            ("HelveticaNeue", "/System/Library/Fonts/HelveticaNeue.ttc"),
            (
                "ArialUnicode",
                "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
            ),
        ];
        let groups: [&[(&str, &str)]; 4] = match lang {
            Language::Ja => [ja_fonts, zh_fonts, ko_fonts, latin_fonts],
            Language::ZhCn | Language::ZhTw => [zh_fonts, ja_fonts, ko_fonts, latin_fonts],
            Language::Ko => [ko_fonts, ja_fonts, zh_fonts, latin_fonts],
            Language::En | Language::De | Language::Fr | Language::Es => {
                [latin_fonts, ja_fonts, zh_fonts, ko_fonts]
            }
        };
        for grp in groups {
            for &(name, p) in grp {
                push_unique(name, PathBuf::from(p));
            }
        }
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let cjk_known: &[(&str, &str)] = match lang {
            Language::Ja => &[
                (
                    "NotoSansCJK",
                    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                ),
                (
                    "NotoSansCJK2",
                    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                ),
                (
                    "NotoSansCJK3",
                    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
                ),
                (
                    "NotoSansJP",
                    "/usr/share/fonts/truetype/noto/NotoSansJP-Regular.ttf",
                ),
                (
                    "IPAGothic",
                    "/usr/share/fonts/opentype/ipafont-gothic/ipagp.ttf",
                ),
                (
                    "IPAGothic2",
                    "/usr/share/fonts/truetype/ipafont-gothic/ipagp.ttf",
                ),
                (
                    "TakaoPGothic",
                    "/usr/share/fonts/truetype/takao-gothic/TakaoPGothic.ttf",
                ),
                (
                    "VLPGothic",
                    "/usr/share/fonts/truetype/vlgothic/VL-PGothic-Regular.ttf",
                ),
                (
                    "DejaVuSans",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                ),
            ],
            Language::ZhCn | Language::ZhTw => &[
                (
                    "NotoSansCJK",
                    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                ),
                (
                    "NotoSansCJK2",
                    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                ),
                (
                    "NotoSansCJK3",
                    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
                ),
                (
                    "WQYMicroHei",
                    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
                ),
                ("WQYZenHei", "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc"),
                (
                    "DejaVuSans",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                ),
            ],
            Language::Ko => &[
                (
                    "NotoSansCJK",
                    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                ),
                (
                    "NotoSansCJK2",
                    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                ),
                (
                    "NanumGothic",
                    "/usr/share/fonts/truetype/nanum/NanumGothic.ttf",
                ),
                (
                    "DejaVuSans",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                ),
            ],
            Language::En | Language::De | Language::Fr | Language::Es => &[
                (
                    "DejaVuSans",
                    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                ),
                (
                    "LiberationSans",
                    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                ),
                (
                    "NotoSansRegular",
                    "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                ),
                (
                    "NotoSansCJK",
                    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                ),
                (
                    "NotoSansCJK2",
                    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                ),
                (
                    "IPAGothic",
                    "/usr/share/fonts/opentype/ipafont-gothic/ipagp.ttf",
                ),
            ],
        };
        for &(name, p) in cjk_known {
            push_unique(name, PathBuf::from(p));
        }
        // フォールバック: 標準Linuxフォントディレクトリから Noto CJK / IPA / WQY / DejaVu を探索
        if out.is_empty() {
            let mut search_roots = vec![
                PathBuf::from("/usr/share/fonts"),
                PathBuf::from("/usr/local/share/fonts"),
            ];
            if let Some(home) = std::env::var_os("HOME") {
                search_roots.push(PathBuf::from(home).join(".local/share/fonts"));
            }
            let keywords = [
                "notosanscjk",
                "notosansjp",
                "ipag",
                "takao",
                "wqy",
                "nanum",
                "dejavusans.ttf",
                "liberationsans-regular.ttf",
            ];
            for sr in search_roots {
                scan_fonts_shallow(&sr, 0, &keywords, &mut out);
                if out.len() >= 4 {
                    break;
                }
            }
        }
    }

    out
}

#[cfg(all(unix, not(target_os = "macos")))]
fn scan_fonts_shallow(
    dir: &std::path::Path,
    depth: usize,
    keywords: &[&str],
    out: &mut Vec<(String, std::path::PathBuf)>,
) {
    if depth > 4 || out.len() >= 4 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_fonts_shallow(&path, depth + 1, keywords, out);
        } else if let Some(fname) = path.file_name().and_then(|n| n.to_str()) {
            let lower = fname.to_ascii_lowercase();
            if (lower.ends_with(".ttf") || lower.ends_with(".ttc") || lower.ends_with(".otf"))
                && keywords.iter().any(|k| lower.contains(k))
                && !out.iter().any(|(_, p)| p == &path)
            {
                let stem = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("SysFont")
                    .to_string();
                out.push((stem, path));
            }
        }
    }
}
