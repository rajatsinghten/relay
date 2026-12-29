use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use transport::{recv, send};
use walkdir::WalkDir;
const CHUNK: usize = 65536;
#[derive(Serialize, Deserialize)]
pub struct Entry {
    relative: String,
    dir: bool,
    size: u64,
    hash: String,
}
pub fn path(s: &str) -> Result<PathBuf> {
    ensure!(!s.is_empty(), "Empty path");
    if s == "@desktop" || s.starts_with("@desktop/") {
        let root = dirs::desktop_dir().context("Desktop folder unavailable")?;
        return Ok(root.join(s.get(9..).unwrap_or("")));
    }
    if s == "~" || s.starts_with("~/") || s.starts_with("~\\") {
        return Ok(dirs::home_dir()
            .context("No home")?
            .join(s.get(2..).unwrap_or("")));
    }
    Ok(s.into())
}
pub fn digest(p: &Path) -> Result<String> {
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(p)?, &mut hash)?;
    Ok(format!("{:x}", hash.finalize()))
}
pub fn manifest(p: &Path) -> Result<Vec<Entry>> {
    let mut result = vec![];
    for item in WalkDir::new(p).follow_root_links(false).sort_by_file_name() {
        let item = item?;
        let info = item.metadata()?;
        ensure!(
            info.is_file() || info.is_dir(),
            "Unsupported link or special file"
        );
        ensure!(result.len() < 3000, "Transfer limited to 3000 entries");
        let relative = item
            .path()
            .strip_prefix(p)?
            .to_str()
            .context("Non UTF-8 path")?
            .replace(std::path::MAIN_SEPARATOR, "/");
        result.push(Entry {
            relative,
            dir: info.is_dir(),
            size: if info.is_file() { info.len() } else { 0 },
            hash: if info.is_file() {
                digest(item.path())?
            } else {
                String::new()
            },
        });
    }
    Ok(result)
}
fn member(root: &Path, relative: &str) -> Result<PathBuf> {
    if relative.is_empty() {
        return Ok(root.to_owned());
    }
    ensure!(
        relative
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != ".." && !s.contains(['\\', ':'])),
        "Unsafe transfer path"
    );
    Ok(root.join(relative))
}
pub fn transmit(w: &mut impl Write, list: &[Entry], root: &Path) -> Result<()> {
    let mut buf = vec![0; CHUNK];
    for entry in list.iter().filter(|e| !e.dir) {
        let mut file = fs::File::open(member(root, &entry.relative)?)?;
        let mut left = entry.size;
        while left > 0 {
            let n = left.min(CHUNK as u64) as usize;
            file.read_exact(&mut buf[..n])?;
            send(w, &STANDARD.encode(&buf[..n]))?;
            left -= n as u64;
        }
    }
    Ok(())
}
pub fn receive(
    r: &mut impl Read,
    list: &[Entry],
    dest: &Path,
    overwrite: bool,
    revision: Option<&str>,
) -> Result<Value> {
    let first = list.first().context("Missing transfer root")?;
    ensure!(
        first.relative.is_empty() && (first.dir || list.len() == 1),
        "Invalid root"
    );
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp = tempfile::tempdir_in(parent)?;
    let root = tmp.path().join("root");
    let mut bytes = 0u64;
    for e in list {
        let file = member(&root, &e.relative)?;
        if e.dir {
            fs::create_dir(&file)?;
            continue;
        }
        let mut writer = fs::File::create_new(&file)?;
        let mut left = e.size;
        let mut hash = Sha256::new();
        while left > 0 {
            let encoded: String = recv(r)?;
            let buf = STANDARD.decode(encoded)?;
            ensure!(buf.len() as u64 == left.min(CHUNK as u64), "Invalid chunk");
            writer.write_all(&buf)?;
            hash.update(&buf);
            left -= buf.len() as u64;
        }
        ensure!(
            format!("{:x}", hash.finalize()) == e.hash,
            "Checksum mismatch"
        );
        bytes += e.size;
    }
    if let Some(old) = revision {
        ensure!(digest(dest)? == old, "CONFLICT")
    }
    if first.dir {
        ensure!(
            fs::symlink_metadata(dest).is_err(),
            "Directory destination exists"
        );
        fs::rename(root, dest)?;
    } else if overwrite {
        fs::rename(root, dest)?;
    } else {
        fs::hard_link(root, dest).context("Destination exists or hard links unavailable")?;
    }
    Ok(json!({"path":dest,"entries":list.len(),"bytes":bytes,"sha256":first.hash}))
}
pub fn search(
    root: &str,
    pattern: &str,
    modified: Option<String>,
    cursor: usize,
    grep: bool,
) -> Result<Value> {
    let root = path(root)?;
    ensure!(root.try_exists()?, "Missing root");
    let glob = if grep {
        None
    } else {
        Some(glob::Pattern::new(pattern)?)
    };
    let today = chrono::Local::now().date_naive();
    let date = match modified.as_deref() {
        None => None,
        Some("today") => Some(today),
        Some("yesterday") => today.pred_opt(),
        Some(s) => Some(chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")?),
    };
    let mut entries = vec![];
    let mut skipped = 0;
    let mut seen = 0;
    for e in WalkDir::new(root)
        .sort_by_file_name()
        .follow_root_links(false)
    {
        let Ok(e) = e else {
            skipped += 1;
            continue;
        };
        if e.file_type().is_symlink() {
            skipped += 1;
            continue;
        }
        if let Some(g) = &glob
            && !g.matches_path(Path::new(e.file_name()))
        {
            continue;
        }
        if let Some(day) = date {
            let Ok(t) = fs::metadata(e.path()).and_then(|m| m.modified()) else {
                skipped += 1;
                continue;
            };
            if chrono::DateTime::<chrono::Local>::from(t).date_naive() != day {
                continue;
            }
        }
        if grep {
            if !e.file_type().is_file() {
                continue;
            }
            let Ok(text) = text(e.path(), 4 * 1024 * 1024) else {
                skipped += 1;
                continue;
            };
            if !text.contains(pattern) {
                continue;
            }
        }
        seen += 1;
        if seen <= cursor {
            continue;
        }
        if entries.len() == 100 {
            return Ok(json!({"entries":entries,"skipped":skipped,"next_cursor":cursor+100}));
        }
        entries.push(e.path().to_owned());
    }
    Ok(json!({"entries":entries,"skipped":skipped,"next_cursor":null}))
}
pub fn text(p: &Path, limit: u64) -> Result<String> {
    ensure!(p.is_file(), "Expected regular file");
    let mut data = String::new();
    fs::File::open(p)?
        .take(limit + 1)
        .read_to_string(&mut data)?;
    ensure!(data.len() as u64 <= limit, "File too large. Use pull");
    Ok(data)
}
pub fn patch(p: &Path, source: &Path, revision: &str) -> Result<Value> {
    let data = text(p, 4 * 1024 * 1024)?;
    ensure!(
        format!("{:x}", Sha256::digest(data.as_bytes())) == revision,
        "CONFLICT"
    );
    let patch = text(source, 4 * 1024 * 1024)?;
    let updated = diffy::apply(&data, &diffy::Patch::from_str(&patch)?)?;
    let mut tmp = tempfile::NamedTempFile::new_in(p.parent().context("Missing parent")?)?;
    tmp.write_all(updated.as_bytes())?;
    tmp.as_file()
        .set_permissions(fs::metadata(p)?.permissions())?;
    ensure!(digest(p)? == revision, "CONFLICT");
    tmp.persist(p)?;
    Ok(json!({"path":p,"revision":digest(p)?}))
}

#[cfg(target_os = "linux")]
pub fn single(list: &[Entry], max: u64) -> bool {
    matches!(list,[e] if !e.dir && e.relative.is_empty() && e.size<=max && e.hash.len()==64 && e.hash.bytes().all(|c|c.is_ascii_hexdigit()))
}
#[cfg(target_os = "linux")]
pub fn range(data: &[u8], offset: u64, limit: u64) -> Result<Value> {
    ensure!(
        offset <= data.len() as u64 && (4..=65536).contains(&limit),
        "Invalid range"
    );
    let mut end = ((offset + limit) as usize).min(data.len());
    let s = std::str::from_utf8(data)?;
    while !s.is_char_boundary(end) {
        end -= 1
    }
    let content = s.get(offset as usize..end).context("Invalid offset")?;
    Ok(
        json!({"content":content,"revision":format!("{:x}",Sha256::digest(data)),"next_offset":(end<data.len()).then_some(end)}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corrupt_transfer_and_escape() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let f = dir.path().join("f");
        fs::write(&f, "a")?;
        let list = manifest(&f)?;
        fs::write(&f, "b")?;
        let mut bytes = vec![];
        transmit(&mut bytes, &list, &f)?;
        assert!(receive(&mut &bytes[..], &list, &f, true, None).is_err());
        assert_eq!(fs::read(&f)?, b"b");
        assert!(member(dir.path(), "../escape").is_err());
        Ok(())
    }
}
