use std::collections::HashSet;
use std::path::Path;

use crate::types::{
    Library, LibraryDownload, LibraryResolution, NativeJar, OsName, ResolvedLibraryDownload,
    Rule, RuleAction, RuleContext, MOJANG_LIBRARIES_URL,
};

pub fn platform_os() -> OsName {
    if cfg!(target_os = "windows") {
        OsName::Windows
    } else if cfg!(target_os = "macos") {
        OsName::Osx
    } else {
        OsName::Linux
    }
}

/// Architecture names in the same style as Node's `process.arch` (x64, ia32, arm64).
pub fn platform_arch() -> String {
    match std::env::consts::ARCH {
        "x86_64" => "x64".to_string(),
        "x86" => "ia32".to_string(),
        "aarch64" => "arm64".to_string(),
        other => other.to_string(),
    }
}

fn arch_matches(rule_arch: &str, arch: &str) -> bool {
    match rule_arch {
        "x86" => arch == "ia32" || arch == "x86",
        "arm64" => arch == "arm64",
        other => other == arch,
    }
}

fn os_matches(rule: &Rule, ctx: &RuleContext) -> bool {
    let Some(os) = &rule.os else {
        return true;
    };
    if let Some(name) = &os.name {
        if name != ctx.os.as_str() {
            return false;
        }
    }
    if let Some(version) = &os.version {
        match regex::Regex::new(version) {
            Ok(re) => {
                if !re.is_match(&ctx.os_version) {
                    return false;
                }
            }
            Err(_) => return false,
        }
    }
    if let Some(arch) = &os.arch {
        if !arch_matches(arch, &ctx.arch) {
            return false;
        }
    }
    true
}

fn features_match(rule: &Rule, ctx: &RuleContext) -> bool {
    let Some(features) = &rule.features else {
        return true;
    };
    features.iter().all(|(key, expected)| {
        let actual = ctx.features.get(key).copied().unwrap_or(false);
        actual == *expected
    })
}

pub fn rule_matches(rule: &Rule, ctx: &RuleContext) -> bool {
    os_matches(rule, ctx) && features_match(rule, ctx)
}

/// Mojang rule semantics: an empty rule list allows; otherwise a rule list starts as
/// "disallowed" and the last matching rule wins.
pub fn rules_allow(rules: Option<&[Rule]>, ctx: &RuleContext) -> bool {
    let Some(rules) = rules else {
        return true;
    };
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule, ctx) {
            allowed = rule.action == RuleAction::Allow;
        }
    }
    allowed
}

pub fn library_allowed(library: &Library, ctx: &RuleContext) -> bool {
    rules_allow(library.rules.as_deref(), ctx)
}

/// Builds a Maven repository path from coordinates like `group:artifact:version[:classifier]`.
pub fn maven_to_path(coordinates: &str) -> Result<String, String> {
    let parts: Vec<&str> = coordinates.split(':').collect();
    let (Some(group), Some(artifact), Some(version)) = (parts.first(), parts.get(1), parts.get(2))
    else {
        return Err(format!("Некорректные координаты библиотеки: {coordinates}"));
    };
    if group.is_empty() || artifact.is_empty() || version.is_empty() {
        return Err(format!("Некорректные координаты библиотеки: {coordinates}"));
    }
    let classifier = parts.get(3).copied().filter(|value| !value.is_empty());
    let file = match classifier {
        Some(classifier) => format!("{artifact}-{version}-{classifier}.jar"),
        None => format!("{artifact}-{version}.jar"),
    };
    Ok(format!(
        "{}/{artifact}/{version}/{file}",
        group.replace('.', "/")
    ))
}

fn resolve_native_classifier<'a>(
    library: &'a Library,
    os: OsName,
    arch: &str,
) -> Option<&'a LibraryDownload> {
    let template = library.natives.as_ref()?.get(os.as_str())?;
    let bits = if arch == "ia32" || arch == "x86" { "32" } else { "64" };
    let classifier = template.replace("${arch}", bits);
    library
        .downloads
        .as_ref()?
        .classifiers
        .as_ref()?
        .get(&classifier)
}

pub fn resolve_libraries(
    libraries: &[Library],
    libraries_dir: &Path,
    ctx: &RuleContext,
) -> Result<LibraryResolution, String> {
    let mut seen: HashSet<String> = HashSet::new();
    let mut classpath: Vec<std::path::PathBuf> = Vec::new();
    let mut downloads: Vec<ResolvedLibraryDownload> = Vec::new();
    let mut native_jars: Vec<NativeJar> = Vec::new();

    let mut push_download = |artifact: &LibraryDownload, is_native: bool, exclude: Vec<String>| {
        let dest = libraries_dir.join(&artifact.path);
        if seen.insert(artifact.path.clone()) {
            downloads.push(ResolvedLibraryDownload {
                path: artifact.path.clone(),
                sha1: artifact.sha1.clone(),
                size: artifact.size,
                url: artifact.url.clone(),
                dest: dest.clone(),
            });
        }
        if is_native {
            native_jars.push(NativeJar {
                jar_path: dest.clone(),
                exclude,
            });
        } else {
            classpath.push(dest.clone());
        }
    };

    for library in libraries {
        if !library_allowed(library, ctx) {
            continue;
        }

        // Legacy libraries with an explicit natives map: artifact goes on the classpath,
        // the classifier jar is unpacked into the natives directory.
        let native_artifact = library
            .natives
            .as_ref()
            .and_then(|_| resolve_native_classifier(library, ctx.os, &ctx.arch))
            .cloned();
        if library.natives.is_some() {
            if let Some(artifact) = library.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
                push_download(artifact, false, Vec::new());
            }
            if let Some(native_artifact) = native_artifact {
                let exclude = library
                    .extract
                    .as_ref()
                    .and_then(|extract| extract.exclude.clone())
                    .unwrap_or_else(|| vec!["META-INF/".to_string()]);
                push_download(&native_artifact, true, exclude);
            }
            continue;
        }

        if let Some(artifact) = library.downloads.as_ref().and_then(|d| d.artifact.as_ref()) {
            push_download(artifact, false, Vec::new());
            continue;
        }

        // Fabric Meta style libraries specify Maven coordinates, a repository base URL
        // and (optionally) top-level sha1/size instead of a `downloads` block.
        if !library.name.is_empty() {
            let path = maven_to_path(&library.name)?;
            let repo_base = library
                .url
                .as_deref()
                .filter(|url| !url.is_empty())
                .unwrap_or(MOJANG_LIBRARIES_URL);
            let repo = format!("{}/", repo_base.trim_end_matches('/'));
            let artifact = LibraryDownload {
                path: path.clone(),
                url: format!("{repo}{path}"),
                sha1: library.sha1.clone().unwrap_or_default(),
                size: library.size.unwrap_or(0),
            };
            push_download(&artifact, false, Vec::new());
        }
    }

    Ok(LibraryResolution {
        classpath,
        downloads,
        native_jars,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{LibraryDownloads, LibraryExtract};
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn win_ctx() -> RuleContext {
        RuleContext {
            os: OsName::Windows,
            os_version: "10.0".to_string(),
            arch: "x64".to_string(),
            features: HashMap::new(),
        }
    }

    fn rule(action: RuleAction) -> Rule {
        Rule {
            action,
            os: None,
            features: None,
        }
    }

    #[test]
    fn rules_allow_without_rules() {
        let ctx = win_ctx();
        assert!(rules_allow(None, &ctx));
        assert!(rules_allow(Some(&[]), &ctx));
    }

    #[test]
    fn rules_allow_only_matching_os() {
        let ctx = win_ctx();
        let rules = vec![Rule {
            action: RuleAction::Allow,
            os: Some(crate::types::RuleOs { name: Some("osx".into()), version: None, arch: None }),
            features: None,
        }];
        assert!(!rules_allow(Some(&rules), &ctx));
        let mut mac = win_ctx();
        mac.os = OsName::Osx;
        assert!(rules_allow(Some(&rules), &mac));
    }

    #[test]
    fn last_matching_rule_wins() {
        let ctx = win_ctx();
        let rules = vec![
            rule(RuleAction::Allow),
            Rule {
                action: RuleAction::Disallow,
                os: Some(crate::types::RuleOs { name: Some("windows".into()), version: None, arch: None }),
                features: None,
            },
        ];
        assert!(!rules_allow(Some(&rules), &ctx));
        let mut linux = win_ctx();
        linux.os = OsName::Linux;
        assert!(rules_allow(Some(&rules), &linux));
    }

    #[test]
    fn os_version_is_a_regex() {
        let ctx = win_ctx();
        let rules = vec![
            Rule {
                action: RuleAction::Allow,
                os: Some(crate::types::RuleOs { name: Some("windows".into()), version: Some("^10\\.".into()), arch: None }),
                features: None,
            },
            Rule {
                action: RuleAction::Disallow,
                os: Some(crate::types::RuleOs { name: Some("windows".into()), version: Some("^6\\.".into()), arch: None }),
                features: None,
            },
        ];
        assert!(rules_allow(Some(&rules), &ctx));
        let mut old = win_ctx();
        old.os_version = "6.1".to_string();
        assert!(!rules_allow(Some(&rules), &old));
    }

    #[test]
    fn checks_features_strictly() {
        let ctx = win_ctx();
        let mut features = HashMap::new();
        features.insert("is_quick_play_multiplayer".to_string(), true);
        let rules = vec![Rule {
            action: RuleAction::Allow,
            os: None,
            features: Some(features),
        }];
        assert!(!rules_allow(Some(&rules), &ctx));
        let mut with_feature = win_ctx();
        with_feature
            .features
            .insert("is_quick_play_multiplayer".to_string(), true);
        assert!(rules_allow(Some(&rules), &with_feature));

        let mut negative_features = HashMap::new();
        negative_features.insert("has_custom_resolution".to_string(), false);
        let negative = vec![Rule {
            action: RuleAction::Allow,
            os: None,
            features: Some(negative_features),
        }];
        assert!(rules_allow(Some(&negative), &ctx));
    }

    #[test]
    fn matches_architecture_rules() {
        let ctx = win_ctx();
        let rules = vec![
            rule(RuleAction::Allow),
            Rule {
                action: RuleAction::Disallow,
                os: Some(crate::types::RuleOs { name: None, version: None, arch: Some("x86".into()) }),
                features: None,
            },
        ];
        assert!(rules_allow(Some(&rules), &ctx));
        let mut ia32 = win_ctx();
        ia32.arch = "ia32".to_string();
        assert!(!rules_allow(Some(&rules), &ia32));
    }

    #[test]
    fn maven_paths() {
        assert_eq!(
            maven_to_path("org.lwjgl:lwjgl:3.3.3").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar"
        );
        assert_eq!(
            maven_to_path("org.lwjgl:lwjgl:3.3.3:natives-windows").unwrap(),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-windows.jar"
        );
        assert!(maven_to_path("org.lwjgl:lwjgl").is_err());
    }

    fn download(path: &str, url: &str, sha1: &str, size: u64) -> LibraryDownload {
        LibraryDownload { path: path.to_string(), url: url.to_string(), sha1: sha1.to_string(), size }
    }

    #[test]
    fn resolves_modern_artifacts_and_deduplicates_downloads() {
        let libraries_dir = PathBuf::from("C:/cache/libraries");
        let alpha = "com/example/alpha/1.0/alpha-1.0.jar";
        let libs = vec![
            Library {
                name: "com.example:alpha:1.0".into(),
                downloads: Some(LibraryDownloads {
                    artifact: Some(download(alpha, "https://x/a.jar", "a", 1)),
                    classifiers: None,
                }),
                ..Default::default()
            },
            Library {
                name: "com.example:alpha:1.0".into(),
                downloads: Some(LibraryDownloads {
                    artifact: Some(download(alpha, "https://x/a.jar", "a", 1)),
                    classifiers: None,
                }),
                ..Default::default()
            },
            Library {
                name: "com.example:mac-only:1.0".into(),
                rules: Some(vec![Rule {
                    action: RuleAction::Allow,
                    os: Some(crate::types::RuleOs { name: Some("osx".into()), version: None, arch: None }),
                    features: None,
                }]),
                downloads: Some(LibraryDownloads {
                    artifact: Some(download("com/example/mac-only/1.0/mac-only-1.0.jar", "https://x/m.jar", "b", 1)),
                    classifiers: None,
                }),
                ..Default::default()
            },
        ];
        let result = resolve_libraries(&libs, &libraries_dir, &win_ctx()).unwrap();
        let alpha_path = libraries_dir.join(alpha);
        assert_eq!(result.classpath, vec![alpha_path.clone(), alpha_path.clone()]);
        assert_eq!(result.downloads.len(), 1);
        assert_eq!(result.downloads[0].path, alpha);
        assert_eq!(result.downloads[0].dest, alpha_path);
        assert!(result.native_jars.is_empty());
    }

    #[test]
    fn returns_native_jars_for_legacy_natives() {
        let libraries_dir = PathBuf::from("C:/cache/libraries");
        let mut natives = HashMap::new();
        natives.insert("windows".to_string(), "natives-windows-${arch}".to_string());
        let mut classifiers = HashMap::new();
        classifiers.insert(
            "natives-windows-64".to_string(),
            download("com/example/native/1.0/native-1.0-natives-windows-64.jar", "https://x/n64.jar", "b", 2),
        );
        let libs = vec![Library {
            name: "com.example:native:1.0".into(),
            natives: Some(natives),
            extract: Some(LibraryExtract { exclude: Some(vec!["META-INF/".into()]) }),
            downloads: Some(LibraryDownloads {
                artifact: Some(download("com/example/native/1.0/native-1.0.jar", "https://x/n.jar", "a", 1)),
                classifiers: Some(classifiers),
            }),
            ..Default::default()
        }];
        let result = resolve_libraries(&libs, &libraries_dir, &win_ctx()).unwrap();
        assert_eq!(result.classpath.len(), 1);
        assert_eq!(result.downloads.len(), 2);
        assert_eq!(result.native_jars.len(), 1);
        assert_eq!(
            result.native_jars[0].jar_path,
            libraries_dir.join("com/example/native/1.0/native-1.0-natives-windows-64.jar")
        );
        assert_eq!(result.native_jars[0].exclude, vec!["META-INF/".to_string()]);
    }

    #[test]
    fn falls_back_to_maven_coordinates() {
        let libraries_dir = PathBuf::from("C:/cache/libraries");
        let libs = vec![Library {
            name: "net.example:mod:2.0".into(),
            url: Some("https://maven.example/".into()),
            ..Default::default()
        }];
        let result = resolve_libraries(&libs, &libraries_dir, &win_ctx()).unwrap();
        assert_eq!(result.downloads.len(), 1);
        let item = &result.downloads[0];
        assert_eq!(item.path, "net/example/mod/2.0/mod-2.0.jar");
        assert_eq!(item.url, "https://maven.example/net/example/mod/2.0/mod-2.0.jar");
        assert_eq!(item.sha1, "");
        assert_eq!(item.size, 0);
    }

    #[test]
    fn uses_top_level_sha1_and_repo_url_of_fabric_libraries() {
        let libraries_dir = PathBuf::from("C:/cache/libraries");
        let libs = vec![
            Library {
                name: "net.fabricmc:fabric-loader:0.20.1".into(),
                url: Some("https://maven.fabricmc.net/".into()),
                sha1: Some("abc123".into()),
                size: Some(2223331),
                ..Default::default()
            },
            Library {
                name: "org.ow2.asm:asm:9.10.1".into(),
                url: Some("https://maven.fabricmc.net/".into()),
                ..Default::default()
            },
        ];
        let result = resolve_libraries(&libs, &libraries_dir, &win_ctx()).unwrap();
        assert_eq!(
            result.classpath,
            vec![
                libraries_dir.join("net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar"),
                libraries_dir.join("org/ow2/asm/asm/9.10.1/asm-9.10.1.jar"),
            ]
        );
        assert_eq!(
            result.downloads[0].url,
            "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar"
        );
        assert_eq!(result.downloads[0].sha1, "abc123");
        assert_eq!(result.downloads[0].size, 2223331);
        assert_eq!(result.downloads[1].url, "https://maven.fabricmc.net/org/ow2/asm/asm/9.10.1/asm-9.10.1.jar");
        assert_eq!(result.downloads[1].sha1, "");
        assert_eq!(result.downloads[1].size, 0);
    }
}
