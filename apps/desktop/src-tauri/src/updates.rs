//! Only signed, stable Windows builds from this project's releases are accepted.
use aura_shared::APP_VERSION;
use ring::signature::{UnparsedPublicKey, ED25519};
use semver::Version;
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path, sync::Mutex, time::Duration};

const RELEASES: &str = "https://github.com/slavniynazzik/AuraLauncher/releases";
const PUBLIC: &str = include_str!("../update-public.hex");
const CHECKING: &str = "Проверка GitHub…";
static STATUS: Mutex<String> = Mutex::new(String::new());
static READY: Mutex<Option<Vec<u8>>> = Mutex::new(None);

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

async fn check() -> Option<String> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .user_agent(concat!("AuraLauncher/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .build()
        .ok()?;
    let meta = fetch(&client, "latest/download/AuraLauncher-update.json", 4096).await?;
    let r: Release = serde_json::from_slice(&meta).ok()?;
    let v = verify(&r, PUBLIC)?;
    if v <= Version::parse(APP_VERSION).ok()? {
        return Some(format!("Версия {APP_VERSION} актуальна"));
    }
    let bytes = fetch(
        &client,
        &format!("download/v{v}/AuraLauncher-Windows-x64.exe"),
        64 * 1024 * 1024,
    )
    .await?;
    if !bytes.starts_with(b"MZ") || hex::encode(Sha256::digest(&bytes)) != r.sha256 {
        return None;
    }
    *READY.lock().ok()? = Some(bytes);
    Some(format!(
        "Версия {v} загружена. Закройте лаунчер и откройте его снова."
    ))
}

#[tauri::command]
pub fn update_status(refresh: bool) -> String {
    if !cfg!(all(windows, target_arch = "x86_64", not(debug_assertions))) {
        return "Обновления доступны в выпуске Windows x64".into();
    }
    let mut status = STATUS.lock().unwrap();
    if (refresh || status.is_empty())
        && status.as_str() != CHECKING
        && READY.lock().unwrap().is_none()
    {
        *status = CHECKING.into();
        tauri::async_runtime::spawn(async {
            let result = check().await.unwrap_or_else(|| {
                "Не удалось проверить обновление. Текущая версия сохранена.".into()
            });
            *STATUS.lock().unwrap() = result;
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
    if let Some(data) = READY.lock().unwrap().take() {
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
