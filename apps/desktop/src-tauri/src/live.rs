use crate::state::AppState;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};

#[tauri::command]
pub async fn live_server(
    state: tauri::State<'_, Arc<AppState>>,
) -> Result<aura_shared::ServerInfo, String> {
    timeout(Duration::from_secs(8), state.backend().get_server())
        .await
        .map_err(|_| "AuraBridge timeout".to_string())?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn map_worlds() -> Option<Vec<String>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(6))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let mut res = client
        .get("http://1.msk.game.apexnodes.xyz:23439/settings.json")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut buf = Vec::new();
    while let Some(chunk) = res.chunk().await.ok()? {
        if buf.len() + chunk.len() > 65536 {
            return None;
        }
        buf.extend_from_slice(&chunk);
    }
    #[derive(serde::Deserialize)]
    struct Settings {
        maps: Vec<String>,
    }
    let worlds = serde_json::from_slice::<Settings>(&buf).ok()?.maps;
    (!worlds.is_empty()).then_some(worlds)
}

const HOST: &str = "1.msk.game.apexnodes.xyz";
const PORT: u16 = 22654;

async fn status_ping() -> Option<u64> {
    let mut stream = TcpStream::connect((HOST, PORT)).await.ok()?;
    stream.set_nodelay(true).ok()?;
    // Java status handshake with protocol -1 followed by Status Request.
    let mut hello = vec![
        (HOST.len() + 10) as u8,
        0,
        255,
        255,
        255,
        255,
        15,
        HOST.len() as u8,
    ];
    hello.extend_from_slice(HOST.as_bytes());
    hello.extend_from_slice(&PORT.to_be_bytes());
    hello.extend_from_slice(&[1, 1, 0]);
    stream.write_all(&hello).await.ok()?;
    let mut length = 0usize;
    for shift in [0, 7, 14] {
        let b = stream.read_u8().await.ok()?;
        length |= usize::from(b & 127) << shift;
        if b < 128 {
            break;
        }
        if shift == 14 {
            return None;
        }
    }
    if !(3..=131072).contains(&length) {
        return None;
    }
    let mut status = vec![0; length];
    stream.read_exact(&mut status).await.ok()?;
    if status[0] != 0 {
        return None;
    }
    let ping = [9, 1, 0, 1, 2, 3, 4, 5, 6, 7];
    let mut pong = [0; 10];
    let start = Instant::now();
    stream.write_all(&ping).await.ok()?;
    stream.read_exact(&mut pong).await.ok()?;
    (ping == pong).then(|| (start.elapsed().as_millis() as u64).max(1))
}

#[tauri::command]
pub async fn game_ping() -> Option<u64> {
    timeout(Duration::from_secs(6), status_ping())
        .await
        .ok()
        .flatten()
}

#[cfg(test)]
mod tests {
    #[tokio::test]
    #[ignore = "requires live AuraCraft services"]
    async fn live_endpoints() {
        let worlds = super::map_worlds().await.unwrap();
        let ping = super::game_ping().await.unwrap();
        println!("{worlds:?} {ping} ms");
    }
}
