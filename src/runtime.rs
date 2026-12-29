//! Resolve against the receiver environment, never the controller's PATH.
use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use std::sync::atomic::{AtomicBool, Ordering};
static VISIBLE: AtomicBool = AtomicBool::new(false);
pub fn permit(value: bool) {
    VISIBLE.store(value, Ordering::Relaxed)
}
pub fn permitted() -> bool {
    VISIBLE.load(Ordering::Relaxed)
}
pub fn resolve(name: &str) -> Option<PathBuf> {
    let mut dirs: Vec<_> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|d| d.is_absolute())
        .collect();
    let names: &[&str] = match name {
        "python" if !cfg!(windows) => &["python3", "python"],
        "powershell" if !cfg!(windows) => &["pwsh"],
        "powershell" => &["powershell", "pwsh"],
        _ => std::slice::from_ref(&name),
    };
    if cfg!(windows) {
        if name == "bash" {
            for root in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
                .into_iter()
                .filter_map(std::env::var_os)
            {
                for folder in [
                    "Git/bin",
                    "Git/usr/bin",
                    "Programs/Git/bin",
                    "Programs/Git/usr/bin",
                ] {
                    dirs.push(PathBuf::from(&root).join(folder))
                }
            }
            dirs.extend(
                ["C:/msys64/usr/bin", "C:/cygwin64/bin", "C:/msys32/usr/bin"].map(PathBuf::from),
            );
        }
        if let Some(root) = std::env::var_os("SystemRoot") {
            dirs.push(PathBuf::from(root).join("System32/WindowsPowerShell/v1.0"))
        }
    }
    for bin in names {
        for dir in &dirs {
            let p = dir.join(if cfg!(windows) {
                format!("{bin}.exe")
            } else {
                bin.to_string()
            });
            if cfg!(windows)
                && ((name == "python"
                    && dir
                        .file_name()
                        .is_some_and(|v| v.eq_ignore_ascii_case("WindowsApps")))
                    || (name == "bash"
                        && dir
                            .file_name()
                            .is_some_and(|v| v.eq_ignore_ascii_case("System32"))))
            {
                continue;
            }
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}
pub fn available() -> Value {
    let mut info = json!({});
    for name in ["python", "node", "bash", "powershell", "pwsh", "wsl"] {
        info[name] = json!(resolve(name))
    }
    info
}
pub fn program(name: &str) -> Result<PathBuf> {
    ensure!(
        matches!(name, "powershell" | "bash" | "python" | "node"),
        "Unknown interpreter {name}"
    );
    resolve(name).with_context(|| {
        format!(
            "Runtime {name} not found on the receiver. Check PATH or relay doctor. Detected: {}",
            available()
        )
    })
}
pub fn powershell(cmd: &mut Command, src: &Path, args: &[String], upload: bool) -> Result<()> {
    let payload = STANDARD.encode(serde_json::to_vec(args)?);
    ensure!(payload.len() < 30000, "PowerShell argument list too long");
    cmd.env("RELAY_PS_ARGS", payload);
    if upload {
        cmd.env("RELAY_PS_FILE", src);
    } else {
        cmd.env_remove("RELAY_PS_FILE");
    }
    let wrapper = include_str!("../deploy/script.ps1");
    let encoded = STANDARD.encode(
        wrapper
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    cmd.args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &encoded]);
    Ok(())
}
#[cfg(not(windows))]
pub fn visible(_: Option<String>, _: Option<(&str, &Path)>, _: Vec<String>) -> Result<Value> {
    bail!("Visible launches require a Windows receiver with an interactive desktop")
}
#[cfg(windows)]
pub fn visible(
    cwd: Option<String>,
    script: Option<(&str, &Path)>,
    mut args: Vec<String>,
) -> Result<Value> {
    ensure!(
        permitted(),
        "Visible launches disabled. Enable visible windows on the Windows receiver"
    );
    let (exe, runtime, source) = if let Some((name, path)) = script {
        (program(name)?, name, STANDARD.encode(fs::read(path)?))
    } else {
        ensure!(!args.is_empty(), "Empty visible command");
        let name = args.remove(0);
        let exe = if matches!(name.as_str(), "python" | "node" | "bash" | "powershell") {
            program(&name)?
        } else {
            PathBuf::from(name)
        };
        (exe, "command", String::new())
    };
    let tmp = tempfile::tempdir()?;
    let data = tmp.path().join("request.json");
    fs::write(
        &data,
        serde_json::to_vec(&json!({"program":exe,"runtime":runtime,"args":args,"source":source}))?,
    )?;
    let mut cmd = setup::ps_host();
    if let Some(dir) = cwd {
        cmd.current_dir(files::path(&dir)?);
    }
    let out = cmd
        .env("RELAY_LAUNCH", &data)
        .env("RELAY_READY", tmp.path().join("ready"))
        .arg("-EncodedCommand")
        .arg(
            STANDARD.encode(
                include_str!("../deploy/visible.ps1")
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes)
                    .collect::<Vec<_>>(),
            ),
        )
        .output()?;
    ensure!(
        out.status.success(),
        "Visible launch failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut result: Value =
        serde_json::from_slice(&out.stdout).context("Invalid desktop launch receipt")?;
    result["runtime_used"] = json!(exe);
    Ok(result)
}
