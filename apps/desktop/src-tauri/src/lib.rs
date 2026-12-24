pub mod app;
pub mod backend;
pub mod channels;
pub mod launcher;
pub mod paths;
pub mod session_store;
pub mod state;
pub mod stats;
pub mod store;

use std::sync::Arc;

use tauri::Manager;

use crate::launcher::LauncherService;
use crate::state::{load_initial_state, AppState};

/// Blocks webview navigation away from the bundled app (or the Vite dev server
/// in debug runs), so a stray link cannot load remote content inside the shell.
fn navigation_guard() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("aura-navigation-guard")
        .on_navigation(|_webview, url| match url.scheme() {
            "about" => url.path() == "blank",
            "tauri" => url.host_str() == Some("localhost"),
            "http" | "https" => {
                url.host_str() == Some("tauri.localhost")
                    || (cfg!(dev)
                        && url.host_str() == Some("localhost")
                        && url.port() == Some(5173))
            }
            _ => false,
        })
        .build()
}

pub fn run() {
    let context = tauri::generate_context!();
    let app = tauri::Builder::default()
        .plugin(navigation_guard())
        // Must be the first plugin: a second launch is handed to the running instance.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let paths = paths::get_paths();
            let (settings, session, stats) = load_initial_state(&paths);
            let state = Arc::new(AppState::new(paths, settings, session.clone(), stats));
            state.attach_app(app.handle().clone());
            let launcher = LauncherService::new(Arc::clone(&state));

            // Initial public data. The demo backend is local and fast, so the first
            // bootstrap already contains it; a remote API is refreshed in the background
            // and delivered through `server:updated` (never blocking window creation).
            if state.mode() == aura_shared::BackendMode::Demo {
                tauri::async_runtime::block_on(state.refresh_public_data(false));
            } else {
                let shared = Arc::clone(&state);
                tauri::async_runtime::spawn(async move {
                    shared.refresh_public_data(true).await;
                });
            }

            // Validate a restored session in the background; the UI re-renders on completion.
            if let Some(current) = session {
                let shared = Arc::clone(&state);
                tauri::async_runtime::spawn(async move {
                    let backend = shared.backend();
                    if let Ok(next) = backend.refresh(&current.refresh_token).await {
                        // Only apply if the user is still signed in with the same session.
                        if shared
                            .session()
                            .is_some_and(|session| session.refresh_token == current.refresh_token)
                        {
                            let _ = shared.set_session(Some(next)).await;
                        }
                    }
                });
            }

            app.manage(state);
            app.manage(launcher);
            Ok(())
        })
        .on_page_load(|webview, payload| {
            if matches!(
                payload.event(),
                tauri::webview::PageLoadEvent::Finished
            ) {
                let window = webview.window();
                let _ = window.show();
                let _ = window.set_focus();
            }
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Resized(_) = event {
                if let Some(state) = window.app_handle().try_state::<Arc<AppState>>() {
                    let maximized = window.is_maximized().unwrap_or(false);
                    if state.set_maximized(maximized) {
                        state.emit(channels::EVT_WINDOW_MAXIMIZED, maximized);
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            app::app_bootstrap,
            app::auth_login,
            app::auth_register,
            app::profile_update,
            app::auth_logout,
            app::auth_refresh,
            app::server_refresh,
            app::settings_update,
            app::admin_client_files,
            app::admin_add_client_file,
            app::admin_remove_client_file,
            app::admin_server_stats,
            app::admin_whitelist,
            app::admin_whitelist_add,
            app::admin_whitelist_remove,
            app::launch_play,
            app::launch_stop,
            app::launch_logs,
            app::window_minimize,
            app::window_toggle_maximize,
            app::window_close,
            app::window_is_maximized,
            app::window_start_dragging,
        ])
        .build(context)
        .expect("Не удалось инициализировать AuraLauncher");

    app.run(|handle, event| {
        if matches!(
            event,
            tauri::RunEvent::Exit | tauri::RunEvent::ExitRequested { .. }
        ) {
            // Closing the launcher must never leave the JVM running in the background.
            if let Some(launcher) = handle.try_state::<Arc<LauncherService>>() {
                launcher.shutdown_blocking();
            }
        }
    });
}
