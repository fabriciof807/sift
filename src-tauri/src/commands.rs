//! The IPC surface. Long work is streamed to the UI with events; commands stay
//! small and return plain, serializable data.

use std::collections::HashMap;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use base64::Engine as _;
use rusqlite::Connection;
use serde_json::json;
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

use crate::apply::{self, ApplyCandidate};
use crate::config::{self, ProviderKind, ProviderSettings, Settings};
use crate::extract;
use crate::memory;
use crate::model::{
    Analysis, AppInfo, ApplyItem, ApplyReport, FileItem, FileKind, MemoryHints, MemoryStats,
    ModelInfo, ProgressEvent, ProviderStatus, ScanResult, StemUpdate, UndoReport,
};
use crate::naming;
use crate::providers::{self, AnalyzeRequest, Engine};
use crate::scan;

pub struct Session {
    pub root: Option<String>,
    pub items: HashMap<String, FileItem>,
    pub order: Vec<String>,
}

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub session: Arc<Mutex<Session>>,
    pub db: Arc<Mutex<Connection>>,
    pub thumbnails: Mutex<HashMap<String, Option<String>>>,
    pub cancels: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
    pub data_dir: PathBuf,
    pub startup_folder: Option<String>,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[tauri::command]
pub async fn scan_folder(
    state: State<'_, AppState>,
    path: String,
    recursive: bool,
) -> Result<ScanResult, String> {
    let root = PathBuf::from(path.trim());
    if path.trim().is_empty() {
        return Err("Choose a folder first.".into());
    }
    let result = tauri::async_runtime::spawn_blocking(move || scan::scan_folder(&root, recursive))
        .await
        .map_err(|e| format!("Scan task failed: {e}"))?
        .map_err(|e| format!("{e:#}"))?;

    {
        let mut session = lock(&state.session);
        session.root = Some(result.root.clone());
        session.items.clear();
        session.order.clear();
        for item in &result.items {
            session.items.insert(item.id.clone(), item.clone());
            session.order.push(item.id.clone());
        }
    }
    {
        let mut settings = lock(&state.settings);
        settings
            .recent_folders
            .retain(|p| !paths_equal(p, &result.root));
        settings.recent_folders.insert(0, result.root.clone());
        settings.recent_folders.truncate(8);
        if let Err(e) = config::save(&settings) {
            eprintln!("[sift] could not save recent folders: {e}");
        }
    }

    Ok(result)
}

fn paths_equal(a: &str, b: &str) -> bool {
    if cfg!(target_os = "windows") || cfg!(target_os = "macos") {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

#[tauri::command]
pub fn get_startup_folder(state: State<'_, AppState>) -> Option<String> {
    state.startup_folder.clone()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    lock(&state.settings).clone()
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<Settings, String> {
    let clean = settings.sanitized();
    config::save(&clean).map_err(|e| format!("Could not save settings: {e}"))?;
    *lock(&state.settings) = clean.clone();
    Ok(clean)
}

#[tauri::command]
pub async fn analyze_files(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<String>,
) -> Result<String, String> {
    let settings = lock(&state.settings).clone();
    let provider = settings.provider.clone();
    provider
        .validate(settings.privacy.offline_only)
        .map_err(|e| e.to_string())?;
    if provider.needs_key() && provider.resolved_api_key().is_empty() {
        return Err(format!(
            "{} needs an API key. Add one in Settings, or switch to a local model.",
            provider.kind.label()
        ));
    }

    let targets: Vec<FileItem> = {
        let session = lock(&state.session);
        let wanted: HashSet<&str> = ids.iter().map(|s| s.as_str()).collect();
        session
            .order
            .iter()
            .filter_map(|id| session.items.get(id))
            .filter(|item| ids.is_empty() || wanted.contains(item.id.as_str()))
            .cloned()
            .collect()
    };
    if targets.is_empty() {
        return Err("There is nothing to analyze.".into());
    }
    let total = targets.len();
    let job_id = uuid::Uuid::new_v4().to_string();
    let job_for_task = job_id.clone();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancels = state.cancels.clone();
    lock(&cancels).insert(job_id.clone(), cancel.clone());

    let db = state.db.clone();
    let session_for_task = state.session.clone();
    let app_handle = app.clone();
    let job = job_for_task.clone();
    let cancels_for_task = cancels.clone();
    let settings_for_task = settings.clone();
    let provider_label = provider.kind.label().to_string();

    tauri::async_runtime::spawn(async move {
        let engine = Arc::new(Engine::new(settings_for_task.clone()));
        let semaphore = Arc::new(Semaphore::new(
            settings_for_task.provider.concurrency.max(1) as usize,
        ));
        let done = Arc::new(AtomicUsize::new(0));
        let failures = Arc::new(AtomicUsize::new(0));
        let first_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let mut set: JoinSet<()> = JoinSet::new();

        for item in targets {
            if cancel.load(Ordering::SeqCst) {
                break;
            }
            let permit = match semaphore.clone().acquire_owned().await {
                Ok(p) => p,
                Err(_) => break,
            };
            if cancel.load(Ordering::SeqCst) {
                drop(permit);
                break;
            }

            let engine = engine.clone();
            let app = app_handle.clone();
            let done = done.clone();
            let failures = failures.clone();
            let first_error = first_error.clone();
            let cancel = cancel.clone();
            let db = db.clone();
            let session = session_for_task.clone();
            let settings = settings_for_task.clone();
            let job = job.clone();
            let total = total;

            set.spawn(async move {
                let progress = |state: &str,
                                analysis: Option<Analysis>,
                                error: Option<String>,
                                done: usize| {
                    let event = ProgressEvent {
                        job_id: job.clone(),
                        id: item.id.clone(),
                        state: state.to_string(),
                        analysis,
                        error,
                        done,
                        total,
                    };
                    let _ = app.emit("analysis-progress", event);
                };

                progress("analyzing", None, None, done.load(Ordering::SeqCst));

                let cache_key = format!("{}:{}", item.signature, item.kind.as_str());
                let cached = {
                    let conn = db.lock().unwrap_or_else(|p| p.into_inner());
                    memory::cache_get(&conn, &cache_key, &engine.signature)
                        .ok()
                        .flatten()
                };
                if let Some(analysis) = cached {
                    if let Ok(mut session) = session.lock() {
                        if let Some(entry) = session.items.get_mut(&item.id) {
                            entry.analysis = Some(analysis.clone());
                        }
                    }
                    let finished = done.fetch_add(1, Ordering::SeqCst) + 1;
                    progress("ready", Some(analysis), None, finished);
                    drop(permit);
                    return;
                }

                let hints: MemoryHints = {
                    let conn = db.lock().unwrap_or_else(|p| p.into_inner());
                    memory::hints(&conn, item.kind, 6).unwrap_or_default()
                };

                let image = if settings.provider.vision
                    && matches!(item.kind, FileKind::Image | FileKind::Video)
                {
                    let path = PathBuf::from(&item.path);
                    let kind = item.kind;
                    tokio::task::spawn_blocking(move || vision_image(&path, kind))
                        .await
                        .ok()
                        .flatten()
                } else {
                    None
                };

                let request = AnalyzeRequest {
                    filename: item.name.clone(),
                    relative_path: item.rel_path.clone(),
                    kind: item.kind,
                    size: item.size,
                    metadata: item.metadata.clone(),
                    image,
                    hints,
                    settings: settings.clone(),
                };

                let analysis = match engine.suggest(&request).await {
                    Ok(value) => {
                        if value.warning.is_none() {
                            let conn = db.lock().unwrap_or_else(|p| p.into_inner());
                            let _ = memory::cache_put(&conn, &cache_key, &engine.signature, &value);
                        }
                        value
                    }
                    Err(error) => {
                        failures.fetch_add(1, Ordering::SeqCst);
                        {
                            let mut guard = first_error.lock().unwrap_or_else(|p| p.into_inner());
                            if guard.is_none() {
                                *guard = Some(error.to_string());
                            }
                        }
                        let mut fallback_request = request.clone();
                        fallback_request.settings.provider.kind = ProviderKind::Heuristic;
                        fallback_request.image = None;
                        let mut value = providers::heuristic::suggest(&fallback_request);
                        value.warning = Some(format!(
                            "AI request failed: {error}. This name came from the offline heuristic."
                        ));
                        value.needs_review = true;
                        value.engine = "Heuristic (offline)".to_string();
                        value
                    }
                };

                if let Ok(mut session) = session.lock() {
                    if let Some(entry) = session.items.get_mut(&item.id) {
                        entry.analysis = Some(analysis.clone());
                    }
                }
                let finished = done.fetch_add(1, Ordering::SeqCst) + 1;
                if cancel.load(Ordering::SeqCst) {
                    progress("cancelled", None, None, finished);
                } else {
                    progress("ready", Some(analysis), None, finished);
                }
                drop(permit);
            });
        }

        while set.join_next().await.is_some() {}
        let cancelled = cancel.load(Ordering::SeqCst);
        let completed = done.load(Ordering::SeqCst);
        let failure_count = failures.load(Ordering::SeqCst);
        let message = first_error
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let _ = app_handle.emit(
            "analysis-done",
            json!({
                "jobId": job_for_task,
                "total": total,
                "done": completed,
                "cancelled": cancelled,
                "failures": failure_count,
                "error": message,
                "provider": provider_label,
            }),
        );
        let _ = app_handle.emit(
            "analysis-progress",
            ProgressEvent {
                job_id: job_for_task.clone(),
                id: String::new(),
                state: "done".into(),
                analysis: None,
                error: None,
                done: completed,
                total,
            },
        );
        cancels_for_task
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&job_for_task);
    });

    Ok(job_id)
}

fn vision_image(path: &Path, kind: FileKind) -> Option<Vec<u8>> {
    match kind {
        FileKind::Image => providers::prepare_image(path),
        FileKind::Video => {
            let data = extract::thumbnail(path, kind)?;
            let b64 = data.strip_prefix("data:image/jpeg;base64,")?;
            base64::engine::general_purpose::STANDARD.decode(b64).ok()
        }
        _ => None,
    }
}

#[tauri::command]
pub fn cancel_analysis(state: State<'_, AppState>, job_id: String) -> bool {
    if let Some(flag) = lock(&state.cancels).get(&job_id) {
        flag.store(true, Ordering::SeqCst);
        true
    } else {
        false
    }
}

#[tauri::command]
pub fn apply_changes(
    state: State<'_, AppState>,
    items: Vec<ApplyItem>,
) -> Result<ApplyReport, String> {
    if items.is_empty() {
        return Err("Select at least one file to apply.".into());
    }
    let settings = lock(&state.settings).clone();
    let (root, candidates) = {
        let session = lock(&state.session);
        let root = session.root.clone().ok_or("Scan a folder first.")?;
        let mut candidates = Vec::new();
        for item in &items {
            let Some(file) = session.items.get(&item.id) else {
                return Err("Some files are no longer in this session. Scan again.".into());
            };
            candidates.push(ApplyCandidate {
                id: file.id.clone(),
                source: PathBuf::from(&file.path),
                ext: file.ext.clone(),
                kind: file.kind,
                original_name: file.name.clone(),
                stem: item.stem.clone(),
                category: item.category.clone(),
                year: naming::year_of(&file.metadata),
            });
        }
        (root, candidates)
    };

    let mut conn = lock(&state.db);
    let report = apply::apply_batch(
        Path::new(&root),
        candidates,
        &settings.naming,
        &mut conn,
        settings.provider.kind.label(),
        &state.data_dir,
    )
    .map_err(|e| format!("{e:#}"))?;

    {
        let mut session = lock(&state.session);
        for moved in &report.moved {
            if let Some(file) = session.items.get_mut(&moved.id) {
                file.path = moved.to.clone();
                file.rel_path = moved.rel_to.clone();
                file.name = Path::new(&moved.to)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| file.name.clone());
                if let Some(analysis) = file.analysis.as_mut() {
                    analysis.category = moved.category.clone();
                }
            }
        }
    }

    Ok(report)
}

#[tauri::command]
pub fn undo_last(state: State<'_, AppState>) -> Result<UndoReport, String> {
    let root = lock(&state.session).root.clone();
    let mut conn = lock(&state.db);
    let report = apply::undo_last(&mut conn).map_err(|e| format!("{e:#}"))?;
    {
        let mut session = lock(&state.session);
        for restored in &report.restored {
            if let Some(file) = session.items.get_mut(&restored.id) {
                file.path = restored.to.clone();
                file.name = Path::new(&restored.to)
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| file.name.clone());
                if let Some(root) = &root {
                    if let Ok(rel) = Path::new(&restored.to).strip_prefix(root) {
                        file.rel_path = rel.to_string_lossy().to_string();
                    }
                }
            }
        }
    }
    Ok(report)
}

#[tauri::command]
pub fn restyle_items(state: State<'_, AppState>) -> Vec<StemUpdate> {
    let settings = lock(&state.settings).clone();
    let mut session = lock(&state.session);
    let order = session.order.clone();
    let mut updates = Vec::new();
    for id in &order {
        let Some(item) = session.items.get_mut(id) else {
            continue;
        };
        let Some(analysis) = item.analysis.as_mut() else {
            continue;
        };
        let stem = naming::suggest_stem(
            item.kind,
            &analysis.title,
            &item.name,
            &item.metadata,
            &settings.naming,
        );
        analysis.stem = stem.clone();
        updates.push(StemUpdate {
            id: item.id.clone(),
            stem,
        });
    }
    updates
}

#[tauri::command]
pub async fn test_provider(
    state: State<'_, AppState>,
    provider: ProviderSettings,
) -> Result<ProviderStatus, String> {
    let provider = provider.normalized();
    if provider.kind == ProviderKind::Heuristic {
        return Ok(ProviderStatus {
            ok: true,
            message: "No model needed — offline rules are built in.".into(),
            models: Vec::new(),
            latency_ms: 0,
        });
    }
    let offline_only = lock(&state.settings).privacy.offline_only;
    if offline_only && !provider.is_loopback() {
        return Ok(ProviderStatus {
            ok: false,
            message: "Strict offline mode is on. Use a localhost endpoint or turn strict offline mode off in Privacy.".into(),
            models: Vec::new(),
            latency_ms: 0,
        });
    }
    if provider.needs_key() && provider.resolved_api_key().is_empty() {
        return Ok(ProviderStatus {
            ok: false,
            message: "Add an API key to connect.".into(),
            models: Vec::new(),
            latency_ms: 0,
        });
    }

    let started = Instant::now();
    match providers::list_models(&provider).await {
        Ok(models) => {
            let n = models.len();
            Ok(ProviderStatus {
                ok: true,
                message: if n == 0 {
                    "Connected, but the server listed no models.".to_string()
                } else {
                    format!(
                        "Connected — {n} model{} available.",
                        if n == 1 { "" } else { "s" }
                    )
                },
                models,
                latency_ms: started.elapsed().as_millis() as u64,
            })
        }
        Err(error) => Ok(ProviderStatus {
            ok: false,
            message: error.to_string(),
            models: Vec::new(),
            latency_ms: started.elapsed().as_millis() as u64,
        }),
    }
}

#[tauri::command]
pub async fn list_models(
    state: State<'_, AppState>,
    provider: ProviderSettings,
) -> Result<Vec<ModelInfo>, String> {
    let provider = provider.normalized();
    let offline_only = lock(&state.settings).privacy.offline_only;
    if provider.kind != ProviderKind::Heuristic && offline_only && !provider.is_loopback() {
        return Err(
            "Strict offline mode is on. Use a localhost endpoint or turn it off in Privacy."
                .to_string(),
        );
    }
    if provider.needs_key() && provider.resolved_api_key().is_empty() {
        return Err("Add an API key first.".to_string());
    }
    providers::list_models(&provider)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_thumbnail(
    state: State<'_, AppState>,
    id: String,
) -> Result<Option<String>, String> {
    let item = {
        let session = lock(&state.session);
        session.items.get(&id).cloned()
    };
    let Some(item) = item else { return Ok(None) };
    let key = format!("{}:{}", item.path, item.modified_ms);
    if let Some(cached) = lock(&state.thumbnails).get(&key) {
        return Ok(cached.clone());
    }
    let path = PathBuf::from(&item.path);
    let kind = item.kind;
    let thumb = tauri::async_runtime::spawn_blocking(move || extract::thumbnail(&path, kind))
        .await
        .map_err(|e| format!("Thumbnail task failed: {e}"))?;
    let mut cache = lock(&state.thumbnails);
    if cache.len() > 600 {
        cache.clear();
    }
    cache.insert(key, thumb.clone());
    Ok(thumb)
}

#[tauri::command]
pub fn get_memory(state: State<'_, AppState>) -> Result<MemoryStats, String> {
    let conn = state.db.lock().unwrap_or_else(|p| p.into_inner());
    memory::stats(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_memory(state: State<'_, AppState>) -> Result<MemoryStats, String> {
    let conn = state.db.lock().unwrap_or_else(|p| p.into_inner());
    memory::clear(&conn).map_err(|e| e.to_string())?;
    memory::stats(&conn).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_app_info(state: State<'_, AppState>) -> AppInfo {
    let settings = lock(&state.settings);
    let ffprobe = std::process::Command::new("ffprobe")
        .arg("-version")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        platform: format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        config_path: config::settings_path().to_string_lossy().to_string(),
        provider_label: settings.provider.kind.label().to_string(),
        ffprobe,
    }
}
