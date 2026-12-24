use serde::Deserialize;

use crate::types::{VersionJson, FABRIC_META_URL};
use crate::version::{
    fetch_version_manifest_with, merge_version_json, resolve_version_with, Fetcher,
    HttpFetcher,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FabricLoaderRef {
    pub version: String,
    pub stable: bool,
}

#[derive(Debug, Deserialize)]
struct FabricLoaderInfo {
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    stable: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct FabricLoaderEntry {
    #[serde(default)]
    loader: Option<FabricLoaderInfo>,
}

fn encode_segment(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

async fn fetch_typed<T: serde::de::DeserializeOwned>(
    fetcher: &dyn Fetcher,
    url: &str,
) -> Result<T, String> {
    let value = fetcher.fetch_value(url).await?;
    serde_json::from_value(value).map_err(|error| format!("Некорректный ответ {url}: {error}"))
}

/// Lists Fabric Loader builds available for a Minecraft version (newest first).
pub async fn fetch_fabric_loaders_with(
    mc_version: &str,
    fetcher: &dyn Fetcher,
) -> Result<Vec<FabricLoaderRef>, String> {
    let url = format!("{FABRIC_META_URL}/versions/loader/{}", encode_segment(mc_version));
    let entries: Vec<FabricLoaderEntry> = fetch_typed(fetcher, &url).await?;
    Ok(entries
        .into_iter()
        .filter_map(|entry| {
            let loader = entry.loader?;
            let version = loader.version?;
            Some(FabricLoaderRef {
                version,
                stable: loader.stable.unwrap_or(true),
            })
        })
        .collect())
}

/// Downloads the Fabric Loader profile (a child manifest with `inheritsFrom`).
pub async fn fetch_fabric_profile_with(
    mc_version: &str,
    loader_version: &str,
    fetcher: &dyn Fetcher,
) -> Result<VersionJson, String> {
    let url = format!(
        "{FABRIC_META_URL}/versions/loader/{}/{}/profile/json",
        encode_segment(mc_version),
        encode_segment(loader_version)
    );
    let profile: VersionJson = fetch_typed(fetcher, &url).await?;
    if let Some(inherits) = &profile.inherits_from {
        if inherits != mc_version {
            return Err(format!(
                "Fabric Loader для {mc_version} ссылается на неожиданную версию {inherits}"
            ));
        }
    }
    if profile.main_class.as_deref().unwrap_or("").is_empty() {
        return Err(format!("В профиле Fabric для {mc_version} не указан mainClass"));
    }
    Ok(profile)
}

pub async fn fetch_fabric_loaders(mc_version: &str) -> Result<Vec<FabricLoaderRef>, String> {
    let fetcher = HttpFetcher::new()?;
    fetch_fabric_loaders_with(mc_version, &fetcher).await
}

pub async fn fetch_fabric_profile(
    mc_version: &str,
    loader_version: &str,
) -> Result<VersionJson, String> {
    let fetcher = HttpFetcher::new()?;
    fetch_fabric_profile_with(mc_version, loader_version, &fetcher).await
}

/// Resolves `mc_version` and merges the latest stable Fabric Loader profile on top,
/// using an existing manifest and/or a pinned loader version when provided.
pub async fn resolve_fabric_version_with(
    mc_version: &str,
    manifest: Option<&crate::types::VersionManifest>,
    loader_version: Option<&str>,
    fetcher: &dyn Fetcher,
) -> Result<VersionJson, String> {
    let owned_manifest;
    let manifest = match manifest {
        Some(manifest) => manifest,
        None => {
            owned_manifest = fetch_version_manifest_with(fetcher).await?;
            &owned_manifest
        }
    };
    let vanilla = resolve_version_with(mc_version, manifest, fetcher).await?;

    let pinned = loader_version.map(str::to_string);
    let loader_version = match pinned {
        Some(version) => version,
        None => {
            let loaders = fetch_fabric_loaders_with(mc_version, fetcher).await?;
            let picked = loaders
                .iter()
                .find(|loader| loader.stable)
                .or_else(|| loaders.first())
                .ok_or_else(|| format!("Fabric Loader не поддерживает Minecraft {mc_version}"))?;
            picked.version.clone()
        }
    };

    let profile = fetch_fabric_profile_with(mc_version, &loader_version, fetcher).await?;
    let merged = merge_version_json(vanilla, profile.clone());
    // Fabric's id is `fabric-loader-<loader>-<mc>`; it becomes the versionName passed to the game.
    Ok(VersionJson {
        id: profile.id,
        ..merged
    })
}

/// Resolves Minecraft `mc_version` + the newest stable Fabric Loader from Fabric Meta.
pub async fn resolve_fabric_version(mc_version: &str) -> Result<VersionJson, String> {
    let fetcher = HttpFetcher::new()?;
    resolve_fabric_version_with(mc_version, None, None, &fetcher).await
}

/// Same as [`resolve_fabric_version`] with an explicitly pinned Fabric Loader build.
pub async fn resolve_fabric_version_pinned(
    mc_version: &str,
    loader_version: &str,
) -> Result<VersionJson, String> {
    let fetcher = HttpFetcher::new()?;
    resolve_fabric_version_with(mc_version, None, Some(loader_version), &fetcher).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        AssetIndexRef, JavaVersion, LatestVersions, Library, VersionArguments, VersionDownloads,
        VersionManifest, VersionManifestEntry,
    };
    use crate::types::{ArgumentEntry, LibraryDownload};
    use async_trait::async_trait;
    use serde_json::{json, Value};
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    fn manifest() -> VersionManifest {
        VersionManifest {
            latest: LatestVersions { release: "26.3".into(), snapshot: "26.3".into() },
            versions: vec![VersionManifestEntry {
                id: "26.3".into(),
                version_type: "release".into(),
                url: "https://meta/26.3.json".into(),
                sha1: String::new(),
                time: String::new(),
                release_time: String::new(),
            }],
        }
    }

    fn vanilla() -> VersionJson {
        VersionJson {
            id: "26.3".into(),
            version_type: "release".into(),
            main_class: Some("net.minecraft.client.main.Main".into()),
            libraries: vec![Library { name: "com.mojang:brigadier:2.0.0".into(), ..Default::default() }],
            arguments: Some(VersionArguments {
                game: Some(vec![ArgumentEntry::Plain("--username".into()), ArgumentEntry::Plain("${auth_player_name}".into())]),
                jvm: Some(vec![ArgumentEntry::Plain("-cp".into()), ArgumentEntry::Plain("${classpath}".into())]),
            }),
            downloads: Some(VersionDownloads {
                client: Some(LibraryDownload {
                    path: "p".into(),
                    url: "https://meta/client.jar".into(),
                    sha1: "c".into(),
                    size: 10,
                }),
                client_mappings: None,
            }),
            asset_index: Some(AssetIndexRef {
                id: "34".into(),
                sha1: "a".into(),
                size: 1,
                total_size: None,
                url: "https://meta/34.json".into(),
            }),
            java_version: Some(JavaVersion { component: "java-runtime-epsilon".into(), major_version: 25 }),
            ..Default::default()
        }
    }

    fn fabric_profile() -> VersionJson {
        VersionJson {
            id: "fabric-loader-0.20.1-26.3".into(),
            inherits_from: Some("26.3".into()),
            version_type: "release".into(),
            main_class: Some("net.fabricmc.loader.impl.launch.knot.KnotClient".into()),
            arguments: Some(VersionArguments {
                game: Some(vec![]),
                jvm: Some(vec![
                    ArgumentEntry::Plain("-XX:+UnlockDiagnosticVMOptions".into()),
                    ArgumentEntry::Plain("-DFabricMcEmu= net.minecraft.client.main.Main ".into()),
                ]),
            }),
            libraries: vec![
                Library {
                    name: "org.ow2.asm:asm:9.10.1".into(),
                    url: Some("https://maven.fabricmc.net/".into()),
                    sha1: Some("ada2141c0cc52ee8f5c48cd5fa4ce0e794f22236".into()),
                    size: Some(126151),
                    ..Default::default()
                },
                Library {
                    name: "net.fabricmc:fabric-loader:0.20.1".into(),
                    url: Some("https://maven.fabricmc.net/".into()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    struct MockFetcher {
        responses: HashMap<String, Value>,
        calls: Arc<Mutex<Vec<String>>>,
        fallback: bool,
    }

    impl MockFetcher {
        fn new(overrides: HashMap<String, Value>, base: &HashMap<String, Value>) -> Self {
            let mut responses = base.clone();
            for (key, value) in overrides {
                responses.insert(key, value);
            }
            Self { responses, calls: Arc::new(Mutex::new(Vec::new())), fallback: true }
        }

        fn without_fallback(responses: HashMap<String, Value>) -> Self {
            Self { responses, calls: Arc::new(Mutex::new(Vec::new())), fallback: false }
        }
    }

    #[async_trait]
    impl Fetcher for MockFetcher {
        async fn fetch_value(&self, url: &str) -> Result<Value, String> {
            self.calls.lock().unwrap().push(url.to_string());
            if let Some(value) = self.responses.get(url) {
                return Ok(value.clone());
            }
            if !self.fallback {
                return Err(format!("Запрос {url} завершился с HTTP 404"));
            }
            if url.ends_with("/versions/loader/26.3") {
                return Ok(json!([
                    { "loader": { "version": "0.20.2-beta", "stable": false } },
                    { "loader": { "version": "0.20.1", "stable": true } },
                    { "loader": { "version": "0.19.0", "stable": true } }
                ]));
            }
            if url.ends_with("/versions/loader/26.3/0.20.1/profile/json") {
                return Ok(serde_json::to_value(fabric_profile()).unwrap());
            }
            if url == "https://meta/26.3.json" {
                return Ok(serde_json::to_value(vanilla()).unwrap());
            }
            Err(format!("Запрос {url} завершился с HTTP 404"))
        }
    }

    #[tokio::test]
    async fn merges_latest_stable_fabric_profile_on_top_of_vanilla() {
        let fetcher = MockFetcher::new(HashMap::new(), &HashMap::new());
        let merged = resolve_fabric_version_with("26.3", Some(&manifest()), None, &fetcher).await.unwrap();
        assert_eq!(merged.id, "fabric-loader-0.20.1-26.3");
        assert_eq!(merged.inherits_from, None);
        assert_eq!(merged.main_class.as_deref(), Some("net.fabricmc.loader.impl.launch.knot.KnotClient"));
        assert_eq!(merged.java_version.as_ref().unwrap().major_version, 25);
        assert_eq!(merged.asset_index.as_ref().unwrap().id, "34");
        assert_eq!(merged.downloads.as_ref().unwrap().client.as_ref().unwrap().url, "https://meta/client.jar");
        let names: Vec<&str> = merged.libraries.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec![
            "org.ow2.asm:asm:9.10.1",
            "net.fabricmc:fabric-loader:0.20.1",
            "com.mojang:brigadier:2.0.0",
        ]);
        let args = merged.arguments.as_ref().unwrap();
        let game: Vec<String> = args.game.as_ref().unwrap().iter().map(|a| match a {
            ArgumentEntry::Plain(value) => value.clone(),
            _ => panic!(),
        }).collect();
        let jvm: Vec<String> = args.jvm.as_ref().unwrap().iter().map(|a| match a {
            ArgumentEntry::Plain(value) => value.clone(),
            _ => panic!(),
        }).collect();
        assert_eq!(game, vec!["--username", "${auth_player_name}"]);
        assert_eq!(jvm, vec![
            "-cp",
            "${classpath}",
            "-XX:+UnlockDiagnosticVMOptions",
            "-DFabricMcEmu= net.minecraft.client.main.Main ",
        ]);
        let calls = fetcher.calls.lock().unwrap();
        assert!(calls.iter().any(|url| url.ends_with("/versions/loader/26.3/0.20.1/profile/json")));
        assert!(!calls.iter().any(|url| url.contains("/26.3/0.20.2-beta/")));
        assert!(!calls.iter().any(|url| url.contains("/26.3/0.19.0/")));
    }

    #[tokio::test]
    async fn supports_pinning_loader_version() {
        let fetcher = MockFetcher::new(HashMap::new(), &HashMap::new());
        let merged = resolve_fabric_version_with("26.3", Some(&manifest()), Some("0.20.1"), &fetcher)
            .await
            .unwrap();
        assert_eq!(merged.id, "fabric-loader-0.20.1-26.3");
        let calls = fetcher.calls.lock().unwrap().clone();
        assert_eq!(calls, vec![
            "https://meta/26.3.json",
            "https://meta.fabricmc.net/v2/versions/loader/26.3/0.20.1/profile/json",
        ]);
    }

    #[tokio::test]
    async fn reports_missing_builds_and_unexpected_profiles() {
        let mut responses = HashMap::new();
        responses.insert("https://meta/26.3.json".to_string(), serde_json::to_value(vanilla()).unwrap());
        let fetcher = MockFetcher::without_fallback(responses.clone());
        // Missing loader profile -> 404.
        let err = resolve_fabric_version_with("26.3", Some(&manifest()), Some("0.20.1"), &fetcher)
            .await
            .unwrap_err();
        assert!(err.contains("HTTP 404"), "{err}");

        // Empty loader list.
        let mut empty_map = HashMap::new();
        empty_map.insert(
            "https://meta.fabricmc.net/v2/versions/loader/26.3".to_string(),
            json!([]),
        );
        let empty_fetcher = MockFetcher::new(empty_map, &responses);
        let err = resolve_fabric_version_with("26.3", Some(&manifest()), None, &empty_fetcher)
            .await
            .unwrap_err();
        assert!(err.contains("не поддерживает Minecraft 26.3"), "{err}");

        // Wrong parent version in profile.
        let mut wrong = fabric_profile();
        wrong.inherits_from = Some("26.2".into());
        responses.insert(
            "https://meta.fabricmc.net/v2/versions/loader/26.3/0.20.1/profile/json".to_string(),
            serde_json::to_value(wrong).unwrap(),
        );
        let wrong_fetcher = MockFetcher::new(HashMap::new(), &responses);
        let err = resolve_fabric_version_with("26.3", Some(&manifest()), Some("0.20.1"), &wrong_fetcher)
            .await
            .unwrap_err();
        assert!(err.contains("неожиданную версию 26.2"), "{err}");
    }
}
