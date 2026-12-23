//! Owner-only grant store. The restricted protocol never exposes admin operations.
use super::*;
use clap::ValueEnum;
#[cfg(target_os = "linux")]
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Args)]
pub struct Options {
    /// Numeric UID of a dedicated, locked-down SSH account. One identity per account.
    #[arg(long)]
    uid: u32,
    #[arg(long)]
    root: PathBuf,
    #[arg(long, value_enum, default_value = "read")]
    access: Scope,
    #[arg(long, value_enum, default_value = "ask")]
    approval: Approval,
    #[arg(long, value_enum, default_value = "once")]
    duration: Lifetime,
    /// Permit bounded import-free WebAssembly execution.
    #[arg(long)]
    wasm: bool,
}
#[derive(Serialize, Deserialize, ValueEnum, Copy, Clone, PartialEq)]
pub enum Scope {
    Read,
    Folder,
}
#[derive(Serialize, Deserialize, ValueEnum, Copy, Clone, PartialEq)]
pub enum Approval {
    Ask,
    Risky,
    Auto,
}
#[derive(Serialize, Deserialize, ValueEnum, Copy, Clone, PartialEq)]
enum Lifetime {
    Once,
    Day,
    UntilRevoked,
}
#[derive(Serialize, Deserialize)]
pub struct Grant {
    pub id: Uuid,
    pub uid: u32,
    pub root: PathBuf,
    pub dev: u64,
    pub ino: u64,
    pub access: Scope,
    pub approval: Approval,
    pub wasm: bool,
    expires: Option<i64>,
    once: bool,
    connection: Option<Uuid>,
}
pub fn dir() -> Result<PathBuf> {
    let dir = home()?.join("access");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}
pub fn lock() -> Result<fs::File> {
    let f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(dir()?.join("lock"))?;
    f.lock()?;
    Ok(f)
}
pub fn now() -> i64 {
    chrono::Utc::now().timestamp()
}
fn store(path: &Path, data: &impl Serialize) -> Result<()> {
    let tmp = tempfile::NamedTempFile::new_in(dir()?)?;
    serde_json::to_writer(&tmp, data)?;
    tmp.persist(path)?;
    Ok(())
}
fn records(prefix: &str) -> Result<Vec<PathBuf>> {
    let mut out = vec![];
    for p in fs::read_dir(dir()?)? {
        let p = p?;
        if p.file_name().to_string_lossy().starts_with(prefix) {
            out.push(p.path())
        }
    }
    Ok(out)
}
#[cfg(target_os = "linux")]
fn entry(uid: u32) -> Result<PathBuf> {
    Ok(dir()?.join(format!("grant-{uid}")))
}
#[cfg(target_os = "linux")]
fn load(uid: u32) -> Result<Grant> {
    let g: Grant = serde_json::from_slice(&fs::read(entry(uid)?).context("NO_GRANT")?)?;
    ensure!(
        g.uid == uid && g.expires.is_none_or(|e| now() < e),
        "EXPIRED"
    );
    Ok(g)
}
pub fn grant(opts: Options) -> Result<Value> {
    #[cfg(not(target_os = "linux"))]
    {
        let _ = opts;
        bail!("Restricted hosting requires Linux openat2")
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::MetadataExt;
        ensure!(
            opts.uid != 0 && opts.uid != unsafe { libc::geteuid() },
            "Use a separate non-root SSH UID"
        );
        let root = opts.root.canonicalize()?;
        let private = home()?.canonicalize()?;
        ensure!(
            root.is_dir() && !root.starts_with(&private) && !private.starts_with(&root),
            "Choose a dedicated directory outside Relay state"
        );
        let info = root.metadata()?;
        ensure!(
            info.uid() == unsafe { libc::geteuid() } && info.mode() & 0o022 == 0,
            "Root must be owner-controlled"
        );
        let g = Grant {
            id: Uuid::new_v4(),
            uid: opts.uid,
            root,
            dev: info.dev(),
            ino: info.ino(),
            access: opts.access,
            approval: opts.approval,
            wasm: opts.wasm,
            expires: (opts.duration == Lifetime::Day).then(|| now() + 86400),
            once: opts.duration == Lifetime::Once,
            connection: None,
        };
        super::gate::root(&g)?;
        let _lock = lock()?;
        ensure!(
            !entry(opts.uid)?.try_exists()?,
            "Revoke previous grant first"
        );
        store(&entry(opts.uid)?, &g)?;
        Ok(json!(g))
    }
}
pub fn list(pending: bool) -> Result<Value> {
    let _lock = lock()?;
    let mut rows = vec![];
    for path in records(if pending { "pending-" } else { "grant-" })? {
        let mut v: Value = serde_json::from_slice(&fs::read(&path)?)?;
        if pending {
            if v["expires"].as_i64().unwrap_or_default() <= now() {
                fs::remove_file(path)?;
                continue;
            }
        } else {
            v["expired"] = json!(v["expires"].as_i64().is_some_and(|e| e <= now()));
        }
        rows.push(v);
    }
    Ok(json!({"entries":rows}))
}
pub fn revoke(id: Uuid) -> Result<Value> {
    let _lock = lock()?;
    for p in records("grant-")? {
        let g: Grant = serde_json::from_slice(&fs::read(&p)?)?;
        if g.id == id {
            fs::remove_file(p)?;
            for path in records("pending-")? {
                let v: Value = serde_json::from_slice(&fs::read(&path)?)?;
                if v["grant"] == json!(id) {
                    fs::remove_file(path)?;
                }
            }
            return Ok(json!({"revoked":id}));
        }
    }
    bail!("Unknown grant")
}
pub fn decide(id: Uuid, allow: bool) -> Result<Value> {
    let _lock = lock()?;
    let p = dir()?.join(format!("pending-{id}"));
    let mut v: Value = serde_json::from_slice(&fs::read(&p)?)?;
    ensure!(
        v["expires"].as_i64().unwrap_or_default() > now() && v["decision"].is_null(),
        "Invalid or expired approval"
    );
    v["decision"] = json!(allow);
    store(&p, &v)?;
    Ok(json!({"id":id,"approved":allow}))
}
#[cfg(target_os = "linux")]
impl Grant {
    pub fn connect(uid: u32) -> Result<Self> {
        let _lock = lock()?;
        let mut g = load(uid)?;
        if g.once {
            ensure!(g.connection.is_none(), "Grant consumed");
            g.connection = Some(Uuid::new_v4());
            store(&entry(uid)?, &g)?;
        }
        Ok(g)
    }
    pub fn check(&self) -> Result<()> {
        let current = load(self.uid)?;
        ensure!(
            current.id == self.id && current.connection == self.connection,
            "REVOKED"
        );
        Ok(())
    }
    pub fn approve(&self, req: &Request, risky: bool) -> Result<()> {
        if self.approval == Approval::Auto || (self.approval == Approval::Risky && !risky) {
            return self.check();
        }
        let id = Uuid::new_v4();
        let pending = dir()?.join(format!("pending-{id}"));
        let digest = format!("{:x}", Sha256::digest(serde_json::to_vec(req)?));
        let expires = now() + 60;
        {
            let _lock = lock()?;
            self.check()?;
            store(
                &pending,
                &json!({"id":id,"uid":self.uid,"grant":self.id,"root":self.root,"request":req,"digest":digest,"expires":expires}),
            )?;
        }
        loop {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let _lock = lock()?;
            let v: Value =
                serde_json::from_slice(&fs::read(&pending).context("Approval cancelled")?)?;
            if v["decision"].is_boolean() || now() >= expires || self.check().is_err() {
                fs::remove_file(&pending)?;
                self.check()?;
                ensure!(
                    now() < expires && v["digest"] == digest && v["decision"] == true,
                    "DENIED"
                );
                return Ok(());
            }
        }
    }
}
