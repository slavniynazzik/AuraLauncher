use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aura_authlib::{build_authlib_jvm_args, ensure_authlib_injector};
use aura_downloader::{download_batch, BatchOptions, DownloadTask, FileHash, HashAlgorithm};
use aura_java::{ensure_java, EnsureJavaOptions};
use aura_minecraft_core::{
    build_asset_downloads, build_launch_arguments, client_jar_path, extract_natives,
    fetch_asset_index, platform_os, resolve_fabric_version, resolve_libraries, AuthOptions,
    LaunchOptions, RuleContext, ServerAddress,
};
use aura_shared::{
    is_valid_client_file_path, BackendError, LaunchProgress, LaunchState, LaunchStatus, LogLine,
    LogStream, APP_NAME, APP_VERSION,
};
use serde::{Deserialize, Serialize};
use tauri::Manager;
use tokio::io::{AsyncBufReadExt, AsyncRead};
use tokio_util::sync::CancellationToken;

use crate::channels;
use crate::state::{now_ms, AppState};
use crate::stats::MIN_PLAY_SECONDS;

const MAX_LOGS: usize = 600;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn os_release() -> String {
    #[cfg(windows)]
    {
        use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
        use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
        let mut info = OSVERSIONINFOW {
            dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        let status = unsafe { RtlGetVersion(&mut info) };
        if status == 0 {
            return format!(
                "{}.{}.{}",
                info.dwMajorVersion, info.dwMinorVersion, info.dwBuildNumber
            );
        }
        String::new()
    }
    #[cfg(not(windows))]
    {
        String::new()
    }
}

fn resolve_inside(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let mut target = root.to_path_buf();
    for component in Path::new(relative).components() {
        match component {
            Component::Normal(part) => target.push(part),
            Component::CurDir => {}
            _ => {
                return Err(format!(
                    "Подозрительный путь в манифесте клиента: {relative}"
                ))
            }
        }
    }
    Ok(target)
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppliedManifest {
    #[serde(default)]
    hashes: std::collections::HashMap<String,String>,
    #[serde(default)]
    files: Vec<String>,
}

pub(crate) fn pack_path(root: &Path, path: &str) -> Result<PathBuf, String> {
    if !crate::pack::valid(path) {
        return Err(format!("Недопустимый путь сборки: {path}"));
    }
    let dest = resolve_inside(root, path)?;
    for p in [root, dest.parent().unwrap(), dest.as_path()] {
        match std::fs::symlink_metadata(p) {
            Ok(meta) => {
                #[cfg(windows)]
                let link = {
                    use std::os::windows::fs::MetadataExt;
                    meta.file_attributes() & 0x400 != 0
                };
                #[cfg(not(windows))]
                let link = meta.is_symlink();
                if link {
                    return Err(format!("Ссылка в пути сборки: {path}"));
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(dest)
}

fn pack_tasks(
    root: &Path,
    manifest: &aura_shared::ClientManifest,
) -> Result<Vec<DownloadTask>, String> {
    let mut seen = std::collections::HashSet::new();
    manifest
        .files
        .iter()
        .map(|file| {
            let dest = pack_path(root, &file.path)?;
            let demo = file.url.starts_with("http://127.0.0.1:");
            if !seen.insert(file.path.to_ascii_lowercase())
                || file.size == 0
                || file.sha1.len() != 40
                || !file.sha1.bytes().all(|b| b.is_ascii_hexdigit())
                || !(file.url.starts_with("https://") || demo)
            {
                return Err(format!("Некорректная запись манифеста: {}", file.path));
            }
            let hash = if let Some(digest) = file
                .url
                .strip_prefix("https://1.msk.game.apexnodes.xyz:24388/v1/files/")
            {
                if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(format!("Неверная ссылка для {}", file.path));
                }
                FileHash {
                    algorithm: HashAlgorithm::Sha256,
                    value: digest.to_string(),
                }
            } else {
                FileHash {
                    algorithm: HashAlgorithm::Sha1,
                    value: file.sha1.clone(),
                }
            };
            Ok(DownloadTask {
                url: file.url.clone(),
                dest,
                size: Some(file.size),
                hash: Some(hash),
            })
        })
        .collect()
}

/// Paths from the previously applied manifest that are no longer delivered and
/// may be deleted safely (only validated client-file locations are touched).
fn stale_client_files(previous: &[String], current: &[String]) -> Vec<String> {
    previous
        .iter()
        .filter(|old| is_valid_client_file_path(old) || old.starts_with("shaderpacks/") && crate::pack::valid(old))
        .filter(|old| !current.iter().any(|path| path.eq_ignore_ascii_case(old)))
        .cloned()
        .collect()
}

/// Network errors are already readable in the Rust core; keep the Node-style
/// "fetch failed" wording recognizable for callers/tests that produce it.
pub fn describe_launch_error(message: &str) -> String {
    if message.trim().eq_ignore_ascii_case("fetch failed") {
        return "Нет соединения с сервером загрузки. Проверьте интернет и повторите запуск."
            .to_string();
    }
    message.to_string()
}

enum Failure {
    Stopped,
    Message(String),
}

struct Spawned {
    _relay: Option<crate::pal::Relay>,
    child: tokio::process::Child,
    pid: u32,
    running_since: i64,
}

struct LauncherInner {
    launch: LaunchState,
    logs: Vec<LogLine>,
}

/**
 * Owns the whole launch pipeline: session refresh, version resolution, Java,
 * downloads, native extraction, authlib-injector and the game process lifecycle.
 */
pub struct LauncherService {
    pub(crate) pack_lock: tokio::sync::Mutex<()>,
    state: Arc<AppState>,
    inner: Mutex<LauncherInner>,
    stop_requested: AtomicBool,
    cancel: Mutex<Option<(u64, CancellationToken)>>,
    run_seq: AtomicU64,
    child_pid: AtomicU32,
}

impl LauncherService {
    pub fn new(state: Arc<AppState>) -> Arc<Self> {
        Arc::new(Self {
            state,
            pack_lock: tokio::sync::Mutex::new(()),
            inner: Mutex::new(LauncherInner {
                launch: LaunchState::default(),
                logs: Vec::new(),
            }),
            stop_requested: AtomicBool::new(false),
            cancel: Mutex::new(None),
            run_seq: AtomicU64::new(0),
            child_pid: AtomicU32::new(0),
        })
    }

    pub fn get_state(&self) -> LaunchState {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .launch
            .clone()
    }

    pub fn get_logs(&self) -> Vec<LogLine> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .logs
            .clone()
    }

    fn update<F: FnOnce(&mut LaunchState)>(&self, patch: F) {
        let snapshot = {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            patch(&mut inner.launch);
            inner.launch.clone()
        };
        self.state.emit(channels::EVT_LAUNCH_EVENT, &snapshot);
    }

    fn log(&self, stream: LogStream, line: &str) {
        if line.trim().is_empty() {
            return;
        }
        let truncated: String = line.chars().take(2000).collect();
        let entry = LogLine {
            ts: now_ms(),
            stream,
            line: truncated,
        };
        {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            inner.logs.push(entry.clone());
            let len = inner.logs.len();
            if len > MAX_LOGS {
                inner.logs.drain(0..len - MAX_LOGS);
            }
        }
        self.state.emit(channels::EVT_LAUNCH_LOG, &entry);
    }

    fn check_stopped(&self, token: &CancellationToken) -> Result<(), Failure> {
        if self.stop_requested.load(Ordering::SeqCst) || token.is_cancelled() {
            Err(Failure::Stopped)
        } else {
            Ok(())
        }
    }

    fn is_stopping(&self, token: &CancellationToken) -> bool {
        self.stop_requested.load(Ordering::SeqCst) || token.is_cancelled()
    }

    pub async fn play(self: &Arc<Self>) -> Result<(), String> {
        self.start(false).await
    }

    pub async fn start(self: &Arc<Self>, files_only: bool) -> Result<(), String> {
        self.start_mode(if files_only {"server"} else {"play"}).await
    }

    pub async fn start_mode(self:&Arc<Self>,mode:&'static str)->Result<(),String>{
        let _pack = self.pack_lock.try_lock().map_err(|_| "Дождитесь изменения сборки".to_string())?;
        if crate::updates::restarting() { return Err("Лаунчер перезапускается".into()); }
        {
            let mut inner = self
                .inner
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if !matches!(
                inner.launch.status,
                LaunchStatus::Idle | LaunchStatus::Error
            ) {
                return Err("Игра уже запускается или запущена".to_string());
            }
            // Reserve the slot synchronously so a second `play` cannot slip in
            // before the spawned task runs.
            inner.launch.status = LaunchStatus::Preparing;
            inner.logs.clear();
        }
        self.stop_requested.store(false, Ordering::SeqCst);
        let service = Arc::clone(self);
        tauri::async_runtime::spawn(async move {
            service.run(mode).await;
        });
        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let status = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .launch
            .status;
        if matches!(status, LaunchStatus::Idle | LaunchStatus::Error) {
            return Ok(());
        }
        self.stop_requested.store(true, Ordering::SeqCst);
        self.update(|state| {
            state.status = LaunchStatus::Stopping;
            state.message = "Остановка…".to_string();
            state.progress = None;
        });
        let token = self
            .cancel
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .map(|(_, token)| token.clone());
        if let Some(token) = token {
            token.cancel();
        }
        Ok(())
    }

    /// Called from the app exit hook: kills the JVM process tree synchronously so
    /// closing the launcher never leaves Minecraft running in the background.
    pub fn shutdown_blocking(&self) {
        self.stop_requested.store(true, Ordering::SeqCst);
        if let Some((_, token)) = self
            .cancel
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
        {
            token.cancel();
        }
        let pid = self.child_pid.load(Ordering::SeqCst);
        if pid != 0 {
            kill_tree_blocking(pid);
        }
    }

    fn finish_stopped(&self, message: &str) {
        self.child_pid.store(0, Ordering::SeqCst);
        self.stop_requested.store(false, Ordering::SeqCst);
        self.update(|state| {
            state.status = LaunchStatus::Idle;
            state.message = message.to_string();
            state.progress = None;
            state.error = None;
            state.started_at = None;
            state.running_since = None;
            state.address = None;
        });
    }

    async fn run(self: Arc<Self>, mode: &'static str) {
        let generation = self.run_seq.fetch_add(1, Ordering::SeqCst) + 1;
        let token = CancellationToken::new();
        *self
            .cancel
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some((generation, token.clone()));
        if self.stop_requested.load(Ordering::SeqCst) {
            token.cancel();
        }

        let outcome = self.prepare_and_spawn(&token, mode).await;
        match outcome {
            Ok(None) => {
                let message = self.get_state().message;
                self.finish_stopped(&message);
            }
            Ok(Some(spawned)) => {
                self.supervise(spawned, &token).await;
            }
            Err(Failure::Stopped) => {
                self.finish_stopped("Запуск отменён");
            }
            Err(Failure::Message(message)) => {
                let message = describe_launch_error(&message);
                self.log(LogStream::System, &format!("Ошибка запуска: {message}"));
                self.child_pid.store(0, Ordering::SeqCst);
                self.stop_requested.store(false, Ordering::SeqCst);
                self.update(|state| {
                    state.status = LaunchStatus::Error;
                    state.message = if !matches!(mode,"play"|"safe") {
                        "Не удалось обновить сборку"
                    } else {
                        "Не удалось запустить игру"
                    }
                    .to_string();
                    state.error = Some(message);
                    state.progress = None;
                    state.started_at = None;
                    state.running_since = None;
                    state.address = None;
                });
            }
        }

        let mut slot = self
            .cancel
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if slot.as_ref().is_some_and(|(id, _)| *id == generation) {
            *slot = None;
        }
    }

    async fn prepare_and_spawn(
        self: &Arc<Self>,
        token: &CancellationToken,
        mode: &str,
    ) -> Result<Option<Spawned>, Failure> {
        if token.is_cancelled() || self.stop_requested.load(Ordering::SeqCst) {
            return Err(Failure::Stopped);
        }
        let paths = &self.state.paths;
        let settings = self.state.settings();
        let backend = self.state.backend();

        self.update(|state| {
            state.status = LaunchStatus::Preparing;
            state.message = "Подготовка к запуску…".to_string();
            state.error = None;
            state.progress = None;
            state.started_at = Some(now_ms());
            state.running_since = None;
            state.address = None;
        });
        self.log(LogStream::System, "Подготовка к запуску…");

        // 1. Keep the session fresh before touching the network-heavy part.
        let mut active = self
            .state
            .ensure_session_fresh()
            .await
            .map_err(Failure::Message)?;
        self.check_stopped(token)?;

        self.update(|state| state.message = "Получение манифеста сборки…".to_string());
        let manifest = match backend.get_client_manifest(&active.access_token).await {
            Err(error) if error.status == 401 => {
                let renewed = self
                    .state
                    .refresh_session(Some(&active.access_token))
                    .await
                    .map_err(Failure::Message)?;
                if renewed.profile.uuid != active.profile.uuid {
                    return Err(Failure::Message(
                        "Аккаунт изменился. Повторите запуск.".into(),
                    ));
                }
                active = renewed;
                backend.get_client_manifest(&active.access_token).await
            }
            other => other,
        }
        .map_err(|error| backend_failure(error, token, self))?;
        let instance=if mode=="safe"{
            let isolated=paths.user_data.join("instances").join(format!("safe-{}",uuid::Uuid::new_v4()));
            tokio::fs::create_dir_all(&isolated).await.map_err(|e|Failure::Message(e.to_string()))?;
            let mut required=manifest.clone();
            required.files.retain(|f|!f.optional);
            let tasks=pack_tasks(&isolated,&required).map_err(Failure::Message)?;
            download_batch(tasks,4,BatchOptions{cancel:Some(token.clone()),on_progress:None,on_bytes:None})
                .await.map_err(|e|failure_with(&self.is_stopping(token),e.message))?;
            isolated
        }else{
            if matches!(mode,"play"|"server"){self.sync_pack(&manifest,token).await?;}
            paths.instance_dir.clone()
        };
        if mode=="server" {
            return Ok(None);
        }
        let (config, server_info) =
            tokio::join!(backend.get_launcher_config(), backend.get_server());
        let config = config.map_err(|error| backend_failure(error, token, self))?;
        let server_info = server_info.map_err(|error| backend_failure(error, token, self))?;
        let version_id = if config.version.is_empty() {
            server_info.version.clone()
        } else {
            config.version.clone()
        };
        self.check_stopped(token)?;

        // 3. Mojang version manifest + Fabric Loader profile.
        self.update(|state| {
            state.status = LaunchStatus::Preparing;
            state.message = format!("Получение данных Fabric для {version_id}…");
            state.progress = None;
        });
        self.log(
            LogStream::System,
            &format!("Версия Minecraft: {version_id} + Fabric Loader (последний стабильный)"),
        );
        let version = resolve_fabric_version(&version_id)
            .await
            .map_err(|error| failure_with(&self.is_stopping(token), error))?;
        self.check_stopped(token)?;
        let java_major = version
            .java_version
            .as_ref()
            .map(|java| java.major_version)
            .unwrap_or(config.java_major);
        let java_major = if java_major == 0 { 25 } else { java_major };
        self.log(
            LogStream::System,
            &format!(
                "Профиль: {} ({}, Java {java_major})",
                version.id,
                version.main_class.as_deref().unwrap_or("")
            ),
        );

        // 5. Libraries and assets.
        self.update(|state| {
            state.status = LaunchStatus::Preparing;
            state.message = "Загрузка списка ресурсов…".to_string();
            state.progress = None;
        });
        let libraries = resolve_libraries(
            &version.libraries,
            &paths.libraries_dir,
            &RuleContext {
                os: platform_os(),
                os_version: os_release(),
                arch: aura_minecraft_core::platform_arch(),
                features: HashMap::new(),
            },
        )
        .map_err(|error| failure_with(&self.is_stopping(token), error))?;

        self.update(|state| state.message = "Загрузка списка ресурсов…".to_string());
        let asset_index = fetch_asset_index(&version)
            .await
            .map_err(|error| failure_with(&self.is_stopping(token), error))?;
        self.check_stopped(token)?;

        let mut tasks: Vec<DownloadTask> = Vec::new();

        for library in &libraries.downloads {
            let has_sha1 = !library.sha1.is_empty();
            tasks.push(DownloadTask {
                url: library.url.clone(),
                dest: library.dest.clone(),
                size: if has_sha1 { Some(library.size) } else { None },
                hash: if has_sha1 {
                    Some(FileHash {
                        algorithm: HashAlgorithm::Sha1,
                        value: library.sha1.clone(),
                    })
                } else {
                    None
                },
            });
        }

        let client = version
            .downloads
            .as_ref()
            .and_then(|downloads| downloads.client.as_ref())
            .ok_or_else(|| {
                Failure::Message(format!(
                    "В версии {} отсутствует клиентский jar",
                    version.id
                ))
            })?;
        tasks.push(DownloadTask {
            url: client.url.clone(),
            // The vanilla jar lives under the vanilla version id, also when Fabric is layered on top.
            dest: client_jar_path(&paths.versions_dir, &version_id),
            size: Some(client.size),
            hash: Some(FileHash {
                algorithm: HashAlgorithm::Sha1,
                value: client.sha1.clone(),
            }),
        });

        if let Some(index_ref) = &version.asset_index {
            tasks.push(DownloadTask {
                url: index_ref.url.clone(),
                dest: paths
                    .assets_dir
                    .join("indexes")
                    .join(format!("{}.json", index_ref.id)),
                size: Some(index_ref.size),
                hash: Some(FileHash {
                    algorithm: HashAlgorithm::Sha1,
                    value: index_ref.sha1.clone(),
                }),
            });
        }

        for asset in build_asset_downloads(&asset_index, &paths.assets_dir) {
            tasks.push(DownloadTask {
                url: asset.url,
                dest: asset.dest,
                size: Some(asset.size),
                hash: Some(FileHash {
                    algorithm: HashAlgorithm::Sha1,
                    value: asset.sha1,
                }),
            });
        }

        if matches!(mode,"check"|"repair"|"fabric"){
            if mode=="check"{
                let selected=crate::pack::choices(paths).await.map_err(Failure::Message)?;
                let mut pack=manifest.clone();
                pack.files.retain(|f| !f.path.starts_with("config/") && (!f.optional||selected.contains(&f.path)));
                tasks.extend(pack_tasks(&paths.instance_dir,&pack).map_err(Failure::Message)?);
            }
            if mode=="repair"{self.sync_pack(&manifest,token).await?;}
            if mode=="fabric"{tasks.retain(|task|task.dest.starts_with(&paths.libraries_dir));}
            self.maintenance(mode,tasks,token).await?;
            return Ok(None);
        }
        // 4. Java runtime (auto-downloaded once).
        self.update(|state| state.message = format!("Проверка Java {java_major}…"));
        let service = Arc::clone(self);
        let stage_token = token.clone();
        let on_stage = Arc::new(move |label: &str| {
            if stage_token.is_cancelled() {
                return;
            }
            let label = label.to_string();
            service.update(|state| state.message = label);
        });
        let service = Arc::clone(self);
        let bytes_token = token.clone();
        let on_bytes = Arc::new(move |received: u64, total: Option<u64>| {
            if bytes_token.is_cancelled() {
                return;
            }
            service.update(|state| {
                state.status = LaunchStatus::Downloading;
                state.progress = Some(LaunchProgress {
                    label: format!("Загрузка Java {java_major}"),
                    current: received,
                    total: total.unwrap_or(0),
                });
            });
        });
        let java_override = settings.java_path.trim();
        let java = ensure_java(EnsureJavaOptions {
            cache_dir: paths.cache_dir.clone(),
            major: java_major,
            cancel: Some(token.clone()),
            on_bytes: Some(on_bytes),
            on_stage: Some(on_stage),
            java_path_override: if java_override.is_empty() {
                None
            } else {
                Some(java_override.to_string())
            },
        })
        .await
        .map_err(|error| failure_with(&self.is_stopping(token), error))?;
        self.check_stopped(token)?;
        self.log(
            LogStream::System,
            &format!("Java: {} ({})", java.java_path.display(), java.major),
        );

        tokio::fs::create_dir_all(&instance)
            .await
            .map_err(|error| failure_with(&self.is_stopping(token), error.to_string()))?;
        tokio::fs::create_dir_all(&paths.natives_dir)
            .await
            .map_err(|error| failure_with(&self.is_stopping(token), error.to_string()))?;

        if !tasks.is_empty() {
            let total = tasks.len() as u64;
            self.update(|state| {
                state.status = LaunchStatus::Downloading;
                state.message = format!("Проверка и загрузка файлов ({total})…");
                state.progress = Some(LaunchProgress {
                    label: "Файлы игры".to_string(),
                    current: 0,
                    total,
                });
            });
            self.log(LogStream::System, &format!("Файлов к проверке: {total}"));
            let service = Arc::clone(self);
            let progress_token = token.clone();
            let on_progress = Arc::new(move |completed: usize, total: usize| {
                if progress_token.is_cancelled() {
                    return;
                }
                service.update(|state| {
                    state.status = LaunchStatus::Downloading;
                    state.message = format!("Проверка и загрузка файлов ({completed}/{total})…");
                    state.progress = Some(LaunchProgress {
                        label: "Файлы игры".to_string(),
                        current: completed as u64,
                        total: total as u64,
                    });
                });
            });
            download_batch(
                tasks,
                8,
                BatchOptions {
                    cancel: Some(token.clone()),
                    on_progress: Some(on_progress),
                    on_bytes: None,
                },
            )
            .await
            .map_err(|error| failure_with(&self.is_stopping(token), error.message))?;
        }
        self.check_stopped(token)?;

        // 7. Legacy native libraries (pre-1.19 versions); modern versions carry natives on the classpath.
        if !libraries.native_jars.is_empty() {
            self.update(|state| {
                state.message = "Распаковка библиотек…".to_string();
                state.progress = None;
            });
            for native in &libraries.native_jars {
                extract_natives(&native.jar_path, &paths.natives_dir, &native.exclude)
                    .map_err(|error| failure_with(&self.is_stopping(token), error))?;
            }
        }
        self.check_stopped(token)?;

        // 8. authlib-injector is only used with a real Yggdrasil backend.
        let mut extra_jvm_args: Vec<String> = Vec::new();
        let yggdrasil_root = active
            .yggdrasil_root
            .as_deref()
            .map(str::trim)
            .filter(|root| !root.is_empty());
        if let Some(root) = yggdrasil_root {
            self.update(|state| {
                state.status = LaunchStatus::Downloading;
                state.message = "Проверка authlib-injector…".to_string();
                state.progress = None;
            });
            let service = Arc::clone(self);
            let authlib_token = token.clone();
            let authlib_bytes = Arc::new(move |received: u64, total: Option<u64>| {
                if authlib_token.is_cancelled() {
                    return;
                }
                service.update(|state| {
                    state.status = LaunchStatus::Downloading;
                    state.progress = Some(LaunchProgress {
                        label: "authlib-injector".to_string(),
                        current: received,
                        total: total.unwrap_or(0),
                    });
                });
            });
            let jar_path =
                ensure_authlib_injector(&paths.cache_dir, Some(token.clone()), Some(authlib_bytes))
                    .await
                    .map_err(|error| failure_with(&self.is_stopping(token), error))?;
            extra_jvm_args.extend(
                build_authlib_jvm_args(&jar_path, root)
                    .map_err(|error| failure_with(&self.is_stopping(token), error))?,
            );
            self.log(LogStream::System, "authlib-injector подключён");
        }
        self.check_stopped(token)?;

        if server_info.host == crate::pal::HOST && server_info.port == crate::pal::PORT {
            if let Err(error) = crate::servers::ensure(&instance) {
                self.log(
                    LogStream::System,
                    &format!("Список серверов оставлен без изменений: {error}"),
                );
            }
        }

        // 9. Build arguments and spawn.
        let aura = settings.api_base_url.trim_end_matches('/') == crate::pal::API;
        let mut server = (server_info.port != 0).then(|| ServerAddress {
            host: server_info.host.clone(),
            port: server_info.port,
        });
        let mut relay = None;
        if aura && server_info.host == crate::pal::HOST && server_info.port == crate::pal::PORT {
            let service = Arc::downgrade(self);
            let report = move |line: &str| {
                if let Some(service) = service.upgrade() {
                    service.log(LogStream::System, line);
                }
            };
            if let Ok((address, guard)) =
                crate::pal::start(active.access_token.clone(), report).await
            {
                server = Some(address);
                relay = Some(guard);
            } else {
                self.log(
                    LogStream::System,
                    "PAL: локальное соединение недоступно. Войдите в игре.",
                );
            }
        }
        let built = build_launch_arguments(&LaunchOptions {
            version: version.clone(),
            version_name: version.id.clone(),
            client_jar_version: Some(version_id.clone()),
            game_dir: instance.clone(),
            assets_dir: paths.assets_dir.clone(),
            libraries_dir: paths.libraries_dir.clone(),
            natives_dir: paths.natives_dir.clone(),
            versions_dir: paths.versions_dir.clone(),
            library_classpath: libraries.classpath.clone(),
            memory_mb: settings.memory_mb,
            launcher_name: APP_NAME.to_string(),
            launcher_version: APP_VERSION.to_string(),
            auth: AuthOptions {
                player_name: active.profile.name.clone(),
                uuid: active.profile.uuid.clone(),
                access_token: if aura {
                    uuid::Uuid::new_v4().to_string()
                } else {
                    active.access_token.clone()
                },
                user_type: Some(
                    if yggdrasil_root.is_some() {
                        "mojang"
                    } else {
                        "msa"
                    }
                    .to_string(),
                ),
                client_id: None,
                xuid: None,
            },
            server,
            extra_jvm_args,
            resolution: None,
            platform: None,
        })
        .map_err(|error| failure_with(&self.is_stopping(token), error))?;

        self.update(|state| {
            state.status = LaunchStatus::Launching;
            state.message = "Запуск Minecraft…".to_string();
            state.progress = None;
        });
        self.log(
            LogStream::System,
            &format!(
                "Запуск: {} ({}, {} МБ)",
                java.java_path.display(),
                version.id,
                settings.memory_mb
            ),
        );

        let mut command = tokio::process::Command::new(&java.java_path);
        command
            .args(&built.all_args)
            .current_dir(&instance)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                self.log(
                    LogStream::System,
                    &format!("Не удалось запустить процесс: {error}"),
                );
                return Err(failure_with(
                    &self.is_stopping(token),
                    format!("Не удалось запустить Java: {error}"),
                ));
            }
        };

        let pid = child.id().unwrap_or(0);
        self.child_pid.store(pid, Ordering::SeqCst);
        let running_since = now_ms();
        let address = format!("{}:{}", server_info.host, server_info.port);
        self.update(|state| {
            state.status = LaunchStatus::Running;
            state.message = "Игра запущена".to_string();
            state.progress = None;
            state.error = None;
            state.running_since = Some(running_since);
            state.address = Some(address.clone());
        });
        self.log(
            LogStream::System,
            &format!("Игра запущена. Сервер: {address}"),
        );
        if settings.minimize_on_launch {
            if let Some(window) = self
                .state
                .app_handle()
                .and_then(|app| app.get_webview_window("main"))
            {
                let _ = window.minimize();
            }
        }

        // Silence "unused mut" on non-Windows targets where creation_flags is absent.
        let _ = &mut child;
        Ok(Some(Spawned {
            _relay: relay,
            child,
            pid,
            running_since,
        }))
    }

    async fn supervise(self: &Arc<Self>, mut spawned: Spawned, token: &CancellationToken) {
        let mut readers=Vec::new();
        if let Some(stdout) = spawned.child.stdout.take() {
            let service = Arc::clone(&self);
            readers.push(tauri::async_runtime::spawn(async move {
                read_lines(stdout, LogStream::Stdout, service).await;
            }));
        }
        if let Some(stderr) = spawned.child.stderr.take() {
            let service = Arc::clone(&self);
            readers.push(tauri::async_runtime::spawn(async move {
                read_lines(stderr, LogStream::Stderr, service).await;
            }));
        }

        let pid = spawned.pid;
        let exit_code = {
            let cancelled = token.cancelled();
            tokio::pin!(cancelled);
            tokio::select! {
                biased;
                _ = &mut cancelled => {
                    let _ = spawned.child.start_kill();
                    match tokio::time::timeout(Duration::from_secs(4), spawned.child.wait()).await {
                        Ok(result) => result.ok().and_then(|status| status.code()),
                        Err(_) => {
                            // Windows: make sure the JVM tree does not survive a stubborn exit.
                            if pid != 0 {
                                taskkill(pid).await;
                            }
                            let _ = tokio::time::timeout(Duration::from_secs(2), spawned.child.wait()).await;
                            None
                        }
                    }
                }
                result = spawned.child.wait() => result.ok().and_then(|status| status.code()),
            }
        };
        self.child_pid.store(0, Ordering::SeqCst);
        // Fabric often prints the root cause just before the JVM exits.
        for reader in readers {
            let _=tokio::time::timeout(Duration::from_secs(2),reader).await;
        }
        self.handle_exit(exit_code, spawned.running_since).await;
    }

    async fn maintenance(&self, mode: &str, tasks: Vec<DownloadTask>, token: &CancellationToken) -> Result<(), Failure> {
        let total=tasks.len();
        let mut damaged=0;
        let mut repaired=0;
        let mut unchecked=0;
        let mut fabric=0;
        for (i,task) in tasks.iter().enumerate(){
            self.check_stopped(token)?;
            if i%50==0 {
                self.update(|s|{
                    s.message=format!("Проверка файлов · {}/{}",i+1,total);
                    s.progress=Some(LaunchProgress{label:"Проверка клиента".into(),current:i as u64,total:total as u64});
                });
            }
            let valid=if let Some(hash)=&task.hash {
                aura_downloader::verify_file(&task.dest,hash,task.size).await
            } else {
                unchecked+=1;
                std::fs::File::open(&task.dest).ok().and_then(|f|zip::ZipArchive::new(f).ok()).is_some_and(|z| !z.is_empty())
            };
            let loader=task.dest.starts_with(&self.state.paths.libraries_dir) &&
                (task.url.starts_with("https://maven.fabricmc.net/") || task.dest.starts_with(self.state.paths.libraries_dir.join("net/fabricmc")));
            if !valid {damaged+=1;self.log(LogStream::System,&format!("Отсутствует или повреждён файл: {}",task.dest.file_name().unwrap_or_default().to_string_lossy()));}
            if (mode=="repair" && (!valid || task.hash.is_none())) || (mode=="fabric" && loader) {
                let mut fresh=task.clone();
                fresh.dest=task.dest.with_extension(format!("{}.part",uuid::Uuid::new_v4()));
                let options=aura_downloader::DownloadOptions{cancel:Some(token.clone()),..Default::default()};
                aura_downloader::download_file(&fresh,&options).await.map_err(|e|failure_with(&self.is_stopping(token),e.to_string()))?;
                if task.hash.is_none() && !std::fs::File::open(&fresh.dest).ok().and_then(|f|zip::ZipArchive::new(f).ok()).is_some_and(|z|!z.is_empty()){
                    let _=tokio::fs::remove_file(&fresh.dest).await;
                    return Err(Failure::Message("Загружен повреждённый архив библиотеки".into()))
                }
                tokio::fs::rename(&fresh.dest,&task.dest).await.map_err(|e|Failure::Message(e.to_string()))?;
                if loader{fabric+=1;}
                if !valid {repaired+=1;}
            }
        }
        if mode=="fabric" && fabric==0 {return Err(Failure::Message("Библиотеки Fabric не найдены в профиле".into()))}
        let result=match mode{
            "fabric"=>format!("Fabric переустановлен · библиотек: {fabric}"),
            "repair"=>format!("Проверено: {total} · восстановлено: {repaired} · обновлено библиотек без хеша: {unchecked}"),
            _=>format!("Проверено: {total} · требуют восстановления: {damaged} · без эталонного хеша: {unchecked}"),
        };
        self.log(LogStream::System,&result);
        self.update(|s|s.message=result);
        Ok(())
    }

    async fn sync_pack(
        &self,
        manifest: &aura_shared::ClientManifest,
        token: &CancellationToken,
    ) -> Result<(), Failure> {
        let paths = &self.state.paths;
        let choices=crate::pack::choices(paths).await.map_err(Failure::Message)?;
        let mut selected=manifest.clone();
        selected.files.retain(|f| !f.optional || choices.contains(&f.path));
        let manifest=&selected;
        let tasks = pack_tasks(&paths.instance_dir, manifest).map_err(Failure::Message)?;
        let prior=crate::store::read_json::<AppliedManifest>(&paths.applied_manifest_file).await;
        let mut owned=std::collections::HashMap::new();
        for (file,task) in manifest.files.iter().zip(tasks.iter()) {
            if task.dest.exists() {
                if file.path.starts_with("config/") {continue;}
                let known=prior.as_ref().is_some_and(|p|p.files.contains(&file.path));
                let actual=crate::pack::fingerprint(&task.dest);
                if !known && actual==file.sha1 {continue;}
                // A formerly managed name can now hold the user's own replacement.
                // Keep its bytes even if a subsequent repair or download fails.
                let previous_hash = prior.as_ref().and_then(|p| p.hashes.get(&file.path));
                if known && actual != file.sha1 && previous_hash != Some(&actual) {
                    let saved = paths.instance_dir.join(format!(".aura-preserved-{}", uuid::Uuid::new_v4()));
                    let fail = |e: std::io::Error| Failure::Message(format!("Не удалось сохранить изменённый файл {}: {e}",file.path));
                    tokio::fs::create_dir(&saved).await.map_err(fail)?;
                    let copy = saved.join(task.dest.file_name().unwrap_or_default());
                    tokio::fs::copy(&task.dest, &copy).await.map_err(fail)?;
                    if actual.is_empty() || crate::pack::fingerprint(&copy) != actual {
                        return Err(Failure::Message(format!("Копия {} не прошла проверку. Замена отменена.",file.path)));
                    }
                    self.log(LogStream::System,&format!("Изменённый файл сохранён: {}",copy.display()));
                }
                if !known && actual!=file.sha1 {
                    return Err(Failure::Message(format!("Личный файл совпадает по имени с серверным. Переместите его перед запуском: {}",file.path)));
                }
            }
            owned.insert(file.path.clone(),file.sha1.clone());
        }
        let total = tasks.len() as u64;
        let mut downloaded = 0;
        for (i, (file, task)) in manifest.files.iter().zip(tasks.iter()).enumerate() {
            self.check_stopped(token)?;
            self.update(|s| {
                s.status = LaunchStatus::Downloading;
                s.message = format!("Сборка · {} из {total} · {}", i + 1, file.path);
                s.progress = Some(LaunchProgress {
                    label: file.path.clone(),
                    current: i as u64,
                    total,
                });
            });
            if file.path.starts_with("config/") && task.dest.exists() {
                self.log(LogStream::System,&format!("Личные настройки сохранены · {}", file.path));
                continue;
            }
            let changed = aura_downloader::download_file(
                task,
                &aura_downloader::DownloadOptions {
                    cancel: Some(token.clone()),
                    ..Default::default()
                },
            )
            .await
            .map_err(|e| failure_with(&self.is_stopping(token), format!("{}: {e}", file.path)))?;
            if changed {
                downloaded += 1;
            }
            self.log(
                LogStream::System,
                &format!(
                    "{} · {}",
                    if changed {
                        "Загружен"
                    } else {
                        "Проверен"
                    },
                    file.path
                ),
            );
        }
        self.check_stopped(token)?;
        let current: Vec<_> = owned.keys().cloned().collect();
        self.sync_applied_client_files(&paths.applied_manifest_file, &current,owned)
            .await?;
        let message = if total == 0 {
            "На сервере пока нет файлов сборки".to_string()
        } else {
            format!(
                "Сборка {} · проверено {total}, загружено {downloaded}",
                manifest.version
            )
        };
        self.log(LogStream::System, &message);
        self.update(|s| {
            s.message = message;
            s.progress = None;
        });
        Ok(())
    }

    /// Deletes client files that disappeared from the manifest and records the
    /// applied set, so removing a mod on the backend removes it for every player.
    async fn sync_applied_client_files(
        &self,
        state_file: &Path,
        current: &[String],
        hashes: std::collections::HashMap<String,String>,
    ) -> Result<(), Failure> {
        let previous = crate::store::read_json::<AppliedManifest>(state_file).await;
        let stale = stale_client_files(previous.as_ref().map(|p|p.files.as_slice()).unwrap_or_default(), current);
        let mut removed = Vec::new();
        for old in stale {
            let Ok(target) = pack_path(&self.state.paths.instance_dir, &old) else {
                continue;
            };
            if !previous.as_ref().and_then(|p|p.hashes.get(&old)).is_some_and(|h|h==&crate::pack::fingerprint(&target)) {continue;}
            match tokio::fs::remove_file(&target).await {
                Ok(()) => removed.push(old),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(Failure::Message(format!(
                        "Не удалось удалить устаревший файл {old}: {error}"
                    )))
                }
            }
        }
        if !removed.is_empty() {
            self.log(
                LogStream::System,
                &format!("Удалены устаревшие файлы клиента: {}", removed.join(", ")),
            );
        }
        let applied = AppliedManifest {
            hashes,
            files: current.to_vec(),
        };
        crate::store::write_json_atomic(state_file, &applied)
            .await
            .map_err(|error| {
                Failure::Message(format!(
                    "Не удалось сохранить список файлов клиента: {error}"
                ))
            })
    }

    async fn handle_exit(&self, code: Option<i32>, running_since: i64) {
        let was_stopping = self.stop_requested.load(Ordering::SeqCst);
        self.stop_requested.store(false, Ordering::SeqCst);
        let seconds = if running_since > 0 {
            ((now_ms() - running_since) as f64) / 1000.0
        } else {
            0.0
        };

        if seconds >= MIN_PLAY_SECONDS as f64 {
            if let Err(error) = self.state.add_playtime(seconds).await {
                self.log(
                    LogStream::System,
                    &format!("Не удалось сохранить статистику: {error}"),
                );
            }
        }

        if was_stopping {
            self.update(|state| {
                state.status = LaunchStatus::Idle;
                state.message = "Игра остановлена".to_string();
                state.progress = None;
                state.error = None;
                state.started_at = None;
                state.running_since = None;
                state.address = None;
            });
            return;
        }
        if code == Some(0) {
            self.update(|state| {
                state.status = LaunchStatus::Idle;
                state.message = "Игра завершена".to_string();
                state.progress = None;
                state.error = None;
                state.started_at = None;
                state.running_since = None;
                state.address = None;
            });
            return;
        }
        let code_label = code
            .map(|value| value.to_string())
            .unwrap_or_else(|| "null".to_string());
        self.log(
            LogStream::System,
            &format!("Процесс Minecraft завершился с кодом {code_label}"),
        );
        self.update(|state| {
            state.status = LaunchStatus::Error;
            state.message = "Игра завершилась с ошибкой".to_string();
            state.error = Some(format!(
                "Процесс завершился с кодом {}. Подробности — в логе запуска.",
                code.map(|value| value.to_string())
                    .unwrap_or_else(|| "неизвестно".to_string())
            ));
            state.progress = None;
            state.started_at = None;
            state.running_since = None;
            state.address = None;
        });
    }
}

fn failure_with(stopped: &bool, message: String) -> Failure {
    if *stopped {
        Failure::Stopped
    } else {
        Failure::Message(message)
    }
}

fn backend_failure(
    error: BackendError,
    token: &CancellationToken,
    service: &LauncherService,
) -> Failure {
    failure_with(&service.is_stopping(token), error.message)
}

async fn read_lines<R: AsyncRead + Unpin>(
    reader: R,
    stream: LogStream,
    service: Arc<LauncherService>,
) {
    let mut lines = tokio::io::BufReader::new(reader).lines();
    loop {
        match lines.next_line().await {
            Ok(Some(line)) => service.log(stream, &line),
            Ok(None) | Err(_) => break,
        }
    }
}

async fn taskkill(pid: u32) {
    let mut command = tokio::process::Command::new("taskkill");
    command
        .args(["/pid", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let _ = command.status().await;
}

fn kill_tree_blocking(pid: u32) {
    let mut command = std::process::Command::new("taskkill");
    command
        .args(["/pid", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let _ = command.status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_through_readable_errors_and_normalizes_fetch_failed() {
        assert_eq!(
            describe_launch_error("fetch failed"),
            "Нет соединения с сервером загрузки. Проверьте интернет и повторите запуск."
        );
        assert_eq!(
            describe_launch_error("Adoptium API вернул HTTP 503"),
            "Adoptium API вернул HTTP 503"
        );
        assert_eq!(describe_launch_error("boom"), "boom");
    }

    #[tokio::test]
    async fn integrity_does_not_write_and_repair_replaces_only_the_bad_jar() {
        use tokio::io::AsyncWriteExt;
        let root=std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let paths=crate::paths::get_paths_in(root.clone(),root.clone());
        let (settings,session,stats)=crate::state::load_initial_state(&paths);
        let jar=paths.libraries_dir.join("net/fabricmc/fabric-loader/test.jar");
        std::fs::create_dir_all(jar.parent().unwrap()).unwrap();
        std::fs::write(&jar,b"bad").unwrap();
        let service=LauncherService::new(Arc::new(AppState::new(paths,settings,session,stats)));
        let listener=tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let task=DownloadTask{url:format!("http://{}/lib",listener.local_addr().unwrap()),dest:jar.clone(),size:Some(3),hash:Some(FileHash{algorithm:HashAlgorithm::Sha1,value:"a9993e364706816aba3e25717850c26c9cd0d89d".into()})};
        let token=CancellationToken::new();
        assert!(service.maintenance("check",vec![task.clone()],&token).await.is_ok());
        assert_eq!(std::fs::read(&jar).unwrap(),b"bad");
        let server=tokio::spawn(async move{
            for _ in 0..2 {
                let (mut peer,_)=listener.accept().await.unwrap();
                let mut reader=tokio::io::BufReader::new(&mut peer);
                let mut line=String::new();
                while reader.read_line(&mut line).await.unwrap()>2{line.clear()}
                peer.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc").await.unwrap();
            }
        });
        assert!(service.maintenance("repair",vec![task.clone()],&token).await.is_ok());
        assert_eq!(std::fs::read(&jar).unwrap(),b"abc");
        assert!(service.maintenance("fabric",vec![task],&token).await.is_ok());
        tokio::time::timeout(Duration::from_secs(5),server).await.unwrap().unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test]
    async fn syncs_both_folders_repairs_and_preserves_personal_files() {
        use tokio::io::AsyncWriteExt;
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let paths = crate::paths::get_paths_in(root.clone(), root.clone());
        let dir = paths.instance_dir.clone();
        let (settings, session, stats) = crate::state::load_initial_state(&paths);
        let service =
            LauncherService::new(Arc::new(AppState::new(paths, settings, session, stats)));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/file", listener.local_addr().unwrap());
        let server = tokio::spawn(async move {
            for _ in 0..3 {
                let (mut peer, _) = listener.accept().await.unwrap();
                let mut reader = tokio::io::BufReader::new(&mut peer);
                let mut line = String::new();
                while reader.read_line(&mut line).await.unwrap() > 2 {
                    line.clear();
                }
                peer.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\nConnection: close\r\n\r\nabc",
                )
                .await
                .unwrap();
            }
        });
        let file = |path: &str| aura_shared::ClientFile {
            optional:false,
            path: path.into(),
            url: url.clone(),
            size: 3,
            sha1: "a9993e364706816aba3e25717850c26c9cd0d89d".into(),
        };
        let mut m = aura_shared::ClientManifest {
            version: "26.3".into(),
            files: vec![file("mods/test.jar"), file("resourcepacks/test.zip")],
        };
        let token = CancellationToken::new();
        assert!(service.sync_pack(&m, &token).await.is_ok());
        std::fs::write(dir.join("mods/personal.jar"), b"mine").unwrap();
        std::fs::write(dir.join("mods/test.jar"), b"bad").unwrap();
        assert!(service.sync_pack(&m, &token).await.is_ok());
        server.await.unwrap();
        let saved=std::fs::read_dir(&dir).unwrap().flatten()
            .find(|f| f.file_name().to_string_lossy().starts_with(".aura-preserved-")).unwrap();
        assert_eq!(std::fs::read(saved.path().join("test.jar")).unwrap(),b"bad");
        assert_eq!(std::fs::read(dir.join("mods/test.jar")).unwrap(), b"abc");
        assert_eq!(
            std::fs::read(dir.join("resourcepacks/test.zip")).unwrap(),
            b"abc"
        );
        m.files.push(file("mods/TEST.jar"));
        assert!(pack_tasks(&dir, &m).is_err());
        m.files.truncate(1);
        assert!(service.sync_pack(&m, &token).await.is_ok());
        assert!(!dir.join("resourcepacks/test.zip").exists());
        assert!(dir.join("mods/personal.jar").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn keeps_manifest_paths_inside_the_instance_directory() {
        let root = Path::new("C:/games/AuraLauncher/instances/main");
        assert_eq!(
            resolve_inside(root, "mods/example.jar").unwrap(),
            root.join("mods").join("example.jar")
        );
        assert_eq!(
            resolve_inside(root, "./config/a.toml").unwrap(),
            root.join("config").join("a.toml")
        );

        for bad in [
            "../escape.jar",
            "mods/../../escape.jar",
            "/absolute.jar",
            "C:/Windows/evil.dll",
            "..\\escape.jar",
        ] {
            let error = resolve_inside(root, bad).unwrap_err();
            assert!(error.contains("Подозрительный путь"), "{bad}: {error}");
        }
    }

    #[test]
    fn stale_client_files_only_include_validated_disappeared_paths() {
        let previous = vec![
            "mods/removed.jar".to_string(),
            "mods/kept.jar".to_string(),
            "resourcepacks/pack.ZIP".to_string(),
            "../outside.jar".to_string(),
            "config/not-a-mod.toml".to_string(),
        ];
        let current = vec!["mods/KEPT.jar".to_string(), "mods/new.jar".to_string()];
        assert_eq!(
            stale_client_files(&previous, &current),
            vec![
                "mods/removed.jar".to_string(),
                "resourcepacks/pack.ZIP".to_string()
            ]
        );
        assert!(stale_client_files(&[], &current).is_empty());
    }
}
