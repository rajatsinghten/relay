use anyhow::{Context, Result, bail, ensure};
use clap::{Args, Parser, Subcommand};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
mod admin;
mod anywhere;
mod extensions;
mod files;
mod forward;
#[cfg(target_os = "linux")]
mod gate;
mod grants;
#[cfg(any(windows, test))]
mod install_log;
mod inventory;
mod jobs;
mod login;
mod mcp;
mod menu;
mod onboarding;
mod pair;
mod runtime;
mod sandbox;
mod service;
mod setup;
mod sync;
mod terminal;
mod transport;
mod worker;

#[derive(Parser)]
#[command(
    name = "relay",
    version,
    about = "Run commands and manage files on trusted machines"
)]
struct Cli {
    #[arg(long, global = true)]
    json: bool,
    #[arg(long, global = true, default_value_t = 120)]
    timeout: u64,
    #[command(subcommand)]
    cmd: Cmd,
}
#[derive(Subcommand)]
enum Cmd {
    /// Authorize a dedicated, forced-command Linux UID.
    Grant(grants::Options),
    Grants,
    Approvals,
    Approve {
        id: uuid::Uuid,
    },
    Deny {
        id: uuid::Uuid,
    },
    Revoke {
        id: uuid::Uuid,
    },
    Gate,
    #[command(hide = true)]
    Restricted {
        #[arg(long)]
        owner: u32,
    },
    /// Run an import-free WebAssembly module exporting run(i32) -> i32.
    Sandbox {
        device: String,
        module: PathBuf,
        #[arg(long, default_value_t = 0)]
        value: i32,
    },
    /// One-way copy. Never mirrors deletion.
    Sync {
        source: PathBuf,
        destination: String,
        #[arg(long, conflicts_with = "watch")]
        dry_run: bool,
        #[arg(long)]
        watch: bool,
    },
    /// Interactive inventory and process monitor.
    Dashboard {
        #[arg(default_value = "local")]
        device: String,
    },
    Tmux {
        #[command(subcommand)]
        action: extensions::Tmux,
    },
    Discover {
        via: String,
    },
    Route {
        device: String,
        #[arg(long, conflicts_with = "clear")]
        fallback: Option<String>,
        #[arg(long)]
        clear: bool,
    },

    Sessions {
        device: String,
    },
    Session {
        #[command(subcommand)]
        action: terminal::Session,
    },
    Ps {
        device: String,
    },
    Logs {
        device: String,
        id: String,
        #[arg(long)]
        follow: bool,
        #[arg(long, default_value_t = 0)]
        cursor: u64,
    },
    Stop {
        device: String,
        id: String,
    },
    Attach {
        target: String,
        #[arg(long, default_value_t = 0)]
        cursor: u64,
    },
    Share {
        #[arg(long)]
        name: String,
        #[arg(long)]
        shell: Option<String>,
    },
    Service {
        #[command(subcommand)]
        action: service::Action,
    },
    Forward {
        device: String,
        port: u16,
        #[arg(long)]
        local_port: Option<u16>,
    },
    Mcp {
        #[command(subcommand)]
        action: Option<onboarding::Action>,
        #[arg(long)]
        profile: Option<String>,
    },

    /// Check or install OpenSSH interactively.
    Setup,
    /// Start the receiver. Only for trusted full-account SSH users.
    Serve {
        #[arg(long)]
        allow_visible: bool,
        #[arg(long)]
        auto: bool,
    },
    #[command(hide = true)]
    Bridge {
        #[arg(long)]
        stdio: bool,
    },
    Add {
        name: String,
        #[arg(long)]
        ssh: String,
    },
    Remove {
        name: String,
    },
    Devices {
        #[arg(long)]
        probe: bool,
    },
    /// Paste an Anywhere code at the prompt, or supply the LAN address.
    Pair {
        address: Option<String>,
    },
    /// Allow full-account requests from paired devices until stopped.
    Receive {
        #[arg(long)]
        loopback: bool,
        /// Connect across networks via Iroh discovery and encrypted relays.
        #[arg(long, conflicts_with = "loopback")]
        anywhere: bool,
        /// Request a separate elevated session with fresh pairing.
        #[arg(long, conflicts_with = "loopback")]
        admin: bool,
        #[arg(long)]
        allow_visible: bool,
    },
    /// Authenticate once via OpenSSH for CLI and MCP (macOS/Linux).
    Login {
        device: String,
        /// Use the per-user Windows installer under LOCALAPPDATA (cmd.exe).
        #[arg(long)]
        windows: bool,
    },
    /// End the shared SSH connection, including active channels.
    Logout {
        device: String,
    },
    Connect {
        device: String,
    },
    Doctor {
        device: String,
    },
    Inspect {
        device: String,
        #[arg(long)]
        hardware: bool,
    },
    Exec {
        device: String,
        #[arg(long, conflicts_with = "shell")]
        visible: bool,
        #[arg(long)]
        cwd: Option<String>,
        #[arg(long, conflicts_with = "argv")]
        shell: Option<String>,
        #[arg(last = true, required_unless_present = "shell")]
        argv: Vec<String>,
    },
    Run {
        device: String,
        #[arg(long)]
        cwd: Option<String>,
        #[command(flatten)]
        script: Script,
        #[arg(long = "script", requires = "lang")]
        file: Option<PathBuf>,
        #[arg(long,requires="file",value_parser=["bash","powershell","python","node"])]
        lang: Option<String>,
        #[arg(long)]
        visible: bool,
        #[arg(long)]
        background: bool,
        #[arg(long)]
        upload: bool,
        #[arg(last = true)]
        args: Vec<String>,
    },
    Ls {
        device: String,
        #[arg(default_value = ".")]
        path: String,
    },
    Find(Search),
    Grep(Search),
    Stat {
        device: String,
        path: String,
    },
    Cat {
        device: String,
        path: String,
    },
    Mkdir {
        device: String,
        path: String,
    },
    Touch {
        device: String,
        path: String,
    },
    Rm {
        device: String,
        path: String,
        #[arg(long)]
        recursive: bool,
    },
    Mv {
        device: String,
        path: String,
        to: String,
    },
    Edit {
        device: String,
        path: String,
    },
    Patch {
        device: String,
        path: String,
        #[arg(long)]
        from: PathBuf,
        #[arg(long)]
        revision: String,
    },
    Push {
        source: PathBuf,
        destination: String,
        #[arg(long)]
        overwrite: bool,
    },
    Pull {
        source: String,
        destination: PathBuf,
        #[arg(long)]
        overwrite: bool,
    },
}
#[derive(Args)]
#[group(required = false, multiple = false)]
struct Script {
    #[arg(long)]
    python: Option<PathBuf>,
    #[arg(long)]
    node: Option<PathBuf>,
    #[arg(long)]
    bash: Option<PathBuf>,
    #[arg(long)]
    powershell: Option<PathBuf>,
}
#[derive(Args)]
struct Search {
    device: String,
    pattern: String,
    #[arg(long, default_value = ".")]
    root: String,
    #[arg(long)]
    modified: Option<String>,
    #[arg(long, default_value_t = 0)]
    cursor: usize,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Op {
    Catalog,
    Probe {
        path: String,
    },
    Wasm {
        value: i32,
    },
    TmuxList,
    TmuxCapture {
        pane: String,
    },

    View {
        id: String,
        cursor: u64,
        interactive: bool,
        json: bool,
    },
    Range {
        path: String,
        offset: u64,
        limit: u64,
    },
    Job {
        action: jobs::Action,
    },
    Forward {
        port: u16,
    },
    Inspect {
        hardware: bool,
    },
    Exec {
        cwd: Option<String>,
        argv: Vec<String>,
        shell: Option<String>,
    },
    VisibleCommand {
        cwd: Option<String>,
        argv: Vec<String>,
    },
    Visible {
        cwd: Option<String>,
        runtime: String,
        args: Vec<String>,
    },
    Run {
        cwd: Option<String>,
        runtime: String,
        upload: bool,
        args: Vec<String>,
    },
    Search {
        root: String,
        pattern: String,
        modified: Option<String>,
        cursor: usize,
        grep: bool,
    },
    Stat {
        path: String,
    },
    Ls {
        path: String,
    },
    Cat {
        path: String,
    },
    Mkdir {
        path: String,
    },
    Touch {
        path: String,
    },
    Rm {
        path: String,
        recursive: bool,
    },
    Mv {
        path: String,
        to: String,
    },
    Patch {
        path: String,
        revision: String,
    },
    Push {
        path: String,
        overwrite: bool,
        revision: Option<String>,
    },
    Pull {
        path: String,
    },
}
#[derive(Serialize, Deserialize)]
struct Request {
    action: Op,
    timeout: u64,
    manifest: Vec<files::Entry>,
}
fn home() -> Result<PathBuf> {
    if let Some(dir) = admin::SESSION.get() {
        return Ok(dir.clone());
    }
    let p = std::env::var_os("RELAY_HOME")
        .map(PathBuf::from)
        .or_else(|| dirs::config_dir().map(|d| d.join("relay")))
        .context("No config directory")?;
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(&p).with_context(|| {
        format!(
            "Cannot create Relay state directory {}. Check permissions and sandbox access",
            p.display()
        )
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = fs::symlink_metadata(&p)?;
        ensure!(
            meta.is_dir() && meta.permissions().mode() & 0o077 == 0,
            "Relay requires a private directory (0700): {}",
            p.display()
        );
    }
    Ok(p)
}
fn profiles() -> Result<BTreeMap<String, String>> {
    let p = home()?.join("devices.json");
    if !p.try_exists()? {
        return Ok(BTreeMap::new());
    }
    serde_json::from_slice(&fs::read(&p).with_context(|| format!("Cannot read {}", p.display()))?)
        .with_context(|| format!("Invalid device registry {}", p.display()))
}
fn profile(name: String, ssh: Option<String>) -> Result<Value> {
    ensure!(
        !name.is_empty()
            && name != "local"
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)),
        "Invalid or reserved alias"
    );
    let mut map = profiles()?;
    if let Some(s) = ssh {
        transport::validate(&s)?;
        ensure!(
            map.insert(name.clone(), s).is_none(),
            "Alias already registered"
        );
    } else {
        if let Some(host) = map.get(&name).filter(|h| pair::paired(h)) {
            pair::forget(host)?;
        } else {
            #[cfg(unix)]
            login::session(&name, None)?;
        }
        map.remove(&name).context("Unknown alias")?;
    }
    save_profiles(&map)?;
    Ok(json!({"device":name,"updated":true}))
}
fn save_profiles(map: &BTreeMap<String, String>) -> Result<()> {
    let dir = home()?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    serde_json::to_writer(&tmp, map)?;
    tmp.flush()?;
    tmp.persist(dir.join("devices.json"))?;
    Ok(())
}
fn endpoint(s: &str) -> Result<(String, String)> {
    let (d, p) = s.split_once(':').context("Expected DEVICE:PATH")?;
    ensure!(!p.is_empty(), "Empty path");
    Ok((d.into(), p.into()))
}
fn dispatch(cmd: Cmd, timeout: u64, json: bool) -> Result<Value> {
    use Cmd::*;
    let mut input = None;
    let mut output = None;
    let (device, action) = match cmd {
        Grant(opts) => return grants::grant(opts),
        Grants => return grants::list(false),
        Approvals => return grants::list(true),
        Approve { id } => return grants::decide(id, true),
        Deny { id } => return grants::decide(id, false),
        Revoke { id } => return grants::revoke(id),
        #[cfg(target_os = "linux")]
        Gate => return gate::serve(),
        #[cfg(target_os = "linux")]
        Restricted { owner } => return gate::bridge(owner),
        #[cfg(not(target_os = "linux"))]
        Gate | Restricted { .. } => bail!("Restricted hosting requires Linux"),
        Sandbox {
            device,
            module,
            value,
        } => {
            ensure!(
                module.is_file() && module.metadata()?.len() <= 262144,
                "Expected module up to 256 KiB"
            );
            input = Some(module);
            (device, Op::Wasm { value })
        }
        Sync {
            source,
            destination,
            dry_run,
            watch,
        } => return sync::run(source, &destination, dry_run, watch),
        Dashboard { device } => return extensions::dashboard(&device),
        Tmux { action } => return extensions::tmux(action),
        Discover { via } => return extensions::discover(&via),
        Route {
            device,
            fallback,
            clear,
        } => return extensions::route(&device, fallback, clear),
        Mcp { profile, action } => {
            return match action {
                None => mcp::serve(profile),
                Some(action) => onboarding::dispatch(action),
            };
        }
        Forward {
            device,
            port,
            local_port,
        } => return forward::cli(device, port, local_port.unwrap_or(port)),
        Service { action } => return service::run(action),
        Session { action } => return terminal::session(action),
        Sessions { device } => {
            return terminal::call(&device, jobs::Action::List { terminals: true });
        }
        Ps { device } => return terminal::call(&device, jobs::Action::List { terminals: false }),
        Stop { device, id } => return terminal::call(&device, jobs::Action::Stop { id }),
        Logs {
            device,
            id,
            cursor,
            follow,
        } => return terminal::logs(&device, id, cursor, follow, json),
        Attach { target, cursor } => {
            let (device, id) = endpoint(&target)?;
            return terminal::attach(device, id, cursor);
        }
        Share { name, shell } => {
            terminal::call(
                "local",
                jobs::Action::Create {
                    name: name.clone(),
                    shell,
                    cwd: Some(std::env::current_dir()?.to_string_lossy().into_owned()),
                },
            )?;
            return terminal::attach("local".into(), name, 0);
        }
        Setup => return menu::setup_menu(),
        Serve {
            auto,
            allow_visible,
        } => {
            runtime::permit(allow_visible);
            return transport::serve(auto);
        }
        Bridge { stdio: true } => return transport::bridge(),
        Bridge { .. } => bail!("Expected --stdio"),
        Pair { address } => {
            return Ok(json!({"device":pair::ask(address)?,"connected":true}));
        }
        Receive {
            loopback,
            anywhere,
            admin,
            allow_visible,
        } => {
            runtime::permit(allow_visible);
            return admin::receive(loopback, anywhere, admin);
        }
        Devices { probe } => {
            return if json {
                inventory::list(probe)
            } else {
                inventory::display(probe)
            };
        }
        Add { name, ssh } => return profile(name, Some(ssh)),
        Remove { name } => return profile(name, None),
        Login { device, windows } => return login::session(&device, Some(windows)),
        Logout { device } => return login::session(&device, None),
        Connect { device } | Doctor { device } => (device, Op::Inspect { hardware: false }),
        Inspect { device, hardware } => (device, Op::Inspect { hardware }),
        Exec {
            device,
            cwd,
            argv,
            shell,
            visible,
        } => (
            device,
            if visible {
                Op::VisibleCommand { cwd, argv }
            } else {
                Op::Exec { cwd, argv, shell }
            },
        ),
        Run {
            device,
            cwd,
            script,
            file,
            lang,
            visible,
            background,
            upload,
            args,
        } => {
            if background {
                ensure!(
                    !upload
                        && !visible
                        && file.is_none()
                        && script.python.is_none()
                        && script.bash.is_none()
                        && script.node.is_none()
                        && script.powershell.is_none(),
                    "Use --background -- PROGRAM ARGS"
                );
                return terminal::call(&device, jobs::Action::Start { argv: args, cwd });
            }
            ensure!(
                file.is_none()
                    || [
                        &script.python,
                        &script.bash,
                        &script.node,
                        &script.powershell
                    ]
                    .iter()
                    .all(|x| x.is_none()),
                "Choose either --script FILE --lang NAME or one interpreter flag"
            );
            let (runtime, p) = [
                (lang.as_deref().unwrap_or(""), file),
                ("python", script.python),
                ("node", script.node),
                ("bash", script.bash),
                ("powershell", script.powershell),
            ]
            .into_iter()
            .find_map(|(r, p)| p.map(|f| (r, f)))
            .context("Interpreter required")?;
            ensure!(p.is_file(), "Cannot read script {}", p.display());
            input = Some(p);
            (
                device,
                if visible {
                    ensure!(!upload, "Use --visible without --upload");
                    Op::Visible {
                        cwd,
                        runtime: runtime.into(),
                        args,
                    }
                } else {
                    Op::Run {
                        cwd,
                        runtime: runtime.into(),
                        upload,
                        args,
                    }
                },
            )
        }
        c @ (Find(_) | Grep(_)) => {
            let grep = matches!(c, Grep(_));
            let (Find(s) | Grep(s)) = c else {
                unreachable!()
            };
            (
                s.device,
                Op::Search {
                    root: s.root,
                    pattern: s.pattern,
                    modified: s.modified,
                    cursor: s.cursor,
                    grep,
                },
            )
        }
        Stat { device, path } => (device, Op::Stat { path }),
        Ls { device, path } => (device, Op::Ls { path }),
        Cat { device, path } => (device, Op::Cat { path }),
        Touch { device, path } => (device, Op::Touch { path }),
        Mkdir { device, path } => (device, Op::Mkdir { path }),
        Rm {
            device,
            path,
            recursive,
        } => (device, Op::Rm { path, recursive }),
        Mv { device, path, to } => (device, Op::Mv { path, to }),
        Patch {
            device,
            path,
            from,
            revision,
        } => {
            input = Some(from);
            (device, Op::Patch { path, revision })
        }
        Push {
            source,
            destination,
            overwrite,
        } => {
            let (d, path) = endpoint(&destination)?;
            input = Some(source);
            (
                d,
                Op::Push {
                    path,
                    overwrite,
                    revision: None,
                },
            )
        }
        Pull {
            source,
            destination,
            overwrite,
        } => {
            let (d, path) = endpoint(&source)?;
            output = Some((destination, overwrite));
            (d, Op::Pull { path })
        }
        Edit { device, path } => {
            let tmp = tempfile::tempdir()?;
            let file = tmp.path().join("edit");
            transport::call(
                &device,
                Op::Pull { path: path.clone() },
                timeout,
                None,
                Some((file.clone(), false)),
            )?;
            let revision = files::digest(&file)?;
            let editor = std::env::var_os("EDITOR").context("Set EDITOR to an executable")?;
            ensure!(
                Command::new(editor).arg(&file).status()?.success(),
                "Editor failed"
            );
            ensure!(file.is_file(), "Missing edited file");
            input = Some(file.clone());
            return transport::call(
                &device,
                Op::Push {
                    path,
                    overwrite: true,
                    revision: Some(revision),
                },
                timeout,
                input,
                None,
            )
            .inspect_err(|_| eprintln!("Edited copy retained at {:?}", tmp.keep()));
        }
    };
    transport::call(&device, action, timeout, input, output)
}
fn main() -> std::process::ExitCode {
    use std::io::IsTerminal;
    if std::env::args_os().len() == 1 && io::stdin().is_terminal() && io::stdout().is_terminal() {
        return match menu::run() {
            Ok(()) => 0.into(),
            Err(e) => {
                eprintln!("relay: {e:#}");
                #[cfg(windows)]
                {
                    eprintln!("Press Enter to close.");
                    let _ = io::stdin().read_line(&mut String::new());
                }
                1.into()
            }
        };
    }
    let cli = Cli::parse();
    match dispatch(cli.cmd, cli.timeout, cli.json) {
        Ok(v) => {
            if v.is_null() {
                return 0.into();
            }
            if cli.json {
                println!("{v}")
            } else if let Some(s) = v["stdout"].as_str() {
                print!("{s}");
                eprint!("{}", v["stderr"].as_str().unwrap_or(""));
                if v["truncated"] == true {
                    eprintln!("Output truncated")
                }
                if v["timeout"] == true {
                    eprintln!("Timed out")
                }
            } else {
                println!("{v:#}")
            };
            (v["exit_code"].as_u64().unwrap_or(0).min(255) as u8).into()
        }
        Err(e) => {
            if cli.json {
                println!("{}", json!({"error":format!("{e:#}")}))
            } else {
                eprintln!("relay: {e:#}")
            };
            1.into()
        }
    }
}
