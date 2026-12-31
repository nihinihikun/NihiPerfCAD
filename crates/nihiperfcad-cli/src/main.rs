use nihiperfcad_core::agent_api::{
    AgentCommand, HeadlessSession, agent_api_schema_doc, parse_agent_commands_json,
};
use nihiperfcad_core::config::RootPaths;
use serde_json::json;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help" | "help") {
        print_usage();
        return ExitCode::SUCCESS;
    }

    if args[0] == "schema" {
        println!(
            "{}",
            serde_json::to_string_pretty(&agent_api_schema_doc()).unwrap_or_default()
        );
        return ExitCode::SUCCESS;
    }

    // 単体ライブラリ検証（directry.txt やインストール環境に依存せず CI 単体バイナリで動作）
    if args[0] == "validate-library" {
        return run_validate_library(&args[1..]);
    }

    // 基準ルートの解決 (directry.txt 優先，--root <dir> で明示上書き可)
    let mut root_override: Option<PathBuf> = None;
    let mut filtered_args = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--root" && i + 1 < args.len() {
            root_override = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else {
            filtered_args.push(args[i].clone());
            i += 1;
        }
    }

    if filtered_args.is_empty() {
        print_usage();
        return ExitCode::SUCCESS;
    }

    let roots = if let Some(r) = root_override {
        RootPaths::from_root(r)
    } else {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."));
        let cwd = std::env::current_dir().ok();
        match RootPaths::resolve_on_startup(&exe_dir, cwd.as_deref(), None) {
            Ok((rp, _)) => rp,
            Err(e) => {
                print_error_json(&e.to_copy_text(), &e.code);
                return ExitCode::FAILURE;
            }
        }
    };

    let mut session = match HeadlessSession::open(roots) {
        Ok(s) => s,
        Err(e) => {
            print_error_json(&e.to_copy_text(), &e.code);
            return ExitCode::FAILURE;
        }
    };

    match filtered_args[0].as_str() {
        "list-boards" => run_single(&mut session, AgentCommand::ListBoards),
        "list-components" => {
            let category = filtered_args.get(1).cloned();
            run_single(&mut session, AgentCommand::ListComponents { category })
        }
        "inspect" => {
            let Some(path) = filtered_args.get(1).cloned() else {
                print_error_json("プロジェクトファイルパスを指定してください", "CLI_ARG");
                return ExitCode::FAILURE;
            };
            if let Err(e) = session.execute_one(AgentCommand::LoadProject { path }) {
                print_error_json(&e.to_copy_text(), &e.code);
                return ExitCode::FAILURE;
            }
            run_single(&mut session, AgentCommand::InspectProject)
        }
        "drc" => {
            let Some(path) = filtered_args.get(1).cloned() else {
                print_error_json("プロジェクトファイルパスを指定してください", "CLI_ARG");
                return ExitCode::FAILURE;
            };
            if let Err(e) = session.execute_one(AgentCommand::LoadProject { path }) {
                print_error_json(&e.to_copy_text(), &e.code);
                return ExitCode::FAILURE;
            }
            match session.execute_one(AgentCommand::Analyze) {
                Ok((msg, data)) => {
                    let drc_errors = data
                        .as_ref()
                        .and_then(|d| d.get("drc_errors"))
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0);
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "ok": drc_errors == 0,
                            "message": msg,
                            "data": data,
                        }))
                        .unwrap_or_default()
                    );
                    if drc_errors > 0 {
                        ExitCode::from(2)
                    } else {
                        ExitCode::SUCCESS
                    }
                }
                Err(e) => {
                    print_error_json(&e.to_copy_text(), &e.code);
                    ExitCode::FAILURE
                }
            }
        }
        "exec" => run_exec(&mut session, &filtered_args[1..]),
        other => {
            print_error_json(
                &format!("不明なサブコマンドです: {other}"),
                "CLI_UNKNOWN_CMD",
            );
            ExitCode::FAILURE
        }
    }
}

fn run_single(session: &mut HeadlessSession, cmd: AgentCommand) -> ExitCode {
    match session.execute_one(cmd) {
        Ok((message, data)) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&json!({
                    "ok": true,
                    "message": message,
                    "data": data
                }))
                .unwrap_or_default()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            print_error_json(&e.to_copy_text(), &e.code);
            ExitCode::FAILURE
        }
    }
}

fn run_exec(session: &mut HeadlessSession, args: &[String]) -> ExitCode {
    let mut project_in: Option<String> = None;
    let mut project_out: Option<String> = None;
    let mut script_path: Option<String> = None;
    let mut inline_json: Option<String> = None;
    let mut stop_on_error = true;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--project" | "-p" if i + 1 < args.len() => {
                project_in = Some(args[i + 1].clone());
                i += 2;
            }
            "--out" | "-o" if i + 1 < args.len() => {
                project_out = Some(args[i + 1].clone());
                i += 2;
            }
            "--script" | "-s" if i + 1 < args.len() => {
                script_path = Some(args[i + 1].clone());
                i += 2;
            }
            "--json" | "-j" if i + 1 < args.len() => {
                inline_json = Some(args[i + 1].clone());
                i += 2;
            }
            "--continue-on-error" => {
                stop_on_error = false;
                i += 1;
            }
            other => {
                print_error_json(&format!("不明なオプション: {other}"), "CLI_OPT");
                return ExitCode::FAILURE;
            }
        }
    }

    if let Some(in_p) = project_in
        && let Err(e) = session.execute_one(AgentCommand::LoadProject { path: in_p })
    {
        print_error_json(&e.to_copy_text(), &e.code);
        return ExitCode::FAILURE;
    }

    let raw_json = if let Some(s) = inline_json {
        s
    } else if let Some(sp) = script_path {
        match std::fs::read_to_string(&sp) {
            Ok(c) => c,
            Err(e) => {
                print_error_json(
                    &format!("スクリプト読込失敗 ({sp}): {e}"),
                    "CLI_SCRIPT_READ",
                );
                return ExitCode::FAILURE;
            }
        }
    } else {
        let mut buf = String::new();
        if let Err(e) = io::stdin().read_to_string(&mut buf) {
            print_error_json(&format!("標準入力読込失敗: {e}"), "CLI_STDIN_READ");
            return ExitCode::FAILURE;
        }
        buf
    };

    let mut commands = match parse_agent_commands_json(&raw_json) {
        Ok(c) => c,
        Err(e) => {
            print_error_json(&e.to_copy_text(), &e.code);
            return ExitCode::FAILURE;
        }
    };

    if let Some(out_p) = project_out {
        commands.push(AgentCommand::SaveProject { path: out_p });
    }

    let report = session.execute_batch(commands, stop_on_error);
    println!(
        "{}",
        serde_json::to_string_pretty(&report).unwrap_or_default()
    );
    if report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn run_validate_library(paths: &[String]) -> ExitCode {
    if paths.is_empty() {
        print_error_json(
            "検証対象のライブラリフォルダまたは TOML パスを1つ以上指定してください",
            "CLI_ARG",
        );
        return ExitCode::FAILURE;
    }
    let reports: Vec<_> = paths
        .iter()
        .map(|p| nihiperfcad_core::library::validate_library_path(std::path::Path::new(p)))
        .collect();
    let all_ok = reports.iter().all(|r| r.ok);
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "ok": all_ok,
            "version": nihiperfcad_core::APP_VERSION,
            "checked": reports,
        }))
        .unwrap_or_default()
    );
    if all_ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn print_error_json(message: &str, code: &str) {
    eprintln!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "ok": false,
            "code": code,
            "error": message,
        }))
        .unwrap_or_default()
    );
}

fn print_usage() {
    println!(
        "NihiPerfCAD CLI v{} (AI・自動化向けヘッドレスインターフェース)\n\n\
         使い方:\n\
           nihiperfcad-cli schema                                   コマンド仕様とJSONサンプルを出力\n\
           nihiperfcad-cli list-boards [--root <dir>]               基板ライブラリ一覧をJSON出力\n\
           nihiperfcad-cli list-components [category] [--root <dir>] 部品ライブラリ一覧をJSON出力\n\
           nihiperfcad-cli inspect <file.npcad>                     プロジェクト全状態・全ピン座標・DRCをJSON出力\n\
           nihiperfcad-cli drc <file.npcad>                         DRCチェックを実行 (エラー時は終了コード2)\n\
           nihiperfcad-cli validate-library <dir_or_toml>...        基板/部品ライブラリの正規パーサ＆2D/3D実機検証\n\
           nihiperfcad-cli exec [--project <in.npcad>] [--out <out.npcad>] [--script <cmd.json> | --json <str> | stdin]\n",
        nihiperfcad_core::APP_VERSION
    );
}
