use std::sync::Arc;

use aura_shared::{
    validate_login_input, validate_profile_patch, validate_register_input, validate_settings_patch,
    BootstrapData, LauncherConfig, Profile, Settings, APP_VERSION, DEFAULT_JAVA_MAJOR,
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
    let backend = state.backend();
    match backend.refresh(&session.refresh_token).await {
        Ok(next) => {
            let profile = next.profile.clone();
            state.set_session(Some(next)).await?;
            Ok(Some(profile))
        }
        Err(_) => {
            state.set_session(None).await?;
            Ok(None)
        }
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
/* Launch                                                              */
/* ------------------------------------------------------------------ */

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
