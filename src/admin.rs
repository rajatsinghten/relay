//! Explicit, local elevation for a single receiver. Never open the ordinary
//! local IPC endpoint or reuse standard device trust in an elevated session.
use super::*;
use std::io::IsTerminal;
pub static SESSION: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

#[cfg(unix)]
fn elevated() -> Result<bool> {
    // SAFETY: geteuid has no preconditions.
    Ok(unsafe { libc::geteuid() } == 0)
}
#[cfg(windows)]
fn elevated() -> Result<bool> {
    let status = setup::powershell().arg(r"
        $ErrorActionPreference='Stop'
        $principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
        if ($principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) { exit 0 }
        exit 42").status()?;
    ensure!(
        matches!(status.code(), Some(0 | 42)),
        "Could not determine Windows account privileges"
    );
    Ok(status.success())
}

fn elevate(online: bool) -> Result<Value> {
    let exe = std::env::current_exe()?;
    #[cfg(unix)]
    let status = {
        let mut cmd = Command::new("/usr/bin/sudo");
        cmd.arg("-H")
            .arg("--")
            .arg(exe)
            .args(["receive", "--admin"]);
        if online {
            cmd.arg("--anywhere");
        }
        cmd.status()?
    };
    #[cfg(windows)]
    let status = {
        let exe = exe.to_str().context("Invalid Relay path")?;
        let args = if online {
            "receive --admin --anywhere"
        } else {
            "receive --admin"
        };
        let args = if runtime::permitted() {
            format!("{args} --allow-visible")
        } else {
            args.to_owned()
        };
        let script = format!(
            r"
            $ErrorActionPreference='Stop'
            Start-Process -FilePath $env:RELAY_ELEVATE_EXE -Verb RunAs -ArgumentList '{args}' -WorkingDirectory $env:USERPROFILE
        "
        );
        setup::powershell()
            .env(
                "RELAY_ELEVATE_EXE",
                exe.strip_prefix(r"\\?\").unwrap_or(exe),
            )
            .arg(script)
            .status()?
    };
    ensure!(
        status.success(),
        "Administrator request cancelled or failed"
    );
    Ok(Value::Null)
}

pub fn receive(loopback: bool, online: bool, admin: bool) -> Result<Value> {
    if loopback {
        return pair::receive(true, false, false);
    }
    if !elevated()? {
        if !admin {
            return pair::receive(false, online, false);
        }
        ensure!(
            io::stdin().is_terminal(),
            "Request administrator access from an interactive terminal"
        );
        return elevate(online);
    }
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Start the elevated receiver in an interactive terminal"
    );
    let mode = if online { "Anywhere" } else { "Local network" };
    if menu::choose(
        &format!("Administrator / {mode} / New pairing required"),
        &[
            ("Cancel", "Use a non-elevated terminal for standard access"),
            (
                "Start administrator session",
                "Code holder gets unrestricted admin commands until stopped",
            ),
        ],
    )? != Some(1)
    {
        return Ok(Value::Null);
    }
    #[cfg(windows)]
    let base =
        PathBuf::from(std::env::var_os("ProgramFiles").context("Program Files unavailable")?);
    #[cfg(unix)]
    let base = PathBuf::from("/tmp");
    let dir = tempfile::Builder::new()
        .prefix("relay-admin-")
        .tempdir_in(base)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700))?;
    }
    SESSION
        .set(dir.path().to_owned())
        .map_err(|_| anyhow::anyhow!("Already elevated"))?;
    eprintln!("  ADMINISTRATOR · Full system access · Pair again after restart");
    let result = pair::receive(false, online, true);
    if let Err(err) = &result {
        eprintln!("  Receiver failed: {err:#}. Press Enter to close.");
        let _ = io::stdin().read_line(&mut String::new());
    }
    result
}
