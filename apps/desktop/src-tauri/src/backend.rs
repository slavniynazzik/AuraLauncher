use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use aura_auth::HttpBackendApi;
use aura_mock_backend::DemoBackend;
use aura_shared::{BackendApi, BackendMode, Settings};

/// Selects the backend implementation. An empty `apiBaseUrl` means the built-in
/// demo backend (persisted to `accountsFile`); otherwise calls go to the HTTP API.
pub struct BackendProvider {
    accounts_file: PathBuf,
    demo: OnceLock<Arc<dyn BackendApi>>,
}

impl BackendProvider {
    pub fn new(accounts_file: PathBuf) -> Self {
        Self {
            accounts_file,
            demo: OnceLock::new(),
        }
    }

    pub fn accounts_file(&self) -> &Path {
        &self.accounts_file
    }

    pub fn get(&self, settings: &Settings) -> Arc<dyn BackendApi> {
        let url = settings.api_base_url.trim();
        if url.is_empty() {
            self.demo
                .get_or_init(|| {
                    Arc::new(DemoBackend::new(Some(self.accounts_file.clone()))) as Arc<dyn BackendApi>
                })
                .clone()
        } else {
            Arc::new(HttpBackendApi::new(url))
        }
    }

    pub fn mode(&self, settings: &Settings) -> BackendMode {
        if settings.api_base_url.trim().is_empty() {
            BackendMode::Demo
        } else {
            BackendMode::Http
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_accounts(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aura-backend-{name}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("data").join("demo-accounts.json")
    }

    #[test]
    fn picks_demo_singleton_or_http_backend() {
        let file = temp_accounts("select");
        let provider = BackendProvider::new(file.clone());
        let demo_settings = Settings::default();
        assert_eq!(provider.mode(&demo_settings), BackendMode::Demo);

        let first = provider.get(&demo_settings);
        let second = provider.get(&demo_settings);
        assert_eq!(first.mode(), BackendMode::Demo);
        assert!(Arc::ptr_eq(&first, &second));
        assert!(file.exists());

        let http_settings = Settings {
            api_base_url: "https://api.example.test".to_string(),
            ..Settings::default()
        };
        assert_eq!(provider.mode(&http_settings), BackendMode::Http);
        let http = provider.get(&http_settings);
        assert_eq!(http.mode(), BackendMode::Http);
        let _ = Arc::ptr_eq(&first, &http);
        let _ = std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap());
    }
}
