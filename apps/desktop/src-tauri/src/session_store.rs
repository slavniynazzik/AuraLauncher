use std::path::Path;

use aura_shared::Session;

use crate::store::write_buffer_atomic;

/// Marker for sessions encrypted by the Rust core. Older Electron builds wrote a bare
/// DPAPI blob (sometimes with a 3-byte version prefix) or plain JSON when encryption
/// was unavailable; both are still accepted on load.
const MARKER: &[u8] = b"AURA1";
const LEGACY_PREFIXES: [&[u8]; 4] = [b"v10", b"v11", b"v20", b"v21"];

#[cfg(windows)]
mod dpapi {
    use std::ptr;

    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    pub fn protect(data: &[u8]) -> Result<Vec<u8>, String> {
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(format!(
                "CryptProtectData: {}",
                std::io::Error::last_os_error()
            ));
        }
        let result = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
        unsafe {
            LocalFree(output.pbData as _);
        }
        Ok(result)
    }

    pub fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> {
        if data.is_empty() {
            return Err("Пустой зашифрованный блок".to_string());
        }
        let input = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_ptr() as *mut u8,
        };
        let mut output = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: ptr::null_mut(),
        };
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(format!(
                "CryptUnprotectData: {}",
                std::io::Error::last_os_error()
            ));
        }
        let result = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize) }.to_vec();
        unsafe {
            LocalFree(output.pbData as _);
        }
        Ok(result)
    }
}

#[cfg(not(windows))]
mod dpapi {
    pub fn protect(_data: &[u8]) -> Result<Vec<u8>, String> {
        Err("DPAPI доступен только в Windows".to_string())
    }

    pub fn unprotect(_data: &[u8]) -> Result<Vec<u8>, String> {
        Err("DPAPI доступен только в Windows".to_string())
    }
}

fn validate_session(session: Session) -> Result<Session, String> {
    if session.access_token.is_empty()
        || session.refresh_token.is_empty()
        || session.profile.uuid.is_empty()
    {
        return Err("Некорректная сессия".to_string());
    }
    Ok(session)
}

/// Encrypts the session with DPAPI (current Windows user). Falls back to plain JSON
/// only if the OS protection is unavailable, matching the old launcher behaviour.
pub fn encrypt_session(session: &Session) -> Result<Vec<u8>, String> {
    let json = serde_json::to_vec(session).map_err(|error| error.to_string())?;
    match dpapi::protect(&json) {
        Ok(blob) => {
            let mut out = Vec::with_capacity(MARKER.len() + blob.len());
            out.extend_from_slice(MARKER);
            out.extend_from_slice(&blob);
            Ok(out)
        }
        Err(error) => {
            eprintln!("[aura] DPAPI недоступен, сессия сохраняется без шифрования: {error}");
            Ok(json)
        }
    }
}

fn decode_session_json(raw: &[u8]) -> Result<Vec<u8>, String> {
    if let Some(rest) = raw.strip_prefix(MARKER) {
        return dpapi::unprotect(rest);
    }
    // Plain JSON (encryption unavailable) or a legacy unencrypted file.
    if let Ok(text) = std::str::from_utf8(raw) {
        if text.trim_start().starts_with('{') {
            return Ok(raw.to_vec());
        }
    }
    // Electron safeStorage: a bare DPAPI blob...
    if let Ok(plain) = dpapi::unprotect(raw) {
        return Ok(plain);
    }
    // ...or a version-prefixed blob.
    for prefix in LEGACY_PREFIXES {
        if let Some(rest) = raw.strip_prefix(prefix) {
            if let Ok(plain) = dpapi::unprotect(rest) {
                return Ok(plain);
            }
        }
    }
    Err("Не удалось расшифровать сессию".to_string())
}

pub fn decrypt_session(raw: &[u8]) -> Result<Session, String> {
    let json = decode_session_json(raw)?;
    let session: Session = serde_json::from_slice(&json).map_err(|error| error.to_string())?;
    validate_session(session)
}

pub async fn load_stored_session(file: &Path) -> Option<Session> {
    let raw = tokio::fs::read(file).await.ok()?;
    if raw.len() < 8 {
        return None;
    }
    decrypt_session(&raw).ok()
}

pub async fn save_stored_session(file: &Path, session: &Session) -> Result<(), String> {
    let data = encrypt_session(session)?;
    write_buffer_atomic(file, &data).await.map_err(|error| error.to_string())
}

pub async fn clear_stored_session(file: &Path) {
    let _ = tokio::fs::remove_file(file).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use aura_shared::{Profile, SkinModel, UserRole};

    fn sample_session() -> Session {
        Session {
            access_token: "demo.access".to_string(),
            refresh_token: "demo.refresh".to_string(),
            expires_at: 1_800_000_000_000,
            profile: Profile {
                uuid: "12345678-1234-4234-a234-123456789abc".to_string(),
                name: "Aura_Test".to_string(),
                role: UserRole::Player,
                skin_url: Some("data:image/png;base64,AAAA".to_string()),
                skin_model: SkinModel::Classic,
            },
            yggdrasil_root: None,
        }
    }

    #[test]
    fn accepts_plain_json_fallback() {
        let session = sample_session();
        let raw = serde_json::to_vec(&session).unwrap();
        assert_eq!(decrypt_session(&raw).unwrap(), session);
    }

    #[test]
    fn rejects_broken_or_incomplete_sessions() {
        assert!(decrypt_session(b"not json at all").is_err());
        assert!(decrypt_session(b"{\"accessToken\":\"a\"}").is_err());
        assert!(decrypt_session(b"{\"accessToken\":\"a\",\"refreshToken\":\"b\",\"expiresAt\":0,\"profile\":{\"uuid\":\"\",\"name\":\"x\"}}").is_err());
    }

    #[cfg(windows)]
    #[test]
    fn round_trips_dpapi_marked_and_legacy_blobs() {
        let session = sample_session();
        let encrypted = encrypt_session(&session).unwrap();
        assert!(encrypted.starts_with(MARKER));
        assert!(!encrypted.windows(6).any(|w| w == b"demo.a"));
        assert_eq!(decrypt_session(&encrypted).unwrap(), session);

        // Legacy Electron-safeStorage style: bare DPAPI blob.
        let json = serde_json::to_vec(&session).unwrap();
        let blob = dpapi::protect(&json).unwrap();
        assert_eq!(decrypt_session(&blob).unwrap(), session);

        // ...and version-prefixed DPAPI blob.
        let mut prefixed = b"v10".to_vec();
        prefixed.extend_from_slice(&blob);
        assert_eq!(decrypt_session(&prefixed).unwrap(), session);

        // Tampered marker payload is rejected instead of leaking garbage.
        let mut tampered = encrypted.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0xff;
        assert!(decrypt_session(&tampered).is_err());
    }

    #[tokio::test]
    async fn saves_loads_and_clears_session_file() {
        let dir = std::env::temp_dir().join(format!(
            "aura-session-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4().simple()
        ));
        let file = dir.join("config").join("session.bin");
        assert_eq!(load_stored_session(&file).await, None);

        let session = sample_session();
        save_stored_session(&file, &session).await.unwrap();
        let raw = std::fs::read(&file).unwrap();
        if cfg!(windows) {
            assert!(raw.starts_with(MARKER));
        }
        assert_eq!(load_stored_session(&file).await, Some(session));

        clear_stored_session(&file).await;
        assert!(!file.exists());
        assert_eq!(load_stored_session(&file).await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
