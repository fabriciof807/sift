//! Sift — private, AI-assisted file naming and organizing.

pub mod apply;
pub mod commands;
pub mod config;
pub mod extract;
pub mod memory;
pub mod model;
pub mod naming;
pub mod providers;
pub mod scan;
pub mod taxonomy;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use commands::{AppState, Session};

fn startup_folder() -> Option<String> {
    if let Ok(value) = std::env::var("SIFT_OPEN_FOLDER") {
        let path = PathBuf::from(value);
        if path.exists() {
            return normalize_startup(path);
        }
    }
    for arg in std::env::args().skip(1) {
        if arg.starts_with('-') {
            continue;
        }
        let path = PathBuf::from(&arg);
        if path.exists() {
            if let Some(folder) = normalize_startup(path) {
                return Some(folder);
            }
        }
    }
    None
}

fn normalize_startup(path: PathBuf) -> Option<String> {
    let path = path.canonicalize().ok()?;
    if path.is_dir() {
        Some(path.to_string_lossy().to_string())
    } else {
        path.parent().map(|p| p.to_string_lossy().to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let settings = config::load();
    let _ = config::ensure_dirs();
    let data_dir = config::data_dir();
    let db_path = data_dir.join("memory.sqlite3");
    let connection = memory::open(&db_path).unwrap_or_else(|error| {
        eprintln!("[sift] could not open memory database: {error}");
        rusqlite::Connection::open_in_memory().expect("in-memory sqlite")
    });
    let _ = memory::prune_cache(&connection, 60);

    let state = AppState {
        settings: Mutex::new(settings),
        session: std::sync::Arc::new(Mutex::new(Session {
            root: None,
            items: HashMap::new(),
            order: Vec::new(),
        })),
        db: std::sync::Arc::new(Mutex::new(connection)),
        thumbnails: Mutex::new(HashMap::new()),
        cancels: std::sync::Arc::new(Mutex::new(HashMap::new())),
        data_dir,
        startup_folder: startup_folder(),
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            commands::scan_folder,
            commands::get_startup_folder,
            commands::get_settings,
            commands::save_settings,
            commands::analyze_files,
            commands::cancel_analysis,
            commands::apply_changes,
            commands::undo_last,
            commands::restyle_items,
            commands::test_provider,
            commands::list_models,
            commands::get_thumbnail,
            commands::get_memory,
            commands::clear_memory,
            commands::get_app_info,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Sift");
}
