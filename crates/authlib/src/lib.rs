use std::path::{Path, PathBuf};
use std::sync::Arc;

use aura_downloader::{download_file, DownloadError, DownloadOptions, DownloadTask, FileHash, HashAlgorithm};
use tokio_util::sync::CancellationToken;

/// Pinned release. SHA-256 is taken from the official GitHub release digest.
pub const AUTHLIB_INJECTOR_VERSION: &str = "1.2.8";
pub const AUTHLIB_INJECTOR_FILE_NAME: &str = "authlib-injector-1.2.8.jar";
pub const AUTHLIB_INJECTOR_URL: &str = "https://github.com/yushijinhun/authlib-injector/releases/download/v1.2.8/authlib-injector-1.2.8.jar";
pub const AUTHLIB_INJECTOR_SHA256: &str =
    "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10";
pub const AUTHLIB_INJECTOR_SIZE: u64 = 349_681;

pub type BytesCallback = Arc<dyn Fn(u64, Option<u64>) + Send + Sync>;

#[derive(Debug, Clone)]
pub struct AuthlibInjectorInfo {
    pub version: &'static str,
    pub file_name: &'static str,
    pub url: &'static str,
    pub sha256: &'static str,
    pub size: u64,
}

pub const AUTHLIB_INJECTOR: AuthlibInjectorInfo = AuthlibInjectorInfo {
    version: AUTHLIB_INJECTOR_VERSION,
    file_name: AUTHLIB_INJECTOR_FILE_NAME,
    url: AUTHLIB_INJECTOR_URL,
    sha256: AUTHLIB_INJECTOR_SHA256,
    size: AUTHLIB_INJECTOR_SIZE,
};

/// Downloads authlib-injector into the shared cache and verifies its SHA-256.
pub async fn ensure_authlib_injector(
    cache_dir: &Path,
    cancel: Option<CancellationToken>,
    on_bytes: Option<BytesCallback>,
) -> Result<PathBuf, String> {
    let dest = cache_dir.join("authlib").join(AUTHLIB_INJECTOR_FILE_NAME);
    download_file(
        &DownloadTask {
            url: AUTHLIB_INJECTOR_URL.to_string(),
            dest: dest.clone(),
            hash: Some(FileHash {
                algorithm: HashAlgorithm::Sha256,
                value: AUTHLIB_INJECTOR_SHA256.to_string(),
            }),
            size: Some(AUTHLIB_INJECTOR_SIZE),
        },
        &DownloadOptions {
            retries: 3,
            cancel,
            on_bytes,
        },
    )
    .await
    .map_err(|error| match error {
        DownloadError::Aborted => "Aborted".to_string(),
        other => other.to_string(),
    })?;
    Ok(dest)
}

/// Validates an http(s) Yggdrasil root URL and strips trailing slashes.
pub fn validate_yggdrasil_root(root: &str) -> Result<String, String> {
    let trimmed = root.trim();
    let parsed = url::Url::parse(trimmed)
        .map_err(|_| format!("Некорректный адрес Yggdrasil API: {root}"))?;
    if parsed.scheme() != "https" && parsed.scheme() != "http" {
        return Err("Yggdrasil API должен использовать http или https".to_string());
    }
    Ok(trimmed.trim_end_matches('/').to_string())
}

/// JVM argument that enables the custom Yggdrasil authentication provider.
pub fn build_authlib_jvm_args(jar_path: &Path, yggdrasil_root: &str) -> Result<Vec<String>, String> {
    let root = validate_yggdrasil_root(yggdrasil_root)?;
    Ok(vec![format!(
        "-javaagent:{}={root}",
        jar_path.to_string_lossy()
    )])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_pinned_release_metadata() {
        assert_eq!(AUTHLIB_INJECTOR.version, "1.2.8");
        assert_eq!(
            AUTHLIB_INJECTOR.sha256,
            "9c7f4343e6c82034958ffb48c14a2cb0c85928be7283103ce17da00c6d5a7b10"
        );
        assert_eq!(AUTHLIB_INJECTOR.size, 349_681);
        assert!(AUTHLIB_INJECTOR.url.contains("authlib-injector-1.2.8.jar"));
    }

    #[test]
    fn validates_and_normalises_yggdrasil_root() {
        assert_eq!(
            validate_yggdrasil_root("  https://auth.aura-craft.example/api/// ").unwrap(),
            "https://auth.aura-craft.example/api"
        );
        assert_eq!(
            validate_yggdrasil_root("http://localhost:8080").unwrap(),
            "http://localhost:8080"
        );
    }

    #[test]
    fn rejects_non_http_schemes_and_garbage() {
        let err = validate_yggdrasil_root("ftp://example.com").unwrap_err();
        assert!(err.contains("http"), "{err}");
        let err = validate_yggdrasil_root("javascript:alert(1)").unwrap_err();
        assert!(err.contains("http"), "{err}");
        let err = validate_yggdrasil_root("not a url").unwrap_err();
        assert!(err.contains("Некорректный"), "{err}");
        assert!(validate_yggdrasil_root("").is_err());
    }

    #[test]
    fn builds_javaagent_argument() {
        assert_eq!(
            build_authlib_jvm_args(
                Path::new("C:/cache/authlib/authlib-injector-1.2.8.jar"),
                "https://auth.example/api/"
            )
            .unwrap(),
            vec!["-javaagent:C:/cache/authlib/authlib-injector-1.2.8.jar=https://auth.example/api"]
        );
    }
}
