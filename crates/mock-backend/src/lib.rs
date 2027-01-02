use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use aura_shared::{
    is_valid_client_file_path, is_valid_http_url, is_valid_register_login, BackendApi, BackendError,
    BackendMode, ClientFile, ClientManifest, LauncherConfig, NewClientFile, NewsIcon, NewsItem,
    OnlinePlayer, PlayerInfo, Profile, ProfilePatch, RegisterInput, ServerInfo, ServerStats, Session,
    SkinModel, UserRole, Whitelist, WhitelistEntry, MAX_CLIENT_FILE_UPLOAD_BYTES,
};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use md5::Md5;
use rand::RngCore;
use scrypt::Params;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha1::{Digest, Sha1};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const LOGIN_MIN_LEN: usize = 3;
const SCRYPT_LOG_N: u8 = 14;
const SCRYPT_R: u32 = 8;
const SCRYPT_P: u32 = 1;
const SCRYPT_KEY_LEN: usize = 32;
const SCRYPT_SALT_LEN: usize = 16;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

async fn delay(ms: u64) {
    tokio::time::sleep(Duration::from_millis(ms)).await;
}

fn default_server() -> ServerInfo {
    ServerInfo {
        name: "AuraCraft".to_string(),
        tagline: "Paper-выживание".to_string(),
        description:
            "Сервер выживания на Paper 26.3. Заходи и строй свою историю."
                .to_string(),
        host: "1.msk.game.apexnodes.xyz".to_string(),
        port: std::env::var("AURA_GAME_PORT")
            .ok()
            .and_then(|value| value.parse::<u16>().ok())
            .filter(|port| *port != 2022)
            .unwrap_or(22654),
        version: "26.3".to_string(),
        online: 47,
        max_online: 100,
        tags: vec!["Paper".into(), "26.3".into(), "Выживание".into()],
        players: vec![
            player("Nikitin", "Основатель", 2340.0, 14.0, true),
            player("Mira", "Архитектор", 1840.0, 328.0, true),
            player("Kestrel", "Краснокаменщик", 1210.0, 268.0, true),
            player("Sol", "Исследователь", 980.0, 44.0, true),
            player("Vortex", "Фермер", 760.0, 170.0, true),
            player("Lumen", "Шахтёр", 615.0, 205.0, false),
            player("Rin", "Строитель", 540.0, 95.0, false),
        ],
    }
}

fn player(name: &str, role: &str, hours: f64, hue: f64, online: bool) -> PlayerInfo {
    PlayerInfo {
        ping_ms: None,
        skin: None,
        name: name.to_string(),
        role: role.to_string(),
        hours,
        hue,
        online,
    }
}

fn default_news() -> Vec<NewsItem> {
    vec![
        news(
            "season-4",
            "Сезон IV: «Северный предел»",
            "Новый мир, обновлённая карта ресурсов и стартовый город на берегу замёрзшего фьорда.",
            "Четвёртый сезон стартовал 14 декабря. Мир сгенерирован заново на Minecraft 26.3 с Fabric: исследованные чанки расширены до 12 000 блоков, а на севере появился ледяной архипелаг с редкими структурами. Стартовый город перенесён к фьорду — там же открыт общий склад и портал в Незер. Все постройки прошлых сезонов доступны в архиве на отдельном мире.",
            "Сезон",
            "2026-12-14T10:00:00.000Z",
            ["#E2545B", "#F29A5B"],
            NewsIcon::Crown,
        ),
        news(
            "winter-event",
            "Зимний ивент «Маяки севера»",
            "Собирайте осколки льда на архипелаге и обменивайте их на уникальные плащи и декор.",
            "До 15 января на сервере проходит зимний ивент. Осколки льда выпадают из ледяных скелетов и спрятаны в сундуках на архипелаге. Награды: плащ «Полярное сияние», светящиеся фонари, ледяные скульптуры и титул в чате. Прогресс ивента отображается в игре командой /event.",
            "Ивент",
            "2026-12-18T09:30:00.000Z",
            ["#4E8DF5", "#7FD7F7"],
            NewsIcon::Spark,
        ),
        news(
            "economy-update",
            "Обновление экономики и аукциона",
            "Новый аукцион, история сделок и защита от случайных продаж по неверной цене.",
            "Мы переписали плагин аукциона: теперь у каждой сделки есть история, а при выставлении предмета дешевле рыночной цены появляется подтверждение. Добавлены налоги на крупные лоты и еженедельная ярмарка по субботам в 19:00 по Москве.",
            "Обновление",
            "2026-12-10T16:00:00.000Z",
            ["#8C6BF5", "#D08CF7"],
            NewsIcon::Sword,
        ),
        news(
            "rules-refresh",
            "Правила сезона и новые роли",
            "Коротко о том, что изменилось: гриферство, освещение, общественные фермы и роли в Discord.",
            "Правила стали короче: всё, что не запрещено явно, разрешено, если не мешает другим игрокам. Обновлены требования к освещению построек в общем мире и к общественным фермам. В Discord появились роли «Строитель», «Ивент-мастер» и «Посол» — заявки принимаются в канале #заявки.",
            "Правила",
            "2026-12-05T12:00:00.000Z",
            ["#3FA77A", "#A7D86B"],
            NewsIcon::Leaf,
        ),
    ]
}

#[allow(clippy::too_many_arguments)]
fn news(
    id: &str,
    title: &str,
    excerpt: &str,
    body: &str,
    tag: &str,
    date: &str,
    accent: [&str; 2],
    icon: NewsIcon,
) -> NewsItem {
    NewsItem {
        id: id.to_string(),
        title: title.to_string(),
        excerpt: excerpt.to_string(),
        body: body.to_string(),
        tag: tag.to_string(),
        date: date.to_string(),
        accent: [accent[0].to_string(), accent[1].to_string()],
        icon,
    }
}

fn default_config() -> LauncherConfig {
    LauncherConfig {
        version: "26.3".to_string(),
        java_major: 25,
        memory_mb: 4096,
    }
}

/* ------------------------------------------------------------------ */
/* Demo admin data: client files, whitelist, simulated Newspaper stats */
/* ------------------------------------------------------------------ */

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredClientFile {
    path: String,
    sha1: String,
    size: u64,
    /// Blob id served by the embedded loopback HTTP file server.
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_url: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClientFilesFile {
    #[serde(default)]
    revision: u64,
    #[serde(default)]
    files: Vec<StoredClientFile>,
}

#[derive(Default)]
struct DemoFiles {
    revision: u64,
    files: Vec<StoredClientFile>,
    /// Blob contents kept in memory when the backend has no data directory (tests).
    memory: HashMap<String, Vec<u8>>,
    server_base: Option<String>,
}

fn is_safe_file_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn offline_uuid(name: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{name}").as_bytes());
    let mut bytes: [u8; 16] = hasher.finalize().into();
    bytes[6] = (bytes[6] & 0x0f) | 0x30;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let hex = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

fn default_whitelist() -> Whitelist {
    let now = now_ms();
    let entries = default_server()
        .players
        .into_iter()
        .enumerate()
        .map(|(index, player)| WhitelistEntry {
            uuid: offline_uuid(&player.name),
            name: player.name,
            added_at: now - (index as i64 + 1) * 3 * 86_400_000,
        })
        .collect();
    Whitelist {
        enabled: true,
        entries,
    }
}

fn sort_whitelist(whitelist: &mut Whitelist) {
    whitelist.entries.sort_by(|a, b| {
        a.name
            .to_ascii_lowercase()
            .cmp(&b.name.to_ascii_lowercase())
            .then_with(|| a.name.cmp(&b.name))
    });
}

fn write_json_file<T: Serialize>(file: &Path, value: &T) -> std::io::Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let json = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    let tmp = PathBuf::from(format!("{}.tmp", file.to_string_lossy()));
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, file)
}

fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

const DEMO_EXTRA_PLAYERS: [&str; 44] = [
    "Alex", "Steve", "Diamond", "Shadow", "Ghost", "Blaze", "Frost", "Ender", "Creeper", "Zombie",
    "Skeleton", "Spider", "Piglin", "Warden", "Sculk", "Copper", "Amethyst", "Ocean", "Forest",
    "Desert", "Nether", "Enderman", "Shulker", "Pearl", "Beacon", "Anvil", "Redstone", "Piston",
    "Obsidian", "Quartz", "Emerald", "Lapis", "Ruby", "Topaz", "Nimbus", "Storm", "Cloud", "Ember",
    "Flame", "Glacier", "Tundra", "Jungle", "Mesa", "Swamp",
];

fn demo_online_players(now: i64) -> Vec<OnlinePlayer> {
    let server = default_server();
    let mut names: Vec<String> = server
        .players
        .into_iter()
        .filter(|player| player.online)
        .map(|player| player.name)
        .collect();
    for name in DEMO_EXTRA_PLAYERS {
        if names.len() >= server.online as usize {
            break;
        }
        if !names.iter().any(|existing| existing.eq_ignore_ascii_case(name)) {
            names.push(name.to_string());
        }
    }
    let bucket = now.div_euclid(10_000).max(0) as usize;
    names
        .into_iter()
        .enumerate()
        .map(|(index, name)| OnlinePlayer {
            name,
            ping_ms: 18 + ((index * 37 + bucket) % 118) as u32,
        })
        .collect()
}

fn demo_server_stats(started_at: i64, now: i64) -> ServerStats {
    let server = default_server();
    let bucket = now.div_euclid(10_000).max(0);
    let players = demo_online_players(now);
    let elapsed = ((now - started_at).max(0) / 1000) as u64;
    ServerStats {
        source: "newspaper".to_string(),
        simulated: true,
        connected: true,
        tps: round2(20.0 - 0.08 - (bucket % 5) as f64 * 0.03),
        mspt: round2(22.0 + (bucket % 9) as f64 * 1.7),
        uptime_seconds: 5 * 86_400 + 7 * 3_600 + elapsed,
        online: players.len() as u32,
        max_online: server.max_online,
        players,
        memory_used_mb: 5120 + (bucket % 13) as u64 * 48,
        memory_max_mb: 8192,
        java_version: "25".to_string(),
        server_version: format!("Fabric {} / Paper {}", server.version, server.version),
        updated_at: now,
    }
}

/// Fetches an administrator-provided URL into memory (bounded to 32 MiB).
async fn fetch_remote_file(url: &str) -> Result<Vec<u8>, BackendError> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(90))
        .user_agent("AuraLauncher/0.1")
        .build()
        .map_err(|_| BackendError::new("Не удалось подготовить загрузку файла", 500))?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|_| BackendError::new("Не удалось скачать файл по ссылке", 502))?;
    if !response.status().is_success() {
        return Err(BackendError::new(
            format!("Сервер файла ответил HTTP {}", response.status().as_u16()),
            502,
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length as usize > MAX_CLIENT_FILE_UPLOAD_BYTES)
    {
        return Err(BackendError::new("Файл больше 32 МБ", 413));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| BackendError::new("Не удалось прочитать файл по ссылке", 502))?
    {
        if bytes.len() + chunk.len() > MAX_CLIENT_FILE_UPLOAD_BYTES {
            return Err(BackendError::new("Файл больше 32 МБ", 413));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Minimal HTTP server for demo client files on 127.0.0.1 (random port).
async fn serve_demo_files(
    listener: tokio::net::TcpListener,
    files_dir: Option<PathBuf>,
    files: Arc<Mutex<DemoFiles>>,
) {
    loop {
        let Ok((mut stream, _)) = listener.accept().await else {
            break;
        };
        let files_dir = files_dir.clone();
        let files = Arc::clone(&files);
        tokio::spawn(async move {
            let mut request = Vec::new();
            let mut buf = [0u8; 2048];
            loop {
                let read = match tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf)).await {
                    Err(_) | Ok(Ok(0)) => break,
                    Ok(Ok(read)) => read,
                    Ok(Err(_)) => return,
                };
                request.extend_from_slice(&buf[..read]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") || request.len() >= 16 * 1024 {
                    break;
                }
            }
            let text = String::from_utf8_lossy(&request);
            let mut parts = text.lines().next().unwrap_or("").split_whitespace();
            let method = parts.next().unwrap_or("");
            let target = parts.next().unwrap_or("");
            let id = if method == "GET" {
                target
                    .strip_prefix("/demo-files/")
                    .filter(|id| is_safe_file_id(id))
            } else {
                None
            };
            let bytes = match id {
                Some(id) => match &files_dir {
                    Some(dir) => tokio::fs::read(dir.join(format!("{id}.bin"))).await.ok(),
                    None => files
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner())
                        .memory
                        .get(id)
                        .cloned(),
                },
                None => None,
            };
            let head = match &bytes {
                Some(bytes) => format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    bytes.len()
                ),
                None => "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_string(),
            };
            let _ = stream.write_all(head.as_bytes()).await;
            if let Some(bytes) = bytes {
                let _ = stream.write_all(&bytes).await;
            }
            let _ = stream.shutdown().await;
        });
    }
}

/// Two built-in demo administrators. They exist only in the local demo backend;
/// a real HTTP backend assigns roles itself and these credentials do nothing there.
pub const DEMO_ADMINS: [(&str, &str, &str); 2] = [
    ("Admin", "AuraAdmin2026!", "Admin"),
    ("Owner", "AuraOwner2026!", "Owner"),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct DemoAccount {
    /// Lowercased login, the lookup key.
    login: String,
    uuid: String,
    name: String,
    role: UserRole,
    /// `scrypt$<saltHex>$<hashHex>`
    password_hash: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    skin_url: Option<String>,
    skin_model: SkinModel,
}

fn demo_uuid(login: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(format!("aura-demo:{}", login.to_lowercase()).as_bytes());
    let hex = hex::encode(hasher.finalize());
    format!(
        "{}-{}-4{}-a{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    )
}

fn demo_name(login: &str) -> String {
    let clean: String = login
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .take(16)
        .collect();
    let clean = if clean.is_empty() { "Player".to_string() } else { clean };
    let mut chars = clean.chars();
    match chars.next() {
        Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
        None => "Player".to_string(),
    }
}

fn scrypt_hash(password: &str, salt: &[u8], len: usize) -> Option<Vec<u8>> {
    let params = Params::new(SCRYPT_LOG_N, SCRYPT_R, SCRYPT_P, len).ok()?;
    let mut output = vec![0u8; len];
    scrypt::scrypt(password.as_bytes(), salt, &params, &mut output).ok()?;
    Some(output)
}

fn hash_password(password: &str) -> String {
    let mut salt = [0u8; SCRYPT_SALT_LEN];
    rand::thread_rng().fill_bytes(&mut salt);
    let hash = scrypt_hash(password, &salt, SCRYPT_KEY_LEN).expect("scrypt parameters are valid");
    format!("scrypt${}${}", hex::encode(salt), hex::encode(hash))
}

fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut diff = 0u8;
    for (a, b) in left.iter().zip(right.iter()) {
        diff |= a ^ b;
    }
    diff == 0
}

fn verify_password(password: &str, stored: &str) -> bool {
    let mut parts = stored.split('$');
    let (Some("scrypt"), Some(salt_hex), Some(hash_hex)) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let (Ok(salt), Ok(expected)) = (hex::decode(salt_hex), hex::decode(hash_hex)) else {
        return false;
    };
    if expected.is_empty() {
        return false;
    }
    match scrypt_hash(password, &salt, expected.len()) {
        Some(actual) => constant_time_eq(&expected, &actual),
        None => false,
    }
}

fn to_profile(account: &DemoAccount) -> Profile {
    Profile {
        uuid: account.uuid.clone(),
        name: account.name.clone(),
        role: account.role,
        skin_url: account.skin_url.clone().filter(|url| !url.is_empty()),
        skin_model: account.skin_model,
    }
}

fn is_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }
    for (index, byte) in bytes.iter().enumerate() {
        let is_dash_position = matches!(index, 8 | 13 | 18 | 23);
        if is_dash_position {
            if *byte != b'-' {
                return false;
            }
        } else if !byte.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

fn parse_accounts(raw: &str) -> Vec<(String, DemoAccount)> {
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(raw) else {
        return Vec::new();
    };
    let mut accounts = Vec::new();
    for item in items {
        let Value::Object(object) = item else {
            continue;
        };
        let Some(login) = object.get("login").and_then(Value::as_str) else {
            continue;
        };
        let Some(uuid) = object.get("uuid").and_then(Value::as_str) else {
            continue;
        };
        let Some(name) = object.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(password_hash) = object.get("passwordHash").and_then(Value::as_str) else {
            continue;
        };
        let role = if object.get("role").and_then(Value::as_str) == Some("admin") {
            UserRole::Admin
        } else {
            UserRole::Player
        };
        let skin_url = object
            .get("skinUrl")
            .and_then(Value::as_str)
            .filter(|url| !url.is_empty())
            .map(str::to_string);
        let skin_model = if object.get("skinModel").and_then(Value::as_str) == Some("slim") {
            SkinModel::Slim
        } else {
            SkinModel::Classic
        };
        let key = login.to_lowercase();
        accounts.push((
            key.clone(),
            DemoAccount {
                login: key,
                uuid: uuid.to_string(),
                name: name.to_string(),
                role,
                password_hash: password_hash.to_string(),
                skin_url,
                skin_model,
            },
        ));
    }
    accounts
}

/// In-process demo implementation of the backend contract. Mirrors the future
/// HTTP backend and lets the launcher work without a server: real registration,
/// password checks, roles and profile editing, optionally persisted to disk.
pub struct DemoBackend {
    accounts: Mutex<HashMap<String, DemoAccount>>,
    accounts_file: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    files_dir: Option<PathBuf>,
    server: ServerInfo,
    news: Vec<NewsItem>,
    config: LauncherConfig,
    started_at: i64,
    files: Arc<Mutex<DemoFiles>>,
    whitelist: Mutex<Whitelist>,
}

impl DemoBackend {
    pub fn new(accounts_file: Option<PathBuf>) -> Self {
        let data_dir = accounts_file
            .as_ref()
            .and_then(|file| file.parent())
            .map(Path::to_path_buf);
        let files_dir = data_dir.as_ref().map(|dir| dir.join("client-files"));

        let mut files = DemoFiles::default();
        if let Some(dir) = &data_dir {
            if let Ok(raw) = std::fs::read_to_string(dir.join("client-files.json")) {
                if let Ok(parsed) = serde_json::from_str::<ClientFilesFile>(&raw) {
                    files.revision = parsed.revision;
                    for entry in parsed.files {
                        if !is_safe_file_id(&entry.id) {
                            continue;
                        }
                        let blob_exists = files_dir
                            .as_ref()
                            .is_some_and(|blobs| blobs.join(format!("{}.bin", entry.id)).is_file());
                        if blob_exists {
                            files.files.push(entry);
                        }
                    }
                }
            }
        }
        files
            .files
            .sort_by(|a, b| a.path.to_ascii_lowercase().cmp(&b.path.to_ascii_lowercase()));

        let whitelist = if let Some(dir) = &data_dir {
            let whitelist_file = dir.join("whitelist.json");
            match std::fs::read_to_string(&whitelist_file)
                .ok()
                .and_then(|raw| serde_json::from_str::<Whitelist>(&raw).ok())
            {
                Some(mut loaded) => {
                    sort_whitelist(&mut loaded);
                    loaded
                }
                None => {
                    let mut seeded = default_whitelist();
                    sort_whitelist(&mut seeded);
                    let _ = write_json_file(&whitelist_file, &seeded);
                    seeded
                }
            }
        } else {
            let mut seeded = default_whitelist();
            sort_whitelist(&mut seeded);
            seeded
        };

        let backend = Self {
            accounts: Mutex::new(HashMap::new()),
            accounts_file,
            data_dir,
            files_dir,
            server: default_server(),
            news: default_news(),
            config: default_config(),
            started_at: now_ms(),
            files: Arc::new(Mutex::new(files)),
            whitelist: Mutex::new(whitelist),
        };

        {
            let mut accounts = backend.lock_accounts();
            if let Some(file) = &backend.accounts_file {
                if let Ok(raw) = std::fs::read_to_string(file) {
                    for (key, account) in parse_accounts(&raw) {
                        accounts.insert(key, account);
                    }
                }
            }
            for (login, password, name) in DEMO_ADMINS {
                let key = login.to_lowercase();
                if accounts.contains_key(&key) {
                    continue;
                }
                accounts.insert(
                    key.clone(),
                    DemoAccount {
                        login: key,
                        uuid: demo_uuid(name),
                        name: name.to_string(),
                        role: UserRole::Admin,
                        password_hash: hash_password(password),
                        skin_url: None,
                        skin_model: SkinModel::Classic,
                    },
                );
            }
        }

        if let Some(file) = &backend.accounts_file {
            if !file.exists() {
                let accounts = backend.lock_accounts();
                backend.save_locked(&accounts);
            }
        }
        backend
    }

    fn lock_accounts(&self) -> MutexGuard<'_, HashMap<String, DemoAccount>> {
        self.accounts
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn save_locked(&self, accounts: &HashMap<String, DemoAccount>) {
        let Some(file) = &self.accounts_file else {
            return;
        };
        if let Err(error) = save_accounts(file, accounts) {
            eprintln!("[aura] Не удалось сохранить демо-аккаунты: {error}");
        }
    }

    fn lock_files(&self) -> MutexGuard<'_, DemoFiles> {
        self.files
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn lock_whitelist(&self) -> MutexGuard<'_, Whitelist> {
        self.whitelist
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn require_admin(&self, access_token: &str) -> Result<DemoAccount, BackendError> {
        let Some(uuid) = Self::token_uuid(access_token) else {
            return Err(BackendError::new("Требуется авторизация", 401));
        };
        let account = {
            let accounts = self.lock_accounts();
            Self::account_by_uuid(&accounts, &uuid)
        };
        match account {
            Some(account) if account.role == UserRole::Admin => Ok(account),
            Some(_) => Err(BackendError::new(
                "Доступ запрещён: требуется роль администратора",
                403,
            )),
            None => Err(BackendError::new("Требуется авторизация", 401)),
        }
    }

    fn ensure_file_server(&self) -> Result<String, BackendError> {
        let mut files = self.lock_files();
        if let Some(base) = &files.server_base {
            return Ok(base.clone());
        }
        if tokio::runtime::Handle::try_current().is_err() {
            return Err(BackendError::new("Локальный сервер файлов недоступен", 500));
        }
        let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
            .map_err(|error| BackendError::new(format!("Не удалось запустить сервер файлов: {error}"), 500))?;
        listener
            .set_nonblocking(true)
            .map_err(|error| BackendError::new(format!("Не удалось запустить сервер файлов: {error}"), 500))?;
        let addr = listener
            .local_addr()
            .map_err(|error| BackendError::new(format!("Не удалось запустить сервер файлов: {error}"), 500))?;
        let listener = tokio::net::TcpListener::from_std(listener)
            .map_err(|error| BackendError::new(format!("Не удалось запустить сервер файлов: {error}"), 500))?;
        let shared = Arc::clone(&self.files);
        let files_dir = self.files_dir.clone();
        tokio::spawn(serve_demo_files(listener, files_dir, shared));
        let base = format!("http://{addr}");
        files.server_base = Some(base.clone());
        Ok(base)
    }

    fn build_manifest(&self) -> Result<ClientManifest, BackendError> {
        let has_files = !self.lock_files().files.is_empty();
        let base = if has_files {
            Some(self.ensure_file_server()?)
        } else {
            None
        };
        let files = self.lock_files();
        let mut list: Vec<ClientFile> = files
            .files
            .iter()
            .map(|stored| ClientFile {
                optional: false,
                path: stored.path.clone(),
                url: format!(
                    "{}/demo-files/{}",
                    base.as_deref().unwrap_or(""),
                    stored.id
                ),
                sha1: stored.sha1.clone(),
                size: stored.size,
            })
            .collect();
        list.sort_by(|a, b| a.path.to_ascii_lowercase().cmp(&b.path.to_ascii_lowercase()));
        let version = if files.revision == 0 {
            self.config.version.clone()
        } else {
            format!("{}+rev{}", self.config.version, files.revision)
        };
        Ok(ClientManifest {
            version,
            files: list,
        })
    }

    fn persist_files_locked(&self, files: &DemoFiles) -> Result<(), BackendError> {
        let Some(dir) = &self.data_dir else {
            return Ok(());
        };
        let data = ClientFilesFile {
            revision: files.revision,
            files: files.files.clone(),
        };
        write_json_file(&dir.join("client-files.json"), &data)
            .map_err(|error| BackendError::new(format!("Не удалось сохранить список файлов: {error}"), 500))
    }

    fn write_blob(&self, id: &str, bytes: &[u8]) -> Result<(), BackendError> {
        match &self.files_dir {
            Some(dir) => {
                std::fs::create_dir_all(dir)
                    .map_err(|error| BackendError::new(format!("Не удалось сохранить файл: {error}"), 500))?;
                let target = dir.join(format!("{id}.bin"));
                let tmp = dir.join(format!("{id}.bin.tmp"));
                std::fs::write(&tmp, bytes)
                    .and_then(|_| std::fs::rename(&tmp, &target))
                    .map_err(|error| BackendError::new(format!("Не удалось сохранить файл: {error}"), 500))
            }
            None => {
                self.lock_files().memory.insert(id.to_string(), bytes.to_vec());
                Ok(())
            }
        }
    }

    fn remove_blob(&self, id: &str) {
        match &self.files_dir {
            Some(dir) => {
                let _ = std::fs::remove_file(dir.join(format!("{id}.bin")));
            }
            None => {
                self.lock_files().memory.remove(id);
            }
        }
    }

    fn persist_whitelist(&self, whitelist: &Whitelist) -> Result<(), BackendError> {
        let Some(dir) = &self.data_dir else {
            return Ok(());
        };
        write_json_file(&dir.join("whitelist.json"), whitelist)
            .map_err(|error| BackendError::new(format!("Не удалось сохранить whitelist: {error}"), 500))
    }

    fn account_by_uuid(accounts: &HashMap<String, DemoAccount>, uuid: &str) -> Option<DemoAccount> {
        accounts.values().find(|account| account.uuid == uuid).cloned()
    }

    fn issue(&self, account: &DemoAccount) -> Session {
        Session {
            access_token: format!("demo.{}.{}", account.uuid, uuid::Uuid::new_v4()),
            refresh_token: self.encode_refresh(&account.uuid),
            expires_at: now_ms() + 60 * 60 * 1000,
            profile: to_profile(account),
            yggdrasil_root: None,
        }
    }

    /// Demo refresh tokens are self-contained (uuid only), so sessions survive a restart.
    fn encode_refresh(&self, uuid: &str) -> String {
        format!(
            "demo.{}.{}",
            URL_SAFE_NO_PAD.encode(uuid.as_bytes()),
            uuid::Uuid::new_v4()
        )
    }

    fn token_uuid(token: &str) -> Option<String> {
        let mut parts = token.split('.');
        let prefix = parts.next()?;
        let payload = parts.next()?;
        if prefix != "demo" || payload.is_empty() {
            return None;
        }
        let uuid_re = |value: &str| is_uuid(value);
        // Access tokens carry the uuid as-is; refresh tokens carry it base64url-encoded.
        if uuid_re(payload) {
            return Some(payload.to_string());
        }
        let decoded = URL_SAFE_NO_PAD.decode(payload).ok()?;
        let decoded = String::from_utf8(decoded).ok()?;
        if uuid_re(&decoded) {
            Some(decoded)
        } else {
            None
        }
    }
}

fn save_accounts(file: &Path, accounts: &HashMap<String, DemoAccount>) -> std::io::Result<()> {
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut list: Vec<&DemoAccount> = accounts.values().collect();
    list.sort_by(|a, b| a.login.cmp(&b.login));
    let json = serde_json::to_string_pretty(&list).map_err(std::io::Error::other)?;
    let tmp = PathBuf::from(format!("{}.tmp", file.to_string_lossy()));
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, file)
}

#[async_trait]
impl BackendApi for DemoBackend {
    fn mode(&self) -> BackendMode {
        BackendMode::Demo
    }

    async fn login(&self, login: &str, password: &str) -> Result<Session, BackendError> {
        delay(250).await;
        let key = login.trim().to_lowercase();
        if key.chars().count() < LOGIN_MIN_LEN {
            return Err("Логин слишком короткий".into());
        }
        if password.chars().count() < 6 {
            return Err("Пароль должен быть не короче 6 символов".into());
        }
        let account = {
            let accounts = self.lock_accounts();
            accounts.get(&key).cloned()
        };
        let Some(account) = account else {
            return Err("Аккаунт не найден — зарегистрируйтесь".into());
        };
        if !verify_password(password, &account.password_hash) {
            return Err("Неверный логин или пароль".into());
        }
        Ok(self.issue(&account))
    }

    async fn register(&self, input: &RegisterInput) -> Result<Session, BackendError> {
        delay(300).await;
        let login = input.login.trim();
        if !aura_shared::is_valid_register_login(login) {
            return Err("Логин: 3–16 символов, буквы, цифры и «_»".into());
        }
        if input.password.chars().count() < 6 {
            return Err("Пароль должен быть не короче 6 символов".into());
        }
        let key = login.to_lowercase();
        let account = {
            let mut accounts = self.lock_accounts();
            if accounts.contains_key(&key) {
                return Err("Этот логин уже занят".into());
            }
            let name = demo_name(login);
            let account = DemoAccount {
                login: key.clone(),
                uuid: demo_uuid(&name),
                name,
                role: UserRole::Player,
                password_hash: hash_password(&input.password),
                skin_url: None,
                skin_model: SkinModel::Classic,
            };
            accounts.insert(key, account.clone());
            self.save_locked(&accounts);
            account
        };
        Ok(self.issue(&account))
    }

    async fn refresh(&self, refresh_token: &str) -> Result<Session, BackendError> {
        delay(120).await;
        let uuid = Self::token_uuid(refresh_token);
        let account = {
            let accounts = self.lock_accounts();
            uuid.and_then(|uuid| Self::account_by_uuid(&accounts, &uuid))
        };
        let Some(account) = account else {
            return Err("Сессия истекла — войдите заново".into());
        };
        Ok(self.issue(&account))
    }

    async fn logout(&self, _access_token: &str) -> Result<(), BackendError> {
        delay(60).await;
        Ok(())
    }

    async fn update_profile(
        &self,
        access_token: &str,
        patch: &ProfilePatch,
    ) -> Result<Profile, BackendError> {
        delay(140).await;
        let uuid = Self::token_uuid(access_token);
        let updated = {
            let mut accounts = self.lock_accounts();
            let key = uuid.and_then(|uuid| {
                accounts
                    .iter()
                    .find(|(_, account)| account.uuid == uuid)
                    .map(|(key, _)| key.clone())
            });
            let Some(key) = key else {
                return Err("Требуется авторизация".into());
            };
            let account = accounts.get_mut(&key).expect("account key exists");
            if let Some(skin_url) = &patch.skin_url {
                account.skin_url = if skin_url.is_empty() {
                    None
                } else {
                    Some(skin_url.clone())
                };
            }
            if let Some(skin_model) = patch.skin_model {
                account.skin_model = skin_model;
            }
            let profile = to_profile(account);
            self.save_locked(&accounts);
            profile
        };
        Ok(updated)
    }

    async fn get_server(&self) -> Result<ServerInfo, BackendError> {
        delay(120).await;
        Ok(self.server.clone())
    }

    async fn get_news(&self) -> Result<Vec<NewsItem>, BackendError> {
        delay(100).await;
        Ok(self.news.clone())
    }

    async fn get_client_manifest(&self, access_token: &str) -> Result<ClientManifest, BackendError> {
        if access_token.is_empty() {
            return Err("Требуется авторизация".into());
        }
        self.build_manifest()
    }

    async fn get_launcher_config(&self) -> Result<LauncherConfig, BackendError> {
        Ok(self.config.clone())
    }

    async fn get_client_files(&self, access_token: &str) -> Result<ClientManifest, BackendError> {
        self.require_admin(access_token)?;
        delay(80).await;
        self.build_manifest()
    }

    async fn add_client_file(
        &self,
        access_token: &str,
        input: &NewClientFile,
    ) -> Result<ClientManifest, BackendError> {
        self.require_admin(access_token)?;
        let path = input.path.trim();
        if !is_valid_client_file_path(path) {
            return Err(BackendError::new(
                "Путь файла: mods/<имя>.jar или resourcepacks/<имя>.zip",
                400,
            ));
        }
        let bytes = match (&input.url, &input.content) {
            (Some(url), None) => {
                if !is_valid_http_url(url) {
                    return Err(BackendError::new(
                        "Ссылка должна начинаться с http:// или https://",
                        400,
                    ));
                }
                delay(120).await;
                fetch_remote_file(url).await?
            }
            (None, Some(bytes)) => {
                delay(160).await;
                bytes.clone()
            }
            _ => {
                return Err(BackendError::new(
                    "Укажите ссылку на файл или его содержимое",
                    400,
                ))
            }
        };
        if bytes.is_empty() {
            return Err(BackendError::new("Файл пустой", 400));
        }
        if bytes.len() > MAX_CLIENT_FILE_UPLOAD_BYTES {
            return Err(BackendError::new("Файл больше 32 МБ", 413));
        }
        let id = uuid::Uuid::new_v4().simple().to_string();
        let sha1 = hex::encode(Sha1::digest(&bytes));
        let size = bytes.len() as u64;
        self.write_blob(&id, &bytes)?;
        let stored = StoredClientFile {
            path: path.to_string(),
            sha1,
            size,
            id: id.clone(),
            source_url: input.url.clone(),
        };
        let replaced = {
            let mut files = self.lock_files();
            let prev_revision = files.revision;
            let prev_files = files.files.clone();
            let index = files
                .files
                .iter()
                .position(|entry| entry.path.eq_ignore_ascii_case(&stored.path));
            if let Some(index) = index {
                files.files.remove(index);
            }
            files.files.push(stored);
            files.files.sort_by(|a, b| {
                a.path
                    .to_ascii_lowercase()
                    .cmp(&b.path.to_ascii_lowercase())
                    .then_with(|| a.path.cmp(&b.path))
            });
            files.revision = files.revision.saturating_add(1);
            if let Err(error) = self.persist_files_locked(&files) {
                files.revision = prev_revision;
                files.files = prev_files;
                drop(files);
                self.remove_blob(&id);
                return Err(error);
            }
            index.map(|index| prev_files[index].id.clone())
        };
        if let Some(old_id) = replaced {
            if old_id != id {
                self.remove_blob(&old_id);
            }
        }
        self.build_manifest()
    }

    async fn remove_client_file(
        &self,
        access_token: &str,
        path: &str,
    ) -> Result<ClientManifest, BackendError> {
        self.require_admin(access_token)?;
        let path = path.trim();
        if !is_valid_client_file_path(path) {
            return Err(BackendError::new("Некорректный путь файла", 400));
        }
        delay(100).await;
        let removed_id = {
            let mut files = self.lock_files();
            let Some(index) = files
                .files
                .iter()
                .position(|entry| entry.path == path || entry.path.eq_ignore_ascii_case(path))
            else {
                return Err(BackendError::new("Файл не найден в манифесте", 404));
            };
            let prev_revision = files.revision;
            let prev_files = files.files.clone();
            let removed = files.files.remove(index);
            files.revision = files.revision.saturating_add(1);
            if let Err(error) = self.persist_files_locked(&files) {
                files.revision = prev_revision;
                files.files = prev_files;
                return Err(error);
            }
            removed.id
        };
        self.remove_blob(&removed_id);
        self.build_manifest()
    }

    async fn get_server_stats(&self, access_token: &str) -> Result<ServerStats, BackendError> {
        self.require_admin(access_token)?;
        delay(140).await;
        Ok(demo_server_stats(self.started_at, now_ms()))
    }

    async fn get_whitelist(&self, access_token: &str) -> Result<Whitelist, BackendError> {
        self.require_admin(access_token)?;
        delay(80).await;
        Ok(self.lock_whitelist().clone())
    }

    async fn add_whitelist_entry(
        &self,
        access_token: &str,
        name: &str,
    ) -> Result<Whitelist, BackendError> {
        self.require_admin(access_token)?;
        let name = name.trim();
        if !is_valid_register_login(name) {
            return Err(BackendError::new(
                "Ник: 3–16 символов, латинские буквы, цифры и «_»",
                400,
            ));
        }
        delay(120).await;
        let mut whitelist = self.lock_whitelist();
        if whitelist
            .entries
            .iter()
            .any(|entry| entry.name.eq_ignore_ascii_case(name))
        {
            return Err(BackendError::new("Игрок уже добавлен в whitelist", 409));
        }
        let previous = whitelist.entries.clone();
        whitelist.entries.push(WhitelistEntry {
            name: name.to_string(),
            uuid: offline_uuid(name),
            added_at: now_ms(),
        });
        sort_whitelist(&mut whitelist);
        if let Err(error) = self.persist_whitelist(&whitelist) {
            whitelist.entries = previous;
            return Err(error);
        }
        Ok(whitelist.clone())
    }

    async fn remove_whitelist_entry(
        &self,
        access_token: &str,
        name: &str,
    ) -> Result<Whitelist, BackendError> {
        self.require_admin(access_token)?;
        let name = name.trim();
        if !is_valid_register_login(name) {
            return Err(BackendError::new(
                "Ник: 3–16 символов, латинские буквы, цифры и «_»",
                400,
            ));
        }
        delay(100).await;
        let mut whitelist = self.lock_whitelist();
        let Some(index) = whitelist
            .entries
            .iter()
            .position(|entry| entry.name.eq_ignore_ascii_case(name))
        else {
            return Err(BackendError::new("Игрок не найден в whitelist", 404));
        };
        let previous = whitelist.entries.clone();
        whitelist.entries.remove(index);
        if let Err(error) = self.persist_whitelist(&whitelist) {
            whitelist.entries = previous;
            return Err(error);
        }
        Ok(whitelist.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWORD: &str = "secret1";
    const NODE_SCRYPT_VECTOR: &str = "scrypt$00112233445566778899aabbccddeeff$0421ced705cb1d2d24a213dc96ff8882b663ac547c847ec64739540bf74ac269";

    fn backend() -> DemoBackend {
        DemoBackend::new(None)
    }

    fn temp_file(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aura-demo-{name}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("data").join("accounts.json")
    }

    #[test]
    fn verifies_node_scrypt_hashes_and_rejects_wrong_passwords() {
        assert!(verify_password(PASSWORD, NODE_SCRYPT_VECTOR));
        assert!(!verify_password("wrong-password", NODE_SCRYPT_VECTOR));
        assert!(!verify_password(PASSWORD, "bcrypt$aa$bb"));
        assert!(!verify_password(PASSWORD, "scrypt$zz$bb"));
        assert!(!verify_password(PASSWORD, "scrypt$00$"));
    }

    #[tokio::test]
    async fn register_issues_refreshable_session() {
        let backend = backend();
        let session = backend
            .register(&RegisterInput { invite: None, login: "  aura_player".into(), password: PASSWORD.into() })
            .await
            .unwrap();
        assert_eq!(session.profile.name, "Aura_player");
        assert_eq!(session.profile.role, UserRole::Player);
        assert_eq!(session.profile.skin_model, SkinModel::Classic);
        let uuid = &session.profile.uuid;
        assert_eq!(uuid.len(), 36);
        assert!(is_uuid(uuid));
        assert_eq!(&uuid[14..15], "4");
        assert_eq!(&uuid[19..20], "a");
        assert_eq!(session.yggdrasil_root, None);
        assert!(session.expires_at > now_ms());
        assert_eq!(DemoBackend::token_uuid(&session.access_token), Some(uuid.clone()));
        assert_eq!(DemoBackend::token_uuid(&session.refresh_token), Some(uuid.clone()));

        let refreshed = backend.refresh(&session.refresh_token).await.unwrap();
        assert_eq!(refreshed.profile, session.profile);
        assert_ne!(refreshed.access_token, session.access_token);
        assert_ne!(refreshed.refresh_token, session.refresh_token);
    }

    #[tokio::test]
    async fn deterministic_for_same_login_case_insensitive() {
        let backend = backend();
        let registered = backend
            .register(&RegisterInput { invite: None, login: "Steve".into(), password: PASSWORD.into() })
            .await
            .unwrap();
        let logged_in = backend.login("steve", PASSWORD).await.unwrap();
        assert_eq!(registered.profile.uuid, logged_in.profile.uuid);
        assert_eq!(registered.profile.name, "Steve");
    }

    #[tokio::test]
    async fn rejects_unknown_accounts_bad_passwords_duplicates_and_broken_tokens() {
        let backend = backend();
        backend
            .register(&RegisterInput { invite: None, login: "Steve".into(), password: PASSWORD.into() })
            .await
            .unwrap();

        let error = backend.login("nobody", PASSWORD).await.unwrap_err();
        assert!(error.message.contains("не найден"), "{}", error.message);
        let error = backend.login("Steve", "wrong-password").await.unwrap_err();
        assert!(error.message.contains("Неверный логин или пароль"), "{}", error.message);
        let error = backend
            .register(&RegisterInput { invite: None, login: "Steve".into(), password: PASSWORD.into() })
            .await
            .unwrap_err();
        assert!(error.message.contains("уже занят"), "{}", error.message);
        for bad_login in ["a", "bad name"] {
            let error = backend
                .register(&RegisterInput { invite: None, login: bad_login.into(), password: PASSWORD.into() })
                .await
                .unwrap_err();
            assert!(error.message.contains("Логин"), "{}", error.message);
        }
        let error = backend
            .register(&RegisterInput { invite: None, login: "good_name".into(), password: "123".into() })
            .await
            .unwrap_err();
        assert!(error.message.contains("Пароль"), "{}", error.message);
        let error = backend.login("a", PASSWORD).await.unwrap_err();
        assert!(error.message.contains("Логин"), "{}", error.message);
        let error = backend.login("Steve", "123").await.unwrap_err();
        assert!(error.message.contains("Пароль"), "{}", error.message);
        for token in ["garbage", "demo.%%%.uuid"] {
            let error = backend.refresh(token).await.unwrap_err();
            assert!(error.message.contains("Сессия истекла"), "{}", error.message);
        }
    }

    #[tokio::test]
    async fn seeds_two_admin_accounts_with_admin_role() {
        let backend = backend();
        assert_eq!(DEMO_ADMINS.len(), 2);
        for (login, password, name) in DEMO_ADMINS {
            let session = backend.login(login, password).await.unwrap();
            assert_eq!(session.profile.role, UserRole::Admin);
            assert_eq!(session.profile.name, name);
            let refreshed = backend.refresh(&session.refresh_token).await.unwrap();
            assert_eq!(refreshed.profile.role, UserRole::Admin);
        }
        backend
            .register(&RegisterInput { invite: None, login: "Steve".into(), password: PASSWORD.into() })
            .await
            .unwrap();
        let player = backend.login("steve", PASSWORD).await.unwrap();
        assert_eq!(player.profile.role, UserRole::Player);
        let error = backend.login("Admin", "not-the-password").await.unwrap_err();
        assert!(error.message.contains("Неверный"), "{}", error.message);
    }

    #[tokio::test]
    async fn stores_and_clears_skin_and_model_for_token_owner_only() {
        let backend = backend();
        backend
            .register(&RegisterInput { invite: None, login: "Steve".into(), password: PASSWORD.into() })
            .await
            .unwrap();
        let session = backend.login("steve", PASSWORD).await.unwrap();
        let skin = "data:image/png;base64,iVBORw0KGgo=";
        let updated = backend
            .update_profile(
                &session.access_token,
                &ProfilePatch {
                    skin_url: Some(skin.into()),
                    skin_model: Some(SkinModel::Slim),
                },
            )
            .await
            .unwrap();
        assert_eq!(updated.uuid, session.profile.uuid);
        assert_eq!(updated.skin_url.as_deref(), Some(skin));
        assert_eq!(updated.skin_model, SkinModel::Slim);
        assert_eq!(updated.role, UserRole::Player);

        let refreshed = backend.refresh(&session.refresh_token).await.unwrap();
        assert_eq!(refreshed.profile.skin_url.as_deref(), Some(skin));
        assert_eq!(refreshed.profile.skin_model, SkinModel::Slim);

        let cleared = backend
            .update_profile(
                &session.access_token,
                &ProfilePatch { skin_url: Some(String::new()), skin_model: Some(SkinModel::Classic) },
            )
            .await
            .unwrap();
        assert_eq!(cleared.skin_url, None);
        assert_eq!(cleared.skin_model, SkinModel::Classic);

        let error = backend
            .update_profile("garbage", &ProfilePatch { skin_url: None, skin_model: Some(SkinModel::Slim) })
            .await
            .unwrap_err();
        assert!(error.message.contains("авторизация"), "{}", error.message);

        let other = backend
            .register(&RegisterInput { invite: None, login: "OtherPlayer".into(), password: PASSWORD.into() })
            .await
            .unwrap();
        let updated = backend
            .update_profile(&other.access_token, &ProfilePatch { skin_url: None, skin_model: Some(SkinModel::Slim) })
            .await
            .unwrap();
        assert_eq!(updated.name, "OtherPlayer");
        assert_eq!(updated.skin_model, SkinModel::Slim);
    }

    #[tokio::test]
    async fn persists_accounts_roles_and_skins_in_accounts_file() {
        let file = temp_file("persist");
        let session = {
            let first = DemoBackend::new(Some(file.clone()));
            let session = first
                .register(&RegisterInput { invite: None, login: "Persisted".into(), password: PASSWORD.into() })
                .await
                .unwrap();
            first
                .update_profile(
                    &session.access_token,
                    &ProfilePatch {
                        skin_url: Some("https://cdn.example/skin.png".into()),
                        skin_model: Some(SkinModel::Slim),
                    },
                )
                .await
                .unwrap();
            session
        };

        let second = DemoBackend::new(Some(file.clone()));
        let login = second.login("persisted", PASSWORD).await.unwrap();
        assert_eq!(login.profile.uuid, session.profile.uuid);
        assert_eq!(login.profile.name, "Persisted");
        assert_eq!(login.profile.role, UserRole::Player);
        assert_eq!(login.profile.skin_url.as_deref(), Some("https://cdn.example/skin.png"));
        assert_eq!(login.profile.skin_model, SkinModel::Slim);
        let admin = second.login("Admin", "AuraAdmin2026!").await.unwrap();
        assert_eq!(admin.profile.role, UserRole::Admin);

        if let Some(dir) = file.parent().and_then(Path::parent) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[tokio::test]
    async fn loads_node_written_accounts_and_base64url_refresh_tokens() {
        // Fixture generated by the previous Node demo backend (scrypt + base64url refresh token).
        let file = temp_file("legacy");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let fixture = serde_json::json!([
            {
                "login": "legacy",
                "uuid": "12345678-1234-4234-a234-123456789abc",
                "name": "Legacy",
                "role": "admin",
                "passwordHash": NODE_SCRYPT_VECTOR,
                "skinUrl": "https://cdn.example/legacy.png",
                "skinModel": "slim"
            }
        ]);
        std::fs::write(&file, serde_json::to_string_pretty(&fixture).unwrap()).unwrap();

        let backend = DemoBackend::new(Some(file.clone()));
        assert!(backend.login("Legacy", PASSWORD).await.is_ok());
        let refreshed = backend
            .refresh("demo.MTIzNDU2NzgtMTIzNC00MjM0LWEyMzQtMTIzNDU2Nzg5YWJj.anything")
            .await
            .unwrap();
        assert_eq!(refreshed.profile.name, "Legacy");
        assert_eq!(refreshed.profile.role, UserRole::Admin);
        assert_eq!(refreshed.profile.skin_model, SkinModel::Slim);
        assert_eq!(refreshed.profile.skin_url.as_deref(), Some("https://cdn.example/legacy.png"));

        let _ = std::fs::remove_dir_all(file.parent().unwrap().parent().unwrap());
    }

    #[tokio::test]
    async fn serves_server_news_and_config_data() {
        let backend = backend();
        let server = backend.get_server().await.unwrap();
        assert_eq!(server.name, "AuraCraft");
        assert_eq!(server.version, "26.3");
        assert_eq!(server.tags[0], "Paper");
        assert_eq!(server.host, "1.msk.game.apexnodes.xyz");
        assert_ne!(server.port, 2022);
        assert!(server.players.len() >= 5);

        let news = backend.get_news().await.unwrap();
        assert_eq!(news.len(), 4);
        for item in &news {
            assert_eq!(item.accent.len(), 2);
            assert!(item.body.chars().count() > 20);
        }

        assert_eq!(
            backend.get_launcher_config().await.unwrap(),
            LauncherConfig { version: "26.3".into(), java_major: 25, memory_mb: 4096 }
        );
        assert_eq!(
            backend.get_client_manifest("token").await.unwrap(),
            ClientManifest { version: "26.3".into(), files: vec![] }
        );
        let error = backend.get_client_manifest("").await.unwrap_err();
        assert!(error.message.contains("авторизация"), "{}", error.message);
    }
}
