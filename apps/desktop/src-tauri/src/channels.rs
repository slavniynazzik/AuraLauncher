/// Event names used between the Rust core and the renderer. They deliberately
/// mirror the channel names from `packages/shared` so the renderer bridge only
/// has to swap `ipcRenderer.on` for Tauri's `listen`.
pub const EVT_LAUNCH_EVENT: &str = "launch:event";
pub const EVT_LAUNCH_LOG: &str = "launch:log";
pub const EVT_SERVER_UPDATED: &str = "server:updated";
pub const EVT_STATS_UPDATED: &str = "stats:updated";
pub const EVT_WINDOW_MAXIMIZED: &str = "window:maximized";
