use super::*;
use interprocess::TryClone;
use interprocess::local_socket::{ListenerOptions, Stream, prelude::*};
use std::io::{BufRead, IsTerminal};
pub const VERSION: u64 = 2;
const LIMIT: usize = 1024 * 1024;
pub fn send(w: &mut impl Write, v: &impl Serialize) -> Result<()> {
    let data = serde_json::to_vec(v)?;
    ensure!(data.len() <= LIMIT, "Frame too large");
    w.write_all(&(data.len() as u32).to_be_bytes())?;
    w.write_all(&data)?;
    w.flush()?;
    Ok(())
}
pub fn recv<T: serde::de::DeserializeOwned>(r: &mut impl Read) -> Result<T> {
    let mut len = [0; 4];
    r.read_exact(&mut len)
        .context("Channel closed or incomplete frame")?;
    let size = u32::from_be_bytes(len) as usize;
    ensure!(size <= LIMIT, "Frame too large");
    let mut buf = vec![0; size];
    r.read_exact(&mut buf)?;
    Ok(serde_json::from_slice(&buf)?)
}
fn name(id: String) -> Result<interprocess::local_socket::Name<'static>> {
    #[cfg(windows)]
    {
        Ok(id.to_ns_name::<interprocess::local_socket::GenericNamespaced>()?)
    }
    #[cfg(unix)]
    {
        Ok(home()?
            .join(id)
            .to_fs_name::<interprocess::local_socket::GenericFilePath>()?)
    }
}
fn socket() -> Result<Stream> {
    let id = fs::read_to_string(home()?.join("endpoint"))
        .context("RECEIVER_OFFLINE: start relay serve")?;
    Stream::connect(name(id)?).context("RECEIVER_OFFLINE: start relay serve")
}
pub fn bridge() -> Result<Value> {
    let mut conn = socket()?;
    let mut input = conn.try_clone()?;
    std::thread::spawn(move || {
        let _ = io::copy(&mut io::stdin().lock(), &mut input);
        // Wake a waiting viewer without leaving unread bytes on detach.
        // Linux resets a socket closed with pending input, losing a clean EOF.
        #[cfg(unix)]
        {
            let Stream::UdSocket(socket) = input;
            let _ = socket.inner().shutdown(std::net::Shutdown::Write);
        }
        // Named pipes have no half-close. Wake the reader with an empty frame.
        #[cfg(windows)]
        let _ = input.write_all(&0_u32.to_be_bytes());
    });
    let mut out = io::stdout().lock();
    let mut buf = [0; 16384];
    loop {
        let n = conn.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        out.flush()?;
    }
    Ok(Value::Null)
}
pub fn serve(auto: bool) -> Result<Value> {
    serve_with(auto, None)
}
pub fn serve_with(auto: bool, network: Option<pair::Listener>) -> Result<Value> {
    ensure!(
        auto || io::stdin().is_terminal(),
        "Interactive terminal required for approval"
    );
    let dir = home()?;
    let lock = fs::File::create(dir.join("serve.lock"))
        .with_context(|| format!("Cannot open receiver lock in {}", dir.display()))?;
    if let Err(e) = lock.try_lock() {
        if matches!(e, std::fs::TryLockError::WouldBlock) {
            eprintln!(
                "Relay is already running. Use the original receiver window to manage connections."
            );
            return Ok(Value::Null);
        }
        return Err(e.into());
    }
    #[cfg(unix)]
    if let Ok(stale) = fs::read_to_string(dir.join("endpoint")) {
        use std::os::unix::fs::FileTypeExt;
        let old = dir.join(&stale);
        if stale.starts_with("relay-")
            && !stale.contains('/')
            && fs::symlink_metadata(&old).is_ok_and(|m| m.file_type().is_socket())
        {
            fs::remove_file(old)?;
        }
    }
    let id = format!(
        "relay-{}",
        tempfile::Builder::new()
            .rand_bytes(22)
            .tempfile_in(&dir)?
            .path()
            .file_name()
            .unwrap()
            .to_string_lossy()
    );
    jobs::init()?;
    let listener = ListenerOptions::new()
        .name(name(id.clone())?)
        .create_sync()?;
    fs::write(dir.join("endpoint"), id)?;
    eprintln!("Relay ready. Trusted full-account access. Auto approval: {auto}");
    if let Some(network) = network {
        pair::start(network)?;
    } else {
        let _ = fs::remove_file(dir.join("pair-address"));
    }
    for conn in listener.incoming() {
        let conn = conn?;
        let audit = dir.join("audit.jsonl");
        std::thread::spawn(move || handle(conn, auto, &audit));
    }
    Ok(Value::Null)
}
pub fn handle(mut conn: impl Read + Write, auto: bool, audit: &Path) {
    let mut label = "handshake";
    let result = respond(&mut conn, auto, &mut label);
    if let Err(ref e) = result {
        let _ = send(&mut conn, &json!({"error":format!("{e:#}")}));
    }
    let event =
        json!({"time":chrono::Utc::now(),"operation":label,"success":result.is_ok(),"auto":auto});
    if let Ok(mut log) = fs::OpenOptions::new().create(true).append(true).open(audit) {
        let _ = writeln!(log, "{event}");
    }
}
fn respond(conn: &mut (impl Read + Write), auto: bool, label: &mut &'static str) -> Result<()> {
    send(
        conn,
        &json!({"version":VERSION,"os":std::env::consts::OS,"capabilities":["exec","files","scripts","inspect","jobs","pty","forward","wasm","sync","catalog"]}),
    )?;
    let version: u64 = recv(conn)?;
    ensure!(version == VERSION, "Incompatible protocol");
    let request: Request = recv(conn)?;
    *label = match request.action {
        Op::Exec { .. } => "exec",
        Op::Run { .. } => "script",
        Op::Visible { .. } | Op::VisibleCommand { .. } => "visible",
        Op::Inspect { .. } => "inspect",
        Op::Pull { .. } => "pull",
        Op::Push { .. } => "push",
        Op::Job { .. } => "job",
        Op::View { .. } => "viewer",
        Op::Forward { .. } => "forward",
        _ => "files",
    };
    if auto {
        match &request.action {
            Op::Job {
                action: jobs::Action::Start { argv, .. },
            }
            | Op::Exec {
                argv, shell: None, ..
            } => eprintln!(
                "Starting {:?} ({} arguments)",
                argv.first(),
                argv.len().saturating_sub(1)
            ),
            Op::Job {
                action: jobs::Action::Claim { id, controller },
            } => eprintln!("Writer request from {controller:?} for {id:?}"),
            Op::Job {
                action: jobs::Action::Create { name, .. },
            } => eprintln!("Opening terminal {name:?}"),
            Op::Forward { port } => eprintln!("Forwarding loopback port {port}"),
            Op::VisibleCommand { argv, .. } => eprintln!("Visible command {:?}", argv.first()),
            Op::Visible { runtime, .. } => eprintln!("Launch visible {runtime:?} script"),
            Op::Run { runtime, .. } => eprintln!("Running {runtime:?} script"),
            Op::Exec { .. } => eprintln!("Executing shell command"),
            _ => {}
        }
    }
    if !auto {
        static APPROVAL: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = APPROVAL.lock().unwrap();
        eprintln!(
            "Request {:?} with {} transfer entries. Full account. Type yes to approve:",
            match &request.action {
                Op::Job {
                    action: jobs::Action::Input { id, .. },
                } => format!("terminal input for {id} (hidden)"),
                Op::Job {
                    action: jobs::Action::Release { id, .. },
                } => format!("Release writer for {id}"),
                Op::Job {
                    action: jobs::Action::Resize { id, .. },
                } => format!("Resize {id}"),
                _ => format!("{:?}", request.action),
            },
            request.manifest.len()
        );
        let mut line = String::new();
        io::stdin().lock().read_line(&mut line)?;
        ensure!(line.trim() == "yes", "DENIED");
    }
    send(conn, &json!({"accepted":true}))?;
    if let Op::View {
        id,
        cursor,
        interactive,
        ..
    } = request.action
    {
        return terminal::stream(conn, id, cursor, interactive);
    }
    if let Op::Push {
        path,
        overwrite,
        revision,
    } = &request.action
    {
        let result = files::receive(
            conn,
            &request.manifest,
            &files::path(path)?,
            *overwrite,
            revision.as_deref(),
        )?;
        return send(conn, &json!({"result":result}));
    }
    let staged = if request.manifest.is_empty() {
        None
    } else {
        let temp = tempfile::tempdir()?;
        files::receive(
            conn,
            &request.manifest,
            &temp.path().join("data"),
            false,
            None,
        )?;
        Some(temp)
    };
    let input = staged.as_ref().map(|s| s.path().join("data"));
    if let Op::Pull { path } = &request.action {
        let p = files::path(path)?;
        let entries = files::manifest(&p)?;
        send(conn, &json!({"manifest":entries}))?;
        files::transmit(conn, &entries, &p)?;
    } else {
        let result = worker::run(request, input)?;
        send(conn, &json!({"result":result}))?;
    }
    Ok(())
}
pub fn validate(s: &str) -> Result<()> {
    ensure!(
        !s.is_empty()
            && !s.starts_with('-')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-@:%".contains(&b)),
        "Invalid SSH destination"
    );
    Ok(())
}
pub fn call(
    device: &str,
    action: Op,
    timeout: u64,
    input: Option<PathBuf>,
    output: Option<(PathBuf, bool)>,
) -> Result<Value> {
    ensure!(
        (1..=86400).contains(&timeout),
        "Timeout must be 1..86400 seconds"
    );
    let manifest = input
        .as_deref()
        .map(files::manifest)
        .transpose()?
        .unwrap_or_default();
    let req = Request {
        action,
        timeout,
        manifest,
    };
    let mut result = if device == "local" {
        let mut s = socket()?;
        exchange(&mut s.try_clone()?, &mut s, req, input, output)?
    } else {
        let map = profiles()?;
        let host = map.get(device).context("Unknown device")?;
        if pair::paired(host) {
            let mut ch = pair::connect(host, 0).with_context(|| inventory::hint(device))?;
            let mut writer = ch.writer()?;
            let inspecting = matches!(req.action, Op::Inspect { .. });
            let value = exchange(&mut ch, &mut writer, req, input, output)?;
            if let Err(e) = inventory::record(device, host, inspecting.then_some(&value)) {
                eprintln!("Relay device metadata: {e:#}")
            }
            value
        } else {
            validate(host)?;
            let (mut ssh, bridge) = extensions::ssh(device, host)?;
            let mut child = ssh
                .args(["-oClearAllForwardings=yes", "--", host, bridge])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .context("Start OpenSSH")?;
            let response = exchange(
                &mut child.stdout.take().unwrap(),
                &mut child.stdin.take().unwrap(),
                req,
                input,
                output,
            );
            if response.is_err() {
                let _ = child.kill();
            }
            let status = child.wait()?;
            let result = response.context(
                "SSH exchange failed. Check route, verified host key, credentials and receiver",
            )?;
            ensure!(
                status.success(),
                "SSH closed abnormally. Check outcome before retrying"
            );
            result
        }
    };
    if !result.is_null() {
        result["device"] = json!(device);
    }
    Ok(result)
}
pub fn response(r: &mut impl Read) -> Result<Value> {
    let v: Value = recv(r)?;
    if let Some(e) = v["error"].as_str() {
        bail!("{e}")
    }
    Ok(v)
}
fn exchange(
    r: &mut impl Read,
    w: &mut impl Write,
    req: Request,
    input: Option<PathBuf>,
    output: Option<(PathBuf, bool)>,
) -> Result<Value> {
    let hello = response(r)?;
    ensure!(hello["version"] == VERSION, "Incompatible protocol");
    send(w, &VERSION)?;
    send(w, &req)?;
    ensure!(response(r)?["accepted"] == true, "Not accepted");
    if let Op::View {
        interactive, json, ..
    } = req.action
    {
        return terminal::viewer(r, w, interactive, json);
    }
    if let Some(p) = input {
        files::transmit(w, &req.manifest, &p)?;
    }
    let v = response(r)?;
    if let Some((dest, overwrite)) = output {
        let manifest: Vec<files::Entry> = serde_json::from_value(v["manifest"].clone())?;
        files::receive(r, &manifest, &dest, overwrite, None)
    } else {
        let mut result = v["result"].clone();
        ensure!(result.is_object(), "Invalid result");
        if matches!(req.action, Op::Inspect { .. }) {
            result["protocol"] = hello;
        }
        Ok(result)
    }
}
pub fn socket_ready() -> bool {
    socket().is_ok()
}
