use aura_auth::HttpBackendApi;
use aura_shared::{BackendApi, validate_register_input};
use std::io::Read;

#[tokio::main]
async fn main() {
    let api = HttpBackendApi::new("https://1.msk.game.apexnodes.xyz:24388");
    let server = api.get_server().await.expect("server");
    println!("{} {}:{}", server.name, server.host, server.port);
    let mut raw = String::new();
    std::io::stdin().read_to_string(&mut raw).unwrap();
    if raw.trim().is_empty() { return; }
    let input = validate_register_input(&serde_json::from_str(&raw).unwrap()).unwrap();
    let first = api.register(&input).await.expect("register");
    assert_eq!(first.profile.name, input.login);
    api.logout(&first.access_token).await.unwrap();
    let login = api.login(&input.login, &input.password).await.expect("login");
    assert_eq!(first.profile.uuid, login.profile.uuid);
    let next = api.refresh(&login.refresh_token).await.expect("refresh");
    api.get_client_manifest(&next.access_token).await.expect("manifest");
    api.logout(&next.access_token).await.unwrap();
    assert!(api.get_client_manifest(&next.access_token).await.is_err());
    println!("PASS register, login, refresh, manifest, logout");
}
