#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod dialogs;
mod panels;
mod shortcuts;
mod theme;
mod viewer3d;

use app::{CrashContext, NihiPerfCadApp};
use chrono::Local;
use nihiperfcad_core::config::{AppSettings, RootPaths};
use nihiperfcad_core::error::{AppError, AppLogger};
use std::backtrace::Backtrace;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

const APP_ICON_PNG: &[u8] = include_bytes!("../../../assets/icon.png");

fn load_app_icon() -> Option<Arc<egui::IconData>> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn main() {
    let crash_ctx = Arc::new(Mutex::new(CrashContext::default()));
    install_panic_hook(Arc::clone(&crash_ctx));

    // 1. directry.txt から基準ルート（唯一の絶対パス基準）を解決
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let cwd = std::env::current_dir().ok();

    // 起動引数処理: `.npcad`/`.npass` なら起動時に直接開く．
    // `--directry <path>`（または `directry.txt` 自体のパス指定）のみ基準ルート上書きとして扱う．
    // `--self-test-startup` は CI 等でのヘッドレス起動自己診断モード（GUI を開かず検証結果を JSON 出力して終了）．
    // macOS LaunchServices が自動付与する `-psn_0_...` 等の `-` 始まりシステム引数は安全に無視する．
    let mut override_dir_file: Option<PathBuf> = None;
    let mut initial_project_file: Option<PathBuf> = None;
    let mut self_test_startup = false;
    let cli_args: Vec<String> = std::env::args().skip(1).collect();
    let mut arg_i = 0;
    while arg_i < cli_args.len() {
        let arg = &cli_args[arg_i];
        if arg == "--directry" && arg_i + 1 < cli_args.len() {
            override_dir_file = Some(PathBuf::from(&cli_args[arg_i + 1]));
            arg_i += 2;
        } else if arg == "--self-test-startup" {
            self_test_startup = true;
            arg_i += 1;
        } else if arg.starts_with('-') {
            // macOS `-psn_...` / `-NSDocumentRevisionsDebugMode` 等の未知オプションを無視
            arg_i += 1;
        } else {
            let p = PathBuf::from(arg);
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("npcad") || e.eq_ignore_ascii_case("npass"))
            {
                initial_project_file = Some(p);
            } else if override_dir_file.is_none()
                && p.file_name().and_then(|n| n.to_str()).is_some_and(|n| {
                    n.eq_ignore_ascii_case(nihiperfcad_core::config::DIRECTRY_FILE_NAME)
                })
            {
                override_dir_file = Some(p);
            }
            arg_i += 1;
        }
    }

    let (roots, created_directry) =
        match RootPaths::resolve_on_startup(&exe_dir, cwd.as_deref(), override_dir_file.as_deref())
        {
            Ok(v) => v,
            Err(err) => {
                if self_test_startup {
                    eprintln!("{}", err.to_copy_text());
                    std::process::exit(1);
                }
                show_native_error_dialog("NihiPerfCAD 起動エラー", &err.to_copy_text());
                return;
            }
        };

    // クラッシュコンテキストへログ・緊急退避フォルダを登録
    if let Ok(mut guard) = crash_ctx.lock() {
        guard.logs_dir = Some(roots.logs_dir());
        guard.autosave_dir = Some(roots.autosave_dir());
    }

    // 2. 実行ロガー初期化 (logs/nihiperfcad.log)
    let mut logger = AppLogger::new(Some(roots.log_file_path()));
    logger.info(
        "Startup",
        format!(
            "NihiPerfCAD v{} 起動 | 基準ルート: {} (directry.txt自動生成: {})",
            nihiperfcad_core::APP_VERSION,
            roots.root_dir().display(),
            created_directry
        ),
    );

    // 3. setting.txt 読み込み（構文エラー時は既定設定で継続しつつUIでエラー通知）
    let mut startup_error: Option<AppError> = None;
    let settings = match AppSettings::load_or_create(&roots.setting_path()) {
        Ok((s, notice)) => {
            if let Some(msg) = notice {
                logger.info("Settings", msg);
            }
            s
        }
        Err(err) => {
            logger.error("Settings", &err);
            startup_error = Some(err);
            AppSettings::default()
        }
    };

    // 3.5. CI / ヘッドレス起動自己診断モード（GUI イベントループ直前までの初期化を全検証して終了）
    if self_test_startup {
        let library =
            nihiperfcad_core::library::LibraryManager::load_from_root(&roots, &mut logger);
        let loaded_fonts: Vec<String> =
            nihiperfcad_core::i18n::system_font_candidates(settings.language)
                .into_iter()
                .filter(|(_, p)| p.is_file())
                .map(|(name, _)| name)
                .collect();
        let report = serde_json::json!({
            "ok": startup_error.is_none() && library.issues().is_empty(),
            "binary": "NihiPerfCAD",
            "version": nihiperfcad_core::APP_VERSION,
            "cwd": cwd.as_ref().map(|p| p.display().to_string()),
            "exe_dir": exe_dir.display().to_string(),
            "root_dir": roots.root_dir().display().to_string(),
            "directry_file": roots.directry_file().display().to_string(),
            "created_directry": created_directry,
            "setting_file_exists": roots.setting_path().is_file(),
            "log_file_exists": roots.log_file_path().is_file(),
            "boards_count": library.boards().len(),
            "components_count": library.components().len(),
            "library_issues": library.issues().len(),
            "fonts_found": loaded_fonts,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
        if startup_error.is_some() || !library.issues().is_empty() {
            std::process::exit(1);
        }
        return;
    }

    // 4. ウィンドウサイズ・位置を接続中モニター領域へ安全クランプ（マルチモニター・低解像度対応）
    let (win_w, win_h, win_pos) = clamp_window_to_virtual_screen(
        settings.window.width,
        settings.window.height,
        settings.window.pos_x,
        settings.window.pos_y,
    );

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("NihiPerfCAD")
        .with_inner_size([win_w, win_h])
        .with_min_inner_size([640.0, 480.0])
        .with_maximized(settings.window.maximized);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }
    if let Some((px, py)) = win_pos {
        viewport = viewport.with_position([px, py]);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    let run_result = eframe::run_native(
        "NihiPerfCAD",
        native_options,
        Box::new(move |cc| {
            Ok(Box::new(NihiPerfCadApp::new(
                cc,
                roots,
                settings,
                logger,
                startup_error,
                initial_project_file,
                crash_ctx,
            )))
        }),
    );

    if let Err(e) = run_result {
        let msg = format!(
            "GUIウィンドウの起動または描画初期化に失敗しました．\n\n詳細:\n{e}\n\nGPUドライバまたは表示設定を確認してください．"
        );
        show_native_error_dialog("NihiPerfCAD GUIエラー", &msg);
    }
}

/// 予期せぬパニックを捕捉し，クラッシュログ保存＋緊急退避＋Windowsネイティブエラーダイアログ表示を行う
fn install_panic_hook(crash_ctx: Arc<Mutex<CrashContext>>) {
    std::panic::set_hook(Box::new(move |info| {
        let now = Local::now();
        let stamp = now.format("%Y%m%d_%H%M%S").to_string();
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown".to_string());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "不明なパニックが発生しました".to_string()
        };
        let bt = Backtrace::force_capture();

        let report = format!(
            "=== NihiPerfCAD クラッシュレポート ===\n\
             バージョン: {}\n\
             発生日時: {}\n\
             発生箇所: {}\n\
             メッセージ: {}\n\n\
             バックトレース:\n{}\n",
            nihiperfcad_core::APP_VERSION,
            now.format("%Y-%m-%d %H:%M:%S"),
            location,
            payload,
            bt
        );

        let mut log_saved_path: Option<PathBuf> = None;
        let mut emergency_saved_path: Option<PathBuf> = None;

        if let Ok(guard) = crash_ctx.lock() {
            if let Some(logs_dir) = &guard.logs_dir {
                let _ = fs::create_dir_all(logs_dir);
                let crash_file = logs_dir.join(format!("crash_{stamp}.log"));
                if fs::write(&crash_file, &report).is_ok() {
                    log_saved_path = Some(crash_file);
                }
            }
            if let (Some(auto_dir), Some(json)) = (&guard.autosave_dir, &guard.project_json) {
                let _ = fs::create_dir_all(auto_dir);
                let em_file = auto_dir.join(format!("emergency_{stamp}.npcad"));
                if fs::write(&em_file, json).is_ok() {
                    emergency_saved_path = Some(em_file);
                }
            }
        }

        let mut dialog_msg = format!(
            "NihiPerfCAD で予期せぬエラーが発生し，続行できなくなりました．\n\n\
             エラー内容: {payload}\n\
             発生箇所: {location}\n"
        );
        if let Some(p) = log_saved_path {
            dialog_msg.push_str(&format!("\nクラッシュログ保存先:\n{}\n", p.display()));
        }
        if let Some(p) = emergency_saved_path {
            dialog_msg.push_str(&format!("\n未保存データの緊急退避先:\n{}\n", p.display()));
        }

        show_native_error_dialog("NihiPerfCAD 異常終了通知", &dialog_msg);
    }));
}

#[cfg(windows)]
fn show_native_error_dialog(title: &str, message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let title_w: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let msg_w: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            msg_w.as_ptr(),
            title_w.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show_native_error_dialog(title: &str, message: &str) {
    eprintln!("[{title}]\n{message}");
    let _ = rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(message)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

#[cfg(windows)]
fn clamp_window_to_virtual_screen(
    width: f32,
    height: f32,
    pos_x: Option<f32>,
    pos_y: Option<f32>,
) -> (f32, f32, Option<(f32, f32)>) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    };
    let vx = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) } as f32;
    let vy = unsafe { GetSystemMetrics(SM_YVIRTUALSCREEN) } as f32;
    let vw = (unsafe { GetSystemMetrics(SM_CXVIRTUALSCREEN) } as f32).max(800.0);
    let vh = (unsafe { GetSystemMetrics(SM_CYVIRTUALSCREEN) } as f32).max(600.0);

    let clamped_w = width.clamp(640.0, (vw - 40.0).max(640.0));
    let clamped_h = height.clamp(480.0, (vh - 60.0).max(480.0));

    let clamped_pos = match (pos_x, pos_y) {
        (Some(x), Some(y)) => {
            let cx = x.clamp(vx, (vx + vw - clamped_w).max(vx));
            let cy = y.clamp(vy, (vy + vh - clamped_h).max(vy));
            Some((cx, cy))
        }
        _ => None,
    };
    (clamped_w, clamped_h, clamped_pos)
}

#[cfg(not(windows))]
fn clamp_window_to_virtual_screen(
    width: f32,
    height: f32,
    pos_x: Option<f32>,
    pos_y: Option<f32>,
) -> (f32, f32, Option<(f32, f32)>) {
    (
        width.clamp(640.0, 3840.0),
        height.clamp(480.0, 2160.0),
        pos_x.zip(pos_y),
    )
}
