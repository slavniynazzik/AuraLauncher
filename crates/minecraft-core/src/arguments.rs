use std::collections::HashMap;

use crate::rules::{platform_arch, platform_os, rules_allow};
use crate::types::{
    ArgumentEntry, ArgumentValue, BuiltLaunch, LaunchOptions, LaunchPlatform, RuleArg, RuleContext,
    ServerAddress, VersionJson,
};
use crate::version::client_jar_path;

fn expand_args(entries: &[ArgumentEntry], ctx: &RuleContext) -> Vec<String> {
    let mut out = Vec::new();
    for entry in entries {
        match entry {
            ArgumentEntry::Plain(value) => out.push(value.clone()),
            ArgumentEntry::Conditional(rule_arg) => {
                if !rules_allow(rule_arg.rules.as_deref(), ctx) {
                    continue;
                }
                match &rule_arg.value {
                    ArgumentValue::One(value) => out.push(value.clone()),
                    ArgumentValue::Many(values) => out.extend(values.iter().cloned()),
                }
            }
        }
    }
    out
}

/// True when the version's game arguments mention `quickPlayMultiplayer`.
pub fn supports_quick_play(version: &VersionJson) -> bool {
    let Some(args) = &version.arguments else {
        return false;
    };
    let Some(game) = &args.game else {
        return false;
    };
    game.iter().any(|entry| match entry {
        ArgumentEntry::Plain(value) => value.contains("quickPlayMultiplayer"),
        ArgumentEntry::Conditional(RuleArg { value, .. }) => match value {
            ArgumentValue::One(value) => value.contains("quickPlayMultiplayer"),
            ArgumentValue::Many(values) => values.iter().any(|value| value.contains("quickPlayMultiplayer")),
        },
    })
}

/// Replaces `${placeholder}` tokens; unknown placeholders expand to an empty string.
fn replace_placeholders(input: &str, values: &HashMap<&'static str, String>) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find("${") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        match after.find('}') {
            Some(end) if end > 0 => {
                let key = &after[..end];
                if let Some(value) = values.get(key) {
                    out.push_str(value);
                }
                rest = &after[end + 1..];
            }
            _ => {
                // No closing brace (or an empty `${}`): keep the literal text.
                out.push_str("${");
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

pub fn build_launch_arguments(options: &LaunchOptions) -> Result<BuiltLaunch, String> {
    let version = &options.version;
    let main_class = version
        .main_class
        .clone()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| format!("В версии {} не указан mainClass", version.id))?;

    let platform = options.platform.clone().unwrap_or_else(|| LaunchPlatform {
        os: platform_os(),
        os_version: String::new(),
        arch: platform_arch(),
        path_separator: if cfg!(target_os = "windows") { ";" } else { ":" }.to_string(),
    });

    let quick_play = options.server.is_some() && supports_quick_play(version);
    let mut features = HashMap::new();
    features.insert("is_demo_user".to_string(), false);
    features.insert("has_custom_resolution".to_string(), options.resolution.is_some());
    features.insert("has_quick_plays_support".to_string(), false);
    features.insert("is_quick_play_multiplayer".to_string(), quick_play);
    features.insert("is_quick_play_singleplayer".to_string(), false);
    features.insert("is_quick_play_realms".to_string(), false);
    let rule_ctx = RuleContext {
        os: platform.os,
        os_version: platform.os_version.clone(),
        arch: platform.arch.clone(),
        features,
    };

    let client_version = options
        .client_jar_version
        .as_deref()
        .unwrap_or(&options.version_name);
    let client_jar = client_jar_path(&options.versions_dir, client_version);
    let mut classpath: Vec<String> = options
        .library_classpath
        .iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect();
    classpath.push(client_jar.to_string_lossy().into_owned());
    let classpath_joined = classpath.join(&platform.path_separator);

    let server_address = options
        .server
        .as_ref()
        .map(|server| format!("{}:{}", server.host, server.port))
        .unwrap_or_default();

    let mut placeholders: HashMap<&'static str, String> = HashMap::new();
    placeholders.insert("auth_player_name", options.auth.player_name.clone());
    placeholders.insert("auth_uuid", options.auth.uuid.replace('-', ""));
    placeholders.insert("auth_access_token", options.auth.access_token.clone());
    placeholders.insert("auth_session", options.auth.access_token.clone());
    placeholders.insert(
        "auth_xuid",
        options.auth.xuid.clone().unwrap_or_default(),
    );
    placeholders.insert(
        "clientid",
        options.auth.client_id.clone().unwrap_or_default(),
    );
    placeholders.insert(
        "user_type",
        options
            .auth
            .user_type
            .clone()
            .unwrap_or_else(|| "msa".to_string()),
    );
    placeholders.insert("user_properties", "{}".to_string());
    placeholders.insert("version_name", options.version_name.clone());
    placeholders.insert("version_type", version.version_type.clone());
    placeholders.insert(
        "game_directory",
        options.game_dir.to_string_lossy().into_owned(),
    );
    placeholders.insert(
        "assets_root",
        options.assets_dir.to_string_lossy().into_owned(),
    );
    placeholders.insert(
        "game_assets",
        options.assets_dir.to_string_lossy().into_owned(),
    );
    let assets_index_name = version
        .asset_index
        .as_ref()
        .map(|index| index.id.clone())
        .or_else(|| version.assets.clone())
        .unwrap_or_else(|| "legacy".to_string());
    placeholders.insert("assets_index_name", assets_index_name);
    placeholders.insert(
        "natives_directory",
        options.natives_dir.to_string_lossy().into_owned(),
    );
    placeholders.insert(
        "library_directory",
        options.libraries_dir.to_string_lossy().into_owned(),
    );
    placeholders.insert("classpath", classpath_joined);
    placeholders.insert("classpath_separator", platform.path_separator.clone());
    placeholders.insert("launcher_name", options.launcher_name.clone());
    placeholders.insert("launcher_version", options.launcher_version.clone());
    placeholders.insert(
        "primary_jar",
        client_jar.to_string_lossy().into_owned(),
    );
    let (resolution_width, resolution_height) = match options.resolution {
        Some((width, height)) => (width.to_string(), height.to_string()),
        None => (String::new(), String::new()),
    };
    placeholders.insert("resolution_width", resolution_width);
    placeholders.insert("resolution_height", resolution_height);
    placeholders.insert(
        "quickPlayMultiplayer",
        if quick_play {
            server_address
        } else {
            String::new()
        },
    );
    placeholders.insert("quickPlaySingleplayer", String::new());
    placeholders.insert("quickPlayRealms", String::new());
    placeholders.insert("quickPlayPath", String::new());

    let default_jvm = [
        "-Djava.library.path=${natives_directory}",
        "-cp",
        "${classpath}",
    ];
    let jvm_entries: Vec<ArgumentEntry> = match version
        .arguments
        .as_ref()
        .and_then(|args| args.jvm.as_ref())
        .filter(|jvm| !jvm.is_empty())
    {
        Some(jvm) => jvm.clone(),
        None => default_jvm
            .iter()
            .map(|value| ArgumentEntry::Plain((*value).to_string()))
            .collect(),
    };
    let expanded_jvm: Vec<String> = expand_args(&jvm_entries, &rule_ctx)
        .iter()
        .map(|arg| replace_placeholders(arg, &placeholders))
        .collect();

    let mut java_args: Vec<String> = Vec::new();
    let min_heap = options.memory_mb.min(512);
    java_args.push(format!("-Xms{min_heap}M"));
    java_args.push(format!("-Xmx{}M", options.memory_mb));
    java_args.extend(options.extra_jvm_args.iter().cloned());
    java_args.extend(expanded_jvm);

    let mut game_args: Vec<String> = match version
        .arguments
        .as_ref()
        .and_then(|args| args.game.as_ref())
        .filter(|game| !game.is_empty())
    {
        Some(game) => expand_args(game, &rule_ctx)
            .iter()
            .map(|arg| replace_placeholders(arg, &placeholders))
            .collect(),
        None => version
            .minecraft_arguments
            .as_deref()
            .unwrap_or("")
            .split_whitespace()
            .filter(|arg| !arg.is_empty())
            .map(|arg| replace_placeholders(arg, &placeholders))
            .collect(),
    };

    // Versions without Quick Play support still accept the classic --server/--port pair.
    if let Some(server) = options.server.as_ref().filter(|_| !quick_play) {
        let ServerAddress { host, port } = server;
        if !game_args.iter().any(|arg| arg == "--server") {
            game_args.push("--server".to_string());
            game_args.push(host.clone());
        }
        if !game_args.iter().any(|arg| arg == "--port") {
            game_args.push("--port".to_string());
            game_args.push(port.to_string());
        }
    }

    // With Quick Play we deliberately skip --quickPlayPath, so make sure it is not emitted.
    if quick_play {
        let original = game_args;
        let mut filtered = Vec::with_capacity(original.len());
        for (index, arg) in original.iter().enumerate() {
            let previous = if index > 0 {
                original.get(index - 1).map(String::as_str)
            } else {
                None
            };
            if arg == "--quickPlayPath" || previous == Some("--quickPlayPath") {
                continue;
            }
            filtered.push(arg.clone());
        }
        game_args = filtered;
    }

    let mut all_args = Vec::with_capacity(java_args.len() + 1 + game_args.len());
    all_args.extend(java_args.iter().cloned());
    all_args.push(main_class.clone());
    all_args.extend(game_args.iter().cloned());
    let jvm_arg_count = java_args.len();

    Ok(BuiltLaunch {
        java_args,
        main_class,
        game_args,
        classpath,
        all_args,
        jvm_arg_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{
        AssetIndexRef, AuthOptions, JavaVersion, Library, LibraryDownload, OsName, VersionArguments,
        VersionDownloads,
    };
    use std::path::{Path, PathBuf};

    fn version() -> VersionJson {
        VersionJson {
            id: "1.21.11".into(),
            version_type: "release".into(),
            main_class: Some("net.minecraft.client.main.Main".into()),
            assets: Some("29".into()),
            asset_index: Some(AssetIndexRef {
                id: "29".into(),
                sha1: "x".into(),
                size: 1,
                total_size: Some(1),
                url: "https://x/index.json".into(),
            }),
            libraries: vec![],
            arguments: Some(VersionArguments {
                jvm: Some(vec![
                    ArgumentEntry::Plain("-Djava.library.path=${natives_directory}".into()),
                    ArgumentEntry::Plain("-Dminecraft.launcher.brand=${launcher_name}".into()),
                    ArgumentEntry::Plain("-Dminecraft.launcher.version=${launcher_version}".into()),
                    ArgumentEntry::Plain("-cp".into()),
                    ArgumentEntry::Plain("${classpath}".into()),
                    ArgumentEntry::Conditional(RuleArg {
                        rules: Some(vec![crate::types::Rule {
                            action: crate::types::RuleAction::Allow,
                            os: None,
                            features: Some(HashMap::from([("has_custom_resolution".into(), true)])),
                        }]),
                        value: ArgumentValue::Many(vec![
                            "--width".into(),
                            "${resolution_width}".into(),
                            "--height".into(),
                            "${resolution_height}".into(),
                        ]),
                    }),
                    ArgumentEntry::Conditional(RuleArg {
                        rules: Some(vec![crate::types::Rule {
                            action: crate::types::RuleAction::Allow,
                            os: Some(crate::types::RuleOs {
                                name: Some("osx".into()),
                                version: None,
                                arch: None,
                            }),
                            features: None,
                        }]),
                        value: ArgumentValue::One("-XstartOnFirstThread".into()),
                    }),
                ]),
                game: Some(vec![
                    ArgumentEntry::Plain("--username".into()),
                    ArgumentEntry::Plain("${auth_player_name}".into()),
                    ArgumentEntry::Plain("--version".into()),
                    ArgumentEntry::Plain("${version_name}".into()),
                    ArgumentEntry::Plain("--uuid".into()),
                    ArgumentEntry::Plain("${auth_uuid}".into()),
                    ArgumentEntry::Plain("--accessToken".into()),
                    ArgumentEntry::Plain("${auth_access_token}".into()),
                    ArgumentEntry::Plain("--userType".into()),
                    ArgumentEntry::Plain("${user_type}".into()),
                    ArgumentEntry::Plain("--assetIndex".into()),
                    ArgumentEntry::Plain("${assets_index_name}".into()),
                    ArgumentEntry::Conditional(RuleArg {
                        rules: Some(vec![crate::types::Rule {
                            action: crate::types::RuleAction::Allow,
                            os: None,
                            features: Some(HashMap::from([("is_quick_play_multiplayer".into(), true)])),
                        }]),
                        value: ArgumentValue::Many(vec![
                            "--quickPlayMultiplayer".into(),
                            "${quickPlayMultiplayer}".into(),
                        ]),
                    }),
                    ArgumentEntry::Plain("--quickPlayPath".into()),
                    ArgumentEntry::Plain("${quickPlayPath}".into()),
                    ArgumentEntry::Conditional(RuleArg {
                        rules: Some(vec![crate::types::Rule {
                            action: crate::types::RuleAction::Allow,
                            os: None,
                            features: Some(HashMap::from([("is_quick_play_multiplayer".into(), false)])),
                        }]),
                        value: ArgumentValue::Many(vec!["--demo".into(), "${unknown_placeholder}".into()]),
                    }),
                ]),
            }),
            ..Default::default()
        }
    }

    fn make_options(version: VersionJson) -> LaunchOptions {
        LaunchOptions {
            version,
            version_name: "1.21.11".into(),
            client_jar_version: None,
            game_dir: PathBuf::from("C:/game"),
            assets_dir: PathBuf::from("C:/assets"),
            libraries_dir: PathBuf::from("C:/libraries"),
            natives_dir: PathBuf::from("C:/natives"),
            versions_dir: PathBuf::from("C:/versions"),
            library_classpath: vec![PathBuf::from("C:/libraries/a.jar"), PathBuf::from("C:/libraries/b.jar")],
            memory_mb: 4096,
            launcher_name: "AuraLauncher".into(),
            launcher_version: "0.1.0".into(),
            auth: AuthOptions {
                player_name: "Steve".into(),
                uuid: "12345678-1234-4234-a234-123456789abc".into(),
                access_token: "tok".into(),
                user_type: Some("msa".into()),
                client_id: None,
                xuid: None,
            },
            server: Some(ServerAddress { host: "play.aura-craft.example".into(), port: 25565 }),
            extra_jvm_args: vec![],
            resolution: None,
            platform: Some(LaunchPlatform {
                os: OsName::Windows,
                os_version: "10.0".into(),
                arch: "x64".into(),
                path_separator: ";".into(),
            }),
        }
    }

    fn value_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
        let index = args.iter().position(|arg| arg == flag)?;
        args.get(index + 1).map(String::as_str)
    }

    #[test]
    fn detects_quick_play_support() {
        let v = version();
        assert!(supports_quick_play(&v));
        let mut no_quick = version();
        no_quick.arguments = Some(VersionArguments {
            game: Some(vec![
                ArgumentEntry::Plain("--username".into()),
                ArgumentEntry::Plain("${auth_player_name}".into()),
            ]),
            jvm: None,
        });
        assert!(!supports_quick_play(&no_quick));
        let mut legacy = version();
        legacy.arguments = None;
        legacy.minecraft_arguments = Some("--username ${auth_player_name}".into());
        assert!(!supports_quick_play(&legacy));
    }

    #[test]
    fn builds_memory_auth_and_quick_play_arguments() {
        let built = build_launch_arguments(&make_options(version())).unwrap();
        assert_eq!(built.main_class, "net.minecraft.client.main.Main");
        assert_eq!(&built.java_args[..2], &["-Xms512M".to_string(), "-Xmx4096M".to_string()]);
        assert!(built.java_args.contains(&"-Djava.library.path=C:/natives".to_string()));
        assert!(built.java_args.contains(&"-Dminecraft.launcher.brand=AuraLauncher".to_string()));
        assert!(!built.java_args.contains(&"-XstartOnFirstThread".to_string()));
        assert!(!built.java_args.contains(&"--width".to_string()));

        assert_eq!(value_after(&built.game_args, "--username"), Some("Steve"));
        assert_eq!(value_after(&built.game_args, "--uuid"), Some("1234567812344234a234123456789abc"));
        assert_eq!(value_after(&built.game_args, "--accessToken"), Some("tok"));
        assert_eq!(value_after(&built.game_args, "--userType"), Some("msa"));
        assert_eq!(value_after(&built.game_args, "--assetIndex"), Some("29"));
        assert_eq!(
            value_after(&built.game_args, "--quickPlayMultiplayer"),
            Some("play.aura-craft.example:25565")
        );
        assert!(!built.game_args.iter().any(|arg| arg == "--quickPlayPath"));
        assert!(!built.game_args.iter().any(|arg| arg == "--demo"));
        assert!(!built.game_args.iter().any(|arg| arg == "--server"));

        assert_eq!(&built.all_args[..built.jvm_arg_count], built.java_args.as_slice());
        assert_eq!(built.all_args[built.jvm_arg_count], "net.minecraft.client.main.Main");
        assert_eq!(
            built.classpath,
            vec![
                "C:/libraries/a.jar".to_string(),
                "C:/libraries/b.jar".to_string(),
                client_jar_path(Path::new("C:/versions"), "1.21.11")
                    .to_string_lossy()
                    .into_owned(),
            ]
        );
    }

    #[test]
    fn adds_feature_dependent_args_and_keeps_classpath_separator() {
        let mut options = make_options(version());
        options.resolution = Some((1280, 720));
        options.platform = Some(LaunchPlatform {
            os: OsName::Linux,
            os_version: String::new(),
            arch: "x64".into(),
            path_separator: ":".into(),
        });
        let built = build_launch_arguments(&options).unwrap();
        assert_eq!(value_after(&built.java_args, "--width"), Some("1280"));
        assert_eq!(value_after(&built.java_args, "--height"), Some("720"));
        let expected = built.classpath.join(":");
        assert_eq!(value_after(&built.java_args, "-cp"), Some(expected.as_str()));
    }

    #[test]
    fn leaves_quick_play_out_when_server_missing() {
        let mut options = make_options(version());
        options.server = None;
        let built = build_launch_arguments(&options).unwrap();
        assert!(!built.game_args.iter().any(|arg| arg == "--quickPlayMultiplayer"));
        assert!(!built.game_args.iter().any(|arg| arg == "--server"));
        assert!(!built.game_args.iter().any(|arg| arg == "--port"));
    }

    #[test]
    fn falls_back_to_server_and_port_for_versions_without_quick_play() {
        let mut legacy = version();
        legacy.arguments = Some(VersionArguments {
            jvm: Some(vec![
                ArgumentEntry::Plain("-cp".into()),
                ArgumentEntry::Plain("${classpath}".into()),
            ]),
            game: Some(vec![
                ArgumentEntry::Plain("--username".into()),
                ArgumentEntry::Plain("${auth_player_name}".into()),
                ArgumentEntry::Plain("--version".into()),
                ArgumentEntry::Plain("${version_name}".into()),
            ]),
        });
        let built = build_launch_arguments(&make_options(legacy)).unwrap();
        assert_eq!(value_after(&built.game_args, "--server"), Some("play.aura-craft.example"));
        assert_eq!(value_after(&built.game_args, "--port"), Some("25565"));
    }

    #[test]
    fn supports_very_old_versions_with_only_minecraft_arguments() {
        let old = VersionJson {
            id: "1.8.9".into(),
            version_type: "release".into(),
            main_class: Some("net.minecraft.client.main.Main".into()),
            libraries: vec![Library {
                name: "unused".into(),
                ..Default::default()
            }],
            downloads: Some(VersionDownloads {
                client: Some(LibraryDownload {
                    path: "p".into(),
                    url: "u".into(),
                    sha1: "s".into(),
                    size: 1,
                }),
                client_mappings: None,
            }),
            java_version: Some(JavaVersion { component: "jre".into(), major_version: 8 }),
            minecraft_arguments: Some(
                "--username ${auth_player_name} --version ${version_name} --gameDir ${game_directory} --assetsDir ${assets_root} --uuid ${auth_uuid} --accessToken ${auth_access_token} --userProperties ${user_properties}".into(),
            ),
            ..Default::default()
        };
        let mut options = make_options(old);
        options.version_name = "1.8.9".into();
        let built = build_launch_arguments(&options).unwrap();
        assert_eq!(
            &built.java_args[..3],
            &[
                "-Xms512M".to_string(),
                "-Xmx4096M".to_string(),
                "-Djava.library.path=C:/natives".to_string()
            ]
        );
        let expected_cp = built.classpath.join(";");
        assert_eq!(value_after(&built.java_args, "-cp"), Some(expected_cp.as_str()));
        assert_eq!(value_after(&built.game_args, "--username"), Some("Steve"));
        assert_eq!(value_after(&built.game_args, "--gameDir"), Some("C:/game"));
        assert_eq!(value_after(&built.game_args, "--server"), Some("play.aura-craft.example"));
        assert_eq!(value_after(&built.game_args, "--port"), Some("25565"));
    }

    #[test]
    fn puts_extra_jvm_args_between_memory_and_profile_jvm_args() {
        let mut options = make_options(version());
        options.extra_jvm_args = vec!["-javaagent:authlib.jar=ely.by".into()];
        let built = build_launch_arguments(&options).unwrap();
        assert_eq!(built.java_args[2], "-javaagent:authlib.jar=ely.by");
        assert!(built.java_args.iter().position(|arg| arg == "-cp").unwrap() > 2);
    }

    #[test]
    fn uses_custom_user_type_and_launcher_version_placeholders() {
        let mut options = make_options(version());
        options.auth.user_type = Some("mojang".into());
        options.launcher_version = "9.9.9".into();
        let built = build_launch_arguments(&options).unwrap();
        assert_eq!(value_after(&built.game_args, "--userType"), Some("mojang"));
        assert!(built.java_args.contains(&"-Dminecraft.launcher.version=9.9.9".to_string()));
    }

    #[test]
    fn keeps_vanilla_client_jar_on_classpath_for_fabric_profile() {
        let mut options = make_options(version());
        options.version_name = "fabric-loader-0.20.1-26.3".into();
        options.client_jar_version = Some("26.3".into());
        let built = build_launch_arguments(&options).unwrap();
        assert_eq!(
            built.classpath.last().unwrap(),
            &client_jar_path(Path::new("C:/versions"), "26.3")
                .to_string_lossy()
                .into_owned()
        );
        assert_eq!(value_after(&built.game_args, "--version"), Some("fabric-loader-0.20.1-26.3"));
    }

    #[test]
    fn fails_when_main_class_missing() {
        let mut v = version();
        v.main_class = None;
        assert!(build_launch_arguments(&make_options(v)).is_err());
    }
}
