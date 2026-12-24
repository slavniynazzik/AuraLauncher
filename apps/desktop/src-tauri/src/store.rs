use std::path::Path;
use std::time::Duration;

use serde::de::DeserializeOwned;
use serde::Serialize;
use tokio::fs;
use uuid::Uuid;

pub async fn read_json<T: DeserializeOwned>(file: &Path) -> Option<T> {
    let raw = fs::read_to_string(file).await.ok()?;
    serde_json::from_str(&raw).ok()
}

pub async fn read_json_value(file: &Path) -> Option<serde_json::Value> {
    read_json::<serde_json::Value>(file).await
}

fn tmp_path(file: &Path) -> std::path::PathBuf {
    let token = Uuid::new_v4().simple().to_string();
    let suffix = &token[..8];
    let mut name = file.as_os_str().to_os_string();
    name.push(format!(".{suffix}.tmp"));
    std::path::PathBuf::from(name)
}

async fn replace_with_retries(tmp: &Path, file: &Path) -> std::io::Result<()> {
    let mut last_error: Option<std::io::Error> = None;
    for attempt in 0..=5u32 {
        match fs::rename(tmp, file).await {
            Ok(()) => return Ok(()),
            Err(error) => {
                last_error = Some(error);
                if attempt == 5 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(80 * u64::from(attempt + 1))).await;
            }
        }
    }
    let _ = fs::remove_file(tmp).await;
    Err(last_error.unwrap_or_else(|| std::io::Error::other("rename failed")))
}

async fn ensure_parent(file: &Path) -> std::io::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).await?;
    }
    Ok(())
}

/// Atomic write: temp file in the same directory, then rename (with retries for Windows locks).
pub async fn write_json_atomic<T: Serialize>(file: &Path, value: &T) -> std::io::Result<()> {
    ensure_parent(file).await?;
    let mut body = serde_json::to_string_pretty(value).map_err(std::io::Error::other)?;
    body.push('\n');
    let tmp = tmp_path(file);
    fs::write(&tmp, body.as_bytes()).await?;
    replace_with_retries(&tmp, file).await
}

pub async fn write_buffer_atomic(file: &Path, data: &[u8]) -> std::io::Result<()> {
    ensure_parent(file).await?;
    let tmp = tmp_path(file);
    fs::write(&tmp, data).await?;
    replace_with_retries(&tmp, file).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aura-store-{name}-{}-{}",
            std::process::id(),
            Uuid::new_v4().simple()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[tokio::test]
    async fn reads_missing_or_broken_json_as_none() {
        let dir = temp_dir("read");
        let file = dir.join("nested").join("value.json");
        assert_eq!(read_json::<serde_json::Value>(&file).await, None);

        std::fs::create_dir_all(dir.join("nested")).unwrap();
        std::fs::write(&file, "{not json").unwrap();
        assert_eq!(read_json::<serde_json::Value>(&file).await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn writes_json_and_buffers_atomically() {
        let dir = temp_dir("write");
        let json_file = dir.join("a").join("b").join("value.json");
        write_json_atomic(&json_file, &json!({"hello": "мир"})).await.unwrap();
        let raw = std::fs::read_to_string(&json_file).unwrap();
        assert!(raw.ends_with('\n'));
        let parsed: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["hello"], "мир");

        let bin_file = dir.join("c").join("session.bin");
        write_buffer_atomic(&bin_file, &[1, 2, 3, 4]).await.unwrap();
        assert_eq!(std::fs::read(&bin_file).unwrap(), vec![1, 2, 3, 4]);

        // No temp files left behind.
        let leftovers: Vec<_> = std::fs::read_dir(bin_file.parent().unwrap())
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
