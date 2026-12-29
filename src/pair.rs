//! Direct pairing. SPAKE2 protects the short code. Noise gives every session
//! fresh keys and authenticates both peers before dispatching any request.
use super::*;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::io::BufRead;
use std::{
    io::Cursor,
    net::{Ipv4Addr, Shutdown, TcpListener, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

const PORT: u16 = 47821;
const TIMEOUT: Duration = Duration::from_secs(8);
const PREFIX: &str = "paired://";
const PROTOCOL: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";
type Key = [u8; 32];

fn packet(s: &mut TcpStream, max: usize) -> io::Result<Vec<u8>> {
    let mut len = [0; 2];
    s.read_exact(&mut len)?;
    let size = u16::from_be_bytes(len) as usize;
    if size == 0 || size > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = vec![0; size];
    s.read_exact(&mut data)?;
    Ok(data)
}
fn put(s: &mut TcpStream, data: &[u8]) -> io::Result<()> {
    let n = u16::try_from(data.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    s.write_all(&n.to_be_bytes())?;
    s.write_all(data)
}
fn pake(s: &mut TcpStream, client: bool, code: &str) -> Result<Key> {
    let a = Identity::new(b"Relay controller v1");
    let b = Identity::new(b"Relay receiver v1");
    let pass = Password::new(code.as_bytes());
    let (state, msg) = if client {
        Spake2::<Ed25519Group>::start_a(&pass, &a, &b)
    } else {
        Spake2::<Ed25519Group>::start_b(&pass, &a, &b)
    };
    put(s, &msg)?;
    let bytes = state
        .finish(&packet(s, 64)?)
        .map_err(|_| anyhow::anyhow!("Invalid pairing message"))?;
    bytes
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid key length"))
}

pub struct Channel {
    s: TcpStream,
    state: Arc<Mutex<snow::TransportState>>,
    pending: Cursor<Vec<u8>>,
}
impl Channel {
    pub fn writer(&self) -> Result<Self> {
        Ok(Self {
            s: self.s.try_clone()?,
            state: self.state.clone(),
            pending: Cursor::default(),
        })
    }
    fn secure(mut s: TcpStream, client: bool, key: &Key, header: &[u8]) -> Result<Self> {
        let builder = snow::Builder::new(PROTOCOL.parse()?)
            .prologue(header)?
            .psk(0, key)?;
        let mut hs = if client {
            builder.build_initiator()?
        } else {
            builder.build_responder()?
        };
        let mut data = [0; 128];
        while !hs.is_handshake_finished() {
            if hs.is_my_turn() {
                let n = hs.write_message(&[], &mut data)?;
                put(&mut s, &data[..n])?
            } else {
                ensure!(
                    hs.read_message(&packet(&mut s, 128)?, &mut data)? == 0,
                    "Unexpected handshake payload"
                );
            }
        }
        Ok(Self {
            s,
            state: Arc::new(Mutex::new(hs.into_transport_mode()?)),
            pending: Cursor::default(),
        })
    }
    fn active(&self) -> Result<()> {
        self.s.set_read_timeout(None)?;
        self.s.set_write_timeout(Some(Duration::from_secs(120)))?;
        Ok(())
    }
}
impl Read for Channel {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        if self.pending.position() as usize == self.pending.get_ref().len() {
            let msg = packet(&mut self.s, 65535)?;
            let mut data = vec![0; msg.len()];
            let n = self
                .state
                .lock()
                .unwrap()
                .read_message(&msg, &mut data)
                .map_err(io::Error::other)?;
            data.truncate(n);
            self.pending = Cursor::new(data);
        }
        self.pending.read(out)
    }
}
impl Write for Channel {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let n = bytes.len().min(60000);
        let mut data = vec![0; n + 16];
        let size = self
            .state
            .lock()
            .unwrap()
            .write_message(&bytes[..n], &mut data)
            .map_err(io::Error::other)?;
        put(&mut self.s, &data[..size])?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn setup(s: &TcpStream) -> Result<()> {
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(TIMEOUT))?;
    s.set_write_timeout(Some(TIMEOUT))?;
    Ok(())
}
fn keyfile(id: Uuid, inbound: bool) -> Result<PathBuf> {
    Ok(home()?.join(format!(
        "{}-{id}.key",
        if inbound { "trusted" } else { "controller" }
    )))
}
fn save(id: Uuid, inbound: bool, key: &Key) -> Result<()> {
    let path = keyfile(id, inbound)?;
    let mut temp = tempfile::NamedTempFile::new_in(home()?)?;
    temp.write_all(key)?;
    temp.persist_noclobber(path)?;
    Ok(())
}
fn load(id: Uuid, inbound: bool) -> Result<Key> {
    fs::read(keyfile(id, inbound)?)
        .context("Device not trusted. Pair again")?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid saved key"))
}
fn route(host: &str) -> Result<(Ipv4Addr, Uuid)> {
    let (ip, id) = host
        .strip_prefix(PREFIX)
        .and_then(|s| s.split_once('/'))
        .context("Invalid paired device")?;
    Ok((ip.parse()?, id.parse()?))
}
pub fn paired(host: &str) -> bool {
    host.starts_with(PREFIX)
}
pub fn forget(host: &str) -> Result<()> {
    let (_, id) = route(host)?;
    let path = keyfile(id, false)?;
    if path.try_exists()? {
        fs::remove_file(path)?;
    }
    Ok(())
}
fn dial(ip: Ipv4Addr) -> Result<TcpStream> {
    let s = TcpStream::connect_timeout(&(ip, PORT).into(), TIMEOUT).with_context(|| {
        format!("Cannot reach {ip}:{PORT}. Check the receiver, firewall and Wi-Fi isolation")
    })?;
    setup(&s)?;
    Ok(s)
}
pub fn connect(host: &str, port: u16) -> Result<Channel> {
    let (ip, id) = route(host)?;
    let key = load(id, false)?;
    let mut s = dial(ip)?;
    s.write_all(id.as_bytes())?;
    let mut ch = Channel::secure(s, true, &key, id.as_bytes())
        .context("Device no longer trusted or address changed. Pair again")?;
    ch.write_all(&port.to_be_bytes())?;
    let mut ack = [0];
    ch.read_exact(&mut ack)
        .context("Receiver refused connection")?;
    ensure!(ack == [1], "Invalid receiver acknowledgement");
    ch.active()?;
    Ok(ch)
}
pub fn enroll(ip: &str, code: &str) -> Result<String> {
    let ip = ip
        .parse::<Ipv4Addr>()
        .context("Enter the receiver IPv4 address")?;
    let code = code.replace([' ', '-'], "");
    ensure!(
        code.len() == 10 && code.bytes().all(|b| b.is_ascii_digit()),
        "Enter the 10-digit Relay code"
    );
    let mut s = dial(ip)?;
    let header = [0; 16];
    s.write_all(&header)?;
    let session = (|| -> Result<Channel> {
        let key = pake(&mut s, true, &code)?;
        Channel::secure(s, true, &key, &header)
    })();
    let mut session = session
        .context("Code incorrect, expired or already used. Request a new code on the receiver")?;
    session.write_all(b"pair")?;
    let mut id = [0; 16];
    let mut key = [0; 32];
    session.read_exact(&mut id)?;
    session.read_exact(&mut key)?;
    let id = Uuid::from_bytes(id);
    let host = format!("{PREFIX}{ip}/{id}");
    let name = format!("pc-{}", ip.to_string().replace('.', "-"));
    let mut map = profiles()?;
    let old = map.get(&name).cloned();
    ensure!(
        old.as_deref().is_none_or(paired),
        "Alias already in use: {name}"
    );
    save(id, false, &key)?;
    session.write_all(b"save")?;
    let mut ack = [0];
    session.read_exact(&mut ack)?;
    ensure!(ack == [1], "Receiver did not save pairing");
    map.insert(name.clone(), host);
    save_profiles(&map)?;
    if let Some(old) = old {
        forget(&old)?;
    }
    Ok(name)
}

struct Invitation {
    code: String,
    expires: Instant,
    attempts: u8,
}
impl Invitation {
    fn new() -> Self {
        let n = Uuid::new_v4().as_u128() % 10_000_000_000;
        Self {
            code: format!("{n:010}"),
            expires: Instant::now() + Duration::from_secs(300),
            attempts: 0,
        }
    }
    fn show(&self, ip: Ipv4Addr) {
        eprintln!(
            "\n  RELAY   /   Receive connections\n\n  IP address    {ip}\n  Relay code    {} {}\n\n  Single use · expires in 5 minutes · keep private\n  Paired devices have full account access while serving.\n  P + Enter  New code    R + Enter  Revoke all and stop    Ctrl+C  Stop\n",
            &self.code[..5],
            &self.code[5..]
        );
    }
}
type Invite = Arc<Mutex<Option<Invitation>>>;
fn accept(mut s: TcpStream, invite: Invite) -> Result<()> {
    setup(&s)?;
    let peer = s.peer_addr()?;
    let mut header = [0; 16];
    s.read_exact(&mut header)?;
    let id = Uuid::from_bytes(header);
    if id.is_nil() {
        let (code, expiry) = {
            let mut guard = invite.lock().unwrap();
            let inv = guard.as_mut().context("No active invitation")?;
            ensure!(
                Instant::now() < inv.expires && inv.attempts < 5,
                "Invitation unavailable"
            );
            inv.attempts += 1;
            (inv.code.clone(), inv.expires)
        };
        let key = pake(&mut s, false, &code)?;
        let mut ch = Channel::secure(s, false, &key, &header)?;
        let mut confirm = [0; 4];
        ch.read_exact(&mut confirm)?;
        ensure!(&confirm == b"pair", "No pairing proof");
        {
            let mut guard = invite.lock().unwrap();
            ensure!(
                guard
                    .as_ref()
                    .is_some_and(|i| i.expires == expiry && Instant::now() < expiry),
                "Code consumed"
            );
            *guard = None;
        }
        let id = Uuid::new_v4();
        let key: Key = snow::Builder::new(PROTOCOL.parse()?)
            .generate_keypair()?
            .private
            .try_into()
            .map_err(|_| anyhow::anyhow!("Key generation failed"))?;
        ch.write_all(id.as_bytes())?;
        ch.write_all(&key)?;
        ch.read_exact(&mut confirm)?;
        ensure!(&confirm == b"save", "Incomplete pairing");
        // Serialize the final trust write with revocation.
        let _guard = invite.lock().unwrap();
        save(id, true, &key)?;
        ch.write_all(&[1])?;
        eprintln!(
            "  Paired {} · code consumed. Press P then Enter for another device.",
            peer.ip()
        );
        return Ok(());
    }
    let key = load(id, true)?;
    let mut ch = Channel::secure(s, false, &key, &header)?;
    let mut port = [0; 2];
    ch.read_exact(&mut port)?;
    let port = u16::from_be_bytes(port);
    ch.active()?;
    if port != 0 {
        let remote = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), TIMEOUT)?;
        ch.write_all(&[1])?;
        return tunnel(ch, Arc::new(remote));
    }
    ch.write_all(&[1])?;
    transport::handle(ch, true, &home()?.join("audit.jsonl"));
    Ok(())
}
pub fn tunnel(mut chan: Channel, local: Arc<TcpStream>) -> Result<()> {
    let mut writer = chan.writer()?;
    let copy = local.clone();
    thread::spawn(move || {
        let _ = io::copy(&mut copy.as_ref(), &mut writer);
        let _ = writer.write(&[]);
    });
    let _ = io::copy(&mut chan, &mut local.as_ref());
    let _ = local.shutdown(Shutdown::Write);
    Ok(())
}

pub fn address() -> Result<Ipv4Addr> {
    match local_ip_address::local_ip().context("Connect to a network first")? {
        std::net::IpAddr::V4(ip) if ip.is_private() || ip.is_loopback() || ip.is_link_local() => {
            Ok(ip)
        }
        _ => bail!("Pairing needs a private IPv4 network. Use SSH for public hosts."),
    }
}
pub fn listen(ip: Ipv4Addr) -> Result<TcpListener> {
    TcpListener::bind((ip, PORT)).with_context(|| {
        format!("Cannot listen on {ip}:{PORT}. Check whether another receiver is active")
    })
}
fn trusted() -> Result<Vec<PathBuf>> {
    let mut list = vec![];
    for file in fs::read_dir(home()?)? {
        let file = file?;
        let name = file.file_name();
        let name = name.to_string_lossy();
        if name
            .strip_prefix("trusted-")
            .and_then(|s| s.strip_suffix(".key"))
            .is_some_and(|s| Uuid::parse_str(s).is_ok())
        {
            list.push(file.path());
        }
    }
    Ok(list)
}
pub fn status() -> String {
    home()
        .ok()
        .and_then(|dir| fs::read_to_string(dir.join("pair-address")).ok())
        .and_then(|s| s.parse::<Ipv4Addr>().ok())
        .map(|ip| format!("Serving on {ip} · P + Enter in the first window for a code"))
        .unwrap_or_else(|| "Local or SSH receiver already running".into())
}
pub fn start(listener: TcpListener) -> Result<()> {
    let std::net::IpAddr::V4(ip) = listener.local_addr()?.ip() else {
        bail!("IPv4 required")
    };
    fs::write(home()?.join("pair-address"), ip.to_string())?;
    let count = trusted()?.len();
    let invite: Invite = Arc::new(Mutex::new(None));
    let control = invite.clone();
    let issue = move || {
        let code = Invitation::new();
        let mut guard = control.lock().unwrap();
        code.show(ip);
        *guard = Some(code);
    };
    if count == 0 {
        issue()
    } else {
        eprintln!(
            "  RELAY   /   {ip}   ·   {count} trusted device(s)\n  P + Enter  Pair another    R + Enter  Revoke all and stop    Ctrl+C  Stop"
        );
    }
    let open = invite.clone();
    thread::spawn(move || {
        let slots = Arc::new(());
        for socket in listener.incoming().flatten() {
            if Arc::strong_count(&slots) > 64 {
                continue;
            }
            let permit = slots.clone();
            let guard = open.clone();
            thread::spawn(move || {
                let _permit = permit;
                if accept(socket, guard).is_err() {
                    eprintln!(
                        "  Connection failed. For an expired or locked code press P then Enter."
                    );
                }
            });
        }
    });
    thread::spawn(move || {
        for line in io::stdin().lock().lines().map_while(Result::ok) {
            match line.trim().to_ascii_lowercase().as_str() {
                "p" => issue(),
                "r" => {
                    let mut guard = invite.lock().unwrap();
                    *guard = None;
                    let result = trusted().and_then(|paths| {
                        for path in paths {
                            fs::remove_file(path)?;
                        }
                        Ok(())
                    });
                    if let Err(e) = result {
                        eprintln!("Could not remove all pairings: {e}");
                        std::process::exit(1)
                    }
                    eprintln!("Pairings revoked. Receiver stopped.");
                    std::process::exit(0);
                }
                _ => eprintln!("  Press P then Enter for a fresh code, or Ctrl+C to stop."),
            }
        }
    });
    Ok(())
}

pub fn receive(loopback: bool) -> Result<Value> {
    if transport::socket_ready() {
        eprintln!(
            "Relay is already running. Use P then Enter in the original pairing window for a new code."
        );
        return Ok(Value::Null);
    }
    let ip = if loopback {
        Ipv4Addr::LOCALHOST
    } else {
        address()?
    };
    #[cfg(windows)]
    if !loopback && !setup::network_access()? {
        return Ok(Value::Null);
    }
    transport::serve_with(true, Some(listen(ip)?))
}

pub fn ask(ip: Option<String>) -> Result<String> {
    let prompt = |title: &str| -> Result<String> {
        eprint!("  {title}   ");
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        Ok(line.trim().into())
    };
    let ip = match ip {
        Some(ip) => ip,
        None => prompt("IP address")?,
    };
    let code = prompt("Relay code")?;
    eprintln!("  Connecting to {ip}...");
    let name = enroll(&ip, &code)?;
    transport::call(&name, Op::Inspect { hardware: false }, 30, None, None)
        .context("Paired, but the command check failed")?;
    Ok(name)
}
