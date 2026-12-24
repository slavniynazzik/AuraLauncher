use std::fs::File;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Extracts native libraries from a jar into `dest_dir`, skipping excluded prefixes
/// (e.g. META-INF/) and protecting against path traversal. Returns the number of files written.
pub fn extract_natives(jar_path: &Path, dest_dir: &Path, exclude: &[String]) -> Result<usize, String> {
    let file = File::open(jar_path)
        .map_err(|error| format!("Не удалось открыть {}: {error}", jar_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|error| format!("Некорректный архив {}: {error}", jar_path.display()))?;
    let root = dest_dir.to_path_buf();
    std::fs::create_dir_all(&root)
        .map_err(|error| format!("Не удалось создать {}: {error}", root.display()))?;
    let mut extracted = 0usize;

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Ошибка чтения {}: {error}", jar_path.display()))?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry.name().replace('\\', "/");
        if raw_name.is_empty() || raw_name.starts_with('/') || raw_name.contains("..") {
            continue;
        }
        if exclude.iter().any(|prefix| raw_name.starts_with(prefix)) {
            continue;
        }
        let relative = Path::new(&raw_name);
        if relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        {
            continue;
        }
        let target = root.join(relative);
        if target == root || !target.starts_with(&root) {
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Не удалось создать {}: {error}", parent.display()))?;
        }
        let mut out = File::create(&target)
            .map_err(|error| format!("Не удалось записать {}: {error}", target.display()))?;
        io::copy(&mut entry, &mut out)
            .map_err(|error| format!("Ошибка распаковки {}: {error}", target.display()))?;
        extracted += 1;
    }

    Ok(extracted)
}

/// Picks the relative paths that extraction should write (used by tests and callers that
/// want to preview the archive contents without touching disk).
pub fn list_extractable(entries: &[String], exclude: &[String]) -> Vec<PathBuf> {
    entries
        .iter()
        .filter_map(|raw| {
            let name = raw.replace('\\', "/");
            if name.is_empty() || name.starts_with('/') || name.contains("..") {
                return None;
            }
            if exclude.iter().any(|prefix| name.starts_with(prefix)) {
                return None;
            }
            let relative = Path::new(&name);
            if relative
                .components()
                .any(|component| !matches!(component, Component::Normal(_)))
            {
                return None;
            }
            Some(relative.to_path_buf())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aura-natives-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_jar(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options = SimpleFileOptions::default();
        for (name, body) in entries {
            zip.start_file(*name, options).unwrap();
            zip.write_all(body).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn extracts_files_skipping_excluded_and_traversal_entries() {
        let dir = temp_dir("extract");
        let jar = dir.join("native.jar");
        write_jar(
            &jar,
            &[
                ("META-INF/MANIFEST.MF", b"manifest"),
                ("windows/x64/org/lwjgl/lwjgl.dll", b"dll-data"),
                ("../escape.txt", b"bad"),
                ("/absolute.txt", b"bad"),
                ("nested/dir/file.txt", b"ok"),
            ],
        );
        let dest = dir.join("out");
        let extracted = extract_natives(&jar, &dest, &["META-INF/".to_string()]).unwrap();
        assert_eq!(extracted, 2);
        assert_eq!(
            std::fs::read(dest.join("windows/x64/org/lwjgl/lwjgl.dll")).unwrap(),
            b"dll-data"
        );
        assert_eq!(std::fs::read(dest.join("nested/dir/file.txt")).unwrap(), b"ok");
        assert!(!dest.join("META-INF").exists());
        assert!(!dir.join("escape.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn list_extractable_filters_paths() {
        let entries = vec![
            "META-INF/MANIFEST.MF".to_string(),
            "a/b.dll".to_string(),
            "../evil".to_string(),
            "c\\d.txt".to_string(),
        ];
        let result = list_extractable(&entries, &["META-INF/".to_string()]);
        assert_eq!(
            result,
            vec![PathBuf::from("a/b.dll"), PathBuf::from("c/d.txt")]
        );
    }
}
