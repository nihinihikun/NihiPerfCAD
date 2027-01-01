#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod editor;

use chrono::Local;
use editor::LibEditorApp;
use nihiperfcad_core::config::{AppSettings, RootPaths};
use nihiperfcad_core::error::AppLogger;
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
    let logs_dir_shared: Arc<Mutex<Option<PathBuf>>> = Arc::new(Mutex::new(None));
    install_panic_hook(Arc::clone(&logs_dir_shared));

    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    let cwd = std::env::current_dir().ok();

    let mut override_dir_file: Option<PathBuf> = None;
    let mut self_test_startup = false;
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--directry" && i + 1 < args.len() {
            override_dir_file = Some(PathBuf::from(&args[i + 1]));
            i += 2;
        } else if args[i] == "--self-test-startup" {
            self_test_startup = true;
            i += 1;
        } else {
            i += 1;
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
                show_native_error_dialog(
                    "NihiPerfCAD Library Editor 起動エラー",
                    &err.to_copy_text(),
                );
                return;
            }
        };

    if let Ok(mut guard) = logs_dir_shared.lock() {
        *guard = Some(roots.logs_dir());
    }

    let mut logger = AppLogger::new(Some(roots.logs_dir().join("nihiperfcad_libeditor.log")));
    logger.info(
        "LibEditor",
        format!(
            "NihiPerfCAD Library Editor v{} 起動 | 基準ルート: {}",
            nihiperfcad_core::APP_VERSION,
            roots.root_dir().display()
        ),
    );

    let settings = AppSettings::load_or_create(&roots.setting_path())
        .map(|(s, _)| s)
        .unwrap_or_default();

    if self_test_startup {
        let library =
            nihiperfcad_core::library::LibraryManager::load_from_root(&roots, &mut logger);
        let report = serde_json::json!({
            "ok": library.issues().is_empty(),
            "binary": "NihiPerfCAD-LibEditor",
            "version": nihiperfcad_core::APP_VERSION,
            "cwd": cwd.as_ref().map(|p| p.display().to_string()),
            "exe_dir": exe_dir.display().to_string(),
            "root_dir": roots.root_dir().display().to_string(),
            "directry_file": roots.directry_file().display().to_string(),
            "created_directry": created_directry,
            "boards_count": library.boards().len(),
            "components_count": library.components().len(),
            "library_issues": library.issues().len(),
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
        if !library.issues().is_empty() {
            std::process::exit(1);
        }
        return;
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("NihiPerfCAD - 部品ライブラリエディタ")
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([720.0, 500.0]);
    if let Some(icon) = load_app_icon() {
        viewport = viewport.with_icon(icon);
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    if let Err(e) = eframe::run_native(
        "NihiPerfCAD Library Editor",
        native_options,
        Box::new(move |cc| Ok(Box::new(LibEditorApp::new(cc, roots, settings, logger)))),
    ) {
        show_native_error_dialog(
            "NihiPerfCAD Library Editor GUIエラー",
            &format!("GUIの初期化に失敗しました．\n\n詳細:\n{e}"),
        );
    }
}

fn install_panic_hook(logs_dir: Arc<Mutex<Option<PathBuf>>>) {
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
            "=== NihiPerfCAD Library Editor クラッシュレポート ===\n日時: {}\n箇所: {}\nメッセージ: {}\n\n{}\n",
            now.format("%Y-%m-%d %H:%M:%S"),
            location,
            payload,
            bt
        );

        let mut saved_log = None;
        if let Ok(guard) = logs_dir.lock()
            && let Some(dir) = &*guard
        {
            let _ = fs::create_dir_all(dir);
            let p = dir.join(format!("crash_libeditor_{stamp}.log"));
            if fs::write(&p, &report).is_ok() {
                saved_log = Some(p);
            }
        }
        let mut msg = format!(
            "部品ライブラリエディタで予期せぬエラーが発生しました．\n\nエラー: {payload}\n発生箇所: {location}\n"
        );
        if let Some(p) = saved_log {
            msg.push_str(&format!("\nクラッシュログ:\n{}\n", p.display()));
        }
        show_native_error_dialog("NihiPerfCAD Library Editor 異常終了", &msg);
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
