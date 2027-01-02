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
const UA: &str = concat!(
    "slavniynazzik/AuraLauncher/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/slavniynazzik/AuraLauncher)"
);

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
fn kind(v: &Value) -> &'static str {
    match text(v, "kind") {
        "resourcepack" => "resourcepack",
        "shader" => "shader",
        _ => "mod",
    }
}
fn matches_game(v: &Value, game: &str, k: &str) -> bool {
    let has = |key: &str, x: &str| v[key].as_array().is_some_and(|a| a.iter().any(|e| e == x));
    has("game_versions", game)
        && match k {
            "shader" => has("loaders", "iris"),
            "resourcepack" => has("loaders", "minecraft") || has("loaders", "vanilla"),
            _ => has("loaders", "fabric"),
        }
}
async fn versions(c: &reqwest::Client, p: &str, g: &str, k: &str) -> Res<Vec<Value>> {
    let mut req = c
        .get(format!("{API}/project/{}/version", id(p)?))
        .query(&[("game_versions", json!([g]).to_string())]);
    if k == "mod" {
        req = req.query(&[("loaders", "[\"fabric\"]")]);
    }
    let list = api(req).await?;
    let mut out: Vec<_> = list
        .as_array()
        .ok_or("Нет версий")?
        .iter()
        .filter(|v| matches_game(v, g, k))
        .cloned()
        .collect();
    out.sort_by(|a, b| text(b, "date_published").cmp(text(a, "date_published")));
    Ok(out)
}
async fn plan(
    client: &reqwest::Client,
    project: &str,
    game: &str,
    kind: &str,
    version: &str,
) -> Res<Vec<Value>> {
    let mut queue = VecDeque::from([(id(project)?.to_owned(), version.to_string())]);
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
        let k = if files.is_empty() { kind } else { "mod" };
        let v = if pin.is_empty() {
            let vs = versions(client, &pid, game, k).await?;
            vs.iter()
                .find(|v| v["version_type"] == "release")
                .or_else(|| vs.first())
                .cloned()
                .ok_or_else(|| format!("Нет совместимой версии {pid} для {game}"))?
        } else {
            api(client.get(format!("{API}/version/{}", id(&pin)?))).await?
        };
        if !matches_game(&v, game, k) || (!pid.is_empty() && v["project_id"] != pid) {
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
        let dir = match k {
            "shader" => "shaderpacks",
            "resourcepack" => "resourcepacks",
            _ => "mods",
        };
        let path = format!("{dir}/{}", text(file, "filename"));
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
        files.push(json!({"path":path,"kind":k,"url":url,"sha1":file["hashes"]["sha1"],"sha512":hash,"size":size,"project":v["project_id"],"version":v["id"],"label":v["version_number"],"channel":v["version_type"]}));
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
    let k = kind(&payload);
    match text(&payload, "action") {
        "library" => {
            let session = state.ensure_session_fresh().await?;
            let backend = state.backend();
            let input = &payload["input"];
            let res = backend.library(&session.access_token, input).await;
            return match res {
                Err(e) if e.status == 401 => {
                    let renewed = state.refresh_session(Some(&session.access_token)).await?;
                    backend.library(&renewed.access_token, input).await
                }
                other => other,
            }
            .map_err(|e| e.message);
        }
        "versions" => {
            return Ok(json!(
                versions(&c, text(&payload, "project"), &game, k).await?
            ))
        }
        "favorites" => {
            let ids = payload["ids"]
                .as_array()
                .ok_or("Нет проектов")?
                .iter()
                .take(100)
                .map(|p| id(p.as_str().unwrap_or_default()))
                .collect::<Res<Vec<_>>>()?;
            return api(c
                .get(format!("{API}/projects"))
                .query(&[("ids", json!(ids).to_string())]))
            .await;
        }
        "image" => {
            let u = text(&payload, "url");
            if !u.starts_with("https://cdn.modrinth.com/") {
                return Err("Адрес изображения".into());
            }
            let dir = state.paths.user_data.join("cache/modrinth");
            let dest = dir.join(hex::encode(Sha512::digest(u.as_bytes())));
            let bytes = if dest.metadata().is_ok_and(|m| {
                m.len() <= 6_291_456
                    && m.modified()
                        .ok()
                        .and_then(|d| d.elapsed().ok())
                        .is_some_and(|t| t.as_secs() < 604800)
            }) {
                tokio::fs::read(dest).await.map_err(|e| e.to_string())?
            } else {
                let b = fetch(c.get(u), 6_291_456).await?;
                if !dir.is_symlink() {
                    let _ = fs::create_dir_all(&dir);
                    if let Ok(entries) = fs::read_dir(&dir) {
                        let mut all: Vec<_> = entries
                            .flatten()
                            .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
                            .collect();
                        all.sort_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
                        let mut used = b.len() as u64;
                        for e in all.iter().rev() {
                            used += e.metadata().map_or(0, |m| m.len());
                            if used > 128 * 1024 * 1024 || e.path() == dest {
                                let _ = fs::remove_file(e.path());
                            }
                        }
                    }
                    let _ = write_new(&dest, &b);
                }
                b
            };
            let mime = if bytes.starts_with(b"\x89PNG") {
                "png"
            } else if bytes.starts_with(b"\xff\xd8") {
                "jpeg"
            } else if bytes.starts_with(b"GIF8") {
                "gif"
            } else if bytes.starts_with(b"RIFF") {
                "webp"
            } else {
                return Err("Формат".into());
            };
            return Ok(json!(format!(
                "data:image/{mime};base64,{}",
                base64::engine::general_purpose::STANDARD.encode(bytes)
            )));
        }
        _ => {}
    }
    if payload["action"] == "detail" {
        let project = id(text(&payload, "project"))?;
        return api(c.get(format!("{API}/project/{project}"))).await;
    }
    if payload["action"] == "plan" {
        return Ok(json!(
            plan(
                &c,
                text(&payload, "project"),
                &game,
                k,
                text(&payload, "version")
            )
            .await?
        ));
    }
    let mut facets = json!([
        ["project_type:mod"],
        ["categories:fabric"],
        [format!("versions:{game}")],
        ["client_side:required", "client_side:optional"]
    ]);
    if k != "mod" {
        facets = json!([[format!("project_type:{k}")], [format!("versions:{game}")]]);
        if k == "shader" {
            facets
                .as_array_mut()
                .unwrap()
                .push(json!(["categories:iris"]));
        }
    }
    if payload["open"] == true {
        facets
            .as_array_mut()
            .unwrap()
            .push(json!(["open_source:true"]));
    }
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
fn pack_type(path: &str) -> &'static str {
    if path.starts_with("shaderpacks/") {
        "shader"
    } else if path.starts_with("resourcepacks/") {
        "resourcepack"
    } else {
        "mod"
    }
}
fn metadata(path: &Path) -> Option<Value> {
    let mut jar = zip::ZipArchive::new(fs::File::open(path).ok()?).ok()?;
    let mut s = String::new();
    jar.by_name("fabric.mod.json")
        .ok()?
        .take(512 * 1024)
        .read_to_string(&mut s)
        .ok()?;
    let v: Value = serde_json::from_str(&s).ok()?;
    Some(
        json!({"id":v["id"],"version":v["version"],"depends":v["depends"],"breaks":v["breaks"],"conflicts":v["conflicts"],"environment":v["environment"],"provides":v["provides"]}),
    )
}
pub(crate) fn fingerprint(p: &Path) -> String {
    use sha1::Sha1;
    let Ok(mut f) = fs::File::open(p) else {
        return String::new();
    };
    let mut h = Sha1::new();
    if std::io::copy(&mut f, &mut h).is_err() {
        return String::new();
    }
    hex::encode(h.finalize())
}
fn history(root: &Path, path: &str) -> Res<std::path::PathBuf> {
    let dir = root.join(".aura-previous");
    if dir.is_symlink() {
        return Err("Недопустимый каталог версий".into());
    }
    Ok(dir.join(hex::encode(Sha512::digest(path.as_bytes()))))
}
fn previous(root: &Path, path: &str) -> Option<(String, std::path::PathBuf)> {
    let dir = history(root, path).ok()?;
    if dir.is_symlink() {
        return None;
    }
    let mut entries = fs::read_dir(dir).ok()?;
    let e = entries.next()?.ok()?;
    if entries.next().is_some() || !e.file_type().ok()?.is_file() {
        return None;
    }
    let old = format!("{}/{}", path.split_once('/')?.0, e.file_name().to_str()?);
    if !valid(&old) {
        return None;
    }
    Some((old, e.path()))
}
async fn audit(root: &Path, m: &ClientManifest, c: &reqwest::Client, game: &str) -> Res<Value> {
    let rows = files(root)?;
    let mut out = serde_json::Map::new();
    for k in ["mod", "shader", "resourcepack"] {
        let entries: Vec<_> = rows
            .iter()
            .filter(|r| pack_type(text(r, "path")) == k && !text(r, "sha1").is_empty())
            .collect();
        for batch in entries.chunks(60) {
            let hashes: Vec<_> = batch.iter().map(|r| text(r, "sha1")).collect();
            let current = api(c
                .post(format!("{API}/version_files"))
                .json(&json!({"hashes":hashes,"algorithm":"sha1"})))
            .await?;
            let loaders = match k {
                "shader" => vec!["iris"],
                "mod" => vec!["fabric"],
                _ => vec!["minecraft", "vanilla"],
            };
            let updates=api(c.post(format!("{API}/version_files/update")).json(&json!({"hashes":hashes,"algorithm":"sha1","loaders":loaders,"game_versions":[game],"version_types":["release"]}))).await?;
            for r in batch {
                let h = text(r, "sha1");
                let v = &current[h];
                let next = &updates[h];
                if !v["project_id"].is_string() {
                    continue;
                }
                let path = text(r, "path");
                let offer = next["id"].is_string()
                    && next["project_id"] == v["project_id"]
                    && next["id"] != v["id"]
                    && text(next, "date_published") > text(v, "date_published")
                    && matches_game(next, game, k);
                out.insert(path.to_string(),json!({"hash":h,"project":v["project_id"],"label":v["version_number"],"id":v["id"],"compatible":matches_game(v,game,k),"dependencies":v["dependencies"],"managed":protected(m,path),"next":if offer{next["id"].clone()}else{Value::Null},"newLabel":next["version_number"]}));
            }
        }
    }
    Ok(json!(out))
}
fn stash(root: &Path, from: &Path, new_path: &str) -> Res<std::path::PathBuf> {
    let dir = history(root, new_path)?;
    fs::create_dir_all(dir.parent().unwrap()).map_err(|e| e.to_string())?;
    if dir.is_symlink() {
        return Err("Недопустимый путь".into());
    }
    if dir.exists() {
        let to = dir.with_file_name(uuid::Uuid::new_v4().to_string());
        fs::rename(&dir, to).map_err(|e| e.to_string())?;
    }
    fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let target = dir.join(from.file_name().ok_or("Нет имени файла")?);
    fs::rename(from, &target).map_err(|e| e.to_string())?;
    Ok(target)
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
            let sha1 = fingerprint(&e.path());
            let meta = if dir == "mods" {
                metadata(&e.path())
            } else {
                None
            };
            let previous = previous(root, &path).map(|p| p.0);
            rows.push(json!({"path":path,"sha1":sha1,"meta":meta,"previous":previous,"enabled":name==file,"size":e.metadata().map(|m|m.len()).unwrap_or_default()}));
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

// Snapshots reference immutable copies. Never follow a user-created link into another directory.
type Index = std::collections::BTreeMap<String, String>;
#[derive(serde::Serialize, serde::Deserialize)]
struct Change {
    before: Index,
    after: Index,
    selected: HashSet<String>,
    current: HashSet<String>,
    version: String,
}
fn directory(root: &Path, name: &str) -> Res<std::path::PathBuf> {
    let p = root.join(name);
    fs::create_dir_all(&p).map_err(|e| e.to_string())?;
    let m = fs::symlink_metadata(&p).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {
            return Err("Ссылка в папке копий".into());
        }
    }
    if !m.is_dir() {
        return Err("Папка копий недоступна".into());
    }
    Ok(p)
}
fn local_path(root: &Path, name: &str) -> Res<std::path::PathBuf> {
    let path = name.strip_suffix(".disabled").unwrap_or(name);
    if !valid(path) || path.starts_with("config/") {
        return Err("Недопустимый путь восстановления".into());
    }
    let p = pack_path(root, path)?;
    Ok(if name == path { p } else { disabled(&p) })
}
fn snapshot(root: &Path, m: &ClientManifest, copy: Option<&Path>, manual: bool) -> Res<Index> {
    let mut result = Index::new();
    for row in files(root)? {
        let path = text(&row, "path");
        if protected(m, path) || (manual && !path.starts_with("mods/")) {
            continue;
        }
        let name = if row["enabled"] == true {
            path.to_owned()
        } else {
            format!("{path}.disabled")
        };
        let hash = text(&row, "sha1");
        if hash.len() != 40 {
            return Err(format!("Не удалось прочитать {path}"));
        }
        if let Some(folder) = copy {
            let target = folder.join(if manual {
                name.trim_start_matches("mods/")
            } else {
                hash
            });
            if !target.exists() {
                let src = local_path(root, &name)?;
                let mut out = fs::File::create_new(&target).map_err(|e| e.to_string())?;
                std::io::copy(
                    &mut fs::File::open(src).map_err(|e| e.to_string())?,
                    &mut out,
                )
                .map_err(|e| e.to_string())?;
                out.sync_all().map_err(|e| e.to_string())?;
            }
            if !fs::symlink_metadata(&target).is_ok_and(|m| m.is_file())
                || fingerprint(&target) != hash
            {
                return Err("Не удалось проверить резервную копию".into());
            }
        }
        result.insert(name, hash.into());
    }
    Ok(result)
}
async fn undo(paths: &AppPaths, m: &ClientManifest, selected: &HashSet<String>) -> Res<bool> {
    let base = directory(&paths.user_data, "recovery")?;
    let file = base.join("last.json");
    let change = store::read_json::<Change>(&file)
        .await
        .ok_or("Нет сохранённых изменений")?;
    let root = &paths.instance_dir;
    if change.version != m.version
        || &change.current != selected
        || snapshot(root, m, None, false)? != change.after
    {
        return Err("Файлы или манифест изменились после операции. Откат отменён.".into());
    }
    let blobs = directory(&base, "objects")?;
    let mut restore = Vec::new();
    for (name, hash) in &change.before {
        if change.after.get(name) == Some(hash) {
            continue;
        }
        let p = local_path(root, name)?;
        if protected(m, name.trim_end_matches(".disabled"))
            || hash.len() != 40
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err("Запрещённый путь".into());
        }
        let src = blobs.join(hash);
        if !fs::symlink_metadata(&src).is_ok_and(|m| m.is_file()) || fingerprint(&src) != *hash {
            return Err("Копия повреждена".into());
        }
        restore.push((src, p));
    }
    let save = directory(root, &format!(".aura-undo-{}", uuid::Uuid::new_v4()))?;
    let mut moved = Vec::new();
    let mut created = Vec::new();
    let result: Res<()> = async {
        for (name, hash) in &change.after {
            if change.before.get(name) == Some(hash) {
                continue;
            }
            let src = local_path(root, name)?;
            let target = save.join(name.replace('/', "_"));
            fs::rename(&src, &target).map_err(|e| e.to_string())?;
            moved.push((src, target));
        }
        for (src, p) in restore {
            write_new(&p, &fs::read(src).map_err(|e| e.to_string())?)?;
            created.push(p);
        }
        store::write_json_atomic(&pref(paths), &change.selected)
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    .await;
    if let Err(e) = result {
        for p in created {
            let _ = fs::remove_file(p);
        }
        for (src, target) in moved {
            let _ = fs::rename(target, src);
        }
        return Err(e);
    }
    let _ = fs::remove_file(file);
    Ok(change.selected != change.current)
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
    if crate::updates::restarting() { return Err("Лаунчер перезапускается".into()); }
    let action = text(&payload, "action");
    if action != "list"
        && !matches!(
            launcher.get_state().status,
            LaunchStatus::Idle | LaunchStatus::Error
        )
    {
        return Err("Сначала закройте Minecraft или дождитесь загрузки".into());
    }
    if let Some(mode) = ["safe", "repair", "fabric", "check", "server"]
        .into_iter()
        .find(|m| *m == action)
    {
        drop(_guard);
        launcher.start_mode(mode).await?;
        return Ok(json!({"started":true}));
    }
    if action == "backup" {
        let dir = directory(&state.paths.user_data, "backups")?;
        let location = directory(&dir, &format!("mods-{}", crate::state::now_ms()))?;
        let applied = store::read_json::<Value>(&state.paths.applied_manifest_file)
            .await
            .unwrap_or_default();
        let server: HashSet<String> = applied["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_ascii_lowercase))
            .collect();
        let mut count = 0;
        for row in files(&state.paths.instance_dir)? {
            let path = text(&row, "path");
            if !path.starts_with("mods/") || server.contains(&path.to_ascii_lowercase()) {
                continue;
            }
            let name = if row["enabled"] == true {
                path.to_string()
            } else {
                format!("{path}.disabled")
            };
            let src = local_path(&state.paths.instance_dir, &name)?;
            let target = location.join(name.trim_start_matches("mods/"));
            fs::copy(src, &target).map_err(|e| e.to_string())?;
            if text(&row, "sha1").is_empty() || fingerprint(&target) != text(&row, "sha1") {
                return Err("Проверка резервной копии не пройдена".into());
            }
            count += 1;
        }
        return Ok(json!({"location":location,"count":count}));
    }
    if action == "report" {
        // Export only fixed fields. Logs may contain credentials, usernames and private URLs.
        let dir = directory(&state.paths.user_data, "reports")?;
        let file = dir.join(format!("diagnostic-{}.json", crate::state::now_ms()));
        let category = match text(&payload, "category") {
            v @ ("missing" | "version" | "conflict" | "memory" | "java" | "files" | "gpu"
            | "network") => v,
            _ => "unknown",
        };
        let installed = files(&state.paths.instance_dir).unwrap_or_default();
        let mods = installed
            .iter()
            .filter(|v| text(v, "path").starts_with("mods/"))
            .collect::<Vec<_>>();
        let report = json!({"enabledMods":mods.iter().filter(|v|v["enabled"]==true).count(),
          "disabledMods":mods.iter().filter(|v|v["enabled"]==false).count(),
          "missingFabricMetadata":mods.iter().filter(|v|v["meta"].is_null()).count(),"launcher":env!("CARGO_PKG_VERSION"),"platform":std::env::consts::OS,
          "architecture":std::env::consts::ARCH,"memoryMb":state.settings().memory_mb,
          "category":category,"logLines":launcher.get_logs().len(),"status":launcher.get_state().status,
          "personalJava":!state.settings().java_path.trim().is_empty()});
        store::write_json_atomic(&file, &report)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(json!({"location":file}));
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
    if action == "undo" {
        if payload["confirmed"] != true {
            return Err("Нужно подтверждение отката".into());
        }
        let sync = undo(&state.paths, &manifest, &selected).await?;
        drop(_guard);
        if sync {
            launcher.start(true).await?;
        }
        return Ok(json!({"started":sync}));
    }
    let before = if matches!(
        action,
        "install" | "import" | "toggle" | "remove" | "update" | "rollback" | "optional" | "choose"
    ) {
        let base = directory(&state.paths.user_data, "recovery")?;
        let blobs = directory(&base, "objects")?;
        Some((
            base,
            snapshot(root, &manifest, Some(&blobs), false)?,
            selected.clone(),
        ))
    } else {
        None
    };
    let mut added = 0;
    match action {
        "audit" => return audit(root, &manifest, &client()?, &game(&state)).await,
        "rollback" => {
            let (old, backup) = previous(root, path).ok_or("Нет предыдущей версии")?;
            if protected(&manifest, path) || protected(&manifest, &old) {
                return Err("Серверный файл защищён".into());
            }
            let src = pack_path(root, path)?;
            let dest = pack_path(root, &old)?;
            if !src.is_file()
                || fingerprint(&src) != text(&payload, "sha1")
                || (dest != src && dest.exists())
                || disabled(&dest).exists()
            {
                return Err("Версия изменилась или имя занято".into());
            }
            let saved = src.with_file_name(format!("{}.rollback", uuid::Uuid::new_v4()));
            fs::rename(&src, &saved).map_err(|e| e.to_string())?;
            if let Err(e) = fs::rename(&backup, &dest) {
                fs::rename(&saved, &src).map_err(|e| e.to_string())?;
                return Err(e.to_string());
            }
            let _ = fs::remove_file(saved);
        }
        "update" => {
            let c = client()?;
            let src = pack_path(root, path)?;
            if protected(&manifest, path)
                || path.starts_with("config/")
                || !src.is_file()
                || fingerprint(&src) != text(&payload, "sha1")
            {
                return Err("Файл защищён или изменился".into());
            }
            let v = api(c.get(format!(
                "{API}/version_file/{}?algorithm=sha1",
                fingerprint(&src)
            )))
            .await?;
            let pin = id(text(&payload, "version"))?;
            let items = plan(
                &c,
                text(&v, "project_id"),
                &game(&state),
                pack_type(path),
                pin,
            )
            .await?;
            let new = text(&items[0], "path").to_owned();
            if protected(&manifest, &new) {
                return Err("Сервер управляет этой версией".into());
            }
            let dest = pack_path(root, &new)?;
            if src != dest && dest.exists() {
                return Err("Эта версия уже есть".into());
            }
            // Keep the installed version in place while resolving and downloading.
            let mut verified = Vec::new();
            for item in &items {
                let p = pack_path(root, text(item, "path"))?;
                if p != src && same(&p, text(item, "sha512")) {
                    continue;
                }
                let b = fetch(
                    c.get(text(item, "url")),
                    item["size"].as_u64().unwrap_or_default() as usize,
                )
                .await?;
                if hex::encode(Sha512::digest(&b)) != text(item, "sha512") {
                    return Err("Ошибка проверки загрузки".into());
                }
                verified.push((item.clone(), b));
            }
            if fingerprint(&src) != text(&payload, "sha1") {
                return Err("Файл был изменён".into());
            }
            let backup = stash(root, &src, &new)?;
            let mut written = Vec::new();
            for (item, b) in verified {
                let p = text(&item, "path").to_owned();
                match install(root, &manifest, vec![item], &c, Some(b)).await {
                    Ok(n) => {
                        added += n;
                        if n > 0 {
                            written.push(p);
                        }
                    }
                    Err(e) => {
                        for name in written {
                            if let Ok(p) = pack_path(root, &name) {
                                let _ = fs::remove_file(p);
                            }
                        }
                        fs::rename(backup, src).map_err(|err| format!("{e}: {err}"))?;
                        return Err(e);
                    }
                }
            }
        }
        "choose" => {
            let paths = payload["paths"].as_array().ok_or("Нет выбора")?;
            for v in paths {
                let p = v.as_str().ok_or("Путь")?;
                if !manifest.files.iter().any(|f| f.optional && f.path == p) {
                    return Err("Список изменился".into());
                }
                if !selected.contains(p) && pack_path(root, p)?.exists() {
                    return Err(format!("Личный файл уже существует: {p}"));
                }
                selected.insert(p.to_owned());
            }
            store::write_json_atomic(&pref(&state.paths), &selected)
                .await
                .map_err(|e| e.to_string())?;
        }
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
            if let Some(expected) = payload["expectedId"].as_str() {
                if metadata(src).as_ref().and_then(|v| v["id"].as_str()) != Some(expected) {
                    return Err("Мод изменился после сбоя. Проверьте сборку.".into());
                }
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
            let items = plan(
                &c,
                text(&payload, "project"),
                &game(&state),
                kind(&payload),
                text(&payload, "version"),
            )
            .await?;
            if payload["plan"] != json!(items) {
                return Err("Список файлов изменился. Откройте карточку заново.".into());
            }
            added = install(root, &manifest, items, &c, None).await?;
        }
        _ => return Err("Неизвестная операция".into()),
    }
    if let Some((base, before, previous)) = before {
        let after = snapshot(root, &manifest, None, false)?;
        if before != after || previous != selected {
            let record = Change {
                before,
                after,
                selected: previous,
                current: selected.clone(),
                version: manifest.version.clone(),
            };
            store::write_json_atomic(&base.join("last.json"), &record)
                .await
                .map_err(|e| e.to_string())?;
        }
    }
    if action == "optional" {
        drop(_guard);
        launcher.start(true).await?;
        return Ok(json!({"sync":true}));
    }
    Ok(json!({"files":files(root)?,"server":manifest.files,"selected":selected,"added":added}))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn undo_preserves_worlds_settings_and_external_changes() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let paths = crate::paths::get_paths_in(root.clone(), root.clone());
        let game = &paths.instance_dir;
        for folder in ["mods", "screenshots", "saves/world", "config"] {
            fs::create_dir_all(game.join(folder)).unwrap();
        }
        let keep = [
            "scores.txt",
            "saves/world/level.dat",
            "screenshots/a.png",
            "config/settings.json",
            "options.txt",
        ];
        for file in keep {
            fs::write(game.join(file), b"player").unwrap();
        }
        let local = game.join("mods/test.jar");
        let off = disabled(&local);
        fs::write(&local, b"original").unwrap();
        let m = ClientManifest {
            version: "test".into(),
            files: Vec::new(),
        };
        let base = directory(&paths.user_data, "recovery").unwrap();
        let blobs = directory(&base, "objects").unwrap();
        let before = snapshot(game, &m, Some(&blobs), false).unwrap();
        fs::rename(&local, &off).unwrap();
        let after = snapshot(game, &m, None, false).unwrap();
        let action = Change {
            before,
            after,
            selected: HashSet::new(),
            current: HashSet::new(),
            version: m.version.clone(),
        };
        store::write_json_atomic(&base.join("last.json"), &action)
            .await
            .unwrap();
        fs::write(&off, b"manual").unwrap();
        assert!(undo(&paths, &m, &HashSet::new()).await.is_err());
        assert_eq!(fs::read(&off).unwrap(), b"manual");
        fs::write(&off, b"original").unwrap();
        let manual = directory(&base, "test-copy").unwrap();
        snapshot(game, &m, Some(&manual), true).unwrap();
        assert_eq!(
            fs::read(manual.join("test.jar.disabled")).unwrap(),
            b"original"
        );
        assert!(!undo(&paths, &m, &HashSet::new()).await.unwrap());
        assert_eq!(fs::read(local).unwrap(), b"original");
        assert!(!off.exists());
        for file in keep {
            assert_eq!(fs::read(game.join(file)).unwrap(), b"player");
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn versions_match_game_and_loader() {
        let v = json!({"game_versions":["26.3"],"loaders":["fabric"]});
        assert!(matches_game(&v, "26.3", "mod"));
        assert!(!matches_game(&v, "26.2", "mod"));
        assert!(!matches_game(&v, "26.3", "shader"));
        assert!(matches_game(
            &json!({"game_versions":["26.3"],"loaders":["iris"]}),
            "26.3",
            "shader"
        ));
        assert!(matches_game(
            &json!({"game_versions":["26.3"],"loaders":["minecraft"]}),
            "26.3",
            "resourcepack"
        ));
    }
    #[test]
    fn backup_follows_new_filename() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(root.join("mods")).unwrap();
        let file = root.join("mods/old.jar");
        fs::write(&file, b"abc").unwrap();
        let saved = stash(&root, &file, "mods/new.jar").unwrap();
        assert_eq!(
            fingerprint(&saved),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            previous(&root, "mods/new.jar"),
            Some(("mods/old.jar".into(), saved))
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn only_pack_locations() {
        for path in [
            "mods/A.jar",
            "shaderpacks/Test.zip",
            "resourcepacks/a.zip",
            "config/a.json",
        ] {
            assert!(valid(path));
        }
        for path in [
            "mods/../test.jar",
            "mods/CON.jar",
            "config/x.exe",
            "config/../../x.json",
            "shaderpacks/a.jar",
            "server.properties",
        ] {
            assert!(!valid(path));
        }
    }
    #[tokio::test]
    #[ignore = "Uses Modrinth network API"]
    async fn modrinth_live() {
        let c = client().unwrap();
        let items = plan(&c, "AANobbMI", "26.3", "mod", "").await.unwrap();
        assert!(!items.is_empty());
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let m = ClientManifest {
            version: String::new(),
            files: Vec::new(),
        };
        assert!(install(&root, &m, items.clone(), &c, None).await.unwrap() > 0);
        assert_eq!(install(&root, &m, items, &c, None).await.unwrap(), 0);
        fs::remove_dir_all(root).unwrap();
    }
}
