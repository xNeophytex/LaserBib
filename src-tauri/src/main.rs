#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod config;
mod preview;
mod scan;
mod shell;

use std::sync::Mutex;
use tauri::{Manager, State};

struct AppState {
    config: Mutex<config::Config>,
}

fn lock_error() -> String {
    "Einstellungen sind gerade gesperrt".into()
}

#[tauri::command]
fn get_config(state: State<'_, AppState>) -> Result<config::Config, String> {
    state
        .config
        .lock()
        .map(|config| config.clone())
        .map_err(|_| lock_error())
}

#[tauri::command]
fn save_config(state: State<'_, AppState>, config: config::Config) -> Result<(), String> {
    config::save(&config)?;
    let mut current = state.config.lock().map_err(|_| lock_error())?;
    *current = config;
    Ok(())
}

#[tauri::command]
fn pick_folder() -> Option<String> {
    rfd::FileDialog::new()
        .pick_folder()
        .map(|path| path.to_string_lossy().to_string())
}

#[tauri::command]
async fn scan_library(state: State<'_, AppState>) -> Result<Vec<scan::Item>, String> {
    let config = state
        .config
        .lock()
        .map_err(|_| lock_error())?
        .clone();
    tauri::async_runtime::spawn_blocking(move || scan::scan(&config))
        .await
        .map_err(|e| format!("Scan abgebrochen: {e}"))?
}

#[tauri::command]
fn inspect_file(path: String, state: State<'_, AppState>) -> Result<Option<scan::Item>, String> {
    let config = state.config.lock().map_err(|_| lock_error())?;
    Ok(scan::metadata_item(std::path::Path::new(&path), &config))
}

#[tauri::command]
async fn load_preview(path: String) -> preview::Preview {
    let result = tauri::async_runtime::spawn_blocking(move || {
        let file = std::path::Path::new(&path);
        let result = preview::load(file, &scan::preview_cache_dir());
        scan::remember_dims(
            file,
            result.width_mm,
            result.height_mm,
            &result.layers,
            result.error.clone(),
        );
        result
    })
    .await;
    result.unwrap_or_else(|e| preview::Preview::none(&format!("Vorschau fehlgeschlagen: {e}")))
}

#[tauri::command]
fn open_file(path: String) -> Result<(), String> {
    shell::open(&path)
}

#[tauri::command]
fn reveal_file(path: String) -> Result<(), String> {
    shell::reveal(&path)
}

#[tauri::command]
fn open_folder(path: String) -> Result<(), String> {
    shell::open(&path)
}

#[tauri::command]
fn open_config_folder() -> Result<(), String> {
    let path = config::config_path();
    let folder = path.parent().unwrap_or(std::path::Path::new("."));
    shell::open(&folder.to_string_lossy())
}

#[tauri::command]
fn rename_item(path: String, new_name: String) -> Result<String, String> {
    shell::rename(&path, &new_name)
}

#[tauri::command]
fn move_item(path: String, target_dir: String) -> Result<String, String> {
    shell::move_to(&path, &target_dir)
}

#[tauri::command]
fn trash_item(path: String) -> Result<(), String> {
    shell::trash(&path)
}

#[tauri::command]
fn missing_folders(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let config = state.config.lock().map_err(|_| lock_error())?;
    Ok(config
        .folders
        .iter()
        .filter(|folder| !std::path::Path::new(folder).is_dir())
        .cloned()
        .collect())
}

#[tauri::command]
fn clear_cache() -> Result<(), String> {
    let dir = scan::preview_cache_dir();
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir).map_err(|e| format!("Cache nicht löschbar: {e}"))
}

#[tauri::command]
fn config_location() -> String {
    config::config_path().to_string_lossy().to_string()
}

#[tauri::command]
fn read_file_base64(path: String, limit: u64) -> Result<String, String> {
    use base64::Engine;
    let meta = std::fs::metadata(&path).map_err(|e| format!("Datei nicht lesbar: {e}"))?;
    if limit > 0 && meta.len() > limit {
        return Err("Datei zu groß für die Vorschau".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| format!("Datei nicht lesbar: {e}"))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(bytes))
}

#[tauri::command]
fn save_job_sheet(data: String, suggested: String) -> Result<Option<String>, String> {
    use base64::Engine;
    let clean = data.split(',').next_back().unwrap_or(&data);
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(clean.as_bytes())
        .map_err(|e| format!("Bilddaten fehlerhaft: {e}"))?;
    let target = rfd::FileDialog::new()
        .set_file_name(&suggested)
        .add_filter("PNG-Bild", &["png"])
        .save_file();
    match target {
        Some(path) => {
            std::fs::write(&path, bytes).map_err(|e| format!("Datei nicht schreibbar: {e}"))?;
            Ok(Some(path.to_string_lossy().to_string()))
        }
        None => Ok(None),
    }
}

#[tauri::command]
fn set_autostart(app: tauri::AppHandle, enabled: bool) -> Result<(), String> {
    use tauri_plugin_autostart::ManagerExt;
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|e| format!("Autostart nicht änderbar: {e}"))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(AppState {
            config: Mutex::new(config::load()),
        })
        .invoke_handler(tauri::generate_handler![
            get_config,
            save_config,
            pick_folder,
            scan_library,
            inspect_file,
            load_preview,
            open_file,
            reveal_file,
            open_folder,
            open_config_folder,
            rename_item,
            move_item,
            trash_item,
            missing_folders,
            clear_cache,
            config_location,
            read_file_base64,
            save_job_sheet,
            set_autostart
        ])
        .setup(|app| {
            use tauri::menu::{Menu, MenuItem};
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

            let handle = app.handle().clone();
            if let Some(window) = app.get_webview_window("main") {
                let close_handle = handle.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        let tray = close_handle
                            .state::<AppState>()
                            .config
                            .lock()
                            .map(|c| c.tray)
                            .unwrap_or(false);
                        if tray {
                            api.prevent_close();
                            if let Some(window) = close_handle.get_webview_window("main") {
                                let _ = window.hide();
                            }
                        }
                    }
                });
            }

            if let Some(icon) = app.default_window_icon().cloned() {
                let show = MenuItem::with_id(app, "show", "Fenster zeigen", true, None::<&str>)?;
                let quit = MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?;
                let menu = Menu::with_items(app, &[&show, &quit])?;
                TrayIconBuilder::with_id("main-tray")
                    .icon(icon)
                    .tooltip("LaserBib")
                    .menu(&menu)
                    .show_menu_on_left_click(false)
                    .on_menu_event(|app, event| match event.id.as_ref() {
                        "show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                        "quit" => app.exit(0),
                        _ => {}
                    })
                    .on_tray_icon_event(|tray, event| {
                        if let TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        } = event
                        {
                            let app = tray.app_handle();
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    })
                    .build(app)?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Fehler beim Start von LaserBib");
}
