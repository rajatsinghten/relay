//! Explicit opt-in to a per-user, auto-approving login receiver.
use super::*;
#[derive(Subcommand)]
pub enum Action {
    Install {
        #[arg(long, required = true)]
        on_login: bool,
        #[arg(long, required = true)]
        auto: bool,
    },
    Uninstall,
    Status,
}
pub fn run(action: Action) -> Result<Value> {
    let exe = std::env::current_exe()?.canonicalize()?;
    let exe = exe.to_str().context("Unsupported executable path")?;
    if matches!(action, Action::Install { .. }) {
        ensure!(
            std::env::var_os("RELAY_HOME").is_none(),
            "Login services require the default Relay state directory"
        );
        ensure!(
            !transport::socket_ready(),
            "Stop the existing receiver before installing"
        );
    }
    let status = configure(action, exe)?;
    Ok(
        json!({"installed":status,"login_auto_approval":status,"receiver_reachable":transport::socket_ready()}),
    )
}
fn check(cmd: &mut Command) -> Result<()> {
    let out = cmd.output()?;
    ensure!(
        out.status.success(),
        "Service manager: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(())
}
#[cfg(target_os = "macos")]
fn configure(a: Action, exe: &str) -> Result<bool> {
    let path = dirs::home_dir()
        .context("Missing home")?
        .join("Library/LaunchAgents/dev.relay.receiver.plist");
    let domain = format!("gui/{}", unsafe { libc::getuid() });
    match a {
        Action::Status => {}
        Action::Install { .. } => {
            let exe = exe
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            fs::create_dir_all(path.parent().unwrap())?;
            let mut f = fs::File::create_new(&path)?;
            write!(
                f,
                r#"<plist version="1.0"><dict><key>Label</key><string>dev.relay.receiver</string><key>ProgramArguments</key><array><string>{exe}</string><string>serve</string><string>--auto</string></array><key>RunAtLoad</key><true/></dict></plist>"#
            )?;
            check(
                Command::new("launchctl")
                    .args(["bootstrap", &domain])
                    .arg(&path),
            )?;
        }
        Action::Uninstall => {
            let _ = Command::new("launchctl")
                .args(["bootout", &domain])
                .arg(&path)
                .status();
            fs::remove_file(&path)?;
        }
    }
    Ok(path.exists())
}
#[cfg(target_os = "linux")]
fn configure(a: Action, exe: &str) -> Result<bool> {
    let file = "relay-receiver.service";
    let path = dirs::config_dir()
        .context("Missing config")?
        .join("systemd/user")
        .join(file);
    match a {
        Action::Status => {}
        Action::Install { .. } => {
            ensure!(
                !exe.contains(['"', '\\', '\n', '\r', '$', '%']),
                "Unsupported service path"
            );
            fs::create_dir_all(path.parent().unwrap())?;
            writeln!(
                fs::File::create_new(&path)?,
                "[Unit]\nDescription=Relay receiver\n[Service]\nExecStart=\"{exe}\" serve --auto\n[Install]\nWantedBy=default.target"
            )?;
            check(Command::new("systemctl").args(["--user", "daemon-reload"]))?;
            check(Command::new("systemctl").args(["--user", "enable", "--now", file]))?;
        }
        Action::Uninstall => {
            check(Command::new("systemctl").args(["--user", "disable", "--now", file]))?;
            fs::remove_file(&path)?;
        }
    }
    Ok(path.exists())
}
#[cfg(windows)]
fn configure(a: Action, exe: &str) -> Result<bool> {
    let name = "RelayUserReceiver";
    match a {
        Action::Status => {}
        Action::Install { .. } => {
            let exe = exe.strip_prefix(r"\\?\").unwrap_or(exe);
            check(Command::new("schtasks").args([
                "/Create",
                "/TN",
                name,
                "/SC",
                "ONLOGON",
                "/IT",
                "/TR",
                &format!("\"{exe}\" serve --auto"),
            ]))?;
            check(Command::new("schtasks").args(["/Run", "/TN", name]))?;
        }
        Action::Uninstall => {
            let _ = Command::new("schtasks")
                .args(["/End", "/TN", name])
                .output();
            check(Command::new("schtasks").args(["/Delete", "/TN", name, "/F"]))?;
        }
    }
    Ok(Command::new("schtasks")
        .args(["/Query", "/TN", name])
        .output()?
        .status
        .success())
}
