use std::path::PathBuf;

use aura_shared::APP_NAME;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    pub user_data: PathBuf,
    pub instance_dir: PathBuf,
    pub settings_file: PathBuf,
    pub session_file: PathBuf,
    pub stats_file: PathBuf,
    /// Client files delivered by the last successful launch (for cleanup).
    pub applied_manifest_file: PathBuf,
    /// Shared, content-addressed cache (libraries, assets, Java, authlib-injector).
    pub cache_dir: PathBuf,
    pub libraries_dir: PathBuf,
    pub assets_dir: PathBuf,
    pub versions_dir: PathBuf,
    pub natives_dir: PathBuf,
}

fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn home_dir() -> PathBuf {
    env_path("USERPROFILE")
        .or_else(|| env_path("HOME"))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn app_data_dir() -> PathBuf {
    env_path("APPDATA").unwrap_or_else(|| home_dir().join("AppData").join("Roaming"))
}

fn local_app_data_dir() -> PathBuf {
    env_path("LOCALAPPDATA").unwrap_or_else(|| home_dir().join("AppData").join("Local"))
}

/// Config and small data stay in `%APPDATA%\AuraLauncher`, while large downloadable
/// artifacts go to `%LOCALAPPDATA%\AuraLauncher\cache` so they do not roam.
pub fn get_paths() -> AppPaths {
    get_paths_in(app_data_dir(), local_app_data_dir())
}

pub fn get_paths_in(app_data: PathBuf, local_app_data: PathBuf) -> AppPaths {
    let user_data = app_data.join(APP_NAME);
    let cache_dir = local_app_data.join(APP_NAME).join("cache");
    let instance_dir = user_data.join("instances").join("main");

    AppPaths {
        settings_file: user_data.join("config").join("settings.json"),
        session_file: user_data.join("config").join("session.bin"),
        stats_file: user_data.join("data").join("stats.json"),
        applied_manifest_file: user_data.join("data").join("applied-manifest.json"),
        libraries_dir: cache_dir.join("libraries"),
        assets_dir: cache_dir.join("assets"),
        versions_dir: cache_dir.join("versions"),
        natives_dir: instance_dir.join("natives"),
        instance_dir,
        cache_dir,
        user_data,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_roaming_and_local_layout() {
        let paths = get_paths_in(PathBuf::from("C:/Roaming"), PathBuf::from("C:/Local"));
        assert_eq!(paths.user_data, PathBuf::from("C:/Roaming/AuraLauncher"));
        assert_eq!(
            paths.settings_file,
            PathBuf::from("C:/Roaming/AuraLauncher/config/settings.json")
        );
        assert_eq!(
            paths.session_file,
            PathBuf::from("C:/Roaming/AuraLauncher/config/session.bin")
        );
        assert_eq!(
            paths.stats_file,
            PathBuf::from("C:/Roaming/AuraLauncher/data/stats.json")
        );
        assert_eq!(
            paths.applied_manifest_file,
            PathBuf::from("C:/Roaming/AuraLauncher/data/applied-manifest.json")
        );
        assert_eq!(
            paths.instance_dir,
            PathBuf::from("C:/Roaming/AuraLauncher/instances/main")
        );
        assert_eq!(
            paths.cache_dir,
            PathBuf::from("C:/Local/AuraLauncher/cache")
        );
        assert_eq!(
            paths.libraries_dir,
            PathBuf::from("C:/Local/AuraLauncher/cache/libraries")
        );
        assert_eq!(
            paths.natives_dir,
            PathBuf::from("C:/Roaming/AuraLauncher/instances/main/natives")
        );
    }
}
