use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use aura_shared::{
    BackendApi, BackendMode, NewsItem, ServerInfo, Session, Settings, SettingsPatch, Stats,
    MAX_MEMORY_MB, MIN_MEMORY_MB,
};
use chrono::Local;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use crate::backend::BackendProvider;
use crate::channels;
use crate::paths::AppPaths;
use crate::session_store::{clear_stored_session, decrypt_session, load_stored_session, save_stored_session};
use crate::stats::{add_play_session, sanitize_stats};
use crate::store::{read_json_value, write_json_atomic};

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// Payload of the `server:updated` event and of the `refresh_server` command.
#[derive(Debug, Clone, Serialize)]
pub struct PublicData {
    pub server: Option<ServerInfo>,
    pub news: Vec<NewsItem>,
}

/// Shared core state. Tokens never leave this process; the renderer only receives profiles.
pub struct AppState {
    pub paths: AppPaths,
    pub backend: BackendProvider,
    settings: Mutex<Settings>,
    session: Mutex<Option<Session>>,
    stats: Mutex<Stats>,
    server_info: Mutex<Option<ServerInfo>>,
    news: Mutex<Vec<NewsItem>>,
    app: OnceLock<AppHandle>,
    session_lock: tokio::sync::Mutex<()>,
    stats_lock: tokio::sync::Mutex<()>,
    settings_lock: tokio::sync::Mutex<()>,
    maximized: AtomicBool,
}

impl AppState {
    pub fn new(paths: AppPaths, settings: Settings, session: Option<Session>, stats: Stats) -> Self {
        let accounts_file = paths.user_data.join("data").join("demo-accounts.json");
        let backend = BackendProvider::new(accounts_file);
        Self {
            paths,
            backend,
            settings: Mutex::new(settings),
            session: Mutex::new(session),
            stats: Mutex::new(stats),
            server_info: Mutex::new(None),
            news: Mutex::new(Vec::new()),
            app: OnceLock::new(),
            session_lock: tokio::sync::Mutex::new(()),
            stats_lock: tokio::sync::Mutex::new(()),
            settings_lock: tokio::sync::Mutex::new(()),
            maximized: AtomicBool::new(false),
        }
    }

    pub fn attach_app(&self, app: AppHandle) {
        let _ = self.app.set(app);
    }

    pub fn app_handle(&self) -> Option<&AppHandle> {
        self.app.get()
    }

    pub fn emit<T: Serialize + Clone>(&self, event: &str, payload: T) {
        if let Some(app) = self.app.get() {
            let _ = app.emit(event, payload);
        }
    }

    pub fn settings(&self) -> Settings {
        self.settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn backend(&self) -> Arc<dyn BackendApi> {
        self.backend.get(&self.settings())
    }

    pub fn mode(&self) -> BackendMode {
        self.backend.mode(&self.settings())
    }

    pub fn session(&self) -> Option<Session> {
        self.session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn stats(&self) -> Stats {
        self.stats
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    pub fn server_snapshot(&self) -> PublicData {
        PublicData {
            server: self
                .server_info
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
            news: self
                .news
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .clone(),
        }
    }

    pub fn persist_session_blocking(&self, next: Option<&Session>) -> Result<(), String> {
        match next {
            Some(session) => {
                let data = crate::session_store::encrypt_session(session)?;
                write_buffer_sync(&self.paths.session_file, &data).map_err(|error| error.to_string())
            }
            None => {
                let _ = std::fs::remove_file(&self.paths.session_file);
                Ok(())
            }
        }
    }

    /// Persists the session first, then publishes it in memory.
    pub async fn set_session(&self, next: Option<Session>) -> Result<(), String> {
        let _guard = self.session_lock.lock().await;
        match &next {
            Some(session) => save_stored_session(&self.paths.session_file, session).await?,
            None => clear_stored_session(&self.paths.session_file).await,
        }
        *self
            .session
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = next;
        Ok(())
    }

    pub async fn ensure_session_fresh(&self) -> Result<Session, String> {
        self.refresh_session(None).await
    }

    // Serialize token rotation with login/logout. A concurrent caller may already
    // have renewed the token that received a 401.
    pub async fn refresh_session(&self, rejected: Option<&str>) -> Result<Session, String> {
        let _guard = self.session_lock.lock().await;
        let current = self.session().ok_or_else(|| "Войдите в аккаунт".to_string())?;
        if rejected.map_or(current.expires_at - now_ms() > 120_000, |old| old != current.access_token) {
            return Ok(current);
        }
        match self.backend().refresh(&current.refresh_token).await {
            Ok(next) => {
                save_stored_session(&self.paths.session_file, &next).await?;
                *self.session.lock().unwrap_or_else(|e| e.into_inner()) = Some(next.clone());
                Ok(next)
            }
            Err(e) if matches!(e.status, 401 | 403) => {
                clear_stored_session(&self.paths.session_file).await;
                *self.session.lock().unwrap_or_else(|e| e.into_inner()) = None;
                let message = "Сессия истекла. Войдите снова с ником и паролем.";
                self.emit("session-expired", message);
                Err(message.to_string())
            }
            Err(e) => Err(e.message),
        }
    }

    pub async fn update_settings(&self, patch: SettingsPatch) -> Result<Settings, String> {
        let _guard = self.settings_lock.lock().await;
        let current = self.settings();
        let next = patch.apply(&current);
        write_json_atomic(&self.paths.settings_file, &next)
            .await
            .map_err(|error| error.to_string())?;
        *self
            .settings
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = next.clone();
        Ok(next)
    }

    /// Adds playtime and notifies the renderer; returns the updated stats.
    pub async fn add_playtime(&self, seconds: f64) -> Result<Stats, String> {
        let _guard = self.stats_lock.lock().await;
        let current = self.stats();
        let next = add_play_session(&current, seconds, Local::now());
        if next == current {
            return Ok(next);
        }
        let previous = self
            .stats
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone();
        *self
            .stats
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = next.clone();
        if let Err(error) = write_json_atomic(&self.paths.stats_file, &next).await {
            *self
                .stats
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = previous;
            return Err(error.to_string());
        }
        self.emit(channels::EVT_STATS_UPDATED, &next);
        Ok(next)
    }

    /// Refreshes server info and news using the current backend. Keeps previous data on failure.
    pub async fn refresh_public_data(&self, notify: bool) {
        let backend = self.backend();
        let (server_result, news_result) = tokio::join!(backend.get_server(), backend.get_news());
        match (server_result, news_result) {
            (Ok(server), Ok(news)) => {
                *self
                    .server_info
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(server);
                *self
                    .news
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = news;
            }
            (server, news) => {
                if let Err(error) = server {
                    eprintln!("[aura] Не удалось обновить данные сервера: {error}");
                }
                if let Err(error) = news {
                    eprintln!("[aura] Не удалось обновить данные сервера: {error}");
                }
            }
        }
        if notify {
            let data = self.server_snapshot();
            self.emit(channels::EVT_SERVER_UPDATED, &data);
        }
    }

    pub fn set_maximized(&self, maximized: bool) -> bool {
        self.maximized.swap(maximized, Ordering::SeqCst) != maximized
    }

    pub fn is_maximized(&self) -> bool {
        self.maximized.load(Ordering::SeqCst)
    }
}

/// Minimal synchronous atomic write used only when persisting the session at exit.
fn write_buffer_sync(file: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = file.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, file)
}

fn load_initial_settings_sync(raw: Option<Value>) -> Settings {
    let mut settings = Settings::default();
    if let Some(map) = raw.as_ref().and_then(Value::as_object) {
        if let Some(memory) = map.get("memoryMb").and_then(Value::as_f64) {
            if memory.is_finite() {
                settings.memory_mb = memory.round().clamp(f64::from(MIN_MEMORY_MB), f64::from(MAX_MEMORY_MB)) as u32;
            }
        }
        if let Some(api) = map.get("apiBaseUrl").and_then(Value::as_str) {
            settings.api_base_url = api.to_string();
        }
        if let Some(java) = map.get("javaPath").and_then(Value::as_str) {
            settings.java_path = java.to_string();
        }
        if let Some(minimize) = map.get("minimizeOnLaunch").and_then(Value::as_bool) {
            settings.minimize_on_launch = minimize;
        }
    }
    if settings.api_base_url.trim().is_empty() {
        settings.api_base_url = "https://1.msk.game.apexnodes.xyz:24388".into();
    }
    aura_shared::normalize_settings(settings)
}

fn read_value_sync(file: &Path) -> Option<Value> {
    let raw = std::fs::read_to_string(file).ok()?;
    serde_json::from_str(&raw).ok()
}

fn load_initial_stats_sync(raw: Option<Value>) -> Stats {
    match raw {
        Some(value) => sanitize_stats(&value),
        None => Stats::default(),
    }
}

fn load_initial_session_sync(raw: Option<Vec<u8>>) -> Option<Session> {
    let bytes = raw?;
    if bytes.len() < 8 {
        return None;
    }
    decrypt_session(&bytes).ok()
}

/// Loads settings, session and stats at startup (all local, fast file reads).
pub fn load_initial_state(paths: &AppPaths) -> (Settings, Option<Session>, Stats) {
    let settings = load_initial_settings_sync(read_value_sync(&paths.settings_file));
    // Older builds stored demo and online sessions in the same file.
    let session = load_initial_session_sync(std::fs::read(&paths.session_file).ok())
        .filter(|s| s.access_token.starts_with("demo.") == settings.api_base_url.is_empty());
    let stats = load_initial_stats_sync(read_value_sync(&paths.stats_file));
    (settings, session, stats)
}

/// Async helper kept for parity with the Electron store and future callers/tests.
pub async fn load_settings_from_disk(file: &Path) -> Settings {
    load_initial_settings_sync(read_json_value(file).await)
}

pub async fn load_session_from_disk(file: &Path) -> Option<Session> {
    load_stored_session(file).await
}

pub async fn load_stats_from_disk(file: &Path) -> Stats {
    load_initial_stats_sync(read_json_value(file).await)
}
