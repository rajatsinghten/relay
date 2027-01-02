//! Iroh Anywhere pairing. SPAKE2 protects the one-time code. Noise gives every session
//! fresh keys and authenticates both peers before dispatching any request.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use iroh::EndpointId;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use std::{
    io::{BufRead, Cursor},
    net::{Shutdown, TcpStream},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

const TIMEOUT: Duration = Duration::from_secs(8);
const PREFIX: &str = "paired://iroh-";
const PROTOCOL: &str = "Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s";
type Key = [u8; 32];

fn open(id: EndpointId) -> Result<TcpStream> {
    let s = anywhere::dial(id)?;
    setup(&s)?;
    Ok(s)
}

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

fn pair_secret(code: &str, elevated: bool) -> String {
    if elevated {
        format!("ADMIN-{code}")
    } else {
        code.to_string()
    }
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

static ADMIN_KEYS: Mutex<BTreeMap<Uuid, Key>> = Mutex::new(BTreeMap::new());

fn save(id: Uuid, inbound: bool, key: &Key) -> Result<()> {
    if inbound && admin::SESSION.get().is_some() {
        ADMIN_KEYS.lock().unwrap().insert(id, *key);
        return Ok(());
    }
    let path = keyfile(id, inbound)?;
    let mut temp = tempfile::NamedTempFile::new_in(home()?)?;
    temp.write_all(key)?;
    temp.persist_noclobber(path)?;
    Ok(())
}

fn load(id: Uuid, inbound: bool) -> Result<Key> {
    if inbound && admin::SESSION.get().is_some() {
        return ADMIN_KEYS
            .lock()
            .unwrap()
            .get(&id)
            .copied()
            .context("Pair again in this administrator session");
    }
    fs::read(keyfile(id, inbound)?)
        .context("Device not trusted. Pair again")?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid saved key"))
}

fn route(host: &str) -> Result<(EndpointId, Uuid)> {
    let (peer, id) = host
        .strip_prefix(PREFIX)
        .and_then(|s| s.split_once('/'))
        .context("Invalid paired device")?;
    Ok((peer.parse()?, id.parse()?))
}

pub fn paired(host: &str) -> bool {
    host.starts_with(PREFIX)
}

pub fn forget(host: &str) -> Result<()> {
    let (_, id) = route(host)?;
    inventory::forget(host)?;
    let path = keyfile(id, false)?;
    if path.try_exists()? {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn connect(host: &str, port: u16) -> Result<Channel> {
    let (peer, id) = route(host)?;
    let key = load(id, false)?;
    let mut s = open(peer)?;
    s.write_all(id.as_bytes())?;
    let mut ch = Channel::secure(s, true, &key, id.as_bytes())
        .context("Device no longer trusted. Pair again")?;
    ch.write_all(&port.to_be_bytes())?;
    let mut ack = [0];
    ch.read_exact(&mut ack)
        .context("Receiver refused connection")?;
    ensure!(ack == [1], "Invalid receiver acknowledgement");
    ch.active()?;
    Ok(ch)
}

pub(crate) fn validate_alias(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty()
            && name != "local"
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
        "Alias must use only letters, numbers, '.', '_' or '-' (and cannot be 'local')"
    );
    Ok(())
}

fn enroll(
    peer: EndpointId,
    secret: &str,
    elevated: bool,
    custom_alias: Option<&str>,
) -> Result<String> {
    let custom = match custom_alias.map(str::trim).filter(|s| !s.is_empty()) {
        Some(alias) => {
            validate_alias(alias)?;
            ensure!(
                !alias.starts_with('-') && alias != "admin-",
                "Use a nonempty device alias without a leading hyphen"
            );
            ensure!(
                elevated || !alias.starts_with("admin-"),
                "The admin- prefix is reserved for administrator sessions"
            );
            let full = if elevated && !alias.starts_with("admin-") {
                format!("admin-{alias}")
            } else {
                alias.to_owned()
            };
            let map = profiles()?;
            ensure!(
                !map.contains_key(&full),
                "Alias '{full}' is already in use. Choose another name or remove it first"
            );
            Some(full)
        }
        None => None,
    };
    let mut s = open(peer)?;
    let header = [0; 16];
    s.write_all(&header)?;
    let session = (|| -> Result<Channel> {
        let code = pair_secret(secret, elevated);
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
    let host = format!("{PREFIX}{peer}/{id}");
    let default_name = {
        let base = format!("remote-{}", &peer.to_string()[..12]);
        if elevated {
            format!("admin-{base}")
        } else {
            base
        }
    };
    let name = custom.unwrap_or(default_name);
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
    secret: String,
    expires: Instant,
    attempts: u8,
}

impl Invitation {
    fn new() -> Self {
        Self {
            secret: URL_SAFE_NO_PAD.encode(Uuid::new_v4().as_bytes()),
            expires: Instant::now() + Duration::from_secs(300),
            attempts: 0,
        }
    }

    fn show(&self, peer: EndpointId) {
        let elevated = admin::SESSION.get().is_some();
        let access = if elevated {
            "Administrator access"
        } else {
            "Full account access"
        };
        let banner = menu::BANNER.join("\n  ");
        eprintln!(
            "\n  {banner}\n  Anywhere · {access} · v{}\n  Share privately. Single use, valid for 5 minutes.\n\n  Relay code\n  {}\n\n  P + Enter  New code    R + Enter  Revoke all and stop    Ctrl+C  Stop\n",
            env!("CARGO_PKG_VERSION"),
            pair_secret(&anywhere::ticket(peer, &self.secret), elevated)
        );
    }
}

type Invite = Arc<Mutex<Option<Invitation>>>;

fn accept(mut s: TcpStream, invite: Invite) -> Result<()> {
    setup(&s)?;
    let mut header = [0; 16];
    s.read_exact(&mut header)?;
    let id = Uuid::from_bytes(header);
    if id.is_nil() {
        let (secret, expiry) = {
            let mut guard = invite.lock().unwrap();
            let inv = guard.as_mut().context("No active invitation")?;
            ensure!(
                Instant::now() < inv.expires && inv.attempts < 5,
                "Invitation unavailable"
            );
            inv.attempts += 1;
            (inv.secret.clone(), inv.expires)
        };
        let code = pair_secret(&secret, admin::SESSION.get().is_some());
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
        eprintln!("  Paired · code consumed. Press P then Enter for another device.");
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

fn trusted() -> Result<Vec<PathBuf>> {
    if admin::SESSION.get().is_some() {
        return Ok(vec![]);
    }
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
        .and_then(|dir| fs::read_to_string(dir.join("pair-mode")).ok())
        .filter(|s| s == "Anywhere")
        .map(|_| "Serving via Anywhere · P + Enter in the first window for a code".into())
        .unwrap_or_else(|| "Local receiver already running".into())
}

pub fn start(ep: iroh::Endpoint) -> Result<()> {
    let peer = ep.id();
    fs::write(home()?.join("pair-mode"), "Anywhere")?;
    let count = trusted()?.len();
    let invite: Invite = Arc::new(Mutex::new(None));
    let control = invite.clone();
    let issue = move || {
        let code = Invitation::new();
        let mut guard = control.lock().unwrap();
        code.show(peer);
        *guard = Some(code);
    };
    if count == 0 {
        issue();
    } else {
        eprintln!(
            "\n  RELAY   /   Anywhere   ·   {count} trusted device(s)\n  P + Enter  Pair another    R + Enter  Revoke all and stop    Ctrl+C  Stop\n"
        );
    }
    let open = invite.clone();
    anywhere::listen(ep, move |socket| {
        if accept(socket, open.clone()).is_err() {
            eprintln!("  Anywhere handshake failed. Check the code or try again.");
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

pub fn receive(admin: bool) -> Result<Value> {
    if transport::socket_ready() {
        eprintln!(
            "Relay is already running. Use P then Enter in the original pairing window for a new code."
        );
        return Ok(Value::Null);
    }
    eprintln!("  Connecting to Iroh discovery and relays…");
    let ep = anywhere::bind()?;
    if admin {
        jobs::init()?;
        start(ep)?;
        loop {
            thread::park();
        }
    }
    transport::serve_with(true, Some(ep))
}

pub fn pair_with_info(code: &str, alias: Option<&str>) -> Result<(String, Value)> {
    let cleaned: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    ensure!(!cleaned.is_empty(), "No pairing code entered");
    let elevated = cleaned.starts_with("ADMIN-");
    let (id, secret) = anywhere::parse(cleaned.strip_prefix("ADMIN-").unwrap_or(&cleaned))?;
    let name = enroll(id, secret, elevated, alias)?;
    let info = transport::call(&name, Op::Inspect { hardware: false }, 30, None, None)
        .context("Paired, but the command check failed")?;
    inventory::paired(&name, &info)?;
    Ok((name, info))
}

pub fn ask(code: Option<String>, alias: Option<String>) -> Result<String> {
    let code = match code {
        Some(code) => code,
        None => {
            eprint!("  Relay code   ");
            let mut line = String::new();
            io::stdin().read_line(&mut line)?;
            line
        }
    };
    let alias = match alias {
        Some(a) => Some(a),
        None => {
            eprint!("  Alias (optional, Enter for default)   ");
            let mut line = String::new();
            io::stdin().read_line(&mut line)?;
            let trimmed = line.trim();
            (!trimmed.is_empty()).then(|| trimmed.to_owned())
        }
    };
    eprintln!("  Connecting to Anywhere receiver…");
    pair_with_info(&code, alias.as_deref()).map(|(name, _)| name)
}

#[cfg(test)]
mod pairing_tests {
    use super::*;

    #[test]
    fn elevated_code_is_distinct() {
        assert_ne!(
            pair_secret("secret-value", true),
            pair_secret("secret-value", false)
        );
        assert_eq!(pair_secret("secret-value", false), "secret-value");
    }

    #[test]
    fn alias_validation() {
        assert!(validate_alias("windows-pc").is_ok());
        assert!(validate_alias("dev_01.home").is_ok());
        for bad in ["", "local", "bad alias", "foo/bar", "a:b"] {
            assert!(validate_alias(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn session_keys_are_isolated() -> Result<()> {
        // Run in a separate process to avoid sharing the receiver globals with other tests.
        if std::env::var_os("RELAY_TEST_SESSION").is_none() {
            let status = Command::new(std::env::current_exe()?)
                .args(["--exact", "pair::pairing_tests::session_keys_are_isolated"])
                .env("RELAY_TEST_SESSION", "1")
                .status()?;
            ensure!(status.success(), "Session isolation check failed");
            return Ok(());
        }
        let dir = tempfile::tempdir()?;
        admin::SESSION.set(dir.path().to_owned()).unwrap();
        let old = Uuid::new_v4();
        fs::write(keyfile(old, true)?, [5; 32])?;
        assert!(load(old, true).is_err());
        let id = Uuid::new_v4();
        save(id, true, &[4; 32])?;
        assert_eq!(load(id, true)?, [4; 32]);
        assert!(!keyfile(id, true)?.exists());
        assert!(trusted()?.is_empty());
        Ok(())
    }
}
