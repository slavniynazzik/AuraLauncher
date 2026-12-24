use std::collections::BTreeMap;
use std::fmt;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const APP_NAME: &str = "AuraLauncher";
/// Kept in sync with the root package.json / Cargo.toml; used for UI and the launcher_version JVM property.
pub const APP_VERSION: &str = "0.1.0";
pub const DEFAULT_SERVER_VERSION: &str = "26.3";
pub const DEFAULT_JAVA_MAJOR: u32 = 25;
pub const MIN_MEMORY_MB: u32 = 1024;
pub const MAX_MEMORY_MB: u32 = 16384;
pub const DEFAULT_MEMORY_MB: u32 = 4096;

/* ------------------------------------------------------------------ */
/* Domain models                                                       */
/* ------------------------------------------------------------------ */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UserRole {
    #[default]
    Player,
    Admin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SkinModel {
    #[default]
    Classic,
    Slim,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub uuid: String,
    pub name: String,
    /// `admin` unlocks the admin section; assigned by the backend, never by the renderer.
    #[serde(default)]
    pub role: UserRole,
    /// Data URL (PNG 64×64) or an https URL of the player's skin.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin_url: Option<String>,
    #[serde(default)]
    pub skin_model: SkinModel,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePatch {
    /// Empty string removes the custom skin. `None` leaves it unchanged.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skin_model: Option<SkinModel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub access_token: String,
    pub refresh_token: String,
    /// Unix epoch, ms.
    pub expires_at: i64,
    pub profile: Profile,
    /// Yggdrasil API root for authlib-injector. `None` means launch without the agent (demo).
    #[serde(default)]
    pub yggdrasil_root: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInfo {
    pub name: String,
    pub role: String,
    pub hours: f64,
    pub hue: f64,
    pub online: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub name: String,
    pub tagline: String,
    pub description: String,
    pub host: String,
    pub port: u16,
    pub version: String,
    pub online: u32,
    pub max_online: u32,
    pub players: Vec<PlayerInfo>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NewsIcon {
    Star,
    Sword,
    Crown,
    Spark,
    Leaf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewsItem {
    pub id: String,
    pub title: String,
    pub excerpt: String,
    pub body: String,
    pub tag: String,
    pub date: String,
    pub accent: [String; 2],
    pub icon: NewsIcon,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientFile {
    /// Relative path inside the game directory. Validated to stay inside it.
    pub path: String,
    pub url: String,
    pub sha1: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientManifest {
    pub version: String,
    pub files: Vec<ClientFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherConfig {
    pub version: String,
    pub java_major: u32,
    pub memory_mb: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub memory_mb: u32,
    /// Empty string = built-in demo backend.
    pub api_base_url: String,
    /// Optional override for the Java executable.
    pub java_path: String,
    pub minimize_on_launch: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            memory_mb: DEFAULT_MEMORY_MB,
            api_base_url: String::new(),
            java_path: String::new(),
            minimize_on_launch: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub total_seconds: u64,
    pub sessions: u64,
    /// ISO date (YYYY-MM-DD) -> seconds played that day.
    pub daily: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackendMode {
    Demo,
    Http,
}

#[async_trait]
pub trait BackendApi: Send + Sync {
    fn mode(&self) -> BackendMode;
    async fn login(&self, login: &str, password: &str) -> Result<Session, BackendError>;
    async fn register(&self, input: &RegisterInput) -> Result<Session, BackendError>;
    async fn refresh(&self, refresh_token: &str) -> Result<Session, BackendError>;
    async fn logout(&self, access_token: &str) -> Result<(), BackendError>;
    async fn update_profile(
        &self,
        access_token: &str,
        patch: &ProfilePatch,
    ) -> Result<Profile, BackendError>;
    async fn get_server(&self) -> Result<ServerInfo, BackendError>;
    async fn get_news(&self) -> Result<Vec<NewsItem>, BackendError>;
    async fn get_client_manifest(&self, access_token: &str) -> Result<ClientManifest, BackendError>;
    async fn get_launcher_config(&self) -> Result<LauncherConfig, BackendError>;
}

/// Error returned by a backend. `status == 0` means the request never reached the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendError {
    pub message: String,
    pub status: u16,
}

impl BackendError {
    pub fn new(message: impl Into<String>, status: u16) -> Self {
        Self {
            message: message.into(),
            status,
        }
    }
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for BackendError {}

impl From<String> for BackendError {
    fn from(message: String) -> Self {
        Self::new(message, 0)
    }
}

impl From<&str> for BackendError {
    fn from(message: &str) -> Self {
        Self::new(message, 0)
    }
}

/* ------------------------------------------------------------------ */
/* Launch state                                                        */
/* ------------------------------------------------------------------ */

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LaunchStatus {
    Idle,
    Preparing,
    Downloading,
    Launching,
    Running,
    Stopping,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchProgress {
    pub label: String,
    pub current: u64,
    pub total: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchState {
    pub status: LaunchStatus,
    pub message: String,
    pub progress: Option<LaunchProgress>,
    pub error: Option<String>,
    pub started_at: Option<i64>,
    /// Unix epoch (ms) when the game process actually started; null unless running.
    pub running_since: Option<i64>,
    /// Server address for quick play, shown while running.
    pub address: Option<String>,
}

impl Default for LaunchState {
    fn default() -> Self {
        Self {
            status: LaunchStatus::Idle,
            message: "Готов к запуску".to_string(),
            progress: None,
            error: None,
            started_at: None,
            running_since: None,
            address: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogStream {
    Stdout,
    Stderr,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogLine {
    pub ts: i64,
    pub stream: LogStream,
    pub line: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapData {
    pub profile: Option<Profile>,
    pub mode: BackendMode,
    pub server: Option<ServerInfo>,
    pub news: Vec<NewsItem>,
    pub config: LauncherConfig,
    pub settings: Settings,
    pub stats: Stats,
    pub launch: LaunchState,
    pub logs: Vec<LogLine>,
    pub app_version: String,
    pub data_dir: String,
    pub cache_dir: String,
}

/* ------------------------------------------------------------------ */
/* Validation schemas (IPC boundary)                                   */
/* ------------------------------------------------------------------ */

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoginInput {
    pub login: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegisterInput {
    pub login: String,
    pub password: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SettingsPatch {
    pub memory_mb: Option<u32>,
    pub api_base_url: Option<String>,
    pub java_path: Option<String>,
    pub minimize_on_launch: Option<bool>,
}

impl SettingsPatch {
    pub fn apply(&self, base: &Settings) -> Settings {
        let mut next = base.clone();
        if let Some(memory) = self.memory_mb {
            next.memory_mb = memory;
        }
        if let Some(url) = &self.api_base_url {
            next.api_base_url = url.clone();
        }
        if let Some(java) = &self.java_path {
            next.java_path = java.clone();
        }
        if let Some(minimize) = self.minimize_on_launch {
            next.minimize_on_launch = minimize;
        }
        normalize_settings(next)
    }
}

pub const MAX_SKIN_DATA_URL: usize = 400_000;

fn object_entries<'a>(
    value: &'a Value,
    allowed: &[&str],
    error: &str,
) -> Result<&'a serde_json::Map<String, Value>, String> {
    let map = value
        .as_object()
        .ok_or_else(|| error.to_string())?;
    if let Some(key) = map.keys().find(|key| !allowed.contains(&key.as_str())) {
        return Err(format!("Неизвестное поле: {key}"));
    }
    Ok(map)
}

fn char_len(value: &str) -> usize {
    value.chars().count()
}

pub fn validate_login_input(value: &Value) -> Result<LoginInput, String> {
    let map = object_entries(value, &["login", "password"], "Некорректные данные для входа")?;
    let login = map
        .get("login")
        .and_then(Value::as_str)
        .ok_or_else(|| "Некорректные данные для входа".to_string())?
        .trim();
    let password = map
        .get("password")
        .and_then(Value::as_str)
        .ok_or_else(|| "Некорректные данные для входа".to_string())?;

    let login_len = char_len(login);
    if login_len < 3 {
        return Err("Логин слишком короткий".to_string());
    }
    if login_len > 16 {
        return Err("Логин слишком длинный".to_string());
    }
    let password_len = char_len(password);
    if password_len < 6 {
        return Err("Пароль должен быть не короче 6 символов".to_string());
    }
    if password_len > 128 {
        return Err("Слишком длинный пароль".to_string());
    }
    Ok(LoginInput {
        login: login.to_string(),
        password: password.to_string(),
    })
}

pub fn is_valid_register_login(login: &str) -> bool {
    let bytes = login.as_bytes();
    (3..=16).contains(&bytes.len())
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

pub fn validate_register_input(value: &Value) -> Result<RegisterInput, String> {
    let map = object_entries(
        value,
        &["login", "password"],
        "Некорректные данные регистрации",
    )?;
    let login = map
        .get("login")
        .and_then(Value::as_str)
        .ok_or_else(|| "Некорректные данные регистрации".to_string())?
        .trim();
    let password = map
        .get("password")
        .and_then(Value::as_str)
        .ok_or_else(|| "Некорректные данные регистрации".to_string())?;

    if !is_valid_register_login(login) {
        return Err("Логин: 3–16 символов, буквы, цифры и «_»".to_string());
    }
    let password_len = char_len(password);
    if password_len < 6 {
        return Err("Пароль должен быть не короче 6 символов".to_string());
    }
    if password_len > 128 {
        return Err("Слишком длинный пароль".to_string());
    }
    Ok(RegisterInput {
        login: login.to_string(),
        password: password.to_string(),
    })
}

pub fn is_valid_skin_url(value: &str) -> bool {
    if value.is_empty() {
        return true;
    }
    if char_len(value) > MAX_SKIN_DATA_URL {
        return false;
    }
    if let Some(rest) = value.strip_prefix("data:image/png;base64,") {
        return !rest.is_empty()
            && rest
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='));
    }
    let lower = value.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("https://") {
        let _ = rest;
        // Reject whitespace and control characters in https links.
        return !value.chars().any(|ch| ch.is_whitespace() || ch.is_control());
    }
    false
}

pub fn validate_profile_patch(value: &Value) -> Result<ProfilePatch, String> {
    let map = object_entries(
        value,
        &["skinUrl", "skinModel"],
        "Некорректные данные профиля",
    )?;
    let mut patch = ProfilePatch::default();
    if let Some(raw) = map.get("skinUrl") {
        let skin = raw
            .as_str()
            .ok_or_else(|| "Некорректные данные профиля".to_string())?;
        if char_len(skin) > MAX_SKIN_DATA_URL {
            return Err("Файл скина слишком большой".to_string());
        }
        if !is_valid_skin_url(skin) {
            return Err("Скин должен быть PNG-файлом или https-ссылкой".to_string());
        }
        patch.skin_url = Some(skin.to_string());
    }
    if let Some(raw) = map.get("skinModel") {
        patch.skin_model = Some(match raw.as_str() {
            Some("classic") => SkinModel::Classic,
            Some("slim") => SkinModel::Slim,
            _ => return Err("Некорректные данные профиля".to_string()),
        });
    }
    Ok(patch)
}

pub fn is_valid_http_url(value: &str) -> bool {
    match url::Url::parse(value) {
        Ok(parsed) => matches!(parsed.scheme(), "http" | "https") && parsed.host_str().is_some(),
        Err(_) => false,
    }
}

pub fn validate_settings_patch(value: &Value) -> Result<SettingsPatch, String> {
    let bad = || "Некорректные настройки".to_string();
    let map = object_entries(
        value,
        &["memoryMb", "apiBaseUrl", "javaPath", "minimizeOnLaunch"],
        "Некорректные настройки",
    )?;
    let mut patch = SettingsPatch::default();

    if let Some(raw) = map.get("memoryMb") {
        let number = raw.as_f64().ok_or_else(bad)?;
        if !number.is_finite() || number.fract() != 0.0 {
            return Err(bad());
        }
        if number < f64::from(MIN_MEMORY_MB) || number > f64::from(MAX_MEMORY_MB) {
            return Err(bad());
        }
        patch.memory_mb = Some(number as u32);
    }
    if let Some(raw) = map.get("apiBaseUrl") {
        let url = raw.as_str().ok_or_else(bad)?;
        if !url.is_empty() && !is_valid_http_url(url) {
            return Err("Только http(s)".to_string());
        }
        patch.api_base_url = Some(url.to_string());
    }
    if let Some(raw) = map.get("javaPath") {
        let path = raw.as_str().ok_or_else(bad)?;
        if char_len(path) > 512 {
            return Err(bad());
        }
        patch.java_path = Some(path.to_string());
    }
    if let Some(raw) = map.get("minimizeOnLaunch") {
        patch.minimize_on_launch = Some(raw.as_bool().ok_or_else(bad)?);
    }
    Ok(patch)
}

/// Normalizes settings loaded from disk or patched over IPC.
pub fn normalize_settings(input: Settings) -> Settings {
    let memory = (input.memory_mb as f64).round();
    let memory_mb = if memory.is_finite() {
        memory.clamp(f64::from(MIN_MEMORY_MB), f64::from(MAX_MEMORY_MB)) as u32
    } else {
        DEFAULT_MEMORY_MB
    };
    let api_trimmed = input.api_base_url.trim();
    let api_base_url = if api_trimmed.starts_with("http://") || api_trimmed.starts_with("https://") {
        api_trimmed.trim_end_matches('/').to_string()
    } else {
        String::new()
    };
    Settings {
        memory_mb,
        api_base_url,
        java_path: input.java_path.trim().to_string(),
        minimize_on_launch: input.minimize_on_launch,
    }
}

pub fn is_admin(profile: Option<&Profile>) -> bool {
    matches!(profile.map(|p| p.role), Some(UserRole::Admin))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn login_schema_trims_and_validates() {
        let parsed = validate_login_input(&json!({"login": "  Steve_99 ", "password": "secret1"})).unwrap();
        assert_eq!(parsed.login, "Steve_99");
        assert_eq!(parsed.password, "secret1");

        assert!(validate_login_input(&json!({"login": "a", "password": "secret1"})).is_err());
        assert!(validate_login_input(&json!({"login": "Steve", "password": "123"})).is_err());
        assert!(validate_login_input(&json!({"login": 42, "password": "secret1"})).is_err());
        assert!(validate_login_input(&Value::Null).is_err());
    }

    #[test]
    fn register_schema_accepts_and_rejects() {
        let parsed = validate_register_input(&json!({"login": " Aura_Player1 ", "password": "secret1"})).unwrap();
        assert_eq!(parsed.login, "Aura_Player1");
        assert!(validate_register_input(&json!({"login": "ab", "password": "secret1"})).is_err());
        assert!(validate_register_input(&json!({"login": "a".repeat(17), "password": "secret1"})).is_err());
        assert!(validate_register_input(&json!({"login": "bad login", "password": "secret1"})).is_err());
        assert!(validate_register_input(&json!({"login": "кириллица", "password": "secret1"})).is_err());
        assert!(validate_register_input(&json!({"login": "Valid_1", "password": "12345"})).is_err());
        assert!(validate_register_input(&json!({"login": "Valid_1", "password": "x".repeat(129)})).is_err());
    }

    #[test]
    fn profile_patch_accepts_and_rejects() {
        assert_eq!(
            validate_profile_patch(&json!({"skinModel": "slim"})).unwrap(),
            ProfilePatch { skin_url: None, skin_model: Some(SkinModel::Slim) }
        );
        assert_eq!(validate_profile_patch(&json!({"skinUrl": ""})).unwrap().skin_url.as_deref(), Some(""));
        assert!(validate_profile_patch(&json!({"skinUrl": "https://cdn.example/skin.png"})).is_ok());
        assert!(validate_profile_patch(&json!({"skinUrl": "data:image/png;base64,iVBORw0KGgo="})).is_ok());
        let huge = format!("data:image/png;base64,{}", "A".repeat(400_000));
        assert!(validate_profile_patch(&json!({"skinUrl": huge})).is_err());
        assert!(validate_profile_patch(&json!({"skinUrl": "http://cdn.example/skin.png"})).is_err());
        assert!(validate_profile_patch(&json!({"skinUrl": "data:image/jpeg;base64,AAAA"})).is_err());
        assert!(validate_profile_patch(&json!({"skinUrl": "javascript:alert(1)"})).is_err());
        assert!(validate_profile_patch(&json!({"skinModel": "wide"})).is_err());
        assert!(validate_profile_patch(&json!({"role": "admin"})).is_err());
    }

    #[test]
    fn settings_patch_accepts_and_rejects() {
        assert_eq!(validate_settings_patch(&json!({"memoryMb": 4096})).unwrap().memory_mb, Some(4096));
        assert!(validate_settings_patch(&json!({"apiBaseUrl": "https://api.aura-craft.example"})).is_ok());
        assert!(validate_settings_patch(&json!({"apiBaseUrl": ""})).is_ok());
        assert!(validate_settings_patch(&json!({"javaPath": "", "minimizeOnLaunch": false})).is_ok());
        assert!(validate_settings_patch(&json!({"memoryMb": 512})).is_err());
        assert!(validate_settings_patch(&json!({"memoryMb": 32768})).is_err());
        assert!(validate_settings_patch(&json!({"memoryMb": 4096.5})).is_err());
        assert!(validate_settings_patch(&json!({"apiBaseUrl": "ftp://example.com"})).is_err());
        assert!(validate_settings_patch(&json!({"apiBaseUrl": "not a url"})).is_err());
        assert!(validate_settings_patch(&json!({"unknownKey": true})).is_err());
    }

    #[test]
    fn normalize_settings_clamps_and_cleans() {
        let normalized = normalize_settings(Settings {
            memory_mb: 200,
            api_base_url: " https://api.example/// ".to_string(),
            java_path: "  C:/java/bin/java.exe ".to_string(),
            minimize_on_launch: false,
        });
        assert_eq!(normalized.memory_mb, MIN_MEMORY_MB);
        assert_eq!(normalized.api_base_url, "https://api.example");
        assert_eq!(normalized.java_path, "C:/java/bin/java.exe");
        assert!(!normalized.minimize_on_launch);

        let cleared = normalize_settings(Settings {
            memory_mb: 99999,
            api_base_url: "ftp://nope".to_string(),
            ..Settings::default()
        });
        assert_eq!(cleared.memory_mb, MAX_MEMORY_MB);
        assert_eq!(cleared.api_base_url, "");
    }
}
