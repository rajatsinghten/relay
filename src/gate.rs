//! Linux-only restricted endpoint. Never dispatch a restricted request to the trusted worker.
use super::*;
use grants::{Grant, Scope};
use sha2::{Digest, Sha256};
use std::{
    ffi::CString,
    fs::File,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            fs::{MetadataExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    time::Duration,
};
use transport::{recv, send};
const MAX: u64 = 16 * 1024 * 1024;
fn uid() -> u32 {
    unsafe { libc::geteuid() }
}
fn peer(s: &UnixStream) -> Result<u32> {
    let mut cred = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut size = std::mem::size_of_val(&cred) as libc::socklen_t;
    // SAFETY: the initialized buffer and its byte count live for the whole syscall.
    let rc = unsafe {
        libc::getsockopt(
            s.as_raw_fd(),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut size,
        )
    };
    ensure!(rc == 0 && cred.pid > 0, "Cannot identify local peer");
    Ok(cred.uid)
}
fn socket(owner: u32) -> PathBuf {
    format!("/tmp/relay-access-{owner}.sock").into()
}
pub fn bridge(owner: u32) -> Result<Value> {
    ensure!(owner != uid() && uid() != 0, "Invalid bridge account");
    ensure!(
        std::env::var("SSH_ORIGINAL_COMMAND").as_deref() == Ok("relay bridge --stdio"),
        "Only the Relay bridge is allowed"
    );
    let mut stream = UnixStream::connect(socket(owner))?;
    ensure!(peer(&stream)? == owner, "Untrusted receiver");
    let mut tx = stream.try_clone()?;
    std::thread::spawn(move || {
        let _ = io::copy(&mut io::stdin().lock(), &mut tx);
        let _ = tx.shutdown(std::net::Shutdown::Write);
    });
    let mut out = io::stdout().lock();
    let mut buf = [0; 16384];
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
        out.flush()?
    }
    Ok(Value::Null)
}
pub fn serve() -> Result<Value> {
    ensure!(uid() != 0, "Use a non-root owner");
    let dir = grants::dir()?;
    let lock = File::create(dir.join("gate.lock"))?;
    lock.try_lock()?;
    let path = socket(uid());
    if let Ok(meta) = path.symlink_metadata() {
        ensure!(meta.uid() == uid(), "Socket path occupied");
        fs::remove_file(&path)?;
    }
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o666))?;
    eprintln!("Restricted socket ready for owner {}", uid());
    let active = std::sync::Arc::new(());
    for stream in listener.incoming() {
        let mut s = stream?;
        let Ok(user) = peer(&s) else { continue };
        if std::sync::Arc::strong_count(&active) > 8 {
            continue;
        }
        let slot = active.clone();
        if user == uid() || user == 0 {
            continue;
        }
        let audit = dir.join("gate.jsonl");
        std::thread::spawn(move || {
            let _slot = slot;
            let mut record = json!({"uid":user,"time":grants::now()});
            let result = handle(&mut s, user, &mut record);
            record["success"] = json!(result.is_ok());
            if let Err(e) = result {
                let _ = send(&mut s, &json!({"error":format!("{e:#}")}));
            }
            if let Ok(mut f) = fs::OpenOptions::new().append(true).create(true).open(audit) {
                let _ = writeln!(f, "{record}");
            }
        });
    }
    Ok(Value::Null)
}
fn clean(p: &str) -> Result<()> {
    ensure!(
        !p.is_empty()
            && p.len() <= 4096
            && !p.contains(['\\', ':', '\0'])
            && (p == "." || p.split('/').all(|v| !matches!(v, "" | "." | ".."))),
        "OUT_OF_SCOPE"
    );
    Ok(())
}
#[repr(C)]
struct How {
    flags: u64,
    mode: u64,
    resolve: u64,
}
fn open(root: &File, p: &str) -> io::Result<File> {
    let name = CString::new(p)?;
    // RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_XDEV.
    let how = How {
        flags: (libc::O_PATH | libc::O_CLOEXEC) as u64,
        mode: 0,
        resolve: 0x08 | 0x04 | 0x01,
    };
    // SAFETY: kernel receives a live directory descriptor, C string and sized open_how.
    let fd = unsafe {
        libc::syscall(
            libc::SYS_openat2,
            root.as_raw_fd(),
            name.as_ptr(),
            &how,
            std::mem::size_of::<How>(),
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: successful openat2 returns a new owned descriptor.
    Ok(unsafe { File::from_raw_fd(fd as i32) })
}
pub fn root(g: &Grant) -> Result<File> {
    let r = File::open(&g.root)?;
    let m = r.metadata()?;
    ensure!(
        (m.dev(), m.ino()) == (g.dev, g.ino) && m.uid() == uid() && m.mode() & 0o022 == 0,
        "Grant root changed"
    );
    open(&r, ".").context("openat2 required")
}
fn pinned(f: &File) -> PathBuf {
    format!("/proc/self/fd/{}", f.as_raw_fd()).into()
}
fn checked(root: &File, p: &str) -> Result<Option<File>> {
    clean(p)?;
    let f = match open(root, p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        other => other?,
    };
    let m = f.metadata()?;
    ensure!(
        m.uid() == uid()
            && m.mode() & 0o022 == 0
            && (m.is_dir() || (m.is_file() && m.nlink() == 1)),
        "Unsafe file, ownership, permissions or hard link"
    );
    Ok(Some(f))
}
fn existing(root: &File, p: &str) -> Result<File> {
    checked(root, p)?.context("Not found")
}
fn parent(root: &File, p: &str) -> Result<(File, String)> {
    clean(p)?;
    ensure!(p != ".", "Cannot mutate root");
    let (dir, name) = p.rsplit_once('/').unwrap_or((".", p));
    let fd = existing(root, dir)?;
    ensure!(fd.metadata()?.is_dir(), "Expected directory");
    Ok((fd, name.to_owned()))
}
fn bytes(f: &File) -> Result<Vec<u8>> {
    ensure!(f.metadata()?.is_file(), "Expected regular file");
    let mut data = vec![];
    File::open(pinned(f))?
        .take(MAX + 1)
        .read_to_end(&mut data)?;
    ensure!(
        data.len() as u64 <= MAX && f.metadata()?.nlink() == 1,
        "Size or link limit"
    );
    Ok(data)
}
fn hash(v: &[u8]) -> String {
    format!("{:x}", Sha256::digest(v))
}
fn write(
    root: &File,
    path: &str,
    data: &[u8],
    replace: bool,
    expected: Option<&str>,
) -> Result<Value> {
    let (dir, name) = parent(root, path)?;
    let dest = pinned(&dir).join(&name);
    let old = checked(&dir, &name)?;
    ensure!(old.is_none() || replace, "Destination exists");
    if let Some(rev) = expected {
        ensure!(
            hash(&bytes(old.as_ref().context("CONFLICT")?)?) == rev,
            "CONFLICT"
        )
    }
    let mut tmp = tempfile::NamedTempFile::new_in(pinned(&dir))?;
    tmp.write_all(data)?;
    if let Some(old) = old {
        ensure!(old.metadata()?.is_file(), "Expected regular file");
        tmp.as_file()
            .set_permissions(fs::Permissions::from_mode(old.metadata()?.mode() & 0o755))?;
        tmp.persist(dest)?;
    } else {
        tmp.persist_noclobber(dest)?;
    }
    Ok(json!({"path":path,"revision":hash(data),"sha256":hash(data),"bytes":data.len()}))
}
fn walk(
    root: &File,
    path: &str,
    search: Option<(&str, bool, usize, Option<&str>)>,
) -> Result<Value> {
    let mut stack = vec![path.to_owned()];
    let mut hits = vec![];
    let mut skipped = 0;
    let mut visited = 0;
    let glob = match search {
        Some((pattern, false, ..)) => Some(glob::Pattern::new(pattern)?),
        _ => None,
    };
    let today = chrono::Local::now().date_naive();
    let date = match search.and_then(|s| s.3) {
        None => None,
        Some("today") => Some(today),
        Some("yesterday") => today.pred_opt(),
        Some(s) => Some(chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")?),
    };
    let mut budget = 64 * 1024 * 1024;
    while let Some(dir) = stack.pop() {
        let fd = existing(root, &dir)?;
        for entry in fs::read_dir(pinned(&fd))? {
            visited += 1;
            ensure!(visited <= 10000, "Search scope too large");
            let name = entry?
                .file_name()
                .into_string()
                .map_err(|_| anyhow::anyhow!("Invalid UTF-8"))?;
            let p = if dir == "." {
                name.clone()
            } else {
                format!("{dir}/{name}")
            };
            let Ok(Some(f)) = checked(root, &p) else {
                skipped += 1;
                continue;
            };
            if let Some((pattern, grep, ..)) = search {
                let meta = f.metadata()?;
                if meta.is_dir() {
                    stack.push(p.clone())
                }
                if let Some(day) = date
                    && chrono::DateTime::<chrono::Local>::from(meta.modified()?).date_naive() != day
                {
                    continue;
                }
                if grep {
                    if !meta.is_file() || meta.len() > MAX {
                        continue;
                    }
                    ensure!(budget >= meta.len(), "Search byte limit exceeded");
                    budget -= meta.len();
                    if !String::from_utf8_lossy(&bytes(&f)?).contains(pattern) {
                        continue;
                    }
                } else if !glob.as_ref().unwrap().matches(&name) {
                    continue;
                }
            }
            hits.push(p)
        }
    }
    hits.sort();
    let start = search.map_or(0, |s| s.2).min(hits.len());
    let end = (start + 100).min(hits.len());
    Ok(
        json!({"entries":&hits[start..end],"skipped":skipped,"next_cursor":(end<hits.len()).then_some(end),"truncated":end<hits.len()}),
    )
}
fn perform(g: &Grant, r: &File, op: Op, data: Vec<u8>) -> Result<Value> {
    match op {
        Op::Inspect { hardware: false } => Ok(json!({"scope":g.access,"grant":g.id,"wasm":g.wasm})),
        Op::Probe { path } => match checked(r, &path)? {
            None => Ok(json!({"kind":"missing"})),
            Some(f) if f.metadata()?.is_dir() => Ok(json!({"kind":"dir"})),
            Some(f) => Ok(json!({"kind":"file","revision":hash(&bytes(&f)?)})),
        },
        Op::Ls { path } => walk(r, &path, None),
        Op::Search {
            root,
            pattern,
            grep,
            cursor,
            modified,
        } => walk(
            r,
            &root,
            Some((&pattern, grep, cursor, modified.as_deref())),
        ),
        Op::Stat { path } => {
            let f = existing(r, &path)?;
            let m = f.metadata()?;
            let revision = if m.is_file() {
                Some(hash(&bytes(&f)?))
            } else {
                None
            };
            Ok(json!({"path":path,"directory":m.is_dir(),"revision":revision,"bytes":m.len()}))
        }
        Op::Cat { path } => {
            let b = bytes(&existing(r, &path)?)?;
            ensure!(b.len() <= 131072, "Use pull");
            Ok(json!({"stdout":String::from_utf8(b)?}))
        }
        Op::Range {
            path,
            offset,
            limit,
        } => files::range(&bytes(&existing(r, &path)?)?, offset, limit),
        Op::Wasm { value } if g.wasm => sandbox::evaluate(&data, value),
        Op::Push {
            path,
            overwrite,
            revision,
        } => write(r, &path, &data, overwrite, revision.as_deref()),
        Op::Patch { path, revision } => {
            let old = String::from_utf8(bytes(&existing(r, &path)?)?)?;
            let diff = String::from_utf8(data)?;
            let updated = diffy::apply(&old, &diffy::Patch::from_str(&diff)?)?;
            ensure!(updated.len() as u64 <= MAX, "Patch too large");
            write(r, &path, updated.as_bytes(), true, Some(&revision))
        }
        Op::Touch { path } => write(r, &path, &[], false, None),
        Op::Mkdir { path } => {
            let (d, n) = parent(r, &path)?;
            fs::create_dir(pinned(&d).join(n))?;
            Ok(json!({"path":path}))
        }
        Op::Rm {
            path,
            recursive: false,
        } => {
            let (d, n) = parent(r, &path)?;
            let f = existing(&d, &n)?;
            let dest = pinned(&d).join(n);
            if f.metadata()?.is_dir() {
                fs::remove_dir(dest)?
            } else {
                fs::remove_file(dest)?
            }
            Ok(json!({"removed":path}))
        }
        Op::Mv { path, to } => {
            let (a, x) = parent(r, &path)?;
            let (b, y) = parent(r, &to)?;
            existing(&a, &x)?;
            let x = CString::new(x)?;
            let y = CString::new(y)?;
            // SAFETY: names are single components and both parent descriptors stay pinned.
            if unsafe {
                libc::renameat2(
                    a.as_raw_fd(),
                    x.as_ptr(),
                    b.as_raw_fd(),
                    y.as_ptr(),
                    libc::RENAME_NOREPLACE,
                )
            } != 0
            {
                return Err(io::Error::last_os_error().into());
            }
            Ok(json!({"path":to}))
        }
        _ => bail!("OUT_OF_SCOPE"),
    }
}
struct Checked<'a>(&'a mut UnixStream, &'a Grant);
impl Read for Checked<'_> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.1.check().map_err(io::Error::other)?;
        self.0.read(b)
    }
}
impl Write for Checked<'_> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.1.check().map_err(io::Error::other)?;
        self.0.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}
fn handle(s: &mut UnixStream, user: u32, record: &mut Value) -> Result<()> {
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    s.set_write_timeout(Some(Duration::from_secs(5)))?;
    let g = Grant::connect(user)?;
    record["grant"] = json!(g.id);
    send(
        s,
        &json!({"version":transport::VERSION,"os":"linux","capabilities":["restricted-files"],"wasm":g.wasm,"scope":g.access}),
    )?;
    ensure!(recv::<u64>(s)? == transport::VERSION, "Version mismatch");
    let req: Request = recv(s)?;
    record["operation"] = serde_json::to_value(&req.action)?["op"].clone();
    let upload = matches!(
        req.action,
        Op::Push { .. } | Op::Patch { .. } | Op::Wasm { .. }
    );
    if upload {
        ensure!(
            files::single(
                &req.manifest,
                if matches!(req.action, Op::Wasm { .. }) {
                    262144
                } else {
                    MAX
                }
            ),
            "Expected one bounded file"
        )
    } else {
        ensure!(req.manifest.is_empty(), "Unexpected payload")
    }
    let risky = match req.action {
        Op::Inspect { hardware: false }
        | Op::Ls { .. }
        | Op::Stat { .. }
        | Op::Search { .. }
        | Op::Range { .. }
        | Op::Cat { .. }
        | Op::Pull { .. }
        | Op::Probe { .. } => false,
        Op::Wasm { .. } if g.wasm => true,
        Op::Push { .. }
        | Op::Patch { .. }
        | Op::Touch { .. }
        | Op::Mkdir { .. }
        | Op::Mv { .. }
        | Op::Rm {
            recursive: false, ..
        } if g.access == Scope::Folder => true,
        _ => bail!("OUT_OF_SCOPE"),
    };
    g.approve(&req, risky)?;
    send(s, &json!({"accepted":true}))?;
    let data = if upload {
        let tmp = tempfile::tempdir_in(grants::dir()?)?;
        let dst = tmp.path().join("upload");
        files::receive(&mut Checked(s, &g), &req.manifest, &dst, false, None)?;
        fs::read(dst)?
    } else {
        vec![]
    };
    let r = root(&g)?;
    if let Op::Pull { path } = req.action {
        let data = bytes(&existing(&r, &path)?)?;
        let tmp = tempfile::NamedTempFile::new_in(grants::dir()?)?;
        fs::write(tmp.path(), data)?;
        let m = files::manifest(tmp.path())?;
        let mut writer = Checked(s, &g);
        send(&mut writer, &json!({"manifest":m}))?;
        return files::transmit(&mut writer, &m, tmp.path());
    }
    let _guard = if risky { Some(grants::lock()?) } else { None };
    g.check()?;
    let result = perform(&g, &r, req.action, data)?;
    drop(_guard);
    send(&mut Checked(s, &g), &json!({"result":result}))
}
