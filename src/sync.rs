use super::*;
pub fn probe(p: &Path) -> Result<Value> {
    match fs::symlink_metadata(p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(json!({"kind":"missing"})),
        Ok(m) if m.is_dir() => Ok(json!({"kind":"dir"})),
        Ok(m) if m.is_file() => Ok(json!({"kind":"file","revision":files::digest(p)?})),
        Ok(_) => bail!("Unsupported destination type"),
        Err(e) => Err(e.into()),
    }
}

use sha2::{Digest, Sha256};
use walkdir::WalkDir;
type Index = BTreeMap<String, String>;
fn excluded(s: &str) -> bool {
    let s = s.to_ascii_lowercase();
    matches!(
        s.as_str(),
        ".git"
            | ".hg"
            | ".svn"
            | ".ssh"
            | ".aws"
            | ".gnupg"
            | ".npmrc"
            | ".netrc"
            | "node_modules"
            | "target"
            | ".venv"
            | "__pycache__"
            | ".cache"
            | ".relay"
            | "id_rsa"
            | "id_ed25519"
    ) || s.starts_with(".env")
        || s.starts_with("credentials")
        || s.starts_with("secrets")
        || [".pem", ".key", ".p12", ".pfx", ".keystore"]
            .iter()
            .any(|ext| s.ends_with(ext))
}
struct Plan {
    source: PathBuf,
    device: String,
    root: String,
    state: PathBuf,
    known: Index,
}
impl Plan {
    fn save(&self) -> Result<()> {
        let mut tmp = tempfile::NamedTempFile::new_in(self.state.parent().unwrap())?;
        serde_json::to_writer(&mut tmp, &self.known)?;
        tmp.flush()?;
        tmp.persist(&self.state)?;
        Ok(())
    }
    fn pass(&mut self, dry: bool) -> Result<Value> {
        let mut dirs = Vec::new();
        let mut writes = Vec::new();
        let mut accepted = Index::new();
        let tree = WalkDir::new(&self.source)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !excluded(&e.file_name().to_string_lossy()));
        for entry in tree {
            let e = entry?;
            ensure!(
                e.file_type().is_file() || e.file_type().is_dir(),
                "Sync refuses links and special files: {:?}",
                e.path()
            );
            let key = e
                .path()
                .strip_prefix(&self.source)?
                .to_str()
                .context("Non-UTF8 path")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            ensure!(!key.contains(['\\', ':']), "Non-portable path");
            let path = if key.is_empty() {
                self.root.clone()
            } else if self.root == "." {
                key.clone()
            } else {
                format!("{}/{}", self.root.trim_end_matches('/'), key)
            };
            let remote = transport::call(
                &self.device,
                Op::Probe { path: path.clone() },
                120,
                None,
                None,
            )?;
            if e.file_type().is_dir() {
                match remote["kind"].as_str() {
                    Some("missing") => dirs.push(path),
                    Some("dir") => {}
                    _ => bail!("CONFLICT: {path} is not a directory"),
                }
                continue;
            }
            let digest = files::digest(e.path())?;
            let current = remote["revision"].as_str();
            if current == Some(&digest) {
                accepted.insert(key, digest);
                continue;
            }
            let previous = self.known.get(&key).cloned();
            ensure!(
                remote["kind"] != "dir" && current == previous.as_deref(),
                "CONFLICT: destination changed: {path}"
            );
            writes.push((key, path, previous, digest));
        }
        let result = json!({"dry_run":dry,"directories":dirs,"files":writes.iter().map(|x|&x.1).collect::<Vec<_>>()});
        if dry {
            return Ok(result);
        }
        self.known.extend(accepted);
        for path in dirs {
            transport::call(&self.device, Op::Mkdir { path }, 120, None, None)?;
        }
        for (key, path, revision, digest) in writes {
            let local = self.source.join(&key);
            ensure!(
                local.canonicalize()? == local && files::digest(&local)? == digest,
                "Source changed during sync"
            );
            let v = transport::call(
                &self.device,
                Op::Push {
                    path,
                    overwrite: revision.is_some(),
                    revision,
                },
                120,
                Some(local),
                None,
            )?;
            ensure!(v["sha256"] == digest, "Source changed during transfer");
            self.known.insert(key, digest);
            self.save()?;
        }
        self.save()?;
        Ok(result)
    }
}
pub fn run(source: PathBuf, destination: &str, dry: bool, watch: bool) -> Result<Value> {
    let (device, root) = endpoint(destination)?;
    ensure!(
        source.is_dir() && !source.is_symlink(),
        "Use a regular source directory"
    );
    let source = source.canonicalize()?;
    let config = home()?.canonicalize()?;
    ensure!(!config.starts_with(&source), "Do not sync Relay state");
    if device == "local" {
        let dst = files::path(&root)?;
        ensure!(
            dst.is_absolute(),
            "Local sync needs an absolute destination"
        );
        let parent = dst
            .ancestors()
            .find(|p| p.exists())
            .context("Missing destination parent")?
            .canonicalize()?;
        ensure!(
            !parent.starts_with(&source)
                && !source.starts_with(dst.canonicalize().unwrap_or(dst.clone())),
            "Overlapping sync directories"
        );
    }
    let identity = serde_json::to_vec(&(&source, destination, profiles()?.get(&device)))?;
    let state = config.join(format!("sync-{:x}.json", Sha256::digest(identity)));
    let known = if state.try_exists()? {
        serde_json::from_slice(&fs::read(&state)?)?
    } else {
        Index::new()
    };
    let mut plan = Plan {
        source,
        device,
        root,
        state,
        known,
    };
    let mut first = true;
    loop {
        let v = plan.pass(dry)?;
        if !watch {
            return Ok(v);
        }
        if first || v["files"] != json!([]) || v["directories"] != json!([]) {
            println!("{v}");
            io::stdout().flush()?
        }
        first = false;
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}
