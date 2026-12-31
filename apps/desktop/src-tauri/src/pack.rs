use crate::{
    launcher::{pack_path, LauncherService},
    paths::AppPaths,
    state::AppState,
    store,
};
use aura_shared::{is_valid_client_file_path, ClientManifest, LaunchStatus};
use base64::Engine;
use serde_json::{json, Value};
use sha2::{Digest, Sha512};
use std::{
    collections::{HashSet, VecDeque},
    fs,
    io::{Read, Write},
    path::Path,
    sync::Arc,
    time::Duration,
};
use tauri::State;

type Res<T> = Result<T, String>;
const LIMIT: usize = 64 * 1024 * 1024;
const API: &str = "https://api.modrinth.com/v2";
const UA: &str = concat!("slavniynazzik/AuraLauncher/", env!("CARGO_PKG_VERSION"), " (https://github.com/slavniynazzik/AuraLauncher)");

pub fn valid(path: &str) -> bool {
    let Some((dir, name)) = path.split_once('/') else {
        return false;
    };
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    if matches!(stem.as_str(), "CON" | "PRN" | "NUL" | "AUX")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()))
    {
        return false;
    }
    match dir {
        "shaderpacks" => is_valid_client_file_path(&format!("resourcepacks/{name}")),
        "config" => name.rsplit_once('.').is_some_and(|(file, ext)| {
            matches!(ext, "json" | "toml" | "properties")
                && is_valid_client_file_path(&format!("mods/{file}.jar"))
        }),
        _ => is_valid_client_file_path(path),
    }
}
fn pref(p: &AppPaths) -> std::path::PathBuf {
    p.user_data.join("data/optional-files.json")
}
pub async fn choices(p: &AppPaths) -> Res<HashSet<String>> {
    match tokio::fs::read(pref(p)).await {
        Ok(bytes) => {
            serde_json::from_slice(&bytes).map_err(|_| "Не удалось прочитать выбор файлов".into())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(HashSet::new()),
        Err(e) => Err(e.to_string()),
    }
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or_default()
}
fn id(s: &str) -> Res<&str> {
    if !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
    {
        Ok(s)
    } else {
        Err("Некорректный идентификатор Modrinth".into())
    }
}
fn game(state: &AppState) -> String {
    state
        .server_snapshot()
        .server
        .map(|s| s.version)
        .unwrap_or_else(|| aura_shared::DEFAULT_SERVER_VERSION.into())
}
fn client() -> Res<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(UA)
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(90))
        .build()
        .map_err(|e| e.to_string())
}
async fn fetch(req: reqwest::RequestBuilder, max: usize) -> Res<Vec<u8>> {
    let mut r = req
        .send()
        .await
        .map_err(|_| "Modrinth недоступен. Проверьте подключение.")?;
    if r.status().as_u16() == 429 {
        return Err("Лимит Modrinth. Повторите через минуту.".into());
    }
    if !r.status().is_success() {
        return Err(format!("Modrinth · HTTP {}", r.status()));
    }
    let mut bytes = Vec::new();
    while let Some(c) = r.chunk().await.map_err(|_| "Загрузка Modrinth прервана")? {
        if bytes.len() + c.len() > max {
            return Err("Слишком большой файл Modrinth".into());
        }
        bytes.extend_from_slice(&c);
    }
    Ok(bytes)
}
async fn api(req: reqwest::RequestBuilder) -> Res<Value> {
    serde_json::from_slice(&fetch(req, 8 * 1024 * 1024).await?)
        .map_err(|_| "Неверный ответ Modrinth".into())
}
fn compatible(v: &Value, game: &str) -> bool {
    ["loaders", "game_versions"]
        .iter()
        .zip(["fabric", game])
        .all(|(k, x)| v[*k].as_array().is_some_and(|a| a.iter().any(|e| e == x)))
}
async fn plan(client: &reqwest::Client, project: &str, game: &str) -> Res<Vec<Value>> {
    let mut queue = VecDeque::from([(id(project)?.to_owned(), String::new())]);
    let mut files: Vec<Value> = Vec::new();
    let mut total = 0usize;
    while let Some((pid, pin)) = queue.pop_front() {
        if let Some(old) = files
            .iter()
            .find(|f| !pid.is_empty() && f["project"] == pid)
        {
            if !pin.is_empty() && old["version"] != pin {
                return Err("Конфликт версий зависимостей".into());
            }
            continue;
        }
        if files.len() >= 24 {
            return Err("Слишком много зависимостей".into());
        }
        let v = if pin.is_empty() {
            let list = api(client
                .get(format!("{API}/project/{}/version", id(&pid)?))
                .query(&[
                    ("loaders", json!(["fabric"]).to_string()),
                    ("game_versions", json!([game]).to_string()),
                ]))
            .await?;
            let vs = list.as_array().ok_or("Не удалось прочитать версии")?;
            vs.iter()
                .find(|v| v["version_type"] == "release" && compatible(v, game))
                .or_else(|| vs.iter().find(|v| compatible(v, game)))
                .cloned()
                .ok_or_else(|| format!("Для {pid} нет версии Fabric {game}"))?
        } else {
            api(client.get(format!("{API}/version/{}", id(&pin)?))).await?
        };
        if !compatible(&v, game) || (!pid.is_empty() && v["project_id"] != pid) {
            return Err("Зависимость несовместима с текущей версией игры".into());
        }
        if files.iter().any(|f| f["version"] == v["id"]) {
            continue;
        }
        let all = v["files"].as_array().ok_or("Нет файлов")?;
        let file = all
            .iter()
            .find(|f| f["primary"] == true)
            .or_else(|| all.first())
            .ok_or("Нет файла мода")?;
        let path = format!("mods/{}", text(file, "filename"));
        let url = text(file, "url");
        let size = file["size"].as_u64().unwrap_or(0) as usize;
        let hash = text(&file["hashes"], "sha512");
        total += size.min(LIMIT + 1);
        if !valid(&path)
            || !url.starts_with("https://cdn.modrinth.com/data/")
            || size == 0
            || size > LIMIT
            || total > 192 * 1024 * 1024
            || hash.len() != 128
        {
            return Err(format!("Неподдерживаемый файл или размер: {path}"));
        }
        files.push(json!({"path":path,"url":url,"sha512":hash,"size":size,"project":v["project_id"],"version":v["id"],"label":v["version_number"],"channel":v["version_type"]}));
        if let Some(deps) = v["dependencies"].as_array() {
            for dep in deps.iter().filter(|d| d["dependency_type"] == "required") {
                queue.push_back((
                    text(dep, "project_id").to_string(),
                    text(dep, "version_id").to_string(),
                ));
            }
        }
    }
    Ok(files)
}

#[tauri::command]
pub async fn modrinth(state: State<'_, Arc<AppState>>, payload: Value) -> Res<Value> {
    let game = game(&state);
    let c = client()?;
    if payload["action"] == "detail" {
        let project = id(text(&payload, "project"))?;
        return api(c.get(format!("{API}/project/{project}"))).await;
    }
    if payload["action"] == "plan" {
        return Ok(json!(plan(&c, text(&payload, "project"), &game).await?));
    }
    let mut facets = json!([
        ["project_type:mod"],
        ["categories:fabric"],
        [format!("versions:{game}")],
        ["client_side:required", "client_side:optional"]
    ]);
    let category = text(&payload, "category");
    if !category.is_empty() {
        facets
            .as_array_mut()
            .unwrap()
            .push(json!([format!("categories:{}", id(category)?)]));
    }
    let sort = match text(&payload, "sort") {
        "newest" => "newest",
        "updated" => "updated",
        "relevance" => "relevance",
        _ => "downloads",
    };
    let offset = payload["offset"].as_u64().unwrap_or(0).min(10000);
    let response = api(c.get(format!("{API}/search")).query(&[
        (
            "query",
            text(&payload, "query")
                .chars()
                .take(100)
                .collect::<String>(),
        ),
        ("facets", facets.to_string()),
        ("index", sort.into()),
        ("limit", "12".into()),
        ("offset", offset.to_string()),
    ]))
    .await?;
    Ok(response)
}

fn identity<R: Read + std::io::Seek>(r: R) -> Res<String> {
    let mut zip = zip::ZipArchive::new(r).map_err(|_| "Повреждённый архив")?;
    let mut s = String::new();
    zip.by_name("fabric.mod.json")
        .map_err(|_| "Нужен мод для Fabric")?
        .take(512 * 1024)
        .read_to_string(&mut s)
        .map_err(|_| "Не удалось прочитать описание мода")?;
    let info: Value = serde_json::from_str(&s).map_err(|_| "Некорректный fabric.mod.json")?;
    if info["environment"] == "server" {
        return Err("Этот мод предназначен только для сервера".into());
    }
    Ok(id(text(&info, "id"))?.to_owned())
}
fn files(root: &Path) -> Res<Vec<Value>> {
    let mut rows = Vec::new();
    for dir in ["mods", "resourcepacks", "shaderpacks"] {
        let probe = if dir == "mods" {
            "probe.jar"
        } else {
            "probe.zip"
        };
        let folder = pack_path(root, &format!("{dir}/{probe}"))?
            .parent()
            .unwrap()
            .to_path_buf();
        if !folder.exists() {
            continue;
        }
        for e in fs::read_dir(folder).map_err(|e| e.to_string())?.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let file = name.strip_suffix(".disabled").unwrap_or(&name);
            let path = format!("{dir}/{file}");
            if !valid(&path) || !e.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            pack_path(root, &path)?;
            rows.push(json!({"path":path,"enabled":name==file,"size":e.metadata().map(|m|m.len()).unwrap_or_default()}));
        }
    }
    Ok(rows)
}
fn write_new(path: &Path, data: &[u8]) -> Res<()> {
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    let tmp = path.with_extension(format!("{}.part", uuid::Uuid::new_v4()));
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    let result = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::hard_link(&tmp, path)
    })();
    let _ = fs::remove_file(tmp);
    result.map_err(|e| format!("Не удалось сохранить файл: {e}"))
}
fn protected(m: &ClientManifest, path: &str) -> bool {
    m.files.iter().any(|f| f.path.eq_ignore_ascii_case(path))
}
fn disabled(p: &Path) -> std::path::PathBuf {
    p.with_file_name(format!(
        "{}.disabled",
        p.file_name().unwrap().to_string_lossy()
    ))
}
fn same(p: &Path, sha: &str) -> bool {
    fs::metadata(p).is_ok_and(|m| m.len() <= LIMIT as u64)
        && fs::read(p).is_ok_and(|data| hex::encode(Sha512::digest(&data)) == sha)
}
async fn install(
    root: &Path,
    m: &ClientManifest,
    items: Vec<Value>,
    client: &reqwest::Client,
    local: Option<Vec<u8>>,
) -> Res<usize> {
    let mut existing = HashSet::new();
    for row in files(root)? {
        let path = text(&row, "path");
        if path.starts_with("mods/") && row["enabled"] == true {
            if let Ok(f) = fs::File::open(pack_path(root, path)?) {
                if let Ok(mid) = identity(f) {
                    existing.insert(mid);
                }
            }
        }
    }
    let mut pending = Vec::new();
    for item in &items {
        let path = text(item, "path");
        if path.starts_with("config/") {
            return Err("Настройки устанавливает только сервер".into());
        }
        let dest = pack_path(root, path)?;
        if local.is_none() && same(&dest, text(item, "sha512")) {
            continue;
        }
        if protected(m, path) || dest.exists() || disabled(&dest).exists() {
            return Err(format!(
                "Файл {path} уже есть в сборке. Проверьте его версию и состояние."
            ));
        }
        let data = if let Some(bytes) = local.as_ref() {
            bytes.clone()
        } else {
            let size = item["size"].as_u64().unwrap_or_default() as usize;
            let data = fetch(client.get(text(item, "url")), size).await?;
            if data.len() != size || hex::encode(Sha512::digest(&data)) != text(item, "sha512") {
                return Err("Контрольная сумма Modrinth не совпала".into());
            }
            data
        };
        if path.starts_with("mods/") {
            let mid = identity(std::io::Cursor::new(&data))?;
            if !existing.insert(mid.clone()) {
                return Err(format!(
                    "Мод {mid} уже установлен в другой версии. Проверьте сборку."
                ));
            }
        } else {
            let mut archive = zip::ZipArchive::new(std::io::Cursor::new(&data))
                .map_err(|_| "Не удалось открыть ZIP")?;
            if archive.is_empty()
                || (path.starts_with("resourcepacks/") && archive.by_name("pack.mcmeta").is_err())
            {
                return Err("В ZIP нет ресурспака с pack.mcmeta".into());
            }
        }
        pending.push((dest, data));
    }
    let mut added = Vec::new();
    for (path, data) in pending {
        if let Err(e) = write_new(&path, &data) {
            for p in added {
                let _ = fs::remove_file(p);
            }
            return Err(e);
        }
        added.push(path);
    }
    Ok(added.len())
}

#[tauri::command]
pub async fn pack_action(
    state: State<'_, Arc<AppState>>,
    launcher: State<'_, Arc<LauncherService>>,
    payload: Value,
) -> Res<Value> {
    let _guard = launcher
        .pack_lock
        .try_lock()
        .map_err(|_| "Дождитесь завершения операции")?;
    let action = text(&payload, "action");
    if action != "list"
        && !matches!(
            launcher.get_state().status,
            LaunchStatus::Idle | LaunchStatus::Error
        )
    {
        return Err("Сначала закройте Minecraft или дождитесь загрузки".into());
    }
    let session = state.ensure_session_fresh().await?;
    let backend = state.backend();
    let manifest = match backend.get_client_manifest(&session.access_token).await {
        Err(e) if e.status == 401 => {
            let renewed = state.refresh_session(Some(&session.access_token)).await?;
            backend.get_client_manifest(&renewed.access_token).await
        }
        other => other,
    }
    .map_err(|e| e.message)?;
    let root = &state.paths.instance_dir;
    let mut selected = choices(&state.paths).await?;
    let path = text(&payload, "path");
    let mut added = 0;
    match action {
        "list" => {}
        "optional" => {
            if !manifest.files.iter().any(|f| f.path == path && f.optional) {
                return Err("Нет такой опции".into());
            }
            if payload["enabled"] == true {
                if pack_path(root, path)?.exists() && !selected.contains(path) {
                    return Err("Сначала переименуйте одноимённый личный файл".into());
                }
                selected.insert(path.to_owned());
            } else {
                selected.remove(path);
            }
            store::write_json_atomic(&pref(&state.paths), &selected)
                .await
                .map_err(|e| e.to_string())?;
            drop(_guard);
            launcher.start(true).await?;
            return Ok(json!({"sync":true}));
        }
        "toggle" | "remove" => {
            if protected(&manifest, path) || path.starts_with("config/") {
                return Err("Серверный файл защищён".into());
            }
            let dest = pack_path(root, path)?;
            let off = disabled(&dest);
            let (src, to) = if payload["enabled"] == true {
                (&dest, &off)
            } else {
                (&off, &dest)
            };
            if !fs::symlink_metadata(src).is_ok_and(|m| m.is_file()) {
                return Err("Файл изменился. Обновите список.".into());
            }
            if action == "remove" {
                let trash = root.join(".aura-removed");
                if trash.is_symlink() {
                    return Err("Недопустимый каталог".into());
                }
                fs::create_dir_all(&trash).map_err(|e| e.to_string())?;
                fs::rename(
                    src,
                    trash.join(format!(
                        "{}-{}",
                        uuid::Uuid::new_v4(),
                        dest.file_name().unwrap().to_string_lossy()
                    )),
                )
                .map_err(|e| e.to_string())?;
            } else {
                if to.exists() {
                    return Err("Уже есть одноимённый файл".into());
                }
                fs::rename(src, to).map_err(|e| e.to_string())?;
            }
        }
        "import" => {
            let raw = text(&payload, "content");
            if raw.len() > 90_000_000 {
                return Err("Файл слишком большой".into());
            }
            let data = base64::engine::general_purpose::STANDARD
                .decode(raw)
                .map_err(|_| "Неверное содержимое файла")?;
            if data.len() > LIMIT {
                return Err("Максимум 64 МБ".into());
            }
            added = install(
                root,
                &manifest,
                vec![json!({"path":path})],
                &client()?,
                Some(data),
            )
            .await?;
        }
        "install" => {
            let c = client()?;
            let items = plan(&c, text(&payload, "project"), &game(&state)).await?;
            if payload["plan"] != json!(items) {
                return Err("Список файлов изменился. Откройте карточку заново.".into());
            }
            added = install(root, &manifest, items, &c, None).await?;
        }
        _ => return Err("Неизвестная операция".into()),
    }
    Ok(json!({"files":files(root)?,"server":manifest.files,"selected":selected,"added":added}))
}

#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn only_pack_locations() {
  for path in ["mods/A.jar","shaderpacks/Test.zip","resourcepacks/a.zip","config/a.json"] {assert!(valid(path));}
  for path in ["mods/../test.jar","mods/CON.jar","config/x.exe","config/../../x.json","shaderpacks/a.jar","server.properties"] {assert!(!valid(path));}
 }
 #[tokio::test]
 #[ignore="Uses Modrinth network API"]
 async fn modrinth_live() {
  let c=client().unwrap();
  let items=plan(&c,"AANobbMI","26.3").await.unwrap();
  assert!(!items.is_empty());
  let root=std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
  let m=ClientManifest{version:String::new(),files:Vec::new()};
  assert!(install(&root,&m,items.clone(),&c,None).await.unwrap()>0);
  assert_eq!(install(&root,&m,items,&c,None).await.unwrap(),0);
  fs::remove_dir_all(root).unwrap();
 }
}
