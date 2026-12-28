//! Only the fixed OS setup step runs elevated. Relay stays under the user's account.
use super::*;

#[cfg(windows)]
fn powershell() -> Command {
    let mut cmd = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    cmd.args(["-NoProfile", "-NonInteractive", "-Command"]);
    cmd
}

pub fn ssh_program() -> PathBuf {
    #[cfg(windows)]
    for (var, relative) in [
        ("SystemRoot", r"System32\OpenSSH\ssh.exe"),
        ("ProgramFiles", r"OpenSSH\ssh.exe"),
    ] {
        if let Some(base) = std::env::var_os(var) {
            let path = PathBuf::from(base).join(relative);
            if path.is_file() {
                return path;
            }
        }
    }
    "ssh".into()
}

pub fn ready(server: bool) -> bool {
    #[cfg(windows)]
    if server && !powershell()
        .arg("if ((Get-Service sshd -ErrorAction SilentlyContinue).Status -ne 'Running') { exit 1 }")
        .status().is_ok_and(|s| s.success()) {
        return false;
    }
    #[cfg(target_os = "macos")]
    if server && !quiet("/bin/launchctl", &["print", "system/com.openssh.sshd"]) {
        return false;
    }
    #[cfg(target_os = "linux")]
    if server
        && !quiet(
            "systemctl",
            &[
                "is-active",
                "--quiet",
                "ssh.service",
                "sshd.service",
                "ssh.socket",
                "sshd.socket",
            ],
        )
    {
        return false;
    }
    quiet(ssh_program(), &["-V"])
}
fn quiet(program: impl AsRef<std::ffi::OsStr>, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(windows)]
fn install(server: bool) -> Result<()> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let path = std::env::current_exe()?.with_file_name("OpenSSH-Win64-v10.4.0.0.msi");
    let path = path.to_str().context("Invalid OpenSSH installer path")?;
    let location = STANDARD.encode(path.strip_prefix(r"\\?\").unwrap_or(path));
    let script = format!(
        "$server = ${}\n$msi = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{location}'))\n{}",
        server,
        include_str!("../deploy/openssh-windows.ps1")
    );
    let encoded = STANDARD.encode(
        script
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    eprintln!(
        "  RELAY  /  Installing OpenSSH offline
  Approve the Windows administrator prompt. Please wait while setup completes."
    );
    let mut child = powershell().arg(format!(
        "$ErrorActionPreference='Stop'; $p=Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile -NonInteractive -EncodedCommand {encoded}'; exit $p.ExitCode"
    )).spawn()?;
    let start = std::time::Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        eprint!(
            "\r  Waiting for OpenSSH setup to finish...  {}s ",
            start.elapsed().as_secs()
        );
    };
    eprintln!();
    match status.code() {
        Some(43) => bail!(
            "Missing OpenSSH installer. Extract the entire Relay ZIP and run install.cmd again."
        ),
        Some(44) => bail!("OpenSSH checksum mismatch. Download a fresh Relay ZIP."),
        Some(45) => {
            bail!("Could not install or start OpenSSH. Check the Windows service and Event Viewer.")
        }
        Some(1618) => {
            bail!("Another Windows installation is running. Wait for it to finish and retry.")
        }
        _ => (),
    }
    ensure!(
        status.code() != Some(42),
        "Restart Windows and open Relay again to finish OpenSSH setup"
    );
    ensure!(
        status.success(),
        "Windows OpenSSH setup was cancelled or failed ({status}). Retry from Set up SSH"
    );
    Ok(())
}
#[cfg(target_os = "macos")]
fn install(server: bool) -> Result<()> {
    ensure!(
        Path::new("/usr/bin/ssh").is_file() && Path::new("/usr/sbin/sshd").is_file(),
        "macOS includes OpenSSH. Check for missing system files or macOS updates"
    );
    if server {
        let status = Command::new("/usr/bin/sudo")
            .args(["/usr/sbin/systemsetup", "-setremotelogin", "on"])
            .status()?;
        ensure!(
            status.success(),
            "In System Settings → General → Sharing, turn on Remote Login for the intended user"
        );
    }
    Ok(())
}
#[cfg(target_os = "linux")]
fn install(server: bool) -> Result<()> {
    let mut cmd = if unsafe { libc::geteuid() } == 0 {
        Command::new("/bin/sh")
    } else {
        let mut cmd = Command::new("/usr/bin/sudo");
        cmd.arg("/bin/sh");
        cmd
    };
    let status = cmd
        .args([
            "-c",
            include_str!("../deploy/openssh-linux.sh"),
            "relay-setup",
            if server { "server" } else { "client" },
        ])
        .status()
        .context("Start SSH setup with sudo")?;
    ensure!(
        status.success(),
        "OpenSSH setup failed or was cancelled. Check the package manager and service output above"
    );
    Ok(())
}
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
fn install(_: bool) -> Result<()> {
    bail!("Install OpenSSH using your operating system's package manager")
}

pub fn configure(server: bool) -> Result<()> {
    if !ready(server) {
        install(server)?;
    }
    #[cfg(windows)]
    ensure!(
        ready(server),
        "OpenSSH was not detected after setup. Reopen your terminal and select Set up SSH."
    );
    #[cfg(not(windows))]
    ensure!(
        ready(server),
        "OpenSSH is not ready. Reopen the terminal to refresh PATH. On macOS check System Settings → General → Sharing → Remote Login"
    );
    println!("OpenSSH is ready. Run relay to open the menu.");
    Ok(())
}
