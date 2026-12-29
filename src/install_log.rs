//! Keep diagnostics separate from command history and agent traffic.
use super::*;

#[cfg(windows)]
fn directory() -> Option<PathBuf> {
    dirs::data_local_dir().map(|p| p.join("Relay").join("logs"))
}

fn append(path: &Path, message: &str) -> io::Result<()> {
    fs::create_dir_all(path)?;
    let file = path.join("install.log");
    if fs::metadata(&file).is_ok_and(|m| m.len() >= 1024 * 1024) {
        let old = path.join("install.previous.log");
        let _ = fs::remove_file(&old);
        fs::rename(&file, old)?;
    }
    let mut out = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file)?;
    writeln!(
        out,
        "{} [{}] {}",
        chrono::Utc::now().to_rfc3339(),
        std::process::id(),
        message.replace(['\r', '\n'], " ")
    )
}

#[cfg(windows)]
pub fn record(message: &str) {
    if let Some(dir) = directory()
        && let Err(error) = append(&dir, message)
    {
        eprintln!("Cannot write install.log ({error})");
    }
}

#[cfg(windows)]
pub fn attempt(label: &str, operation: impl FnMut() -> Result<()>) -> Result<bool> {
    recover(label, operation, io::stdin().lock(), directory(), record)
}

fn recover(
    label: &str,
    mut operation: impl FnMut() -> Result<()>,
    mut reader: impl io::BufRead,
    dir: Option<PathBuf>,
    record: impl Fn(&str),
) -> Result<bool> {
    let log = dir.map(|p| p.join("install.log"));
    loop {
        record(&format!(
            "Relay {} | {label} | started",
            env!("CARGO_PKG_VERSION")
        ));
        let err = match operation() {
            Ok(()) => {
                record(&format!("{label} | completed"));
                return Ok(true);
            }
            Err(err) => err,
        };
        record(&format!("{label} | failed | {err:#}"));
        eprintln!("\n  RELAY  /  {label} failed\n\n  {err:#}\n");
        if let Some(path) = &log {
            eprintln!("  Installation log {}", path.display());
        }
        loop {
            eprint!("\n  [R] Retry    [L] View log    [Enter] Back to menu    [Q] Quit\n  > ");
            let mut input = String::new();
            if reader.read_line(&mut input)? == 0 {
                return Err(err);
            }
            match input.trim().to_ascii_lowercase().as_str() {
                "r" => break,
                "l" => match log.as_ref().and_then(|p| fs::read_to_string(p).ok()) {
                    Some(text) => {
                        for line in text.lines().skip(text.lines().count().saturating_sub(25)) {
                            eprintln!(
                                "{}",
                                line.chars().filter(|c| !c.is_control()).collect::<String>()
                            );
                        }
                    }
                    None => eprintln!("No log file available."),
                },
                "" | "m" => return Ok(false),
                "q" => std::process::exit(1),
                _ => (),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recover_after_failure() {
        let dir = tempfile::tempdir().unwrap();
        let mut count = 0;
        let success = recover(
            "setup",
            || {
                count += 1;
                ensure!(count == 2, "simulated failure");
                Ok(())
            },
            &b"l\nr\n"[..],
            Some(dir.path().to_owned()),
            |s| append(dir.path(), s).unwrap(),
        )
        .unwrap();
        assert!(success);
        let log = fs::read_to_string(dir.path().join("install.log")).unwrap();
        assert!(log.contains("simulated failure") && log.contains("completed"));
        assert!(!recover("setup", || bail!("cancelled"), &b"\n"[..], None, |_| {}).unwrap());
    }
    #[test]
    fn append_and_rotate() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("install.log");
        append(d.path(), "stage\r\nfailed").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap().lines().count(), 1);
        fs::write(&p, vec![0; 1024 * 1024]).unwrap();
        append(d.path(), "retry").unwrap();
        assert!(d.path().join("install.previous.log").exists());
        assert!(fs::read_to_string(p).unwrap().ends_with("retry\n"));
    }
}
