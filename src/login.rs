//! A controller-owned SSH master. Only OpenSSH handles credentials.
use super::*;

pub const BRIDGE: &str = "relay bridge --stdio";
#[cfg(unix)]
mod unix {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::os::unix::fs::FileTypeExt;
    const WINDOWS: &str = r#""%LOCALAPPDATA%\Programs\Relay\relay.exe" bridge --stdio"#;

    fn socket(device: &str, host: &str, windows: bool) -> Result<PathBuf> {
        let hash = format!("{:x}", Sha256::digest(format!("{device}\0{host}")));
        let path = home()?.join(format!(
            "ssh-{}-{}",
            &hash[..24],
            if windows { "win" } else { "std" }
        ));
        Ok(path)
    }
    fn current(device: &str, host: &str) -> Result<Option<(PathBuf, bool)>> {
        for win in [false, true] {
            let path = socket(device, host, win)?;
            if path
                .symlink_metadata()
                .is_ok_and(|m| m.file_type().is_socket())
            {
                return Ok(Some((path, win)));
            }
        }
        Ok(None)
    }
    pub fn configure(cmd: &mut Command, device: &str, host: &str) -> Result<&'static str> {
        if let Some((path, win)) = current(device, host)? {
            cmd.arg("-S").arg(path);
            if win {
                return Ok(WINDOWS);
            }
        }
        Ok(BRIDGE)
    }
    fn control(path: &Path, host: &str, op: &str) -> Result<bool> {
        Ok(Command::new("ssh")
            .arg("-S")
            .arg(path)
            .args(["-O", op, "--", host])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .status()?
            .success())
    }
    pub fn session(device: &str, mode: Option<bool>) -> Result<Value> {
        let map = profiles()?;
        let host = map
            .get(device)
            .context("Unknown device. Use relay add NAME --ssh ALIAS first")?;
        transport::validate(host)?;
        if let Some((path, win)) = current(device, host)? {
            // A killed SSH master can leave a socket behind.
            if matches!(std::os::unix::net::UnixStream::connect(&path), Err(ref e) if e.kind() == io::ErrorKind::ConnectionRefused)
            {
                fs::remove_file(path)?;
            } else if mode.is_none() {
                ensure!(
                    control(&path, host, "exit")?,
                    "Could not close SSH session. Check {}",
                    path.display()
                );
                return Ok(json!({"device":device,"signed_out":true}));
            } else {
                ensure!(
                    mode == Some(win),
                    "Run relay logout {device} before changing the bridge"
                );
                if control(&path, host, "check")? {
                    return Ok(json!({"device":device,"connected":true,"reused":true}));
                }
            }
        }
        let Some(win) = mode else {
            return Ok(json!({"device":device,"signed_out":true}));
        };
        let path = socket(device, host, win)?;
        ensure!(
            path.as_os_str().len() < 87 && !path.as_os_str().as_encoded_bytes().contains(&b'%'),
            "Use a shorter Relay state directory without % for SSH sessions"
        );
        let mut cmd = extensions::ssh_base(device, host, false)?;
        let status = cmd
            .args([
                "-fN",
                "-oControlMaster=yes",
                "-oControlPersist=1h",
                "-oClearAllForwardings=yes",
                "-oServerAliveInterval=30",
                "-oServerAliveCountMax=3",
                "-S",
            ])
            .arg(&path)
            .args(["--", host])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .status()?;
        ensure!(
            status.success() && control(&path, host, "check")?,
            "SSH sign-in failed. Verify the host key, credentials and SSH configuration"
        );
        Ok(json!({"device":device,"connected":true,"idle_minutes":60,"windows_installer":win}))
    }
}
#[cfg(unix)]
pub use unix::*;
#[cfg(not(unix))]
pub fn configure(_: &mut Command, _: &str, _: &str) -> Result<&'static str> {
    Ok(BRIDGE)
}
#[cfg(not(unix))]
pub fn session(_: &str, _: Option<bool>) -> Result<Value> {
    bail!(
        "SSH session reuse requires a macOS or Linux controller. Use an SSH key and agent on Windows."
    )
}
