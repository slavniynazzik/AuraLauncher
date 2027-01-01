use std::time::Duration;

use async_trait::async_trait;
use aura_shared::{
    BackendApi, BackendError, BackendMode, ClientManifest, LauncherConfig, NewClientFile,
    NewsItem, Profile, ProfilePatch, RegisterInput, ServerInfo, ServerStats, Session, SkinModel,
    UserRole, Whitelist,
};
use base64::Engine as _;
use reqwest::header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE};
use reqwest::Method;
use serde::de::DeserializeOwned;
use serde_json::{json, Map, Value};

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// HTTP client for the AuraCraft backend. The contract lives in the repository
/// (see README): auth, server info, news, client manifest and launcher config.
pub struct HttpBackendApi {
    base_url: String,
    client: Option<reqwest::Client>,
}

impl HttpBackendApi {
    pub fn new(base_url: &str) -> Self {
        let mut builder = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none());
        if base_url.trim_end_matches('/') == "https://1.msk.game.apexnodes.xyz:24388" {
            let cert = reqwest::Certificate::from_der(include_bytes!("../apex.der")).expect("Aura TLS");
            builder = builder.add_root_certificate(cert);
        }
        let client = builder
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(15))
            .user_agent("AuraLauncher/0.1")
            .build()
            .ok();
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            client,
        }
    }

    pub async fn game_ticket(&self, token: &str) -> Option<String> {
        let reply = self.request(Method::POST, "/v1/game/ticket", None, Some(token)).await.ok()??;
        let ticket = reply.get("ticket")?.as_str()?;
        (ticket.len() == 48 && ticket.bytes().all(|b| b.is_ascii_hexdigit())).then(|| ticket.to_owned())
    }

    async fn request(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
        token: Option<&str>,
    ) -> Result<Option<Value>, BackendError> {
        self.request_timeout(method, path, body, token, 15).await
    }

    async fn request_timeout(
        &self,
        method: Method,
        path: &str,
        body: Option<&Value>,
        token: Option<&str>,
        timeout_secs: u64,
    ) -> Result<Option<Value>, BackendError> {
        let client = self.client.as_ref().ok_or_else(unavailable)?;
        let url = format!("{}{}", self.base_url, path);
        let mut request = client
            .request(method, &url)
            .header(ACCEPT, "application/json")
            .timeout(Duration::from_secs(timeout_secs));
        if let Some(body) = body {
            request = request.header(CONTENT_TYPE, "application/json").json(body);
        }
        if let Some(token) = token {
            request = request.header(AUTHORIZATION, format!("Bearer {token}"));
        }

        let response = request.send().await.map_err(|error| {
            if error.is_timeout() {
                BackendError::new("Сервер не ответил вовремя. Проверьте состояние Paper и повторите запрос.", 0)
            } else if error.is_connect() {
                BackendError::new("Сервер недоступен. Не удалось установить защищённое соединение с API.", 0)
            } else {
                BackendError::new("Соединение прервано. Обновите список перед повторной отправкой.", 0)
            }
        })?;
        let status = response.status();
        let code = status.as_u16();

        if !status.is_success() {
            let text = response.text().await.unwrap_or_default();
            let parsed = serde_json::from_str::<Value>(&text).ok();
            let message = parsed
                .as_ref()
                .and_then(|value| {
                    value
                        .get("message")
                        .and_then(Value::as_str)
                        .filter(|message| !message.is_empty())
                        .or_else(|| {
                            value
                                .get("error")
                                .and_then(Value::as_str)
                                .filter(|message| !message.is_empty())
                        })
                })
                .map(str::to_string)
                .unwrap_or_else(|| format!("Ошибка API (HTTP {code})"));
            return Err(BackendError::new(message, code));
        }

        if code == 204 {
            return Ok(None);
        }

        let text = response.text().await.unwrap_or_default();
        let value = serde_json::from_str::<Value>(&text).map_err(|_| bad_response())?;
        Ok(Some(value))
    }

    fn to_profile(raw: &Value) -> Result<Profile, BackendError> {
        let uuid = raw
            .get("uuid")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty());
        let name = raw
            .get("name")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty());
        let (Some(uuid), Some(name)) = (uuid, name) else {
            return Err(bad_response());
        };
        // Roles are assigned by the backend; anything unknown is treated as a player.
        let role = if raw.get("role").and_then(Value::as_str) == Some("admin") {
            UserRole::Admin
        } else {
            UserRole::Player
        };
        let skin_model = if raw.get("skinModel").and_then(Value::as_str) == Some("slim") {
            SkinModel::Slim
        } else {
            SkinModel::Classic
        };
        let skin_url = raw
            .get("skinUrl")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string);
        Ok(Profile {
            uuid: uuid.to_string(),
            name: name.to_string(),
            role,
            skin_url,
            skin_model,
        })
    }

    fn to_session(raw: &Value) -> Result<Session, BackendError> {
        let access_token = raw
            .get("accessToken")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty());
        let refresh_token = raw
            .get("refreshToken")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty());
        let (Some(access_token), Some(refresh_token)) = (access_token, refresh_token) else {
            return Err(bad_response());
        };
        let lifetime = raw
            .get("expiresIn")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite())
            .unwrap_or(3600.0);
        let profile = raw.get("profile").ok_or_else(bad_response)?;
        let profile = Self::to_profile(profile)?;
        let yggdrasil_root = raw
            .get("yggdrasilRoot")
            .and_then(Value::as_str)
            .map(str::to_string);
        Ok(Session {
            access_token: access_token.to_string(),
            refresh_token: refresh_token.to_string(),
            expires_at: now_ms() + (lifetime * 1000.0) as i64,
            profile,
            yggdrasil_root,
        })
    }

    async fn auth_request(
        &self,
        path: &str,
        body: &Value,
    ) -> Result<Session, BackendError> {
        let raw = self
            .request(Method::POST, path, Some(body), None)
            .await?
            .ok_or_else(bad_response)?;
        Self::to_session(&raw)
    }
}

fn unavailable() -> BackendError {
    BackendError::new(
        "Сервер авторизации недоступен. Проверьте подключение и адрес API в настройках.",
        0,
    )
}

fn bad_response() -> BackendError {
    BackendError::new("Некорректный ответ сервера авторизации", 500)
}

fn parse_typed<T: DeserializeOwned>(value: Option<Value>) -> Result<T, BackendError> {
    let value = value.ok_or_else(bad_response)?;
    serde_json::from_value(value).map_err(|_| bad_response())
}

#[async_trait]
impl BackendApi for HttpBackendApi {
    fn mode(&self) -> BackendMode {
        BackendMode::Http
    }

    async fn login(&self, login: &str, password: &str) -> Result<Session, BackendError> {
        self.auth_request("/v1/auth/login", &json!({ "login": login, "password": password }))
            .await
    }

    async fn register(&self, input: &RegisterInput) -> Result<Session, BackendError> {
        self.auth_request(
            "/v1/auth/register",
            &json!(input),
        )
        .await
    }

    async fn refresh(&self, refresh_token: &str) -> Result<Session, BackendError> {
        self.auth_request(
            "/v1/auth/refresh",
            &json!({ "refreshToken": refresh_token }),
        )
        .await
    }

    async fn logout(&self, access_token: &str) -> Result<(), BackendError> {
        // Logout is best-effort: the local session is cleared regardless.
        let _ = self
            .request(Method::POST, "/v1/auth/logout", None, Some(access_token))
            .await;
        Ok(())
    }

    async fn change_password(&self, token: &str, password: &str, next: &str) -> Result<(), BackendError> {
        let body = json!({"password": password, "newPassword": next});
        let reply = self.request(Method::POST, "/v1/auth/password", Some(&body), Some(token)).await?;
        if reply.as_ref().and_then(|v| v["changed"].as_bool()) != Some(true) {
            return Err(BackendError::new("Сервер не подтвердил смену пароля", 502));
        }
        Ok(())
    }

    async fn update_profile(
        &self,
        access_token: &str,
        patch: &ProfilePatch,
    ) -> Result<Profile, BackendError> {
        let mut body = Map::new();
        if let Some(skin_url) = &patch.skin_url {
            body.insert("skinUrl".to_string(), Value::String(skin_url.clone()));
        }
        if let Some(skin_model) = patch.skin_model {
            let model = match skin_model {
                SkinModel::Classic => "classic",
                SkinModel::Slim => "slim",
            };
            body.insert("skinModel".to_string(), Value::String(model.to_string()));
        }
        let raw = self
            .request(
                Method::PATCH,
                "/v1/profile",
                Some(&Value::Object(body)),
                Some(access_token),
            )
            .await?
            .ok_or_else(bad_response)?;
        Self::to_profile(&raw)
    }

    async fn get_server(&self) -> Result<ServerInfo, BackendError> {
        parse_typed(self.request(Method::GET, "/v1/server", None, None).await?)
    }

    async fn get_news(&self) -> Result<Vec<NewsItem>, BackendError> {
        parse_typed(self.request(Method::GET, "/v1/news", None, None).await?)
    }

    async fn get_client_manifest(&self, access_token: &str) -> Result<ClientManifest, BackendError> {
        parse_typed(
            self.request(Method::GET, "/v1/client/manifest?catalog=1", None, Some(access_token))
                .await?,
        )
    }

    async fn get_launcher_config(&self) -> Result<LauncherConfig, BackendError> {
        parse_typed(self.request(Method::GET, "/v1/launcher/config", None, None).await?)
    }

    async fn library(&self, token: &str, input: &Value) -> Result<Value, BackendError> {
        let path=if input["admin"]==true {"/v1/admin/library"}else{"/v1/library"};
        self.request_timeout(Method::POST,path,Some(input),Some(token),if input["admin"]==true {240}else{10}).await?.ok_or_else(bad_response)
    }
    async fn admin_player(&self, token: &str, input: &Value) -> Result<Value, BackendError> {
        self.request(Method::POST, "/v1/admin/player", Some(input), Some(token))
            .await?.ok_or_else(bad_response)
    }

    async fn admin_invite(&self, token: &str, name: &str) -> Result<Value, BackendError> {
        self.request(Method::POST, "/v1/admin/invite", Some(&json!({"name":name})), Some(token))
            .await?.ok_or_else(bad_response)
    }

    async fn server_files(&self, token: &str, path: &str) -> Result<Value, BackendError> {
        self.request(Method::POST, "/v1/admin/server-files", Some(&json!({"path":path})), Some(token))
            .await?.ok_or_else(bad_response)
    }

    async fn publish_news(&self, token: &str, input: &Value) -> Result<Vec<NewsItem>, BackendError> {
        parse_typed(self.request(Method::POST, "/v1/admin/news", Some(input), Some(token)).await?)
    }

    async fn get_client_files(&self, access_token: &str) -> Result<ClientManifest, BackendError> {
        parse_typed(
            self.request(Method::GET, "/v1/admin/client-files", None, Some(access_token))
                .await?,
        )
    }

    async fn add_client_file(
        &self,
        access_token: &str,
        input: &NewClientFile,
    ) -> Result<ClientManifest, BackendError> {
        let mut body = Map::new();
        body.insert("path".to_string(), Value::String(input.path.clone()));
        match (&input.url, &input.content) {
            (Some(url), None) => {
                if self.base_url == "https://1.msk.game.apexnodes.xyz:24388" {
                    let fail = || BackendError::new("Не удалось скачать архив по прямой HTTPS-ссылке (до 32 МБ)", 400);
                    let mut response = reqwest::Client::builder().https_only(true)
                        .redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(60))
                        .build().map_err(|_| fail())?.get(url).send().await.map_err(|_| fail())?;
                    if !response.status().is_success() { return Err(fail()); }
                    let mut bytes = Vec::new();
                    while let Some(chunk) = response.chunk().await.map_err(|_| fail())? {
                        if bytes.len() + chunk.len() > aura_shared::MAX_CLIENT_FILE_UPLOAD_BYTES { return Err(fail()); }
                        bytes.extend_from_slice(&chunk);
                    }
                    body.insert("contentBase64".into(), Value::String(base64::engine::general_purpose::STANDARD.encode(bytes)));
                } else {
                    body.insert("url".to_string(), Value::String(url.clone()));
                }
            }
            (None, Some(bytes)) => {
                body.insert(
                    "contentBase64".to_string(),
                    Value::String(base64::engine::general_purpose::STANDARD.encode(bytes)),
                );
            }
            _ => {
                return Err(BackendError::new(
                    "Укажите ссылку на файл или его содержимое",
                    400,
                ))
            }
        }
        parse_typed(
            self.request_timeout(
                Method::POST,
                "/v1/admin/client-files",
                Some(&Value::Object(body)),
                Some(access_token),
                120,
            )
            .await?,
        )
    }

    async fn remove_client_file(
        &self,
        access_token: &str,
        path: &str,
    ) -> Result<ClientManifest, BackendError> {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("path", path)
            .finish();
        parse_typed(
            self.request(
                Method::DELETE,
                &format!("/v1/admin/client-files?{query}"),
                None,
                Some(access_token),
            )
            .await?,
        )
    }

    async fn get_server_stats(&self, access_token: &str) -> Result<ServerStats, BackendError> {
        parse_typed(
            self.request(Method::GET, "/v1/admin/server-stats", None, Some(access_token))
                .await?,
        )
    }

    async fn get_whitelist(&self, access_token: &str) -> Result<Whitelist, BackendError> {
        parse_typed(
            self.request(Method::GET, "/v1/admin/whitelist", None, Some(access_token))
                .await?,
        )
    }

    async fn add_whitelist_entry(
        &self,
        access_token: &str,
        name: &str,
    ) -> Result<Whitelist, BackendError> {
        parse_typed(
            self.request(
                Method::POST,
                "/v1/admin/whitelist",
                Some(&json!({ "name": name })),
                Some(access_token),
            )
            .await?,
        )
    }

    async fn remove_whitelist_entry(
        &self,
        access_token: &str,
        name: &str,
    ) -> Result<Whitelist, BackendError> {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("name", name)
            .finish();
        parse_typed(
            self.request(
                Method::DELETE,
                &format!("/v1/admin/whitelist?{query}"),
                None,
                Some(access_token),
            )
            .await?,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[derive(Debug, Clone)]
    struct Recorded {
        url: String,
        method: String,
        headers: HashMap<String, String>,
        body: Value,
    }

    type Handler = Arc<dyn Fn(&Recorded) -> (u16, String) + Send + Sync>;

    async fn spawn_server(handler: Handler) -> (String, Arc<Mutex<Vec<Recorded>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let calls = Arc::new(Mutex::new(Vec::<Recorded>::new()));
        let calls_clone = Arc::clone(&calls);
        tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                let handler = Arc::clone(&handler);
                let calls = Arc::clone(&calls_clone);
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut temp = [0u8; 4096];
                    let header_end;
                    loop {
                        let read = match socket.read(&mut temp).await {
                            Ok(0) | Err(_) => return,
                            Ok(n) => n,
                        };
                        buf.extend_from_slice(&temp[..read]);
                        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                            header_end = pos;
                            break;
                        }
                    }
                    let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
                    let mut lines = head.split("\r\n");
                    let mut request_line = lines.next().unwrap_or("").split_whitespace();
                    let method = request_line.next().unwrap_or("GET").to_string();
                    let path = request_line.next().unwrap_or("/").to_string();
                    let mut headers = HashMap::new();
                    for line in lines {
                        if let Some((key, value)) = line.split_once(':') {
                            headers.insert(key.trim().to_ascii_lowercase(), value.trim().to_string());
                        }
                    }
                    let content_length = headers
                        .get("content-length")
                        .and_then(|value| value.parse::<usize>().ok())
                        .unwrap_or(0);
                    let mut body_bytes = buf[header_end + 4..].to_vec();
                    while body_bytes.len() < content_length {
                        let read = match socket.read(&mut temp).await {
                            Ok(0) | Err(_) => break,
                            Ok(n) => n,
                        };
                        body_bytes.extend_from_slice(&temp[..read]);
                    }
                    body_bytes.truncate(content_length);
                    let body_text = String::from_utf8_lossy(&body_bytes);
                    let body = serde_json::from_str::<Value>(&body_text).unwrap_or(Value::Null);
                    let record = Recorded {
                        url: path.clone(),
                        method,
                        headers,
                        body,
                    };
                    calls.lock().unwrap().push(record.clone());
                    let (status, response_body) = handler(&record);
                    let reason = match status {
                        200 => "OK",
                        204 => "No Content",
                        401 => "Unauthorized",
                        500 => "Internal Server Error",
                        502 => "Bad Gateway",
                        _ => "OK",
                    };
                    let head = if status == 204 {
                        format!("HTTP/1.1 {status} {reason}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    } else {
                        format!(
                            "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            response_body.len()
                        )
                    };
                    let _ = socket.write_all(head.as_bytes()).await;
                    if status != 204 {
                        let _ = socket.write_all(response_body.as_bytes()).await;
                    }
                    let _ = socket.shutdown().await;
                });
            }
        });
        (format!("http://{addr}"), calls)
    }

    fn auth_response(value: Value) -> String {
        serde_json::to_string(&value).unwrap()
    }

    #[tokio::test]
    async fn logs_in_refreshes_and_maps_session_fields() {
        let handler: Handler = Arc::new(|record| {
            if record.url == "/v1/auth/login" || record.url == "/v1/auth/refresh" {
                (
                    200,
                    auth_response(json!({
                        "accessToken": "access-1",
                        "refreshToken": "refresh-1",
                        "expiresIn": 3600,
                        "profile": { "uuid": "u-1", "name": "Steve", "skinUrl": "https://x/skin.png" },
                        "yggdrasilRoot": null
                    })),
                )
            } else {
                (404, auth_response(json!({ "message": "not found" })))
            }
        });
        let (base, calls) = spawn_server(handler).await;
        let api = HttpBackendApi::new(&format!("{base}///"));
        assert_eq!(api.mode(), BackendMode::Http);

        let before = now_ms();
        let session = api.login("Steve", "secret").await.unwrap();
        assert_eq!(session.access_token, "access-1");
        assert_eq!(session.refresh_token, "refresh-1");
        assert_eq!(
            session.profile,
            Profile {
                uuid: "u-1".into(),
                name: "Steve".into(),
                role: UserRole::Player,
                skin_model: SkinModel::Classic,
                skin_url: Some("https://x/skin.png".into()),
            }
        );
        assert!(session.expires_at >= before + 3600 * 1000);
        assert_eq!(session.yggdrasil_root, None);

        {
            let calls = calls.lock().unwrap();
            assert_eq!(calls[0].url, "/v1/auth/login");
            assert_eq!(calls[0].method, "POST");
            assert_eq!(calls[0].body, json!({ "login": "Steve", "password": "secret" }));
            assert_eq!(calls[0].headers.get("content-type").map(String::as_str), Some("application/json"));
        }

        let refreshed = api.refresh("refresh-1").await.unwrap();
        assert_eq!(refreshed.access_token, "access-1");
        {
            let calls = calls.lock().unwrap();
            assert_eq!(calls[1].url, "/v1/auth/refresh");
            assert_eq!(calls[1].body, json!({ "refreshToken": "refresh-1" }));
        }
    }

    #[tokio::test]
    async fn defaults_expiry_and_tolerates_missing_yggdrasil_root() {
        let handler: Handler = Arc::new(|_| {
            (
                200,
                auth_response(json!({
                    "accessToken": "a",
                    "refreshToken": "r",
                    "profile": { "uuid": "u", "name": "n" }
                })),
            )
        });
        let (base, _) = spawn_server(handler).await;
        let api = HttpBackendApi::new(&base);
        let before = now_ms();
        let session = api.login("Steve", "secret").await.unwrap();
        assert!(session.expires_at >= before + 3600 * 1000);
        assert_eq!(session.yggdrasil_root, None);
    }

    #[tokio::test]
    async fn registers_maps_admin_roles_and_updates_profile_with_bearer() {
        let handler: Handler = Arc::new(|record| match record.url.as_str() {
            "/v1/auth/register" => (
                200,
                auth_response(json!({
                    "accessToken": "access-r",
                    "refreshToken": "refresh-r",
                    "expiresIn": 600,
                    "profile": { "uuid": "u-r", "name": "Newbie", "role": "admin", "skinModel": "slim", "skinUrl": "https://x/new.png" },
                    "yggdrasilRoot": "https://auth.example/api"
                })),
            ),
            "/v1/profile" => (
                200,
                auth_response(json!({ "uuid": "u-r", "name": "Newbie", "role": "admin", "skinModel": "classic" })),
            ),
            _ => (404, auth_response(json!({ "message": "not found" }))),
        });
        let (base, calls) = spawn_server(handler).await;
        let api = HttpBackendApi::new(&base);

        let session = api
            .register(&RegisterInput { invite: None, login: "Newbie".into(), password: "secret1".into() })
            .await
            .unwrap();
        assert_eq!(
            session.profile,
            Profile {
                uuid: "u-r".into(),
                name: "Newbie".into(),
                role: UserRole::Admin,
                skin_model: SkinModel::Slim,
                skin_url: Some("https://x/new.png".into()),
            }
        );
        assert_eq!(session.yggdrasil_root.as_deref(), Some("https://auth.example/api"));
        {
            let calls = calls.lock().unwrap();
            assert_eq!(calls[0].url, "/v1/auth/register");
            assert_eq!(calls[0].body, json!({ "login": "Newbie", "password": "secret1" }));
            assert!(calls[0].headers.get("authorization").is_none());
        }

        let updated = api
            .update_profile(
                "access-r",
                &ProfilePatch { skin_url: Some(String::new()), skin_model: Some(SkinModel::Classic) },
            )
            .await
            .unwrap();
        assert_eq!(
            updated,
            Profile {
                uuid: "u-r".into(),
                name: "Newbie".into(),
                role: UserRole::Admin,
                skin_model: SkinModel::Classic,
                skin_url: None,
            }
        );
        {
            let calls = calls.lock().unwrap();
            assert_eq!(calls[1].url, "/v1/profile");
            assert_eq!(calls[1].method, "PATCH");
            assert_eq!(calls[1].body, json!({ "skinUrl": "", "skinModel": "classic" }));
            assert_eq!(calls[1].headers.get("authorization").map(String::as_str), Some("Bearer access-r"));
        }
    }

    #[tokio::test]
    async fn rejects_malformed_auth_responses() {
        let handler: Handler = Arc::new(|_| (200, auth_response(json!({ "accessToken": "a" }))));
        let (base, _) = spawn_server(handler).await;
        let api = HttpBackendApi::new(&base);
        let error = api.login("Steve", "secret").await.unwrap_err();
        assert_eq!(error.status, 500);
        assert!(error.message.contains("Некорректный ответ"), "{}", error.message);
    }

    #[tokio::test]
    async fn surfaces_json_error_messages_and_falls_back_for_plain_text() {
        let json_mode = Arc::new(Mutex::new(true));
        let mode = Arc::clone(&json_mode);
        let handler: Handler = Arc::new(move |_| {
            if *mode.lock().unwrap() {
                (401, auth_response(json!({ "message": "Неверный пароль" })))
            } else {
                (502, "oops".to_string())
            }
        });
        let (base, _) = spawn_server(handler).await;
        let api = HttpBackendApi::new(&base);

        let error = api.login("Steve", "wrong").await.unwrap_err();
        assert_eq!(error.status, 401);
        assert_eq!(error.message, "Неверный пароль");

        *json_mode.lock().unwrap() = false;
        let error = api.get_server().await.unwrap_err();
        assert_eq!(error.status, 502);
        assert_eq!(error.message, "Ошибка API (HTTP 502)");
    }

    #[tokio::test]
    async fn reports_friendly_error_when_network_unreachable() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);
        let api = HttpBackendApi::new(&format!("http://{addr}"));
        let error = api.get_server().await.unwrap_err();
        assert_eq!(error.status, 0);
        assert!(error.message.contains("недоступен"), "{}", error.message);
    }

    #[tokio::test]
    async fn sends_bearer_token_for_scoped_calls_and_logout_is_best_effort() {
        let handler: Handler = Arc::new(|record| match record.url.as_str() {
            "/v1/auth/logout" => (204, String::new()),
            "/v1/client/manifest?catalog=1" => (
                200,
                auth_response(json!({ "version": "1.21.11", "files": [] })),
            ),
            "/v1/server" => (
                200,
                auth_response(json!({
                    "name": "AuraCraft", "tagline": "", "description": "", "host": "h", "port": 1,
                    "version": "1.21.11", "online": 1, "maxOnline": 2, "tags": [], "players": []
                })),
            ),
            "/v1/news" => (200, "[]".to_string()),
            "/v1/launcher/config" => (
                200,
                auth_response(json!({ "version": "1.21.11", "javaMajor": 21, "memoryMb": 4096 })),
            ),
            _ => (404, "{}".to_string()),
        });
        let (base, calls) = spawn_server(handler).await;
        let api = HttpBackendApi::new(&base);

        let manifest = api.get_client_manifest("tok-123").await.unwrap();
        assert_eq!(manifest.version, "1.21.11");
        assert!(manifest.files.is_empty());
        {
            let calls = calls.lock().unwrap();
            assert_eq!(calls[0].headers.get("authorization").map(String::as_str), Some("Bearer tok-123"));
            assert_eq!(calls[0].headers.get("accept").map(String::as_str), Some("application/json"));
        }

        let server = api.get_server().await.unwrap();
        assert_eq!(server.name, "AuraCraft");
        assert!(api.get_news().await.unwrap().is_empty());
        let config = api.get_launcher_config().await.unwrap();
        assert_eq!(config.java_major, 21);
        {
            let calls = calls.lock().unwrap();
            assert!(calls[1].headers.get("authorization").is_none());
        }

        api.logout("tok-123").await.unwrap();
        {
            let calls = calls.lock().unwrap();
            let last = calls.last().unwrap();
            assert_eq!(last.url, "/v1/auth/logout");
            assert_eq!(last.method, "POST");
            assert_eq!(last.headers.get("authorization").map(String::as_str), Some("Bearer tok-123"));
        }
    }
}
