//! Receiver-owned process handles. Only metadata survives a receiver restart.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, OnceLock},
    thread,
    time::{Duration, Instant},
};
use uuid::Uuid;

const HISTORY: usize = 4 * 1024 * 1024;
const PAGE: usize = 65536;
const LEASE: Duration = Duration::from_secs(30);
type Handle = Arc<Mutex<Job>>;
type Writer = Arc<Mutex<Box<dyn Write + Send>>>;
static JOBS: OnceLock<Mutex<BTreeMap<String, Handle>>> = OnceLock::new();
fn table() -> &'static Mutex<BTreeMap<String, Handle>> {
    JOBS.get_or_init(Default::default)
}
fn db() -> Result<rusqlite::Connection> {
    Ok(rusqlite::Connection::open(home()?.join("jobs.sqlite"))?)
}
pub fn init() -> Result<()> {
    db()?.execute_batch("CREATE TABLE IF NOT EXISTS jobs(id TEXT PRIMARY KEY, state TEXT, summary TEXT, updated INTEGER);
 UPDATE jobs SET state='lost' WHERE state IN ('running','stopping');
 DELETE FROM jobs WHERE updated < unixepoch()-2592000;")?;
    thread::spawn(|| {
        loop {
            thread::sleep(Duration::from_secs(30));
            table().lock().unwrap().retain(|_, j| {
                j.lock()
                    .unwrap()
                    .ended
                    .is_none_or(|t| t.elapsed() < Duration::from_secs(900))
            });
        }
    });
    Ok(())
}
#[derive(Serialize, Deserialize, Debug)]
pub enum Action {
    Tmux {
        name: String,
        cwd: Option<String>,
    },
    Start {
        argv: Vec<String>,
        cwd: Option<String>,
    },
    Create {
        name: String,
        shell: Option<String>,
        cwd: Option<String>,
    },
    List {
        terminals: bool,
    },
    Read {
        id: String,
        cursor: u64,
        wait: bool,
    },
    Claim {
        id: String,
        controller: String,
    },
    Input {
        id: String,
        lease: String,
        data: String,
        human: bool,
    },
    Resize {
        id: String,
        lease: String,
        cols: u16,
        rows: u16,
    },
    Release {
        id: String,
        lease: String,
    },
    Resume {
        id: String,
    },
    Stop {
        id: String,
    },
}
struct Lease {
    key: String,
    controller: String,
    updated: Instant,
}
#[derive(Default)]
struct History {
    chunks: VecDeque<(&'static str, Vec<u8>)>,
    start: u64,
    end: u64,
}
impl History {
    fn push(&mut self, kind: &'static str, data: &[u8]) {
        self.end += data.len() as u64;
        self.chunks.push_back((kind, data.to_vec()));
        while self.end - self.start > HISTORY as u64 || self.chunks.len() > 32768 {
            self.start += self.chunks.pop_front().unwrap().1.len() as u64;
        }
    }
    fn page(&self, cursor: u64) -> Value {
        let mut pos = self.start;
        let mut next = cursor.max(pos);
        let mut buf = Vec::new();
        let mut parts = vec![];
        for (kind, data) in &self.chunks {
            let offset = next.saturating_sub(pos) as usize;
            pos += data.len() as u64;
            if offset >= data.len() {
                continue;
            }
            let bytes = &data[offset..data.len().min(offset + PAGE - buf.len())];
            buf.extend_from_slice(bytes);
            next += bytes.len() as u64;
            parts.push(json!({"stream":kind,"length":bytes.len()}));
            if buf.len() == PAGE || parts.len() == 512 {
                break;
            }
        }
        json!({"output":String::from_utf8_lossy(&buf),"base64":STANDARD.encode(&buf),"segments":parts,"gap":cursor<self.start,"next_cursor":next,"more":next<self.end})
    }
}
struct Job {
    id: String,
    name: Option<String>,
    pid: u32,
    history: History,
    state: String,
    code: Option<i32>,
    ended: Option<Instant>,
    lease: Option<Lease>,
    paused: bool,
    writer: Option<Writer>,
    master: Option<Box<dyn MasterPty + Send>>,
    stop: std::sync::mpsc::Sender<()>,
}
impl Job {
    fn summary(&self) -> Value {
        json!({"id":self.id,"name":self.name,"pid":self.pid,"state":self.state,"exit_code":self.code,"paused":self.paused,"writer":self.lease.as_ref().filter(|l|l.updated.elapsed()<LEASE).map(|l|&l.controller)})
    }
    fn save(&self) -> Result<()> {
        db()?.execute(
            "INSERT OR REPLACE INTO jobs VALUES(?1,?2,?3,unixepoch())",
            rusqlite::params![self.id, self.state, self.summary().to_string()],
        )?;
        Ok(())
    }
    fn check(&mut self, key: &str) -> Result<()> {
        ensure!(!self.paused, "WRITER_PAUSED");
        let lease = self
            .lease
            .as_mut()
            .filter(|l| l.key == key && l.updated.elapsed() < LEASE)
            .context("LEASE_EXPIRED")?;
        lease.updated = Instant::now();
        Ok(())
    }
}
fn find(id: &str) -> Result<Handle> {
    let all = table().lock().unwrap();
    all.get(id)
        .or_else(|| {
            all.values()
                .find(|v| v.lock().unwrap().name.as_deref() == Some(id))
        })
        .cloned()
        .context("Unknown or expired session/job")
}
fn capture(
    mut r: impl Read + Send + 'static,
    job: Handle,
    kind: &'static str,
    reply: Option<Writer>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut buf = [0; 8192];
        let mut tail = Vec::new();
        while let Ok(n) = r.read(&mut buf) {
            if n == 0 {
                break;
            }
            if cfg!(windows)
                && let Some(w) = &reply
            {
                tail.extend_from_slice(&buf[..n]);
                if tail.windows(4).any(|s| s == b"\x1b[6n") {
                    let _ = w.lock().unwrap().write_all(b"\x1b[1;1R");
                }
                tail.drain(..tail.len().saturating_sub(3));
            }
            job.lock().unwrap().history.push(kind, &buf[..n]);
        }
    })
}
enum Process {
    Pipe(std::process::Child),
    Pty(Box<dyn portable_pty::Child + Send + Sync>),
}
impl Process {
    fn poll(&mut self) -> io::Result<Option<i32>> {
        match self {
            Self::Pipe(c) => Ok(c.try_wait()?.map(|s| s.code().unwrap_or(-1))),
            Self::Pty(c) => Ok(c.try_wait()?.map(|s| s.exit_code() as i32)),
        }
    }
    fn stop(&mut self, pid: u32, force: bool) {
        #[cfg(unix)]
        if pid > 1 {
            // The receiver creates a fresh process group for each command and PTY.
            unsafe {
                libc::kill(
                    -(pid as i32),
                    if force { libc::SIGKILL } else { libc::SIGTERM },
                );
            }
        }
        #[cfg(windows)]
        if pid > 1 {
            let mut cmd = Command::new("taskkill.exe");
            cmd.args(["/T", "/PID", &pid.to_string()]);
            if force {
                cmd.arg("/F");
            }
            let _ = cmd.output();
        }
        if force {
            match self {
                Self::Pipe(c) => {
                    let _ = c.kill();
                }
                Self::Pty(c) => {
                    let _ = c.kill();
                }
            }
        }
    }
}
fn start(name: Option<String>, argv: Vec<String>, cwd: Option<String>) -> Result<Value> {
    // Only the managed tmux constructor below supplies additional PTY arguments.
    let managed_tmux = (name.is_some() && argv.len() > 1).then(|| argv[2].clone());
    let mut all = table().lock().unwrap();
    ensure!(all.len() < 256, "Too many retained jobs");
    if let Some(ref n) = name {
        ensure!(
            !n.is_empty()
                && n.len() <= 64
                && n.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b)),
            "Invalid session name"
        );
        ensure!(
            !all.contains_key(n)
                && !all
                    .values()
                    .any(|v| v.lock().unwrap().name.as_ref() == Some(n)),
            "Session name in use"
        );
    }
    let dir = files::path(cwd.as_deref().unwrap_or("."))?;
    let (stop, rx) = std::sync::mpsc::channel();
    let mut j = Job {
        id: Uuid::new_v4().to_string(),
        name,
        pid: 0,
        history: History::default(),
        state: "running".into(),
        code: None,
        ended: None,
        lease: None,
        paused: false,
        master: None,
        writer: None,
        stop,
    };
    let exe = argv.first().context("Empty command")?;
    let mut readers = vec![];
    let (mut process, job) = if j.name.is_some() {
        let pair = native_pty_system().openpty(PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 0,
            pixel_height: 0,
        })?;
        let mut cmd = CommandBuilder::new(exe);
        cmd.cwd(dir);
        cmd.args(&argv[1..]);
        cmd.env("TERM", "xterm-256color");
        let reader = pair.master.try_clone_reader()?;
        let writer = Arc::new(Mutex::new(pair.master.take_writer()?));
        j.writer = Some(writer.clone());
        j.master = Some(pair.master);
        let child = pair.slave.spawn_command(cmd)?;
        j.pid = child.process_id().unwrap_or(0);
        drop(pair.slave);
        let job = Arc::new(Mutex::new(j));
        readers.push(capture(reader, job.clone(), "pty", Some(writer)));
        (Process::Pty(child), job)
    } else {
        let mut cmd = Command::new(exe);
        cmd.args(&argv[1..])
            .current_dir(dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        let mut child = cmd.spawn()?;
        j.pid = child.id();
        let job = Arc::new(Mutex::new(j));
        readers.push(capture(
            child.stdout.take().unwrap(),
            job.clone(),
            "stdout",
            None,
        ));
        readers.push(capture(
            child.stderr.take().unwrap(),
            job.clone(),
            "stderr",
            None,
        ));
        (Process::Pipe(child), job)
    };
    let summary = {
        let j = job.lock().unwrap();
        if let Err(e) = j.save() {
            process.stop(j.pid, true);
            return Err(e);
        }
        all.insert(j.id.clone(), job.clone());
        j.summary()
    };
    thread::spawn(move || {
        let mut stopping = None;
        let pid = job.lock().unwrap().pid;
        let code = loop {
            match process.poll() {
                Ok(Some(code)) => break Some(code),
                Err(_) => break None,
                Ok(None) => {}
            }
            if rx.try_recv().is_ok() {
                process.stop(pid, false);
                stopping = Some(Instant::now())
            }
            if stopping.is_some_and(|s| s.elapsed() > Duration::from_secs(2)) {
                process.stop(pid, true);
                stopping = None;
            }
            thread::sleep(Duration::from_millis(25));
        };
        drop(process);
        if let Some(socket) = managed_tmux {
            let _ = Command::new("tmux")
                .args(["-L", &socket, "kill-server"])
                .output();
        }
        let master = {
            let mut j = job.lock().unwrap();
            j.writer.take();
            j.master.take()
        };
        drop(master);
        let deadline = Instant::now() + Duration::from_secs(1);
        while readers.iter().any(|h| !h.is_finished()) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(10));
        }
        let mut j = job.lock().unwrap();
        j.state = if code.is_some() { "exited" } else { "lost" }.into();
        j.code = code;
        j.ended = Some(Instant::now());
        j.lease = None;
        if let Err(e) = j.save() {
            eprintln!("Job metadata: {e}");
        }
    });
    Ok(summary)
}
pub fn run(action: Action) -> Result<Value> {
    use Action::*;
    let id = match &action {
        Tmux { name, cwd } => {
            ensure!(cfg!(target_os = "linux"), "Managed tmux requires Linux");
            return start(
                Some(name.clone()),
                vec![
                    "tmux".into(),
                    "-L".into(),
                    format!("relay-{}", Uuid::new_v4()),
                    "-f".into(),
                    "/dev/null".into(),
                    "new-session".into(),
                ],
                cwd.clone(),
            );
        }
        Start { argv, cwd } => return start(None, argv.clone(), cwd.clone()),
        Create { name, shell, cwd } => {
            return start(
                Some(name.clone()),
                vec![shell.clone().unwrap_or_else(|| {
                    if cfg!(windows) {
                        "powershell.exe".into()
                    } else {
                        std::env::var("SHELL").unwrap_or("/bin/sh".into())
                    }
                })],
                cwd.clone(),
            );
        }
        List { terminals } => {
            let all = table().lock().unwrap();
            let mut jobs = vec![];
            for j in all.values() {
                let j = j.lock().unwrap();
                if j.name.is_some() == *terminals {
                    jobs.push(j.summary())
                }
            }
            let db = db()?;
            let mut query = db.prepare(
                "SELECT id,summary FROM jobs WHERE state='lost' ORDER BY updated DESC LIMIT 100",
            )?;
            for row in
                query.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
            {
                let (id, summary) = row?;
                let mut v: Value = serde_json::from_str(&summary)?;
                if !all.contains_key(&id) && v["name"].is_string() == *terminals {
                    v["state"] = json!("lost");
                    v["pid"] = Value::Null;
                    jobs.push(v)
                }
            }
            return Ok(json!({"jobs":jobs}));
        }
        Read { id, .. }
        | Claim { id, .. }
        | Stop { id }
        | Input { id, .. }
        | Release { id, .. }
        | Resume { id }
        | Resize { id, .. } => id,
    };
    let handle = find(id)?;
    if let Read { cursor, wait, .. } = action {
        let until = Instant::now() + Duration::from_millis(500);
        loop {
            let j = handle.lock().unwrap();
            ensure!(cursor <= j.history.end, "Invalid cursor");
            if !wait || cursor < j.history.end || j.ended.is_some() || Instant::now() >= until {
                let mut page = j.history.page(cursor);
                page["job"] = j.summary();
                return Ok(page);
            }
            drop(j);
            thread::sleep(Duration::from_millis(25));
        }
    }
    let mut j = handle.lock().unwrap();
    ensure!(j.ended.is_none(), "Process exited");
    match action {
        Stop { .. } => {
            if j.state == "running" {
                j.stop.send(())?;
                j.state = "stopping".into();
                j.save()?;
            }
        }
        Claim { controller, .. } => {
            ensure!(j.name.is_some() && !j.paused, "WRITER_PAUSED");
            ensure!(
                j.lease
                    .as_ref()
                    .is_none_or(|l| l.updated.elapsed() >= LEASE),
                "WRITER_BUSY"
            );
            let key = Uuid::new_v4().to_string();
            j.lease = Some(Lease {
                key: key.clone(),
                controller,
                updated: Instant::now(),
            });
            return Ok(json!({"lease":key,"job":j.summary()}));
        }
        Input {
            lease, data, human, ..
        } => {
            ensure!(data.len() <= 16384, "Input too long");
            if human {
                j.paused = true;
                j.lease = None;
            } else {
                j.check(&lease)?
            }
            let writer = j.writer.clone().context("No terminal")?;
            let mut w = writer
                .try_lock()
                .map_err(|_| anyhow::anyhow!("Writer busy"))?;
            drop(j);
            w.write_all(data.as_bytes())?;
            w.flush()?;
            return Ok(json!({"delivered":true}));
        }
        Release { lease, .. } => {
            j.check(&lease)?;
            j.lease = None;
        }
        Resume { .. } => j.paused = false,
        Resize {
            lease, cols, rows, ..
        } => {
            j.check(&lease)?;
            ensure!(
                (1..=1000).contains(&cols) && (1..=1000).contains(&rows),
                "Invalid size"
            );
            j.master.as_ref().context("Missing PTY")?.resize(PtySize {
                cols,
                rows,
                pixel_width: 0,
                pixel_height: 0,
            })?;
        }
        _ => unreachable!(),
    }
    Ok(j.summary())
}

pub fn resize_viewer(id: &str, cols: u16, rows: u16) -> Result<()> {
    if rows == 0 || cols == 0 {
        return Ok(());
    }
    let h = find(id)?;
    let j = h.lock().unwrap();
    if j.lease
        .as_ref()
        .is_none_or(|l| l.updated.elapsed() >= LEASE)
        && let Some(master) = &j.master
    {
        master.resize(PtySize {
            cols: cols.clamp(1, 1000),
            rows: rows.clamp(1, 1000),
            pixel_width: 0,
            pixel_height: 0,
        })?;
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_gaps_and_pagination() {
        let mut h = History::default();
        for _ in 0..513 {
            h.push("stdout", &[b'a'; 8192]);
        }
        let first = h.page(0);
        assert_eq!(first["gap"], true);
        assert_eq!(first["next_cursor"], 8192 + 65536);
        assert_eq!(first["more"], true);
        let end = h.page(h.end);
        assert_eq!(end["gap"], false);
        assert_eq!(end["output"], "");
    }
}
