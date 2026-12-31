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
        out.push_str("ALIAS                  CONNECTION\nlocal                  Local receiver\n");
        if let Some(map) = v["devices"].as_object() {
            for (name, detail) in map {
                let priv_level = detail["privilege"].as_str().unwrap_or("standard");
                let host = detail["hostname"].as_str().unwrap_or("paired");
                let _ = writeln!(out, "{name:22} Anywhere · {host} · {priv_level}");
            }
        }
        return out;
    }
    let items = &v["jobs"];
    out.push_str("STATE       PID      NAME / ID                         WRITER\n");
    if let Some(items) = items.as_array() {
        if items.is_empty() {
            out.push_str("  No entries. Press r to refresh.");
        }
        for item in items {
            let field = |key: &str| item[key].as_str().unwrap_or("-");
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
    let labels = ["Devices", "Jobs", "Terminals"];
    let mut body = String::new();
    let mut details = false;
    terminal::enable_raw_mode()?;
    let _restore = Restore;
    execute!(io::stdout(), terminal::EnterAlternateScreen, cursor::Hide)?;
    loop {
        if reload {
            let value = match tab {
                0 => profiles().map(|p| json!({"local":true,"devices":inventory::rows(&p)})),
                _ => crate::terminal::call(
                    device,
                    jobs::Action::List {
                        terminals: tab == 2,
                    },
                ),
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
                    reload = true;
                }
                KeyCode::Left => {
                    tab = (tab + labels.len() - 1) % labels.len();
                    offset = 0;
                    reload = true;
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
