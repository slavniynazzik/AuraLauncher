use std::path::{Component, Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use aura_downloader::{download_file, DownloadError, DownloadOptions, DownloadTask, FileHash, HashAlgorithm};
use serde::Deserialize;
use tokio::process::Command;
use tokio_util::sync::CancellationToken;

pub const ADOPTIUM_API: &str = "https://api.adoptium.net/v3/assets/latest";
pub const DEFAULT_JAVA_MAJOR: u32 = 25;

pub type StageCallback = Arc<dyn Fn(&str) + Send + Sync>;
pub type BytesCallback = Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;

pub struct EnsureJavaOptions {
    pub cache_dir: PathBuf,
    pub major: u32,
    pub cancel: Option<CancellationToken>,
    pub on_bytes: Option<BytesCallback>,
    pub on_stage: Option<StageCallback>,
    /// User-provided Java executable; used instead of the managed runtime after validation.
    pub java_path_override: Option<String>,
}

impl EnsureJavaOptions {
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            cache_dir: cache_dir.into(),
            major: DEFAULT_JAVA_MAJOR,
            cancel: None,
            on_bytes: None,
            on_stage: None,
            java_path_override: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaRuntime {
    pub java_path: PathBuf,
    pub major: u32,
    pub managed: bool,
}

#[derive(Debug, Deserialize, Default)]
struct AdoptiumPackage {
    #[serde(default)]
    link: Option<String>,
    #[serde(default)]
    checksum: Option<String>,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Debug, Deserialize, Default)]
struct AdoptiumBinary {
    #[serde(default)]
    package: Option<AdoptiumPackage>,
}

#[derive(Debug, Deserialize)]
struct AdoptiumAsset {
    #[serde(default)]
    binary: Option<AdoptiumBinary>,
    #[serde(default)]
    #[allow(dead_code)]
    release_name: Option<String>,
}

fn java_executable_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "java.exe"
    } else {
        "java"
    }
}

/// `<cacheDir>/java/temurin-<major>/bin/java(.exe)`.
pub fn managed_java_path(cache_dir: &Path, major: u32) -> PathBuf {
    cache_dir
        .join("java")
        .join(format!("temurin-{major}"))
        .join("bin")
        .join(java_executable_name())
}

/// Parses `java -version` output (`openjdk version "25.0.1"`, `java version "1.8.0_402"`).
pub fn parse_java_major_output(output: &str) -> Option<u32> {
    let re = regex::Regex::new(r#"version "(\d+)(?:\.(\d+))?"#).ok()?;
    let captures = re.captures(output)?;
    let first: u32 = captures.get(1)?.as_str().parse().ok()?;
    match (first, captures.get(2)) {
        // Old style: 1.8.0_402 -> 8
        (1, Some(minor)) => minor.as_str().parse().ok(),
        _ => Some(first),
    }
}

fn is_cancelled(cancel: &Option<CancellationToken>) -> bool {
    cancel.as_ref().is_some_and(|token| token.is_cancelled())
}

async fn sleep_or_cancel(ms: u64, cancel: &Option<CancellationToken>) -> Result<(), String> {
    if is_cancelled(cancel) {
        return Err("Aborted".to_string());
    }
    match cancel {
        Some(token) => {
            tokio::select! {
                _ = token.cancelled() => Err("Aborted".to_string()),
                _ = tokio::time::sleep(Duration::from_millis(ms)) => Ok(()),
            }
        }
        None => {
            tokio::time::sleep(Duration::from_millis(ms)).await;
            Ok(())
        }
    }
}

pub async fn detect_java_major(java_path: &str) -> Option<u32> {
    let mut command = Command::new(java_path);
    command
        .arg("-version")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW: never flash a console window when probing Java.
        command.creation_flags(0x0800_0000);
    }

    let child = command.spawn().ok()?;
    let output = match tokio::time::timeout(Duration::from_secs(15), child.wait_with_output()).await {
        Ok(Ok(output)) => output,
        _ => return None,
    };
    if !output.status.success() {
        return None;
    }
    let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
    combined.push('\n');
    combined.push_str(&String::from_utf8_lossy(&output.stderr));
    parse_java_major_output(&combined)
}

async fn find_java_executable(dir: &Path) -> Option<PathBuf> {
    let mut entries = match tokio::fs::read_dir(dir).await {
        Ok(entries) => entries,
        Err(_) => return None,
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let file_type = match entry.file_type().await {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if !file_type.is_dir() {
            continue;
        }
        let candidate = entry.path().join("bin").join(java_executable_name());
        if tokio::fs::try_exists(&candidate).await.unwrap_or(false) {
            return Some(candidate);
        }
    }
    None
}

async fn fetch_adoptium_json(
    client: &reqwest::Client,
    api_url: &str,
    major: u32,
    cancel: &Option<CancellationToken>,
    on_stage: &Option<StageCallback>,
) -> Result<Vec<AdoptiumAsset>, String> {
    let mut last_error: Option<String> = None;
    for attempt in 1..=3u64 {
        if is_cancelled(cancel) {
            return Err("Aborted".to_string());
        }

        let request = client.get(api_url).send();
        let response = match cancel {
            Some(token) => tokio::select! {
                _ = token.cancelled() => return Err("Aborted".to_string()),
                result = request => result,
            },
            None => request.await,
        };

        match response {
            Ok(resp) if resp.status().is_success() => match resp.json::<Vec<AdoptiumAsset>>().await {
                Ok(assets) => return Ok(assets),
                Err(error) => {
                    last_error = Some(format!("Некорректный ответ Adoptium API: {error}"));
                }
            },
            Ok(resp) => {
                let status = resp.status().as_u16();
                if status < 500 && status != 429 {
                    return Err(format!("Adoptium API вернул HTTP {status}"));
                }
                last_error = Some(format!("Adoptium API вернул HTTP {status}"));
            }
            Err(error) => {
                if is_cancelled(cancel) {
                    return Err("Aborted".to_string());
                }
                if error.is_timeout() {
                    last_error = Some("истекло время ожидания (30 с)".to_string());
                } else {
                    last_error = Some(if error.is_connect() {
                        "fetch failed".to_string()
                    } else {
                        format!("ошибка сети: {error}")
                    });
                }
            }
        }

        if attempt < 3 {
            if let Some(callback) = on_stage {
                callback(&format!("Поиск Java {major}… (попытка {})", attempt + 1));
            }
            sleep_or_cancel(1500 * attempt, cancel).await?;
        }
    }
    let reason = last_error.unwrap_or_else(|| "неизвестная ошибка".to_string());
    Err(format!("Не удалось подключиться к Adoptium API ({reason})"))
}

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = std::fs::File::open(zip_path)
        .map_err(|error| format!("Не удалось открыть архив Java: {error}"))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|error| format!("Некорректный архив Java: {error}"))?;
    std::fs::create_dir_all(dest)
        .map_err(|error| format!("Не удалось создать каталог распаковки Java: {error}"))?;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Ошибка чтения архива Java: {error}"))?;
        let raw_name = entry.name().replace('\\', "/");
        if raw_name.is_empty() || raw_name.starts_with('/') || raw_name.contains("..") {
            continue;
        }
        let relative = Path::new(&raw_name);
        if relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        {
            continue;
        }
        let target = dest.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&target).ok();
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Не удалось создать каталог Java: {error}"))?;
        }
        let mut out = std::fs::File::create(&target)
            .map_err(|error| format!("Не удалось записать файл Java: {error}"))?;
        std::io::copy(&mut entry, &mut out)
            .map_err(|error| format!("Ошибка распаковки Java: {error}"))?;
    }
    Ok(())
}

fn adoptium_os() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    }
}

fn adoptium_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86" => "x32",
        "aarch64" => "aarch64",
        _ => "x64",
    }
}

/// Returns a working Java runtime of the requested major version, downloading
/// Eclipse Temurin JRE into the shared cache when no managed copy exists.
pub async fn ensure_java(options: EnsureJavaOptions) -> Result<JavaRuntime, String> {
    let major = if options.major == 0 {
        DEFAULT_JAVA_MAJOR
    } else {
        options.major
    };
    let cancel = options.cancel.clone();
    let on_stage = options.on_stage.clone();

    if let Some(override_path) = options.java_path_override.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        let detected = detect_java_major(override_path).await;
        if detected != Some(major) {
            return Err(match detected {
                Some(found) => format!(
                    "Указанная Java {found} не подходит: для этой версии нужна Java {major}."
                ),
                None => format!("Не удалось запустить Java по пути {override_path}."),
            });
        }
        return Ok(JavaRuntime {
            java_path: PathBuf::from(override_path),
            major,
            managed: false,
        });
    }

    let root = options.cache_dir.join("java");
    let target_dir = root.join(format!("temurin-{major}"));
    let marker = target_dir.join(".ready");
    let managed_exe = managed_java_path(&options.cache_dir, major);
    if tokio::fs::try_exists(&marker).await.unwrap_or(false)
        && tokio::fs::try_exists(&managed_exe).await.unwrap_or(false)
    {
        return Ok(JavaRuntime {
            java_path: managed_exe,
            major,
            managed: true,
        });
    }

    let os_name = adoptium_os();
    let arch = adoptium_arch();
    let api_url = format!(
        "{ADOPTIUM_API}/{major}/hotspot?architecture={arch}&image_type=jre&os={os_name}&vendor=eclipse"
    );

    if let Some(callback) = &on_stage {
        callback(&format!("Поиск Java {major}…"));
    }

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(30))
        .user_agent("AuraLauncher/0.1")
        .build()
        .map_err(|error| format!("Не удалось создать HTTP-клиент: {error}"))?;

    let assets = fetch_adoptium_json(&client, &api_url, major, &cancel, &on_stage).await?;
    let package = assets
        .into_iter()
        .filter_map(|asset| asset.binary.and_then(|binary| binary.package))
        .find(|pkg| {
            pkg.link.as_deref().is_some_and(|link| !link.is_empty())
                && pkg.checksum.as_deref().is_some_and(|checksum| !checksum.is_empty())
        })
        .ok_or_else(|| format!("Не удалось найти сборку Temurin {major} для {os_name}/{arch}"))?;
    let link = package.link.clone().unwrap_or_default();
    let checksum = package.checksum.clone().unwrap_or_default();

    tokio::fs::create_dir_all(&root)
        .await
        .map_err(|error| format!("Не удалось создать каталог Java: {error}"))?;
    let archive = root.join(format!("temurin-{major}.zip"));
    if let Some(callback) = &on_stage {
        callback(&format!("Загрузка Java {major}…"));
    }
    let download_url = if link.starts_with("http") {
        link
    } else {
        format!("https://api.adoptium.net{link}")
    };
    download_file(
        &DownloadTask {
            url: download_url,
            dest: archive.clone(),
            hash: Some(FileHash {
                algorithm: HashAlgorithm::Sha256,
                value: checksum,
            }),
            size: package.size,
        },
        &DownloadOptions {
            retries: 3,
            cancel: cancel.clone(),
            on_bytes: options.on_bytes.clone(),
        },
    )
    .await
    .map_err(|error| match error {
        DownloadError::Aborted => "Aborted".to_string(),
        other => other.to_string(),
    })?;

    if let Some(callback) = &on_stage {
        callback(&format!("Установка Java {major}…"));
    }
    let tmp = root.join(format!(
        "tmp-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|duration| duration.as_millis())
            .unwrap_or(0)
    ));
    let _ = tokio::fs::remove_dir_all(&tmp).await;
    tokio::fs::create_dir_all(&tmp)
        .await
        .map_err(|error| format!("Не удалось создать временный каталог Java: {error}"))?;

    let install_result: Result<(), String> = async {
        let archive_clone = archive.clone();
        let tmp_clone = tmp.clone();
        tokio::task::spawn_blocking(move || extract_zip(&archive_clone, &tmp_clone))
            .await
            .map_err(|error| format!("Ошибка распаковки Java: {error}"))??;

        let extracted_exe = find_java_executable(&tmp)
            .await
            .ok_or_else(|| "В архиве Java не найден исполняемый файл".to_string())?;
        // extractedExe is inside tmp: .../tmp-<ts>/<jdk-dir>/bin/java(.exe)
        let extracted_root = extracted_exe
            .parent()
            .and_then(|bin| bin.parent())
            .map(Path::to_path_buf)
            .ok_or_else(|| "Не удалось определить каталог установленной Java".to_string())?;

        let _ = tokio::fs::remove_dir_all(&target_dir).await;
        tokio::fs::rename(&extracted_root, &target_dir)
            .await
            .map_err(|error| format!("Не удалось установить Java: {error}"))?;
        let stamp = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        tokio::fs::write(&marker, stamp)
            .await
            .map_err(|error| format!("Не удалось записать маркер Java: {error}"))?;
        Ok(())
    }
    .await;

    let _ = tokio::fs::remove_dir_all(&tmp).await;
    install_result?;

    let detected = detect_java_major(&managed_exe.to_string_lossy()).await;
    if detected != Some(major) {
        return Err(format!(
            "Установленная Java не запустилась (ожидалась версия {major})"
        ));
    }
    Ok(JavaRuntime {
        java_path: managed_exe,
        major,
        managed: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modern_and_legacy_version_strings() {
        assert_eq!(
            parse_java_major_output("openjdk version \"25.0.1\" 2026-10-20\nOpenJDK Runtime Environment"),
            Some(25)
        );
        assert_eq!(
            parse_java_major_output("java version \"1.8.0_402\"\nJava(TM) SE Runtime"),
            Some(8)
        );
        assert_eq!(parse_java_major_output("java version \"21\" 2023-09-19"), Some(21));
        assert_eq!(parse_java_major_output("garbage"), None);
        assert_eq!(parse_java_major_output(""), None);
    }

    #[test]
    fn computes_managed_java_paths() {
        let root = Path::new("C:/cache");
        let expected = root
            .join("java")
            .join("temurin-25")
            .join("bin")
            .join(java_executable_name());
        assert_eq!(managed_java_path(root, 25), expected);
        assert_eq!(java_executable_name(), if cfg!(windows) { "java.exe" } else { "java" });
    }

    #[tokio::test]
    async fn rejects_missing_override_executable_with_actionable_error() {
        let mut options = EnsureJavaOptions::new(std::env::temp_dir().join("aura-java-none"));
        options.java_path_override = Some("Z:/definitely/missing/java.exe".to_string());
        let error = ensure_java(options).await.unwrap_err();
        assert!(error.contains("Не удалось запустить Java по пути"), "{error}");
    }

    #[tokio::test]
    async fn finds_java_executable_in_extracted_tree() {
        let dir = std::env::temp_dir().join(format!("aura-java-find-{}", std::process::id()));
        let _ = tokio::fs::remove_dir_all(&dir).await;
        let bin = dir.join("jdk-25").join("bin");
        tokio::fs::create_dir_all(&bin).await.unwrap();
        tokio::fs::write(bin.join(java_executable_name()), b"stub").await.unwrap();
        let found = find_java_executable(&dir).await.unwrap();
        assert_eq!(found, bin.join(java_executable_name()));
        assert!(find_java_executable(&dir.join("missing")).await.is_none());
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
