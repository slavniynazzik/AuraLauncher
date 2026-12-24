use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use async_trait::async_trait;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::types::{
    AssetDownload, AssetIndex, VersionArguments, VersionDownloads, VersionJson, VersionManifest,
    VersionManifestEntry, MOJANG_MANIFEST_URL, MOJANG_RESOURCES_URL,
};

#[async_trait]
pub trait Fetcher: Send + Sync {
    async fn fetch_value(&self, url: &str) -> Result<Value, String>;
}

pub struct HttpFetcher {
    client: reqwest::Client,
}

impl HttpFetcher {
    pub fn new() -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("AuraLauncher/0.1 (+https://example.invalid)")
            .build()
            .map_err(|error| format!("Не удалось создать HTTP-клиент: {error}"))?;
        Ok(Self { client })
    }
}

impl Default for HttpFetcher {
    fn default() -> Self {
        Self::new().expect("failed to build HTTP client")
    }
}

#[async_trait]
impl Fetcher for HttpFetcher {
    async fn fetch_value(&self, url: &str) -> Result<Value, String> {
        let response = self
            .client
            .get(url)
            .send()
            .await
            .map_err(|error| format!("Запрос {url} не выполнен: {error}"))?;
        let status = response.status();
        if !status.is_success() {
            return Err(format!("Запрос {url} завершился с HTTP {}", status.as_u16()));
        }
        let text = response
            .text()
            .await
            .map_err(|error| format!("Не удалось прочитать ответ {url}: {error}"))?;
        serde_json::from_str::<Value>(&text)
            .map_err(|error| format!("Некорректный JSON от {url}: {error}"))
    }
}

async fn fetch_typed<T: DeserializeOwned>(fetcher: &dyn Fetcher, url: &str) -> Result<T, String> {
    let value = fetcher.fetch_value(url).await?;
    serde_json::from_value(value).map_err(|error| format!("Некорректный ответ {url}: {error}"))
}

/// Public helper used by API callers and tests.
pub async fn fetch_json<T: DeserializeOwned>(url: &str) -> Result<T, String> {
    let fetcher = HttpFetcher::new()?;
    fetch_typed(&fetcher, url).await
}

pub async fn fetch_version_manifest_with(fetcher: &dyn Fetcher) -> Result<VersionManifest, String> {
    fetch_typed(fetcher, MOJANG_MANIFEST_URL).await
}

pub async fn fetch_version_manifest() -> Result<VersionManifest, String> {
    let fetcher = HttpFetcher::new()?;
    fetch_version_manifest_with(&fetcher).await
}

pub fn merge_version_json(parent: VersionJson, child: VersionJson) -> VersionJson {
    let arguments = match (&parent.arguments, &child.arguments) {
        (None, None) => None,
        _ => {
            let mut game = parent
                .arguments
                .as_ref()
                .and_then(|args| args.game.clone())
                .unwrap_or_default();
            game.extend(
                child
                    .arguments
                    .as_ref()
                    .and_then(|args| args.game.clone())
                    .unwrap_or_default(),
            );
            let mut jvm = parent
                .arguments
                .as_ref()
                .and_then(|args| args.jvm.clone())
                .unwrap_or_default();
            jvm.extend(
                child
                    .arguments
                    .as_ref()
                    .and_then(|args| args.jvm.clone())
                    .unwrap_or_default(),
            );
            Some(VersionArguments {
                game: Some(game),
                jvm: Some(jvm),
            })
        }
    };

    let downloads = match (parent.downloads, child.downloads) {
        (None, None) => None,
        (parent_downloads, child_downloads) => {
            let client = child_downloads
                .as_ref()
                .and_then(|downloads| downloads.client.clone())
                .or_else(|| parent_downloads.as_ref().and_then(|downloads| downloads.client.clone()));
            let client_mappings = child_downloads
                .as_ref()
                .and_then(|downloads| downloads.client_mappings.clone())
                .or_else(|| {
                    parent_downloads
                        .as_ref()
                        .and_then(|downloads| downloads.client_mappings.clone())
                });
            Some(VersionDownloads {
                client,
                client_mappings,
            })
        }
    };

    let mut libraries = child.libraries;
    libraries.extend(parent.libraries);

    VersionJson {
        id: child.id,
        version_type: if child.version_type.is_empty() {
            parent.version_type
        } else {
            child.version_type
        },
        inherits_from: None,
        main_class: child.main_class.or(parent.main_class),
        assets: child.assets.or(parent.assets),
        asset_index: child.asset_index.or(parent.asset_index),
        downloads,
        java_version: child.java_version.or(parent.java_version),
        libraries,
        arguments,
        minecraft_arguments: child.minecraft_arguments.or(parent.minecraft_arguments),
        logging: child.logging.or(parent.logging),
        release_time: child.release_time.or(parent.release_time),
        time: child.time.or(parent.time),
        minimum_launcher_version: child.minimum_launcher_version.or(parent.minimum_launcher_version),
    }
}

async fn load_version(
    id: &str,
    manifest: &VersionManifest,
    fetcher: &dyn Fetcher,
) -> Result<VersionJson, String> {
    let entry: &VersionManifestEntry = manifest
        .versions
        .iter()
        .find(|version| version.id == id)
        .ok_or_else(|| format!("Версия {id} не найдена в манифесте Mojang"))?;
    fetch_typed(fetcher, &entry.url).await
}

/// Resolves a version (following `inheritsFrom`) into a single merged manifest using the given manifest.
pub async fn resolve_version_with(
    version_id: &str,
    manifest: &VersionManifest,
    fetcher: &dyn Fetcher,
) -> Result<VersionJson, String> {
    let mut current = load_version(version_id, manifest, fetcher).await?;
    let mut visited: HashSet<String> = HashSet::new();
    visited.insert(version_id.to_string());
    let mut parent_id = current.inherits_from.clone();

    while let Some(parent) = parent_id {
        if visited.contains(&parent) {
            return Err(format!("Циклическое наследование версий: {parent}"));
        }
        visited.insert(parent.clone());
        let parent_version = load_version(&parent, manifest, fetcher).await?;
        parent_id = parent_version.inherits_from.clone();
        current = merge_version_json(parent_version, current);
    }

    Ok(current)
}

/// Resolves a version using the live Mojang version manifest.
pub async fn resolve_version(version_id: &str) -> Result<VersionJson, String> {
    let fetcher = HttpFetcher::new()?;
    let manifest = fetch_version_manifest_with(&fetcher).await?;
    resolve_version_with(version_id, &manifest, &fetcher).await
}

pub async fn fetch_asset_index_with(
    version: &VersionJson,
    fetcher: &dyn Fetcher,
) -> Result<AssetIndex, String> {
    let asset_index = version
        .asset_index
        .as_ref()
        .ok_or_else(|| format!("В версии {} отсутствует assetIndex", version.id))?;
    fetch_typed(fetcher, &asset_index.url).await
}

pub async fn fetch_asset_index(version: &VersionJson) -> Result<AssetIndex, String> {
    let fetcher = HttpFetcher::new()?;
    fetch_asset_index_with(version, &fetcher).await
}

/// Content-addressed asset objects under `<assetsDir>/objects/<first two hex chars>/<hash>`.
pub fn build_asset_downloads(index: &AssetIndex, assets_dir: &Path) -> Vec<AssetDownload> {
    let mut by_hash: BTreeMap<String, AssetDownload> = BTreeMap::new();
    for object in index.objects.values() {
        if by_hash.contains_key(&object.hash) {
            continue;
        }
        let prefix = object.hash.get(..2).unwrap_or(&object.hash);
        by_hash.insert(
            object.hash.clone(),
            AssetDownload {
                dest: assets_dir.join("objects").join(prefix).join(&object.hash),
                url: format!("{MOJANG_RESOURCES_URL}/{prefix}/{}", object.hash),
                sha1: object.hash.clone(),
                size: object.size,
            },
        );
    }
    let mut result: Vec<AssetDownload> = by_hash.into_values().collect();
    result.sort_by(|a, b| a.sha1.cmp(&b.sha1));
    result
}

pub fn client_jar_path(versions_dir: &Path, version_name: &str) -> PathBuf {
    versions_dir
        .join(version_name)
        .join(format!("{version_name}.jar"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        AssetIndexRef, AssetObject, JavaVersion, LatestVersions, Library,
    };
    use std::collections::HashMap;
    use std::sync::Arc;

    struct MockFetcher {
        responses: HashMap<String, Value>,
        calls: Arc<std::sync::Mutex<Vec<String>>>,
    }

    impl MockFetcher {
        fn new(responses: HashMap<String, Value>) -> Self {
            Self {
                responses,
                calls: Arc::new(std::sync::Mutex::new(Vec::new())),
            }
        }
    }

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn fetch_value(&self, url: &str) -> Result<Value, String> {
            self.calls.lock().unwrap().push(url.to_string());
            self.responses
                .get(url)
                .cloned()
                .ok_or_else(|| format!("Запрос {url} завершился с HTTP 404"))
        }
    }

    fn base_version() -> VersionJson {
        VersionJson {
            id: "child".into(),
            version_type: "release".into(),
            main_class: Some("child.Main".into()),
            libraries: vec![Library { name: "child:lib:1".into(), ..Default::default() }],
            arguments: Some(VersionArguments {
                game: Some(vec![crate::types::ArgumentEntry::Plain("--child".into())]),
                jvm: Some(vec![crate::types::ArgumentEntry::Plain("-child".into())]),
            }),
            downloads: Some(VersionDownloads {
                client: Some(crate::types::LibraryDownload {
                    path: "p".into(),
                    url: "https://x/client.jar".into(),
                    sha1: "c".into(),
                    size: 10,
                }),
                client_mappings: None,
            }),
            ..Default::default()
        }
    }

    #[test]
    fn merge_inherits_from_parent_while_child_values_win() {
        let parent = VersionJson {
            id: "parent".into(),
            version_type: "release".into(),
            main_class: Some("parent.Main".into()),
            assets: Some("5".into()),
            asset_index: Some(AssetIndexRef {
                id: "5".into(),
                sha1: "a".into(),
                size: 1,
                total_size: None,
                url: "https://x/5.json".into(),
            }),
            java_version: Some(JavaVersion { component: "jre-legacy".into(), major_version: 8 }),
            libraries: vec![Library { name: "parent:lib:1".into(), ..Default::default() }],
            arguments: Some(VersionArguments {
                game: Some(vec![crate::types::ArgumentEntry::Plain("--parent".into())]),
                jvm: Some(vec![crate::types::ArgumentEntry::Plain("-parent".into())]),
            }),
            downloads: Some(VersionDownloads {
                client: None,
                client_mappings: Some(crate::types::LibraryDownload {
                    path: "m".into(),
                    url: "https://x/m.txt".into(),
                    sha1: "m".into(),
                    size: 2,
                }),
            }),
            ..Default::default()
        };
        let mut child = base_version();
        child.inherits_from = Some("parent".into());
        let merged = merge_version_json(parent, child);
        assert_eq!(merged.id, "child");
        assert_eq!(merged.inherits_from, None);
        assert_eq!(merged.main_class.as_deref(), Some("child.Main"));
        assert_eq!(merged.assets.as_deref(), Some("5"));
        assert_eq!(merged.asset_index.as_ref().unwrap().id, "5");
        assert_eq!(merged.java_version.as_ref().unwrap().major_version, 8);
        assert_eq!(merged.downloads.as_ref().unwrap().client.as_ref().unwrap().path, "p");
        assert_eq!(merged.downloads.as_ref().unwrap().client_mappings.as_ref().unwrap().path, "m");
        let libs: Vec<&str> = merged.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(libs, vec!["child:lib:1", "parent:lib:1"]);
        let args = merged.arguments.as_ref().unwrap();
        let game: Vec<String> = args.game.as_ref().unwrap().iter().map(|a| match a {
            crate::types::ArgumentEntry::Plain(s) => s.clone(),
            _ => panic!(),
        }).collect();
        let jvm: Vec<String> = args.jvm.as_ref().unwrap().iter().map(|a| match a {
            crate::types::ArgumentEntry::Plain(s) => s.clone(),
            _ => panic!(),
        }).collect();
        assert_eq!(game, vec!["--parent", "--child"]);
        assert_eq!(jvm, vec!["-parent", "-child"]);
    }

    #[test]
    fn merge_keeps_parent_main_class_and_asset_index_when_child_omits_them() {
        let parent = VersionJson {
            id: "parent".into(),
            main_class: Some("parent.Main".into()),
            asset_index: Some(AssetIndexRef {
                id: "5".into(),
                sha1: "a".into(),
                size: 1,
                total_size: None,
                url: "https://x/5.json".into(),
            }),
            ..base_version()
        };
        let mut child = base_version();
        child.main_class = None;
        child.asset_index = None;
        let merged = merge_version_json(parent, child);
        assert_eq!(merged.main_class.as_deref(), Some("parent.Main"));
        assert_eq!(merged.asset_index.as_ref().unwrap().id, "5");
    }

    fn manifest() -> VersionManifest {
        VersionManifest {
            latest: LatestVersions { release: "child".into(), snapshot: "child".into() },
            versions: vec![
                VersionManifestEntry {
                    id: "child".into(),
                    version_type: "release".into(),
                    url: "https://x/child.json".into(),
                    sha1: String::new(),
                    time: String::new(),
                    release_time: String::new(),
                },
                VersionManifestEntry {
                    id: "parent".into(),
                    version_type: "release".into(),
                    url: "https://x/parent.json".into(),
                    sha1: String::new(),
                    time: String::new(),
                    release_time: String::new(),
                },
            ],
        }
    }

    #[tokio::test]
    async fn resolve_follows_inherits_from_and_merges_chain() {
        let parent = VersionJson {
            id: "parent".into(),
            version_type: "release".into(),
            main_class: Some("parent.Main".into()),
            libraries: vec![Library { name: "parent:lib:1".into(), ..Default::default() }],
            ..Default::default()
        };
        let mut child = base_version();
        child.inherits_from = Some("parent".into());
        let mut responses = HashMap::new();
        responses.insert("https://x/child.json".to_string(), serde_json::to_value(&child).unwrap());
        responses.insert("https://x/parent.json".to_string(), serde_json::to_value(&parent).unwrap());
        let fetcher = MockFetcher::new(responses);
        let merged = resolve_version_with("child", &manifest(), &fetcher).await.unwrap();
        assert_eq!(merged.id, "child");
        assert_eq!(merged.main_class.as_deref(), Some("child.Main"));
        let names: Vec<&str> = merged.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["child:lib:1", "parent:lib:1"]);
    }

    #[tokio::test]
    async fn resolve_rejects_cycles_and_unknown_versions() {
        let mut child = base_version();
        child.inherits_from = Some("parent".into());
        let parent = VersionJson {
            id: "parent".into(),
            inherits_from: Some("child".into()),
            ..base_version()
        };
        let mut responses = HashMap::new();
        responses.insert("https://x/child.json".to_string(), serde_json::to_value(&child).unwrap());
        responses.insert("https://x/parent.json".to_string(), serde_json::to_value(&parent).unwrap());
        let fetcher = MockFetcher::new(responses);
        let err = resolve_version_with("child", &manifest(), &fetcher).await.unwrap_err();
        assert!(err.contains("Циклическое"), "{err}");
        let err = resolve_version_with("missing", &manifest(), &fetcher).await.unwrap_err();
        assert!(err.contains("не найдена"), "{err}");
    }

    #[tokio::test]
    async fn http_fetcher_reports_status_and_parses_json() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            for _ in 0..2 {
                let Ok((mut socket, _)) = listener.accept().await else { break; };
                let mut buf = [0u8; 2048];
                let read = socket.read(&mut buf).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..read]);
                let path = request.lines().next().and_then(|l| l.split_whitespace().nth(1)).unwrap_or("/");
                let (status, body) = if path == "/ok" {
                    ("200 OK", "{\"ok\":true}")
                } else {
                    ("404 Not Found", "nope")
                };
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = socket.write_all(response.as_bytes()).await;
            }
        });

        let fetcher = HttpFetcher::new().unwrap();
        let value = fetcher.fetch_value(&format!("http://{addr}/ok")).await.unwrap();
        assert_eq!(value, serde_json::json!({"ok": true}));
        let err = fetcher.fetch_value(&format!("http://{addr}/missing")).await.unwrap_err();
        assert!(err.contains("HTTP 404"), "{err}");
        let _ = server.await;
    }

    #[test]
    fn asset_downloads_are_content_addressed_and_deduplicated() {
        let assets_dir = Path::new("C:/assets");
        let mut objects = BTreeMap::new();
        objects.insert("icons/icon_16x16.png".to_string(), AssetObject { hash: "aa11".into(), size: 10 });
        objects.insert("icons/icon_32x32.png".to_string(), AssetObject { hash: "aa11".into(), size: 10 });
        objects.insert("minecraft/sounds.json".to_string(), AssetObject { hash: "bb22".into(), size: 20 });
        let result = build_asset_downloads(&AssetIndex { objects }, assets_dir);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].dest, assets_dir.join("objects").join("aa").join("aa11"));
        assert_eq!(result[0].url, "https://resources.download.minecraft.net/aa/aa11");
        assert_eq!(result[0].sha1, "aa11");
        assert_eq!(result[0].size, 10);
        assert_eq!(result[1].sha1, "bb22");
    }

    #[test]
    fn client_jar_path_joins_version_dir() {
        assert_eq!(
            client_jar_path(Path::new("C:/versions"), "1.21.11"),
            PathBuf::from("C:/versions").join("1.21.11").join("1.21.11.jar")
        );
    }
}
