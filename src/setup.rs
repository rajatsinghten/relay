//! Only the fixed OS setup step runs elevated. Relay stays under the user's account.
use super::*;

#[cfg(windows)]
pub(crate) fn powershell() -> Command {
    let mut cmd = ps_host();
    cmd.arg("-Command");
    cmd
}
#[cfg(windows)]
pub(crate) fn ps_host() -> Command {
    let mut cmd = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    cmd.args(["-NoProfile", "-NonInteractive"]);
    cmd
}

pub fn ssh_program() -> PathBuf {
    #[cfg(windows)]
    for (var, relative) in [
        ("SystemRoot", r"System32\OpenSSH\ssh.exe"),
        ("ProgramFiles", r"Relay OpenSSH 10.4\ssh.exe"),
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
    install_log::record("Staging embedded Win64 OpenSSH ZIP");
    let temp = tempfile::tempdir()?;
    let path = temp.path().join("OpenSSH-Win64.zip");
    fs::write(&path, include_bytes!("../vendor/OpenSSH-Win64.zip"))?;
    let path = path.to_str().context("Invalid OpenSSH installer path")?;
    let location = STANDARD.encode(path.strip_prefix(r"\\?\").unwrap_or(path));
    let script = format!(
        "$server = ${}\n$archive = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{location}'))\n{}",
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
    install_log::record("Requesting administrator approval");
    let detail = PathBuf::from(std::env::var_os("ProgramFiles").unwrap_or_default())
        .join("Relay OpenSSH Setup.log");
    let mut offset = fs::metadata(&detail).map_or(0, |m| m.len() as usize);
    let mut child = powershell().arg(format!(
        "$ErrorActionPreference='Stop'; try {{ $p=Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile -NonInteractive -EncodedCommand {encoded}'; exit $p.ExitCode }} catch {{ exit 50 }}"
    )).spawn()?;
    let start = std::time::Instant::now();
    let status = loop {
        let finished = child.try_wait()?;
        if let Ok(bytes) = fs::read(&detail) {
            if offset > bytes.len() {
                offset = 0;
            }
            for line in bytes[offset..].split_inclusive(|b| *b == b'\n') {
                if line.ends_with(b"\n") {
                    let line_text = String::from_utf8_lossy(line);
                    install_log::record(line_text.trim());
                    if let Some((_, step)) = line_text.trim().split_once(' ') {
                        eprintln!(
                            "\r  {:<58}",
                            step.chars().filter(|c| !c.is_control()).collect::<String>()
                        );
                    }
                    offset += line.len();
                }
            }
        }
        if let Some(status) = finished {
            break status;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
        eprint!(
            "\r  Waiting for OpenSSH setup to finish...  {}s ",
            start.elapsed().as_secs()
        );
    };
    eprintln!();
    install_log::record(&format!(
        "Administrator helper returned {status} after {}s",
        start.elapsed().as_secs()
    ));
    match status.code() {
        Some(50) => bail!(
            "Administrator approval was cancelled or unavailable. Retry to request access again."
        ),
        Some(0) => (),
        Some(43) => {
            bail!("Cannot read the temporary OpenSSH archive. Check administrator access to TEMP.")
        }
        Some(44) => bail!("OpenSSH ZIP checksum mismatch. Download a fresh relay.exe."),
        Some(45) => {
            bail!("Cannot extract OpenSSH into Program Files. Check free space and permissions.")
        }
        Some(46) => {
            bail!("Existing Relay OpenSSH files differ from this build. No files were replaced.")
        }
        Some(47) => bail!("Windows could not register the sshd service."),
        Some(48) => {
            bail!("Windows could not start sshd. Check port 22, sshd_config and Event Viewer.")
        }
        Some(49) => {
            bail!("SSH started but Windows could not create the private LAN firewall rule.")
        }
        _ => bail!("Windows setup cancelled or failed ({status}). Retry from Set up SSH."),
    }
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
    install_log::record("Verifying SSH client and requested service status");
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

#[cfg(windows)]
pub fn interactive(server: bool) -> Result<bool> {
    install_log::attempt(
        if server {
            "SSH server setup"
        } else {
            "SSH client setup"
        },
        || configure(server),
    )
}

#[cfg(windows)]
pub fn offer_install() -> Result<bool> {
    let source = std::env::current_exe()?;
    let dest = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("No LOCALAPPDATA")?)
        .join(r"Programs\Relay\relay.exe");
    let origin = source.canonicalize()?;
    if dest
        .canonicalize()
        .is_ok_and(|p| p.as_os_str().eq_ignore_ascii_case(origin.as_os_str()))
    {
        return Ok(true);
    }
    let launch = || -> Result<bool> {
        let status = Command::new(&dest)
            .status()
            .context("Open installed Relay")?;
        ensure!(status.success(), "Installed Relay stopped ({status})");
        Ok(false)
    };
    if dest.is_file()
        && fs::read(&dest).is_ok_and(|bytes| fs::read(&source).is_ok_and(|v| v == bytes))
    {
        return launch();
    }
    match menu::choose(
        "Welcome to Relay",
        &[
            (
                "Install for me",
                "Copy Relay to your user account and add it to PATH",
            ),
            (
                "Run portable",
                "Use this executable without installing Relay",
            ),
            ("Quit", "Leave this computer unchanged"),
        ],
    )? {
        Some(0) => {
            let installed = install_log::attempt("Relay installation", || {
                install_log::record("Copying executable to user Programs folder and checking PATH");
                let output = powershell()
                    .env("RELAY_INSTALL_SOURCE", &source)
                    .arg(include_str!("../deploy/install-user.ps1"))
                    .output()?;
                if !output.status.success() {
                    install_log::record(&format!(
                        "User installer {} | {}",
                        output.status,
                        String::from_utf8_lossy(&output.stderr)
                            .chars()
                            .take(1400)
                            .collect::<String>()
                    ));
                }
                ensure!(
                    output.status.success(),
                    "Installation failed. Close any running Relay receiver and retry."
                );
                Ok(())
            })?;
            if installed { launch() } else { Ok(true) }
        }
        Some(1) => Ok(true),
        _ => Ok(false),
    }
}

#[cfg(windows)]
pub fn network_access() -> Result<bool> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let exe = std::env::current_exe()?;
    let exe = exe.to_str().context("Invalid Relay path")?;
    let exe = exe.strip_prefix(r"\\?\").unwrap_or(exe);
    let location = STANDARD.encode(exe);
    let script = format!(
        "$exe=[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{location}'))\n{}",
        include_str!("../deploy/pair-firewall.ps1")
    );
    let encoded = STANDARD.encode(
        script
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect::<Vec<_>>(),
    );
    install_log::attempt("Local network access", || {
        let check=powershell().env("RELAY_NETWORK_EXE",exe).arg(r"
        $rule=Get-NetFirewallRule -Name Relay-Pair-47821 -ErrorAction SilentlyContinue
        if ($rule -and $rule.Enabled -eq 'True' -and $rule.Action -eq 'Allow' -and ($rule | Get-NetFirewallApplicationFilter).Program -eq $env:RELAY_NETWORK_EXE) { exit 0 }
        exit 1").status()?;
        if check.success() {
            return Ok(());
        }
        eprintln!("  Allowing local subnet connections on TCP 47821. Approve the Windows prompt.");
        let status=powershell().arg(format!("$ErrorActionPreference='Stop'; try {{ $p=Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -Verb RunAs -WindowStyle Hidden -Wait -PassThru -ArgumentList '-NoProfile -NonInteractive -EncodedCommand {encoded}'; exit $p.ExitCode }} catch {{ exit 50 }}")).status()?;
        ensure!(
            status.success(),
            "Could not enable local network access ({status}). Check administrator permission or firewall policy."
        );
        Ok(())
    })
}
