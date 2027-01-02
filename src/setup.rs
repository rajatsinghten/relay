//! Windows-only helpers for PowerShell invocation and per-user installation.
use super::*;

pub(crate) fn powershell() -> Command {
    let mut cmd = ps_host();
    cmd.arg("-Command");
    cmd
}

pub(crate) fn ps_host() -> Command {
    let mut cmd = Command::new(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default())
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    cmd.args(["-NoProfile", "-NonInteractive"]);
    cmd
}

pub fn offer_install() -> Result<bool> {
    // npm already manages PATH and updates. Avoid creating a stale second copy.
    if std::env::var_os("RELAY_NPM_LAUNCH").is_some_and(|v| v == "1") {
        return Ok(true);
    }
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
