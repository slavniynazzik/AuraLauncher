use std::fmt;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use md5::Md5;
use rand::RngCore;
use reqwest::header::CONTENT_LENGTH;
use sha1::Sha1;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Sha1,
    Sha256,
    Md5,
}

impl HashAlgorithm {
    pub fn name(self) -> &'static str {
        match self {
            HashAlgorithm::Sha1 => "sha1",
            HashAlgorithm::Sha256 => "sha256",
            HashAlgorithm::Md5 => "md5",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileHash {
    pub algorithm: HashAlgorithm,
    pub value: String,
}

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub url: String,
    pub dest: PathBuf,
    pub hash: Option<FileHash>,
    pub size: Option<u64>,
}

impl DownloadTask {
    pub fn new(url: impl Into<String>, dest: impl Into<PathBuf>) -> Self {
        Self {
            url: url.into(),
            dest: dest.into(),
            hash: None,
            size: None,
        }
    }
}

pub type BytesCallback = Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;

pub struct DownloadOptions {
    pub retries: usize,
    pub cancel: Option<CancellationToken>,
    pub on_bytes: Option<BytesCallback>,
}

impl Default for DownloadOptions {
    fn default() -> Self {
        Self {
            retries: 3,
            cancel: None,
            on_bytes: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DownloadError {
    Aborted,
    Failed { url: String, reason: String },
}

impl fmt::Display for DownloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DownloadError::Aborted => f.write_str("Aborted"),
            DownloadError::Failed { url, reason } => {
                write!(f, "Не удалось скачать {url}: {reason}")
            }
        }
    }
}

impl std::error::Error for DownloadError {}

enum MultiHasher {
    Sha1(Sha1),
    Sha256(Sha256),
    Md5(Md5),
}

impl MultiHasher {
    fn new(algorithm: HashAlgorithm) -> Self {
        match algorithm {
            HashAlgorithm::Sha1 => MultiHasher::Sha1(Sha1::new()),
            HashAlgorithm::Sha256 => MultiHasher::Sha256(Sha256::new()),
            HashAlgorithm::Md5 => MultiHasher::Md5(Md5::new()),
        }
    }

    fn update(&mut self, chunk: &[u8]) {
        match self {
            MultiHasher::Sha1(h) => h.update(chunk),
            MultiHasher::Sha256(h) => h.update(chunk),
            MultiHasher::Md5(h) => h.update(chunk),
        }
    }

    fn finalize_hex(self) -> String {
        match self {
            MultiHasher::Sha1(h) => hex::encode(h.finalize()),
            MultiHasher::Sha256(h) => hex::encode(h.finalize()),
            MultiHasher::Md5(h) => hex::encode(h.finalize()),
        }
    }
}

pub async fn hash_file(file_path: &Path, algorithm: HashAlgorithm) -> std::io::Result<String> {
    let mut file = tokio::fs::File::open(file_path).await?;
    let mut hasher = MultiHasher::new(algorithm);
    let mut buffer = vec![0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).await?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize_hex())
}

pub async fn verify_file(
    file_path: &Path,
    expected: &FileHash,
    expected_size: Option<u64>,
) -> bool {
    let Ok(info) = tokio::fs::metadata(file_path).await else {
        return false;
    };
    if !info.is_file() {
        return false;
    }
    if let Some(size) = expected_size {
        if info.len() != size {
            return false;
        }
    }
    if info.len() == 0 && expected_size != Some(0) {
        return false;
    }
    match hash_file(file_path, expected.algorithm).await {
        Ok(actual) => actual.eq_ignore_ascii_case(&expected.value),
        Err(_) => false,
    }
}

fn is_cancelled(cancel: &Option<CancellationToken>) -> bool {
    cancel.as_ref().is_some_and(|token| token.is_cancelled())
}

async fn sleep_or_cancel(ms: u64, cancel: &Option<CancellationToken>) -> Result<(), DownloadError> {
    if is_cancelled(cancel) {
        return Err(DownloadError::Aborted);
    }
    match cancel {
        Some(token) => {
            tokio::select! {
                _ = token.cancelled() => Err(DownloadError::Aborted),
                _ = tokio::time::sleep(Duration::from_millis(ms)) => Ok(()),
            }
        }
        None => {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            Ok(())
        }
    }
}

fn random_suffix() -> String {
    let mut bytes = [0u8; 4];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn failed(url: &str, reason: impl Into<String>) -> DownloadError {
    DownloadError::Failed {
        url: url.to_string(),
        reason: reason.into(),
    }
}

async fn download_attempt(
    client: &reqwest::Client,
    task: &DownloadTask,
    part: &Path,
    cancel: &Option<CancellationToken>,
    on_bytes: &Option<BytesCallback>,
) -> Result<(), DownloadError> {
    if is_cancelled(cancel) {
        return Err(DownloadError::Aborted);
    }

    let response = match cancel {
        Some(token) => tokio::select! {
            _ = token.cancelled() => return Err(DownloadError::Aborted),
            response = client.get(&task.url).send() => response,
        },
        None => client.get(&task.url).send().await,
    }
    .map_err(|error| {
        if is_cancelled(cancel) {
            DownloadError::Aborted
        } else if error.is_timeout() {
            failed(&task.url, "истекло время ожидания (60 с)")
        } else {
            failed(&task.url, format!("ошибка сети: {error}"))
        }
    })?;

    if !response.status().is_success() {
        let status = response.status();
        let reason = status.canonical_reason().unwrap_or("");
        return Err(failed(&task.url, format!("HTTP {} {}", status.as_u16(), reason).trim().to_string()));
    }

    let header_size = response
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let total = task.size.or(header_size);

    let mut file = tokio::fs::File::create(part)
        .await
        .map_err(|error| failed(&task.url, format!("не удалось создать файл: {error}")))?;
    let mut hasher = task.hash.as_ref().map(|hash| MultiHasher::new(hash.algorithm));
    let mut received: u64 = 0;
    let mut stream = response.bytes_stream();

    loop {
        let next = match cancel {
            Some(token) => tokio::select! {
                _ = token.cancelled() => return Err(DownloadError::Aborted),
                next = stream.next() => next,
            },
            None => stream.next().await,
        };
        let Some(chunk) = next else {
            break;
        };
        let chunk = chunk.map_err(|error| {
            if is_cancelled(cancel) {
                DownloadError::Aborted
            } else {
                failed(&task.url, format!("обрыв загрузки: {error}"))
            }
        })?;
        received += chunk.len() as u64;
        if task.size.is_some_and(|size| received > size) {
            return Err(failed(&task.url, "Размер превышает указанный в манифесте".to_string()));
        }
        if let Some(hasher) = hasher.as_mut() {
            hasher.update(&chunk);
        }
        file.write_all(&chunk)
            .await
            .map_err(|error| failed(&task.url, format!("ошибка записи: {error}")))?;
        if let Some(callback) = on_bytes {
            callback(received, total);
        }
    }

    file.flush()
        .await
        .map_err(|error| failed(&task.url, format!("ошибка записи: {error}")))?;
    drop(file);

    if let (Some(expected), Some(hasher)) = (&task.hash, hasher) {
        let actual = hasher.finalize_hex().to_ascii_lowercase();
        if actual != expected.value.to_ascii_lowercase() {
            return Err(failed(
                &task.url,
                format!("Хеш не совпадает: ожидался {}, получен {}", expected.value, actual),
            ));
        }
    }
    if let Some(expected_size) = task.size {
        if received != expected_size {
            return Err(failed(
                &task.url,
                format!("Неверный размер файла: ожидался {expected_size}, получен {received}"),
            ));
        }
    }
    Ok(())
}

/// Downloads a file with hash verification, retries and atomic replace.
/// Returns `true` when the file was downloaded, `false` when the existing file was already valid.
pub async fn download_file(
    task: &DownloadTask,
    options: &DownloadOptions,
) -> Result<bool, DownloadError> {
    let retries = options.retries.max(1);

    if is_cancelled(&options.cancel) {
        return Err(DownloadError::Aborted);
    }

    if let Some(hash) = &task.hash {
        if verify_file(&task.dest, hash, task.size).await {
            if let Some(callback) = &options.on_bytes {
                callback(task.size.unwrap_or(0), task.size);
            }
            return Ok(false);
        }
    }

    if let Some(parent) = task.dest.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|error| failed(&task.url, format!("не удалось создать каталог: {error}")))?;
        }
    }

    let mut builder = reqwest::Client::builder();
    if task.url.starts_with("https://1.msk.game.apexnodes.xyz:24388/v1/files/") {
        let cert = reqwest::Certificate::from_der(include_bytes!("../../auth/apex.der"))
            .map_err(|e| failed(&task.url, e.to_string()))?;
        builder = builder.add_root_certificate(cert).redirect(reqwest::redirect::Policy::none());
    }
    let client = builder
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60))
        .user_agent("AuraLauncher/0.1")
        .build()
        .map_err(|error| failed(&task.url, format!("не удалось создать HTTP-клиент: {error}")))?;

    let mut last_error: Option<DownloadError> = None;
    for attempt in 1..=retries {
        if is_cancelled(&options.cancel) {
            return Err(DownloadError::Aborted);
        }
        let file_name = task
            .dest
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "download".to_string());
        let part = task.dest.with_file_name(format!("{file_name}.{}.part", random_suffix()));

        match download_attempt(&client, task, &part, &options.cancel, &options.on_bytes).await {
            Ok(()) => {
                // Windows может временно блокировать файл (антивирус, индексатор) — пробуем ещё раз.
                let mut renamed = false;
                let mut last_rename_error = None;
                for i in 0..=5 {
                    if is_cancelled(&options.cancel) {
                        let _ = tokio::fs::remove_file(&part).await;
                        return Err(DownloadError::Aborted);
                    }
                    match tokio::fs::rename(&part, &task.dest).await {
                        Ok(()) => {
                            renamed = true;
                            break;
                        }
                        Err(error) => {
                            last_rename_error = Some(error);
                            if i >= 5 {
                                break;
                            }
                            if sleep_or_cancel(120 * (i + 1), &options.cancel).await.is_err() {
                                let _ = tokio::fs::remove_file(&part).await;
                                return Err(DownloadError::Aborted);
                            }
                        }
                    }
                }
                if renamed {
                    return Ok(true);
                }
                let _ = tokio::fs::remove_file(&part).await;
                let reason = last_rename_error
                    .map(|error| format!("не удалось заменить файл: {error}"))
                    .unwrap_or_else(|| "не удалось заменить файл".to_string());
                last_error = Some(failed(&task.url, reason));
            }
            Err(DownloadError::Aborted) => {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(DownloadError::Aborted);
            }
            Err(error) => {
                let _ = tokio::fs::remove_file(&part).await;
                if is_cancelled(&options.cancel) {
                    return Err(DownloadError::Aborted);
                }
                last_error = Some(error);
            }
        }

        if attempt < retries {
            match sleep_or_cancel(400 * attempt as u64, &options.cancel).await {
                Ok(()) => {}
                Err(error) => return Err(error),
            }
        }
    }

    let reason = match last_error {
        Some(DownloadError::Failed { reason, .. }) => reason,
        Some(DownloadError::Aborted) => return Err(DownloadError::Aborted),
        None => "неизвестная ошибка".to_string(),
    };
    Err(failed(&task.url, reason))
}

/* ------------------------------------------------------------------ */
/* Bounded concurrency pool                                            */
/* ------------------------------------------------------------------ */

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolError {
    pub message: String,
    pub aborted: bool,
}

impl fmt::Display for PoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PoolError {}

pub type ProgressCallback = Arc<dyn Fn(usize, usize) + Send + Sync>;
pub type TaskBytesCallback = Arc<dyn Fn(&DownloadTask, u64, Option<u64>) + Send + Sync>;

pub struct PoolOptions {
    pub cancel: Option<CancellationToken>,
    pub on_progress: Option<ProgressCallback>,
}

impl Default for PoolOptions {
    fn default() -> Self {
        Self {
            cancel: None,
            on_progress: None,
        }
    }
}

/// Runs `worker` over `items` with bounded concurrency. Stops scheduling new work on the first error or cancellation.
pub async fn run_pool<T, F, Fut, E>(
    items: Vec<T>,
    worker: F,
    concurrency: usize,
    options: PoolOptions,
) -> Result<(), PoolError>
where
    T: Clone + Send + Sync + 'static,
    E: fmt::Display + Send + 'static,
    F: Fn(T) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<(), E>> + Send + 'static,
{
    let total = items.len();
    if total == 0 {
        return Ok(());
    }
    let workers = concurrency.max(1).min(total);
    let items = Arc::new(items);
    let worker = Arc::new(worker);
    let next = Arc::new(AtomicUsize::new(0));
    let completed = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let aborted = Arc::new(AtomicBool::new(false));
    let cancel = options.cancel.clone();
    let on_progress = options.on_progress.clone();

    let mut set = tokio::task::JoinSet::new();
    for _ in 0..workers {
        let items = Arc::clone(&items);
        let worker = Arc::clone(&worker);
        let next = Arc::clone(&next);
        let completed = Arc::clone(&completed);
        let stop = Arc::clone(&stop);
        let aborted = Arc::clone(&aborted);
        let cancel = cancel.clone();
        let on_progress = on_progress.clone();
        set.spawn(async move {
            loop {
                if stop.load(Ordering::SeqCst) {
                    return Ok(());
                }
                if cancel.as_ref().is_some_and(|token| token.is_cancelled()) {
                    aborted.store(true, Ordering::SeqCst);
                    stop.store(true, Ordering::SeqCst);
                    return Ok(());
                }
                let index = next.fetch_add(1, Ordering::SeqCst);
                if index >= items.len() {
                    return Ok(());
                }
                match worker(items[index].clone()).await {
                    Ok(()) => {
                        let done = completed.fetch_add(1, Ordering::SeqCst) + 1;
                        if let Some(callback) = &on_progress {
                            callback(done, items.len());
                        }
                    }
                    Err(error) => {
                        stop.store(true, Ordering::SeqCst);
                        return Err(error.to_string());
                    }
                }
            }
        });
    }

    let mut first_error: Option<String> = None;
    while let Some(result) = set.join_next().await {
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
            Err(error) => {
                if first_error.is_none() {
                    first_error = Some(format!("Задача пула загрузок завершилась аварийно: {error}"));
                }
            }
        }
    }

    if aborted.load(Ordering::SeqCst)
        || cancel.as_ref().is_some_and(|token| token.is_cancelled())
    {
        return Err(PoolError {
            message: "Aborted".to_string(),
            aborted: true,
        });
    }
    if let Some(message) = first_error {
        return Err(PoolError {
            message,
            aborted: false,
        });
    }
    Ok(())
}

pub struct BatchOptions {
    pub cancel: Option<CancellationToken>,
    pub on_progress: Option<ProgressCallback>,
    pub on_bytes: Option<TaskBytesCallback>,
}

impl Default for BatchOptions {
    fn default() -> Self {
        Self {
            cancel: None,
            on_progress: None,
            on_bytes: None,
        }
    }
}

/// Downloads a list of tasks with bounded concurrency and reports file-level progress.
pub async fn download_batch(
    tasks: Vec<DownloadTask>,
    concurrency: usize,
    options: BatchOptions,
) -> Result<(), PoolError> {
    let cancel = options.cancel.clone();
    let on_bytes = options.on_bytes.clone();
    let retries = 3usize;

    run_pool(
        tasks,
        move |task| {
            let cancel = cancel.clone();
            let on_bytes = on_bytes.clone();
            async move {
                let callback = on_bytes.map(|callback| {
                    let task = task.clone();
                    Arc::new(move |received: u64, total: Option<u64>| {
                        callback(&task, received, total);
                    }) as BytesCallback
                });
                let download_options = DownloadOptions {
                    retries,
                    cancel,
                    on_bytes: callback,
                };
                download_file(&task, &download_options)
                    .await
                    .map(|_| ())
                    .map_err(|error| error.to_string())
            }
        },
        concurrency,
        PoolOptions {
            cancel: options.cancel,
            on_progress: options.on_progress,
        },
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tokio::net::TcpListener;

    const PAYLOAD: &[u8] = "AuraCraft downloader test payload 🚀".as_bytes();

    struct TestServer {
        base_url: String,
        handle: tokio::task::JoinHandle<()>,
    }

    impl Drop for TestServer {
        fn drop(&mut self) {
            self.handle.abort();
        }
    }

    fn hex_digest(algorithm: HashAlgorithm, data: &[u8]) -> String {
        let mut hasher = MultiHasher::new(algorithm);
        hasher.update(data);
        hasher.finalize_hex()
    }

    async fn spawn_server() -> TestServer {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let mut buffer = vec![0u8; 4096];
                    let read = match socket.read(&mut buffer).await {
                        Ok(n) => n,
                        Err(_) => return,
                    };
                    let request = String::from_utf8_lossy(&buffer[..read]);
                    let path = request
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or("/");
                    let (status, body, declared_len): (&str, Vec<u8>, usize) = if path == "/file" || path == "/bad-hash" {
                        ("200 OK", PAYLOAD.to_vec(), PAYLOAD.len())
                    } else if path == "/truncated" {
                        ("200 OK", PAYLOAD.to_vec(), PAYLOAD.len() + 10)
                    } else if path.starts_with("/batch/") {
                        let body = format!("batch:{path}").into_bytes();
                        let len = body.len();
                        ("200 OK", body, len)
                    } else {
                        ("404 Not Found", b"not found".to_vec(), 9)
                    };
                    let header = format!(
                        "HTTP/1.1 {status}\r\nContent-Length: {declared_len}\r\nConnection: close\r\n\r\n"
                    );
                    let _ = socket.write_all(header.as_bytes()).await;
                    let _ = socket.write_all(&body).await;
                    let _ = socket.shutdown().await;
                });
            }
        });
        TestServer {
            base_url: format!("http://{}", addr),
            handle,
        }
    }

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aura-dl-{name}-{}", random_suffix()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn downloads_verifies_hash_and_creates_parent_dirs() {
        let server = spawn_server().await;
        let dir = temp_dir("ok");
        let dest = dir.join("nested/dir/file.bin");
        let sha1 = hex_digest(HashAlgorithm::Sha1, PAYLOAD);
        let progress = Arc::new(Mutex::new(Vec::<u64>::new()));
        let progress_clone = Arc::clone(&progress);
        let result = download_file(
            &DownloadTask {
                url: format!("{}/file", server.base_url),
                dest: dest.clone(),
                hash: Some(FileHash { algorithm: HashAlgorithm::Sha1, value: sha1.clone() }),
                size: Some(PAYLOAD.len() as u64),
            },
            &DownloadOptions {
                retries: 1,
                cancel: None,
                on_bytes: Some(Arc::new(move |received, _| progress_clone.lock().unwrap().push(received))),
            },
        )
        .await
        .unwrap();
        assert!(result);
        assert_eq!(std::fs::read(&dest).unwrap(), PAYLOAD);
        assert_eq!(hash_file(&dest, HashAlgorithm::Sha1).await.unwrap(), sha1);
        assert_eq!(*progress.lock().unwrap().last().unwrap(), PAYLOAD.len() as u64);
        assert!(verify_file(
            &dest,
            &FileHash { algorithm: HashAlgorithm::Sha1, value: sha1 },
            Some(PAYLOAD.len() as u64)
        )
        .await);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn does_not_redownload_valid_file_and_replaces_invalid_one() {
        let server = spawn_server().await;
        let dir = temp_dir("cache");
        let sha256 = hex_digest(HashAlgorithm::Sha256, PAYLOAD);
        let dest = dir.join("cached.bin");
        std::fs::write(&dest, PAYLOAD).unwrap();
        // First request URL is bogus: the file is valid, so no network call happens.
        let created = download_file(
            &DownloadTask {
                url: "http://127.0.0.1:1/never".to_string(),
                dest: dest.clone(),
                hash: Some(FileHash { algorithm: HashAlgorithm::Sha256, value: sha256.clone() }),
                size: Some(PAYLOAD.len() as u64),
            },
            &DownloadOptions { retries: 1, ..Default::default() },
        )
        .await
        .unwrap();
        assert!(!created);

        let stale = dir.join("stale.bin");
        std::fs::write(&stale, b"old data").unwrap();
        let created = download_file(
            &DownloadTask {
                url: format!("{}/file", server.base_url),
                dest: stale.clone(),
                hash: Some(FileHash { algorithm: HashAlgorithm::Sha256, value: sha256 }),
                size: Some(PAYLOAD.len() as u64),
            },
            &DownloadOptions { retries: 1, ..Default::default() },
        )
        .await
        .unwrap();
        assert!(created);
        assert_eq!(std::fs::read(&stale).unwrap(), PAYLOAD);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn fails_on_hash_mismatch_and_cleans_part_file() {
        let server = spawn_server().await;
        let dir = temp_dir("hash-fail");
        let dest = dir.join("file.bin");
        let error = download_file(
            &DownloadTask {
                url: format!("{}/bad-hash", server.base_url),
                dest: dest.clone(),
                hash: Some(FileHash { algorithm: HashAlgorithm::Sha1, value: "0".repeat(40) }),
                size: None,
            },
            &DownloadOptions { retries: 1, ..Default::default() },
        )
        .await
        .unwrap_err();
        assert!(matches!(error, DownloadError::Failed { .. }));
        assert!(error.to_string().contains("Хеш не совпадает"));
        let entries: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert!(entries.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn fails_on_size_mismatch_and_http_error() {
        let server = spawn_server().await;
        let dir = temp_dir("size-fail");
        let dest = dir.join("short.bin");
        let error = download_file(
            &DownloadTask {
                url: format!("{}/file", server.base_url),
                dest,
                hash: None,
                size: Some(PAYLOAD.len() as u64 + 10),
            },
            &DownloadOptions { retries: 1, ..Default::default() },
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("Неверный размер"));
        assert!(std::fs::read_dir(&dir).unwrap().next().is_none());

        let error = download_file(
            &DownloadTask::new(format!("{}/missing", server.base_url), dir.join("missing.bin")),
            &DownloadOptions { retries: 1, ..Default::default() },
        )
        .await
        .unwrap_err();
        assert!(error.to_string().contains("HTTP 404"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn aborts_promptly_when_cancelled() {
        let server = spawn_server().await;
        let dir = temp_dir("abort");
        let cancel = CancellationToken::new();
        cancel.cancel();
        let error = download_file(
            &DownloadTask::new(format!("{}/file", server.base_url), dir.join("aborted.bin")),
            &DownloadOptions { retries: 3, cancel: Some(cancel), on_bytes: None },
        )
        .await
        .unwrap_err();
        assert_eq!(error, DownloadError::Aborted);
        assert!(error.to_string().contains("Aborted"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn pool_respects_concurrency_and_reports_progress() {
        let active = Arc::new(AtomicUsize::new(0));
        let max_active = Arc::new(AtomicUsize::new(0));
        let done = Arc::new(Mutex::new(Vec::<usize>::new()));
        let items: Vec<usize> = (0..12).collect();
        let active_w = Arc::clone(&active);
        let max_w = Arc::clone(&max_active);
        let done_w = Arc::clone(&done);
        run_pool(
            items,
            move |item| {
                let active = Arc::clone(&active_w);
                let max = Arc::clone(&max_w);
                async move {
                    let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                    max.fetch_max(now, Ordering::SeqCst);
                    let delay = if item % 3 == 0 { 8 } else { 2 };
                    tokio::time::sleep(Duration::from_millis(delay as u64)).await;
                    active.fetch_sub(1, Ordering::SeqCst);
                    Ok::<(), String>(())
                }
            },
            3,
            PoolOptions {
                cancel: None,
                on_progress: Some(Arc::new(move |completed, _| done_w.lock().unwrap().push(completed))),
            },
        )
        .await
        .unwrap();
        assert!(max_active.load(Ordering::SeqCst) <= 3);
        assert_eq!(*done.lock().unwrap(), (1..=12).collect::<Vec<_>>());
    }

    #[tokio::test]
    async fn pool_stops_scheduling_after_first_error() {
        let started = Arc::new(Mutex::new(Vec::<usize>::new()));
        let started_w = Arc::clone(&started);
        let result = run_pool(
            (0..6).collect::<Vec<usize>>(),
            move |item| {
                let started = Arc::clone(&started_w);
                async move {
                    started.lock().unwrap().push(item);
                    if item == 1 {
                        return Err("boom".to_string());
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                    Ok(())
                }
            },
            2,
            PoolOptions::default(),
        )
        .await;
        let error = result.unwrap_err();
        assert!(error.message.contains("boom"));
        assert!(started.lock().unwrap().len() < 6);
    }

    #[tokio::test]
    async fn pool_handles_empty_list() {
        run_pool(Vec::<usize>::new(), |_| async { Ok::<(), String>(()) }, 4, PoolOptions::default())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn batch_downloads_in_parallel_and_reports_bytes() {
        let server = spawn_server().await;
        let dir = temp_dir("batch");
        let tasks: Vec<DownloadTask> = (0..4)
            .map(|i| DownloadTask::new(format!("{}/batch/{i}", server.base_url), dir.join(format!("f{i}.txt"))))
            .collect();
        let expected: Vec<PathBuf> = tasks.iter().map(|task| task.dest.clone()).collect();
        let touched = Arc::new(Mutex::new(Vec::<String>::new()));
        let touched_w = Arc::clone(&touched);
        download_batch(
            tasks,
            4,
            BatchOptions {
                cancel: None,
                on_progress: None,
                on_bytes: Some(Arc::new(move |task, _, _| touched_w.lock().unwrap().push(task.url.clone()))),
            },
        )
        .await
        .unwrap();
        for (i, dest) in expected.iter().enumerate() {
            assert_eq!(std::fs::read_to_string(dest).unwrap(), format!("batch:/batch/{i}"));
        }
        assert_eq!(touched.lock().unwrap().len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
