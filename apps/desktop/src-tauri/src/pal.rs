//! The game connects on loopback. Only the initial login handshake is rewritten.
//! Never put the launcher access token in the game arguments or game packets.
use aura_auth::HttpBackendApi;
use aura_minecraft_core::ServerAddress;
use std::{io, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    time::timeout,
};

pub const API: &str = "https://1.msk.game.apexnodes.xyz:24388";
pub const HOST: &str = "1.msk.game.apexnodes.xyz";
pub const PORT: u16 = 22654;

pub struct Relay(tokio::task::JoinHandle<()>);
impl Drop for Relay {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn invalid() -> io::Error {
    io::Error::from(io::ErrorKind::InvalidData)
}

fn varint(bytes: &mut &[u8]) -> io::Result<usize> {
    let mut value = 0;
    for shift in (0..35).step_by(7) {
        let (&b, rest) = bytes.split_first().ok_or_else(invalid)?;
        *bytes = rest;
        value |= usize::from(b & 127) << shift;
        if b < 128 {
            return Ok(value);
        }
    }
    Err(invalid())
}

fn handshake(data: &[u8], host: &str) -> io::Result<Vec<u8>> {
    let mut rest = data;
    if varint(&mut rest)? != 0 {
        return Err(invalid());
    }
    varint(&mut rest)?;
    let prefix = &data[..data.len() - rest.len()];
    let len = varint(&mut rest)?;
    if len > 255 || rest.len() != len + 3 || host.len() > 100 {
        return Err(invalid());
    }
    let intent = rest[len + 2];
    if !matches!(intent, 1 | 2) {
        return Err(invalid());
    }
    let mut packet = vec![(prefix.len() + host.len() + 4) as u8];
    packet.extend_from_slice(prefix);
    packet.push(host.len() as u8);
    packet.extend_from_slice(host.as_bytes());
    packet.extend_from_slice(&PORT.to_be_bytes());
    packet.push(intent);
    Ok(packet)
}

async fn read_frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut len = 0usize;
    for shift in [0, 7, 14] {
        let b = stream.read_u8().await?;
        len |= usize::from(b & 127) << shift;
        if b < 128 {
            if len == 0 || len > 1024 {
                return Err(invalid());
            }
            let mut frame = vec![0; len];
            stream.read_exact(&mut frame).await?;
            return Ok(frame);
        }
    }
    Err(invalid())
}

async fn connect(stream: &mut TcpStream, token: &str, log: &impl Fn(&str)) -> io::Result<(TcpStream, bool)> {
    let data = read_frame(stream).await?;
    let mut initial = handshake(&data, HOST)?;
    let login = data.last() == Some(&2);
    let mut remote = TcpStream::connect((HOST, PORT)).await?;
    remote.set_nodelay(true)?;
    stream.set_nodelay(true)?;
    if login {
        let api = HttpBackendApi::new(API);
        match timeout(Duration::from_secs(5), api.game_ticket(token)).await {
            Ok(Some(ticket)) => {
                initial = handshake(&data, &format!("{ticket}.aura.invalid"))?;
                log("PAL: одноразовый пропуск получен");
            }
            Ok(None) => log("PAL: пропуск не получен. Проверьте сессию и доступность AuraBridge. Войдите в игре."),
            Err(_) => log("PAL: сервер не ответил за 5 секунд. Войдите в игре."),
        }
    }
    remote.write_all(&initial).await?;
    Ok((remote, login))
}

pub async fn start(token: String, log: impl Fn(&str) + Send + Sync + 'static) -> io::Result<(ServerAddress, Relay)> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = ServerAddress {
        host: "127.0.0.1".into(),
        port: listener.local_addr()?.port(),
    };
    let task = tokio::spawn(async move {
        let mut probes = tokio::task::JoinSet::new();
        let deadline = tokio::time::Instant::now() + Duration::from_secs(600);
        while let Ok(Ok((mut local, _))) =
            tokio::time::timeout_at(deadline, listener.accept()).await
        {
            let Ok(Ok((mut remote, login))) =
                timeout(Duration::from_secs(12), connect(&mut local, &token, &log)).await
            else {
                continue;
            };
            if login {
                drop(listener);
                drop(token);
                let _ = tokio::io::copy_bidirectional(&mut local, &mut remote).await;
                return;
            }
            while probes.try_join_next().is_some() {}
            if probes.len() < 4 {
                probes.spawn(async move {
                    let _ = timeout(
                        Duration::from_secs(10),
                        tokio::io::copy_bidirectional(&mut local, &mut remote),
                    )
                    .await;
                });
            }
        }
    });
    Ok((address, Relay(task)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_protocol_and_intent() {
        let p = [0, 0x85, 6, 1, b'x', 0, 1, 2];
        assert_eq!(
            handshake(&p, "abc").unwrap(),
            [10, 0, 0x85, 6, 3, b'a', b'b', b'c', 88, 126, 2]
        );
        assert!(handshake(&p[..6], "abc").is_err());
    }
}
