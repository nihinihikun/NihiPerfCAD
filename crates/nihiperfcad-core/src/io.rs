use crate::PROJECT_SCHEMA_VERSION;
use crate::config::atomic_write_text;
use crate::error::{AppError, AppResult};
use crate::library::LibraryManager;
use crate::model::Project;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// プロジェクト (.npass) を整形済みUTF-8 JSONとしてアトミック保存する
pub fn save_project(path: &Path, project: &Project) -> AppResult<()> {
    let mut to_save = project.clone();
    to_save.schema_version = PROJECT_SCHEMA_VERSION;
    let json = serde_json::to_string_pretty(&to_save).map_err(|e| {
        AppError::new(
            "PRJ_SER",
            "プロジェクトデータのシリアライズに失敗しました",
            e.to_string(),
        )
        .with_path(path)
    })?;
    atomic_write_text(path, &json)
}

/// プロジェクト (.npass) を読み込む（スキーマバージョン確認・後方互換対応）
pub fn load_project(path: &Path) -> AppResult<(Project, Option<String>)> {
    let raw = fs::read_to_string(path).map_err(|e| {
        AppError::io(
            "PRJ_READ",
            "プロジェクトファイル (.npass) の読み込みに失敗しました",
            path,
            &e,
        )
    })?;

    let mut project: Project = serde_json::from_str(&raw).map_err(|e| {
        AppError::new(
            "PRJ_PARSE",
            "プロジェクトファイル (.npass) の形式が不正です",
            e.to_string(),
        )
        .with_path(path)
        .with_hint("ファイルが破損していないか，NihiPerfCAD形式(.npass)であるか確認してください．")
    })?;

    let mut notice = None;
    if project.schema_version < PROJECT_SCHEMA_VERSION {
        project.schema_version = PROJECT_SCHEMA_VERSION;
        notice = Some(
            "旧バージョンのプロジェクトを最新スキーマへ自動マイグレーションしました．".to_string(),
        );
    } else if project.schema_version > PROJECT_SCHEMA_VERSION {
        notice = Some(format!(
            "新しいスキーマバージョン({})のプロジェクトを互換モードで読み込みました．",
            project.schema_version
        ));
    }

    // next_uid が既存UIDより小さくならないよう安全補正
    let max_uid = project
        .components
        .iter()
        .map(|c| c.uid)
        .chain(project.wires.iter().map(|w| w.uid))
        .chain(project.vias.iter().map(|v| v.uid))
        .chain(project.pattern_cuts.iter().map(|p| p.uid))
        .chain(project.texts.iter().map(|t| t.uid))
        .max()
        .unwrap_or(0);
    if project.next_uid <= max_uid {
        project.next_uid = max_uid + 1;
    }

    Ok((project, notice))
}

#[derive(Debug, Clone)]
pub struct BomRow {
    pub refs: Vec<String>,
    pub component_id: String,
    pub component_name: String,
    pub value: String,
    pub quantity: usize,
    pub notes: String,
}

/// BOM（部品表）を集計する
pub fn build_bom(project: &Project, library: &LibraryManager) -> Vec<BomRow> {
    let mut grouped: BTreeMap<(String, String, String), BomRow> = BTreeMap::new();
    for c in &project.components {
        let base_name = library
            .get_component(&c.component_id)
            .or(c.snapshot.as_ref())
            .map(|d| d.name.clone())
            .unwrap_or_else(|| c.component_id.clone());
        let name = match (c.param_rows, c.param_cols) {
            (Some(r), Some(cols)) => format!("{base_name} [{r}x{cols}]"),
            _ => base_name,
        };
        let key = (
            c.component_id.clone(),
            format!("{}|{:?}|{:?}", c.value, c.param_rows, c.param_cols),
            c.notes.clone(),
        );
        let entry = grouped.entry(key).or_insert_with(|| BomRow {
            refs: Vec::new(),
            component_id: c.component_id.clone(),
            component_name: name,
            value: c.value.clone(),
            quantity: 0,
            notes: c.notes.clone(),
        });
        entry.refs.push(c.ref_des.clone());
        entry.quantity += 1;
    }
    let mut rows: Vec<BomRow> = grouped.into_values().collect();
    for r in &mut rows {
        r.refs.sort();
    }
    rows.sort_by(|a, b| a.refs.first().cmp(&b.refs.first()));
    rows
}

/// BOM（部品表）を UTF-8 BOM付き CSV として出力する（Excel文字化け対策）
pub fn export_bom_csv(path: &Path, project: &Project, library: &LibraryManager) -> AppResult<()> {
    let rows = build_bom(project, library);
    let mut csv = String::from("\u{feff}参照記号,部品名,定数・型番,数量,ライブラリID,備考\r\n");
    for row in rows {
        csv.push_str(&format!(
            "{},{},{},{},{},{}\r\n",
            csv_escape(&row.refs.join(" ")),
            csv_escape(&row.component_name),
            csv_escape(&row.value),
            row.quantity,
            csv_escape(&row.component_id),
            csv_escape(&row.notes),
        ));
    }
    atomic_write_text(path, &csv)
}

fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}
