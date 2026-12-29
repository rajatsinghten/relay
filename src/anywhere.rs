//! The public endpoint ID locates a peer. Only the existing Relay handshake
//! authenticates a controller. The invitation secret never enters discovery.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use iroh::{
    Endpoint, EndpointId, SecretKey,
    endpoint::{Connection, presets},
};
use std::{
    net::{TcpListener, TcpStream},
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::{runtime::Runtime, time::timeout};

const ALPN: &[u8] = b"relay-terminal/1";
const LIMIT: Duration = Duration::from_secs(25);
pub const PREFIX: &str = "R6-";

pub fn ticket(id: EndpointId, secret: &str) -> String {
    format!("{PREFIX}{}{secret}", B64.encode(id.as_bytes()))
}
pub fn parse(code: &str) -> Result<(EndpointId, &str)> {
    let data = code
        .strip_prefix(PREFIX)
        .context("Paste the entire R6- code")?;
    ensure!(
        data.is_ascii() && data.len() == 65,
        "Incomplete Anywhere code"
    );
    let (id, secret) = data.split_at(43);
    ensure!(B64.decode(secret)?.len() == 16, "Invalid Anywhere secret");
    let bytes: [u8; 32] = B64
        .decode(id)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid endpoint"))?;
    Ok((EndpointId::from_bytes(&bytes)?, secret))
}

fn runtime() -> &'static Runtime {
    static RT: OnceLock<Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("network runtime")
    })
}

// Run on an independent runtime even when called from a synchronous MCP handler.
fn wait<T: Send + 'static>(work: impl Future<Output = Result<T>> + Send + 'static) -> Result<T> {
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    runtime().spawn(async move {
        let _ = tx.send(work.await);
    });
    rx.recv_timeout(LIMIT + Duration::from_secs(2))
        .context("Iroh network timed out")?
}

// Preserve Relay's blocking, cloneable byte stream including its handshake
// deadlines. Check both ends before handing a private local socket to Relay.
async fn stream(conn: Connection, client: bool, ep: Endpoint) -> Result<TcpStream> {
    let (mut send, mut recv) = if client {
        conn.open_bi().await?
    } else {
        conn.accept_bi().await?
    };
    let listener = TcpListener::bind(("127.0.0.1", 0))?;
    let local = TcpStream::connect(listener.local_addr()?)?;
    let (other, peer) = listener.accept()?;
    ensure!(peer == local.local_addr()?, "Unexpected bridge peer");
    drop(listener);
    other.set_nodelay(true)?;
    other.set_nonblocking(true)?;
    let socket = tokio::net::TcpStream::from_std(other)?;
    let (mut read, mut write) = socket.into_split();
    tokio::spawn(async move {
        let _keep = (ep, conn);
        let up = async {
            tokio::io::copy(&mut read, &mut send).await?;
            let _ = send.finish();
            let _ = timeout(LIMIT, send.stopped()).await;
            Ok::<_, io::Error>(())
        };
        let down = async {
            tokio::io::copy(&mut recv, &mut write).await?;
            tokio::io::AsyncWriteExt::shutdown(&mut write).await
        };
        tokio::pin!(up, down);
        tokio::select! {
            _ = &mut up => {},
            result = &mut down => {
                if result.is_ok() {
                    let _ = timeout(LIMIT, up).await;
                }
            }
        }
    });
    Ok(local)
}

fn builder() -> iroh::endpoint::Builder {
    let builder = Endpoint::builder(presets::N0);
    if std::env::var("RELAY_RELAY_ONLY").as_deref() == Ok("1") {
        builder.clear_ip_transports()
    } else {
        builder
    }
}

pub fn dial(id: EndpointId) -> Result<TcpStream> {
    wait(async move {
        timeout(LIMIT, async {
            static CLIENT: tokio::sync::OnceCell<Endpoint> = tokio::sync::OnceCell::const_new();
            let ep = CLIENT.get_or_try_init(|| builder().bind()).await?.clone();
            let conn = ep.connect(id, ALPN).await?;
            stream(conn, true, ep).await
        })
        .await
        .context("Anywhere connection timed out")?
    })
    .context("Cannot reach Anywhere receiver. Check internet access and keep Serve open")
}

pub fn bind() -> Result<Endpoint> {
    let file = home()?.join("anywhere.key");
    wait(async move {
        timeout(LIMIT, async {
            let mut builder = builder().alpns(vec![ALPN.to_vec()]);
            if admin::SESSION.get().is_none() && file.try_exists()? {
                let key: [u8; 32] = fs::read(&file)?
                    .try_into()
                    .map_err(|_| anyhow::anyhow!("Invalid Anywhere identity"))?;
                builder = builder.secret_key(SecretKey::from_bytes(&key));
            }
            let ep = builder.bind().await?;
            if admin::SESSION.get().is_none() && !file.try_exists()? {
                let mut tmp = tempfile::NamedTempFile::new_in(home()?)?;
                tmp.write_all(&ep.secret_key().to_bytes())?;
                tmp.persist_noclobber(file)?;
            }
            ep.online().await;
            Ok(ep)
        })
        .await
        .context("Discovery unavailable. Check internet access or choose Local network")?
    })
}
pub fn listen(ep: Endpoint, handle: impl Fn(TcpStream) + Send + Sync + 'static) {
    let handle = Arc::new(handle);
    runtime().spawn(async move {
        let slots = Arc::new(tokio::sync::Semaphore::new(64));
        while let Some(incoming) = ep.accept().await {
            let Ok(permit) = slots.clone().try_acquire_owned() else {
                continue;
            };
            let ep = ep.clone();
            let handle = handle.clone();
            tokio::spawn(async move {
                let open = async { stream(incoming.await?, false, ep).await };
                if let Ok(Ok(socket)) = timeout(Duration::from_secs(10), open).await {
                    tokio::task::spawn_blocking(move || {
                        let _permit = permit;
                        handle(socket)
                    });
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn code_roundtrip_and_rejection() {
        let id = SecretKey::from_bytes(&[4; 32]).public();
        let secret = B64.encode([7; 16]);
        let code = ticket(id, &secret);
        assert_eq!(parse(&code).unwrap(), (id, secret.as_str()));
        for bad in [
            "R6-",
            "1234567890",
            &code[1..],
            &code[..67],
            &format!("{code}x"),
            &format!("R6-{}", "é".repeat(33)),
        ] {
            assert!(parse(bad).is_err());
        }
    }
}
