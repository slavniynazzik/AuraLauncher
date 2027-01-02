//! Only signed, stable Windows builds from this project's releases are accepted.
use aura_shared::{APP_VERSION, LaunchStatus};
use std::sync::{Arc, atomic::{AtomicBool, Ordering}};
use tauri::Manager;
use crate::launcher::LauncherService;
use ring::signature::{UnparsedPublicKey, ED25519};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path, sync::Mutex, time::Duration};

const RELEASES: &str = "https://github.com/slavniynazzik/AuraLauncher/releases";
const PUBLIC: &str = include_str!("../update-public.hex");
const CHECKING: &str = "Проверка GitHub…";
static STATUS: Mutex<String> = Mutex::new(String::new());
static READY: Mutex<Option<(Version, Vec<u8>)>> = Mutex::new(None);

#[derive(serde::Deserialize)]
struct Release {
    version: String,
    sha256: String,
    signature: String,
}

fn verify(r: &Release, public: &str) -> Option<Version> {
    let v = Version::parse(&r.version).ok()?;
    if !v.pre.is_empty() || !v.build.is_empty() || r.sha256.len() != 64 {
        return None;
    }
    let message = format!("AuraLauncher/windows-x64/{v}/{}", r.sha256);
    UnparsedPublicKey::new(&ED25519, hex::decode(public.trim()).ok()?)
        .verify(message.as_bytes(), &hex::decode(&r.signature).ok()?)
        .ok()?;
    Some(v)
}

async fn fetch(client: &reqwest::Client, path: &str, limit: usize) -> Option<Vec<u8>> {
    let mut response = client
        .get(format!("{RELEASES}/{path}"))
        .header(reqwest::header::CACHE_CONTROL, "no-cache")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut buf = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if buf.len() + chunk.len() > limit {
            return None;
        }
        buf.extend_from_slice(&chunk);
    }
    Some(buf)
}

fn newer(candidate: &Version, running: &Version, pending: Option<&Version>) -> bool {
    candidate > running && pending.is_none_or(|v| candidate > v)
}

async fn check() -> Result<String, &'static str> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .user_agent(concat!("AuraLauncher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|_| "Ошибка сетевого клиента")?;
    let meta = fetch(&client, "latest/download/AuraLauncher-update.json", 4096)
        .await.ok_or("Не удалось получить сведения об обновлении с GitHub")?;
    let r: Release = serde_json::from_slice(&meta).map_err(|_| "Некорректный манифест обновления")?;
    let v = verify(&r, PUBLIC).ok_or("Недействительная подпись обновления")?;
    let running = Version::parse(APP_VERSION).map_err(|_| "Некорректная версия лаунчера")?;
    {
        let pending = READY.lock().unwrap();
        if !newer(&v, &running, pending.as_ref().map(|p| &p.0)) {
            return Ok(format!("Версия {APP_VERSION} актуальна"));
        }
    }
    let bytes = fetch(
        &client,
        &format!("download/v{v}/AuraLauncher-Windows-x64.exe"),
        64 * 1024 * 1024,
    )
    .await.ok_or("Не удалось скачать обновление с GitHub")?;
    if !bytes.starts_with(b"MZ") || hex::encode(Sha256::digest(&bytes)) != r.sha256 {
        return Err("Контрольная сумма обновления не совпадает");
    }
    *READY.lock().unwrap() = Some((v, bytes));
    Ok(String::new())
}

static RESTARTING: AtomicBool = AtomicBool::new(false);

pub fn restarting() -> bool {
    RESTARTING.load(Ordering::Acquire)
}

fn can_install(status: LaunchStatus) -> bool {
    matches!(status, LaunchStatus::Idle | LaunchStatus::Error)
}

fn install_and_restart(app: &tauri::AppHandle) -> Result<(), &'static str> {
    let launcher = app.state::<Arc<LauncherService>>();
    // Serialize the final check and swap with game launch and pack edits.
    let _guard = launcher.pack_lock.try_lock().map_err(|_| "Дождитесь изменения сборки")?;
    if !can_install(launcher.get_state().status) {
        return Err("Сначала закройте Minecraft или дождитесь завершения загрузки");
    }
    let mut pending = READY.lock().unwrap();
    let (_, bytes) = pending.as_ref().ok_or("Обновление недоступно")?;
    let exe = std::env::current_exe().map_err(|_| "Не найден файл лаунчера")?;
    replace(&exe, bytes).map_err(|_| "Не удалось заменить EXE. Проверьте права на запись в папку лаунчера")?;
    *pending = None;
    RESTARTING.store(true, Ordering::Release);
    drop(pending);
    drop(_guard);
    app.request_restart();
    Ok(())
}

pub fn background_check() {
    start_check(None);
}

#[tauri::command]
pub fn update_status(app: tauri::AppHandle, refresh: bool) -> String {
    start_check(refresh.then_some(app))
}

fn start_check(manual: Option<tauri::AppHandle>) -> String {
    if !cfg!(all(windows, target_arch = "x86_64", not(debug_assertions))) {
        return "Обновления доступны в выпуске Windows x64".into();
    }
    let mut status = STATUS.lock().unwrap();
    if restarting() { return "Перезапуск лаунчера…".into(); }
    if (manual.is_some() || status.is_empty())
        && status.as_str() != CHECKING
    {
        *status = CHECKING.into();
        tauri::async_runtime::spawn(async move {
            let cached = READY.lock().unwrap().is_some();
            let result = if cached { Ok(String::new()) } else { check().await };
            if let Some(app) = manual {
                if result.is_ok() && READY.lock().unwrap().is_some() {
                    let message = match install_and_restart(&app) {
                        Ok(()) => "Перезапуск лаунчера…".to_string(),
                        Err(error) => format!("{error}. Обновление готово к установке."),
                    };
                    *STATUS.lock().unwrap() = message;
                    return;
                }
            }
            let ready = READY.lock().unwrap().as_ref().map(|(v, _)| {
                format!("Версия {v} загружена. Обновление готово к установке.")
            });
            *STATUS.lock().unwrap() = match (result, ready) {
                (Err(e), Some(note)) => format!("{e}. {note}"),
                (Err(e), None) => format!("{e}. Текущая версия сохранена."),
                (Ok(_), Some(note)) => note,
                (Ok(note), None) => note,
            };
        });
    }
    status.clone()
}

// The live image is renamed only after the new file is fully written. Keep one backup.
fn replace(exe: &Path, data: &[u8]) -> std::io::Result<()> {
    let tmp = exe.with_extension(format!("{}.new", uuid::Uuid::new_v4()));
    let backup = exe.with_extension("previous.bak");
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)?;
    let result = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(exe, &backup)?;
        if let Err(e) = fs::rename(&tmp, exe) {
            fs::rename(&backup, exe)?;
            return Err(e);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}

pub fn install_on_exit() {
    if let Some((_, data)) = READY.lock().unwrap().take() {
        if let Ok(exe) = std::env::current_exe() {
            if replace(&exe, &data).is_err() {
                let _ = fs::write(
                    crate::paths::get_paths().user_data.join("update-error.txt"),
                    "Не удалось обновить EXE. Проверьте права на запись в папку лаунчера.",
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};
    #[test]
    fn manual_restart_requires_an_idle_game() {
        for status in [LaunchStatus::Preparing, LaunchStatus::Downloading, LaunchStatus::Launching,
                       LaunchStatus::Running, LaunchStatus::Stopping] {
            assert!(!can_install(status));
        }
        assert!(can_install(LaunchStatus::Idle));
        assert!(can_install(LaunchStatus::Error));
    }
    #[test]
    fn version_matches_build_and_never_downgrades() {
        assert_eq!(APP_VERSION, env!("CARGO_PKG_VERSION"));
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(config["version"], APP_VERSION);
        let installed = Version::new(1, 8, 2);
        let next = Version::new(1, 8, 3);
        assert!(!newer(&Version::new(1, 8, 1), &installed, None));
        assert!(!newer(&installed, &installed, None));
        assert!(newer(&next, &installed, None));
        assert!(!newer(&next, &installed, Some(&next)));
        assert!(newer(&Version::new(1, 8, 10), &installed, Some(&next)));
    }
    #[test]
    fn signed_version_and_checksum_are_bound() {
        let pair = Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap();
        let public = hex::encode(pair.public_key().as_ref());
        let hash = "a".repeat(64);
        let sig = pair.sign(format!("AuraLauncher/windows-x64/2.0.0/{hash}").as_bytes());
        let mut r = Release {
            version: "2.0.0".into(),
            sha256: hash,
            signature: hex::encode(sig.as_ref()),
        };
        assert!(verify(&r, &public).is_some());
        assert!(verify(&r, PUBLIC).is_none());
        r.version = "3.0.0".into();
        assert!(verify(&r, &public).is_none());
        r.version = "2.0.0".into();
        r.sha256 = "b".repeat(64);
        assert!(verify(&r, &public).is_none());
    }
    #[tokio::test]
    #[ignore = "uses the public GitHub release assets"]
    async fn published_update_round_trip() {
        let client = reqwest::Client::builder()
            .https_only(true)
            .user_agent("AuraLauncher/update-test")
            .timeout(Duration::from_secs(120))
            .build().unwrap();
        let meta = fetch(&client, "latest/download/AuraLauncher-update.json", 4096).await.unwrap();
        let release: Release = serde_json::from_slice(&meta).unwrap();
        let version = verify(&release, PUBLIC).unwrap();
        assert!(newer(&version, &Version::new(1, 8, 1), None));
        let path = format!("download/v{version}/AuraLauncher-Windows-x64.exe");
        let bytes = fetch(&client, &path, 64 * 1024 * 1024).await.unwrap();
        assert!(bytes.starts_with(b"MZ"));
        assert_eq!(hex::encode(Sha256::digest(&bytes)), release.sha256);
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("launcher.exe");
        fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
        let old = fs::read(&exe).unwrap();
        fs::write(exe.with_extension("previous.bak"), b"older").unwrap();
        replace(&exe, &bytes).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), bytes);
        assert_eq!(fs::read(exe.with_extension("previous.bak")).unwrap(), old);
        assert!(!newer(&version, &version, None));
        fs::remove_dir_all(dir).unwrap();
        println!("Verified GitHub release {version}, signature, checksum and replacement");
    }

    #[test]
    fn keeps_previous_build() {
        let dir = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("launcher.exe");
        fs::write(&exe, b"old").unwrap();
        replace(&exe, b"new").unwrap();
        assert_eq!(fs::read(&exe).unwrap(), b"new");
        assert_eq!(
            fs::read(exe.with_extension("previous.bak")).unwrap(),
            b"old"
        );
        fs::remove_dir_all(dir).unwrap();
    }
}
