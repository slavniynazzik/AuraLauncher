use std::sync::Arc;

use aura_shared::{
    validate_client_file_path_input, validate_login_input, validate_new_client_file,
    validate_profile_patch, validate_register_input, validate_settings_patch,
    validate_whitelist_name, BackendApi, BootstrapData, ClientManifest, LauncherConfig, Profile,
    ServerStats, Session, Settings, Whitelist, APP_VERSION, DEFAULT_JAVA_MAJOR,
    DEFAULT_SERVER_VERSION,
};
use serde_json::Value;
use tauri::{State, WebviewWindow};

use crate::channels;
use crate::launcher::LauncherService;
use crate::state::{AppState, PublicData};

type SharedState = Arc<AppState>;

/* ------------------------------------------------------------------ */
/* App / auth / profile                                                */
/* ------------------------------------------------------------------ */

#[tauri::command]
pub async fn app_bootstrap(
    state: State<'_, SharedState>,
    launcher: State<'_, Arc<LauncherService>>,
    window: WebviewWindow,
) -> Result<BootstrapData, String> {
    let settings = state.settings();
    let snapshot = state.server_snapshot();
    state.set_maximized(window.is_maximized().unwrap_or(false));
    let config = LauncherConfig {
        version: snapshot
            .server
            .as_ref()
            .map(|server| server.version.clone())
            .unwrap_or_else(|| DEFAULT_SERVER_VERSION.to_string()),
        java_major: DEFAULT_JAVA_MAJOR,
        memory_mb: settings.memory_mb,
    };
    Ok(BootstrapData {
        profile: state.session().map(|session| session.profile),
        mode: state.mode(),
        server: snapshot.server,
        news: snapshot.news,
        config,
        settings,
        stats: state.stats(),
        launch: launcher.get_state(),
        logs: launcher.get_logs(),
        app_version: APP_VERSION.to_string(),
        data_dir: state.paths.user_data.to_string_lossy().into_owned(),
        cache_dir: state.paths.cache_dir.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
pub async fn auth_login(state: State<'_, SharedState>, payload: Value) -> Result<Profile, String> {
    let input = validate_login_input(&payload)?;
    let backend = state.backend();
    let next = backend
        .login(&input.login, &input.password)
        .await
        .map_err(|error| error.message)?;
    let profile = next.profile.clone();
    state.set_session(Some(next)).await?;
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn(async move {
        shared.refresh_public_data(true).await;
    });
    Ok(profile)
}

#[tauri::command]
pub async fn auth_register(state: State<'_, SharedState>, payload: Value) -> Result<Profile, String> {
    let input = validate_register_input(&payload)?;
    let backend = state.backend();
    let next = backend
        .register(&input)
        .await
        .map_err(|error| error.message)?;
    let profile = next.profile.clone();
    state.set_session(Some(next)).await?;
    let shared = Arc::clone(state.inner());
    tauri::async_runtime::spawn(async move {
        shared.refresh_public_data(true).await;
    });
    Ok(profile)
}

#[tauri::command]
pub async fn auth_password(state: State<'_, SharedState>, password: String, next: String) -> Result<(), String> {
    let session = state.session().ok_or_else(|| "Требуется авторизация".to_string())?;
    if next.encode_utf16().count() < 6 || next.encode_utf16().count() > 128 ||
        next.chars().any(char::is_whitespace) || password == next {
        return Err("Выберите другой пароль от 6 до 128 символов без пробелов".into());
    }
    state.backend().change_password(&session.access_token, &password, &next)
        .await.map_err(|error| error.message)
}

#[tauri::command]
pub async fn profile_update(state: State<'_, SharedState>, payload: Value) -> Result<Profile, String> {
    let patch = validate_profile_patch(&payload)?;
    let session = state
        .session()
        .ok_or_else(|| "Требуется авторизация".to_string())?;
    let backend = state.backend();
    let profile = backend
        .update_profile(&session.access_token, &patch)
        .await
        .map_err(|error| error.message)?;
    // Re-read the session: a background refresh may have rotated the tokens meanwhile.
    if let Some(mut current) = state.session() {
        current.profile = profile.clone();
        state.set_session(Some(current)).await?;
    }
    Ok(profile)
}

#[tauri::command]
pub async fn auth_logout(state: State<'_, SharedState>) -> Result<(), String> {
    let current = state.session();
    state.set_session(None).await?;
    if let Some(session) = current {
        let backend = state.backend();
        tauri::async_runtime::spawn(async move {
            let _ = backend.logout(&session.access_token).await;
        });
    }
    Ok(())
}

#[tauri::command]
pub async fn auth_refresh(state: State<'_, SharedState>) -> Result<Option<Profile>, String> {
    let Some(session) = state.session() else {
        return Ok(None);
    };
    match state.refresh_session(Some(&session.access_token)).await {
        Ok(next) => Ok(Some(next.profile)),
        Err(_) if state.session().is_none() => Ok(None),
        Err(message) => Err(message),
    }
}

/* ------------------------------------------------------------------ */
/* Public data / settings                                              */
/* ------------------------------------------------------------------ */

#[tauri::command]
pub async fn server_refresh(state: State<'_, SharedState>) -> Result<PublicData, String> {
    state.refresh_public_data(true).await;
    Ok(state.server_snapshot())
}

#[tauri::command]
pub async fn settings_update(state: State<'_, SharedState>, payload: Value) -> Result<Settings, String> {
    let patch = validate_settings_patch(&payload)?;
    let previous_api = state.settings().api_base_url;
    let next = state.update_settings(patch).await?;
    if next.api_base_url != previous_api {
        let shared = Arc::clone(state.inner());
        tauri::async_runtime::spawn(async move {
            shared.refresh_public_data(true).await;
        });
    }
    Ok(next)
}

/* ------------------------------------------------------------------ */
/* Admin panel                                                         */
/* ------------------------------------------------------------------ */

async fn admin_context(state: &AppState) -> Result<(Session, Arc<dyn BackendApi>), String> {
    let current = state
        .session()
        .ok_or_else(|| "Требуется авторизация".to_string())?;
    if !aura_shared::is_admin(Some(&current.profile)) {
        return Err("Доступ запрещён: требуется роль администратора".to_string());
    }
    let session = state.ensure_session_fresh().await?;
    if !aura_shared::is_admin(Some(&session.profile)) {
        return Err("Доступ запрещён: требуется роль администратора".to_string());
    }
    Ok((session, state.backend()))
}

#[tauri::command]
pub async fn admin_player(state: State<'_, SharedState>, payload: Value) -> Result<Value, String> {
    let (session, backend) = admin_context(&state).await?;
    if !matches!(payload["action"].as_str(), Some("stats" | "ban" | "unban" | "grant" | "reset")) {
        return Err("Неизвестное действие".into());
    }
    backend.admin_player(&session.access_token, &payload).await.map_err(|e| e.message)
}

#[tauri::command]
pub async fn admin_invite(state: State<'_, SharedState>, payload: Value) -> Result<Value, String> {
    let name = validate_whitelist_name(&payload)?;
    let (session, backend) = admin_context(&state).await?;
    backend.admin_invite(&session.access_token, &name).await.map_err(|e| e.message)
}

#[tauri::command]
pub async fn admin_server_files(state: State<'_, SharedState>, path: String) -> Result<Value, String> {
    let (session, backend) = admin_context(&state).await?;
    backend.server_files(&session.access_token, &path).await.map_err(|e| e.message)
}

#[tauri::command]
pub async fn admin_publish_news(state: State<'_, SharedState>, payload: Value) -> Result<Vec<aura_shared::NewsItem>, String> {
    let (session, backend) = admin_context(&state).await?;
    backend.publish_news(&session.access_token, &payload).await.map_err(|e| e.message)
}

#[tauri::command]
pub async fn admin_client_files(state: State<'_, SharedState>) -> Result<ClientManifest, String> {
    let (session, backend) = admin_context(&state).await?;
    backend
        .get_client_files(&session.access_token)
        .await
        .map_err(|error| error.message)
}

#[tauri::command]
pub async fn admin_add_client_file(
    state: State<'_, SharedState>,
    payload: Value,
) -> Result<ClientManifest, String> {
    let input = validate_new_client_file(&payload)?;
    let (session, backend) = admin_context(&state).await?;
    backend
        .add_client_file(&session.access_token, &input)
        .await
        .map_err(|error| error.message)
}

#[tauri::command]
pub async fn admin_remove_client_file(
    state: State<'_, SharedState>,
    payload: Value,
) -> Result<ClientManifest, String> {
    let path = validate_client_file_path_input(&payload)?;
    let (session, backend) = admin_context(&state).await?;
    backend
        .remove_client_file(&session.access_token, &path)
        .await
        .map_err(|error| error.message)
}

#[tauri::command]
pub async fn admin_server_stats(state: State<'_, SharedState>) -> Result<ServerStats, String> {
    let (session, backend) = admin_context(&state).await?;
    backend
        .get_server_stats(&session.access_token)
        .await
        .map_err(|error| error.message)
}

#[tauri::command]
pub async fn admin_whitelist(state: State<'_, SharedState>) -> Result<Whitelist, String> {
    let (session, backend) = admin_context(&state).await?;
    backend
        .get_whitelist(&session.access_token)
        .await
        .map_err(|error| error.message)
}

#[tauri::command]
pub async fn admin_whitelist_add(
    state: State<'_, SharedState>,
    payload: Value,
) -> Result<Whitelist, String> {
    let name = validate_whitelist_name(&payload)?;
    let (session, backend) = admin_context(&state).await?;
    backend
        .add_whitelist_entry(&session.access_token, &name)
        .await
        .map_err(|error| error.message)
}

#[tauri::command]
pub async fn admin_whitelist_remove(
    state: State<'_, SharedState>,
    payload: Value,
) -> Result<Whitelist, String> {
    let name = validate_whitelist_name(&payload)?;
    let (session, backend) = admin_context(&state).await?;
    backend
        .remove_whitelist_entry(&session.access_token, &name)
        .await
        .map_err(|error| error.message)
}

/* ------------------------------------------------------------------ */
/* Launch                                                              */
/* ------------------------------------------------------------------ */

#[tauri::command]
pub async fn sync_client_files(launcher: State<'_, Arc<LauncherService>>) -> Result<(), String> {
    launcher.start(true).await
}

#[tauri::command]
pub async fn launch_play(launcher: State<'_, Arc<LauncherService>>) -> Result<(), String> {
    launcher.play().await
}

#[tauri::command]
pub async fn launch_stop(launcher: State<'_, Arc<LauncherService>>) -> Result<(), String> {
    launcher.stop().await
}

#[tauri::command]
pub async fn launch_logs(
    launcher: State<'_, Arc<LauncherService>>,
) -> Result<Vec<aura_shared::LogLine>, String> {
    Ok(launcher.get_logs())
}

/* ------------------------------------------------------------------ */
/* Window controls (custom titlebar, decorations are disabled)         */
/* ------------------------------------------------------------------ */

#[tauri::command]
pub async fn window_minimize(window: WebviewWindow) -> Result<(), String> {
    window.minimize().map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn window_toggle_maximize(
    state: State<'_, SharedState>,
    window: WebviewWindow,
) -> Result<(), String> {
    let maximized = window.is_maximized().unwrap_or(false);
    if maximized {
        window.unmaximize().map_err(|error| error.to_string())?;
    } else {
        window.maximize().map_err(|error| error.to_string())?;
    }
    let next = !maximized;
    state.set_maximized(next);
    state.emit(channels::EVT_WINDOW_MAXIMIZED, next);
    Ok(())
}

#[tauri::command]
pub async fn window_close(window: WebviewWindow) -> Result<(), String> {
    window.close().map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn window_is_maximized(window: WebviewWindow) -> Result<bool, String> {
    Ok(window.is_maximized().unwrap_or(false))
}

#[tauri::command]
pub async fn window_start_dragging(window: WebviewWindow) -> Result<(), String> {
    window.start_dragging().map_err(|error| error.to_string())
}

#[tauri::command]
pub fn open_telegram() -> Result<(), String> {
    const URL: &str = "https://t.me/+gJBp2bgvWLNkYmQy";
    #[cfg(target_os = "windows")]
    let opener = std::path::PathBuf::from(std::env::var_os("SystemRoot").ok_or("Windows не найдена")?)
        .join("explorer.exe");
    #[cfg(target_os = "macos")]
    let opener = "open";
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let opener = "xdg-open";
    std::process::Command::new(opener)
        .arg(URL)
        .spawn()
        .map(|_| ())
        .map_err(|_| "Не удалось открыть Telegram".to_string())
}
