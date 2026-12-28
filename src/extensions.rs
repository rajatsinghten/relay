use super::*;
#[derive(Subcommand)]
pub enum Tmux {
    List {
        device: String,
    },
    Capture {
        device: String,
        pane: String,
    },
    Create {
        device: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        cwd: Option<String>,
    },
}
pub fn tmux(action: Tmux) -> Result<Value> {
    match action {
        Tmux::List { device } => transport::call(&device, Op::TmuxList, 120, None, None),
        Tmux::Capture { device, pane } => {
            transport::call(&device, Op::TmuxCapture { pane }, 120, None, None)
        }
        Tmux::Create { device, name, cwd } => {
            terminal::call(&device, jobs::Action::Tmux { name, cwd })
        }
    }
}
pub fn capture(pane: Option<String>) -> Result<Value> {
    ensure!(
        cfg!(target_os = "linux"),
        "tmux adapter requires a validated Linux target"
    );
    let mut cmd = Command::new("tmux");
    if let Some(pane) = pane {
        ensure!(
            pane.strip_prefix('%')
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())),
            "Use a pane id such as %1"
        );
        cmd.args(["capture-pane", "-p", "-t", &pane]);
    } else {
        cmd.args([
            "list-panes",
            "-a",
            "-F",
            "#{pane_id} #{session_name}:#{window_index}.#{pane_index}",
        ]);
    }
    let out = cmd.output()?;
    ensure!(
        out.status.success(),
        "tmux: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    ensure!(out.stdout.len() <= 131072, "Pane too large");
    Ok(json!({"text":String::from_utf8_lossy(&out.stdout),"read_only":true}))
}

use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;
type Routes = BTreeMap<String, (String, String)>;
fn routes() -> Result<Routes> {
    let f = home()?.join("routes.json");
    if !f.try_exists()? {
        return Ok(Routes::new());
    }
    Ok(serde_json::from_slice(&fs::read(f)?)?)
}
pub fn route(device: &str, fallback: Option<String>, clear: bool) -> Result<Value> {
    let mut map = routes()?;
    if clear {
        map.remove(device);
    } else if let Some(jump) = fallback {
        let host = profiles()?
            .remove(device)
            .context("Register the direct SSH alias first")?;
        ensure!(
            host != jump
                && jump
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b)),
            "Use a different SSH jump alias"
        );
        transport::validate(&jump)?;
        map.insert(device.into(), (host, jump));
    } else {
        return Ok(json!({"device":device,"route":map.get(device)}));
    }
    let mut tmp = tempfile::NamedTempFile::new_in(home()?)?;
    serde_json::to_writer(&mut tmp, &map)?;
    tmp.persist(home()?.join("routes.json"))?;
    Ok(json!({"device":device,"route":map.get(device)}))
}
/// Decide the route before sending any request. Never retry a mutation or a
/// failed host-key check via another connection.
pub fn ssh(device: &str, host: &str) -> Result<(Command, &'static str)> {
    let mut cmd = ssh_base(device, host, true)?;
    let bridge = login::configure(&mut cmd, device, host)?;
    Ok((cmd, bridge))
}
pub fn ssh_base(device: &str, host: &str, batch: bool) -> Result<Command> {
    transport::validate(host)?;
    let mut cmd = Command::new(setup::ssh_program());
    cmd.args([
        "-T",
        if batch {
            "-oBatchMode=yes"
        } else {
            "-oBatchMode=no"
        },
        "-oStrictHostKeyChecking=yes",
        "-oConnectTimeout=10",
        "-oForwardAgent=no",
    ]);
    if let Some((expected, jump)) = routes()?.get(device) {
        ensure!(expected == host, "Stale fallback configuration");
        transport::validate(jump)?;
        let out = Command::new(setup::ssh_program())
            .args(["-G", "--", host])
            .output()?;
        ensure!(out.status.success(), "Cannot resolve SSH profile");
        let config = String::from_utf8(out.stdout)?;
        let field = |name: &str| config.lines().find_map(|line| line.strip_prefix(name));
        ensure!(
            field("proxycommand ").is_none() && field("proxyjump ").is_none(),
            "Fallback needs a direct profile"
        );
        let hostname = field("hostname ").context("Missing hostname")?;
        let port = field("port ").context("Missing SSH port")?.parse::<u16>()?;
        let direct = (hostname, port).to_socket_addrs().is_ok_and(|mut addrs| {
            addrs.any(|a| TcpStream::connect_timeout(&a, Duration::from_millis(900)).is_ok())
        });
        if !direct {
            eprintln!("Relay: direct TCP unavailable. Using SSH jump {jump} for {device}");
            cmd.args(["-J", jump]);
        }
    }
    Ok(cmd)
}
pub fn catalog() -> Result<Value> {
    let data = files::text(&home()?.join("catalog.json"), 65536)?;
    let aliases: BTreeMap<String, String> = serde_json::from_str(&data)?;
    for (key, addr) in &aliases {
        transport::validate(key)?;
        transport::validate(addr)?;
    }
    Ok(json!({"inventory":aliases}))
}
pub fn discover(via: &str) -> Result<Value> {
    transport::call(via, Op::Catalog, 120, None, None)
}
pub(crate) struct Restore;
impl Drop for Restore {
    fn drop(&mut self) {
        let _ = crossterm::terminal::disable_raw_mode();
        let _ = crossterm::execute!(
            io::stdout(),
            crossterm::cursor::Show,
            crossterm::terminal::LeaveAlternateScreen
        );
    }
}
fn rows(tab: usize, v: &Value) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    if tab == 0 {
        out.push_str(
            "ALIAS                  SSH DESTINATION\nlocal                  Local receiver\n",
        );
        if let Some(map) = v["ssh"].as_object() {
            for (name, host) in map {
                let _ = writeln!(out, "{name:22} {}", host.as_str().unwrap_or("-"));
            }
        }
        return out;
    }
    let items = if tab <= 2 { &v["jobs"] } else { &v["entries"] };
    out.push_str(match tab {
        1 | 2 => "STATE       PID      NAME / ID                         WRITER\n",
        3 => "UID       ACCESS     APPROVAL     GRANT / ROOT\n",
        _ => "UID       OPERATION        REQUEST / TARGET\n",
    });
    if let Some(items) = items.as_array() {
        if items.is_empty() {
            out.push_str("  No entries. Press r to refresh.")
        }
        for item in items {
            let field = |key: &str| item[key].as_str().unwrap_or("-");
            match tab {
                1 | 2 => {
                    let _ = writeln!(
                        out,
                        "{:<11} {:<8} {:<33} {}",
                        field("state"),
                        item["pid"].to_string(),
                        item["name"].as_str().unwrap_or_else(|| field("id")),
                        if item["paused"] == true {
                            "paused"
                        } else {
                            field("writer")
                        }
                    );
                }
                3 => {
                    let _ = writeln!(
                        out,
                        "{:<9} {:<10} {:<12} {}\n  {}  {}",
                        item["uid"].to_string(),
                        field("access"),
                        field("approval"),
                        field("id"),
                        field("root"),
                        if item["expired"] == true {
                            "expired"
                        } else if item["connection"].is_string() {
                            "consumed"
                        } else {
                            "active"
                        }
                    );
                }
                _ => {
                    let action = &item["request"]["action"];
                    let _ = writeln!(
                        out,
                        "{:<9} {:<16} {}\n  {}  {}",
                        item["uid"].to_string(),
                        action["op"].as_str().unwrap_or("-"),
                        field("id"),
                        field("root"),
                        action["path"].as_str().unwrap_or("-")
                    );
                }
            }
        }
    }
    out
}
pub fn dashboard(device: &str) -> Result<Value> {
    use crossterm::{
        cursor,
        event::{self, Event, KeyCode},
        execute, terminal,
    };
    use std::io::IsTerminal;
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Use an interactive terminal"
    );
    let mut tab = 0usize;
    let mut offset = 0usize;
    let mut reload = true;
    let labels = [
        "Devices",
        "Jobs",
        "Terminals",
        "Local grants",
        "Local approvals",
    ];
    let mut body = String::new();
    let mut details = false;
    terminal::enable_raw_mode()?;
    let _restore = Restore;
    execute!(io::stdout(), terminal::EnterAlternateScreen, cursor::Hide)?;
    loop {
        if reload {
            let value = match tab {
                0 => profiles().map(|p| json!({"local":true,"ssh":p})),
                1 | 2 => crate::terminal::call(
                    device,
                    jobs::Action::List {
                        terminals: tab == 2,
                    },
                ),
                _ => grants::list(tab == 4),
            };
            body = match value {
                Ok(v) if !details => rows(tab, &v),
                Ok(v) => format!("{v:#}"),
                Err(e) => format!("{e:#}"),
            };
            reload = false;
        }
        let (cols, rows) = terminal::size()?;
        let height = rows.saturating_sub(4) as usize;
        offset = offset.min(body.lines().count().saturating_sub(height));
        let fit = |line: &str| {
            line.chars()
                .filter(|c| !c.is_control())
                .take(cols.saturating_sub(1) as usize)
                .collect::<String>()
        };
        let mut frame = format!(
            "\x1b[H\x1b[1;36m{}\x1b[0m\x1b[K\r\n{}\x1b[K\r\n\x1b[K",
            fit(&format!("RELAY   /   {device}   /   {}", labels[tab])),
            fit("Tab switch   ↑↓ scroll   d details   r refresh   q quit")
        );
        for line in body.lines().skip(offset).take(height) {
            frame.push_str("\r\n");
            frame.push_str(&fit(line));
            frame.push_str("\x1b[K");
        }
        frame.push_str("\x1b[J");
        {
            let mut out = io::stdout().lock();
            out.write_all(frame.as_bytes())?;
            out.flush()?;
        }
        if let Event::Key(k) = event::read()? {
            if k.kind == event::KeyEventKind::Release {
                continue;
            }
            match k.code {
                KeyCode::Char('q') | KeyCode::Esc => break,
                KeyCode::Tab | KeyCode::Right => {
                    tab = (tab + 1) % labels.len();
                    offset = 0;
                    reload = true
                }
                KeyCode::Left => {
                    tab = (tab + labels.len() - 1) % labels.len();
                    offset = 0;
                    reload = true
                }
                KeyCode::Down => offset += 1,
                KeyCode::Up => offset = offset.saturating_sub(1),
                KeyCode::Char('d') => {
                    details = !details;
                    reload = true;
                    offset = 0;
                }
                KeyCode::Char('r') => reload = true,
                _ => {}
            }
        }
    }
    Ok(Value::Null)
}
