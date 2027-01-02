use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};

#[derive(Subcommand)]
pub enum Tmux {
    /// List panes in the existing tmux server
    List { device: String },
    /// Read a snapshot of an existing pane
    Capture { device: String, pane: String },
    /// Create a managed session with a private tmux server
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

struct Row {
    key: String,
    text: String,
}

fn format_dashboard_error(device: &str, err: &anyhow::Error) -> String {
    let raw = format!("{err:#}");
    if device == "local" && raw.contains("RECEIVER_OFFLINE") {
        "Local receiver is not running.\n  Start Serve from the main menu (or run `relay serve` for local-only access).".into()
    } else if raw.contains("Cannot reach") || raw.contains("timed out") {
        format!(
            "Cannot reach {device}.\n  Check that Serve is open on {device} and both computers have internet access.\n  Press r to retry or Tab / Esc to go back."
        )
    } else {
        raw
    }
}

fn build_rows(tab: usize, v: &Value) -> (String, Vec<Row>) {
    if tab == 0 {
        let mut list = vec![Row {
            key: "local".into(),
            text: "local  ·  Local receiver".into(),
        }];
        if let Some(map) = v["devices"].as_object() {
            for (name, detail) in map {
                let priv_level = detail["privilege"].as_str().unwrap_or("standard");
                let host = detail["hostname"].as_str().unwrap_or("paired");
                list.push(Row {
                    key: name.clone(),
                    text: format!("{name}  ·  {host}  ·  {priv_level}  ·  Anywhere"),
                });
            }
        }
        return (format!("Saved devices  ·  {}", list.len() - 1), list);
    }
    let mut list = Vec::new();
    if let Some(items) = v["jobs"].as_array() {
        for item in items {
            let field = |key: &str| item[key].as_str().unwrap_or("-");
            let id = field("id");
            let label = item["name"].as_str().unwrap_or(id);
            let writer = if item["paused"] == true {
                "paused"
            } else {
                field("writer")
            };
            list.push(Row {
                key: id.to_owned(),
                text: format!(
                    "{:<11} {:<8} {:<33} {writer}",
                    field("state"),
                    item["pid"],
                    label
                ),
            });
        }
    }
    (
        "STATE       PID      NAME / ID                         WRITER".into(),
        list,
    )
}

fn inspect_job(device: &str, id: &str) {
    let result = if device == "local" {
        terminal::call(
            device,
            jobs::Action::Read {
                id: id.to_owned(),
                cursor: 0,
                wait: false,
            },
        )
    } else {
        let d = device.to_owned();
        let job_id = id.to_owned();
        menu::with_spinner(
            &format!("Reading job {id}"),
            &format!("Fetching output from {device}…"),
            move || {
                terminal::call(
                    &d,
                    jobs::Action::Read {
                        id: job_id,
                        cursor: 0,
                        wait: false,
                    },
                )
            },
        )
    };
    match result {
        Ok(page) => {
            let state = page["job"]["state"].as_str().unwrap_or("unknown");
            let output = page["base64"]
                .as_str()
                .and_then(|s| STANDARD.decode(s).ok())
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let body = if output.trim().is_empty() {
                format!("Job     {id}\nDevice  {device}\nState   {state}\n\n(No output yet.)")
            } else {
                format!("Job     {id}\nDevice  {device}\nState   {state}\n\n{output}")
            };
            menu::notice(&format!("Job  /  {id}"), &body, menu::Tone::Info);
        }
        Err(e) => menu::notice(
            &format!("Could not read job {id}"),
            &format_dashboard_error(device, &e),
            menu::Tone::Error,
        ),
    }
}

pub fn dashboard(device: &str) -> Result<Value> {
    use crossterm::{
        cursor,
        event::{self, Event, KeyCode, KeyModifiers},
        execute, queue,
        style::{Print, Stylize},
        terminal as term,
    };
    use std::io::IsTerminal;
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Use an interactive terminal"
    );
    let mut tab = 0usize;
    let mut selected = 0usize;
    let mut focus = Some(device.to_owned());
    let mut offset = 0usize;
    let mut reload = true;
    let labels = ["Devices", "Jobs", "Terminals"];
    let mut heading = String::new();
    let mut rows = Vec::<Row>::new();
    let mut raw_text = String::new();
    let mut details = false;
    let mut error_text: Option<String> = None;

    term::enable_raw_mode()?;
    let _restore = Restore;
    execute!(io::stdout(), term::EnterAlternateScreen, cursor::Hide)?;
    loop {
        if reload {
            error_text = None;
            rows.clear();
            raw_text.clear();
            let value = match tab {
                0 => profiles().map(|p| json!({"local":true,"devices":inventory::rows(&p)})),
                _ if device == "local" => crate::terminal::call(
                    device,
                    jobs::Action::List {
                        terminals: tab == 2,
                    },
                ),
                _ => {
                    let d = device.to_owned();
                    let terminals = tab == 2;
                    let label = if terminals { "terminals" } else { "jobs" };
                    menu::with_spinner(
                        &format!("Connecting to {device}"),
                        &format!("Fetching {label}…"),
                        move || crate::terminal::call(&d, jobs::Action::List { terminals }),
                    )
                }
            };
            match value {
                Ok(v) if details => {
                    raw_text = format!("{v:#}");
                }
                Ok(v) => {
                    let (h, r) = build_rows(tab, &v);
                    heading = h;
                    rows = r;
                    if tab == 0
                        && let Some(name) = focus.take()
                        && let Some(idx) = rows.iter().position(|r| r.key == name)
                    {
                        selected = idx;
                    }
                    if selected >= rows.len() {
                        selected = rows.len().saturating_sub(1);
                    }
                }
                Err(e) => {
                    error_text = Some(format_dashboard_error(device, &e));
                }
            }
            reload = false;
        }
        let (cols, term_rows) = term::size()?;
        let body_start: u16 = if error_text.is_some() || details {
            3
        } else {
            4
        };
        let height = term_rows.saturating_sub(body_start + 5).max(1) as usize;
        let fit = |line: &str| menu::fit_cells(line, cols.saturating_sub(4) as usize);
        let mut out = io::stdout().lock();
        queue!(
            out,
            cursor::MoveTo(0, 0),
            term::Clear(term::ClearType::FromCursorDown),
            cursor::MoveTo(2, 0),
            Print(fit(&format!("relay.  /  {device}")).cyan().bold()),
            cursor::MoveTo(2, 1)
        )?;
        if cols >= 40 {
            for (idx, label) in labels.iter().enumerate() {
                let label = format!(" {label} ");
                queue!(
                    out,
                    Print(if idx == tab {
                        label.black().on_cyan().bold()
                    } else {
                        label.dark_grey()
                    })
                )?;
            }
        } else {
            queue!(out, Print(labels[tab].cyan()))?;
        }
        let editable = !details && tab == 0 && rows.get(selected).is_some_and(|r| r.key != "local");
        let shortcuts = if details {
            "Esc Back   ↑↓ Scroll   R Refresh"
        } else {
            "Esc Back   ↑↓ Move   Enter Open   Tab Switch   D Details   R Refresh"
        };
        queue!(
            out,
            cursor::MoveTo(2, term_rows.saturating_sub(1)),
            Print(fit(shortcuts).cyan())
        )?;
        if editable {
            queue!(
                out,
                cursor::MoveTo(2, term_rows.saturating_sub(2)),
                Print(fit("N Rename   X / Del Delete").cyan())
            )?;
        }
        if let Some(err) = &error_text {
            for (i, line) in err.lines().take(height).enumerate() {
                queue!(
                    out,
                    cursor::MoveTo(2, body_start + i as u16),
                    Print(fit(line).yellow())
                )?;
            }
        } else if details {
            let lines: Vec<&str> = raw_text.lines().collect();
            offset = offset.min(lines.len().saturating_sub(height));
            for (i, line) in lines.iter().skip(offset).take(height).enumerate() {
                queue!(
                    out,
                    cursor::MoveTo(0, body_start + i as u16),
                    Print(fit(line))
                )?;
            }
        } else {
            queue!(out, cursor::MoveTo(2, 3), Print(fit(&heading).bold()))?;
            if rows.is_empty() {
                let empty = if tab == 1 {
                    "No background jobs running. Press r to refresh."
                } else {
                    "No terminals open. Start one with Open shell or press r to refresh."
                };
                queue!(out, cursor::MoveTo(2, 4), Print(fit(empty).dark_grey()))?;
            } else {
                if selected < offset {
                    offset = selected;
                } else if selected >= offset + height {
                    offset = selected + 1 - height;
                }
                for (i, row) in rows.iter().enumerate().skip(offset).take(height) {
                    let y = body_start + (i - offset) as u16 + 2 * u16::from(i > selected);
                    menu::draw_option(&mut out, cols, y, &row.text, None, selected == i)?;
                }
            }
        }
        out.flush()?;
        drop(out);

        let Event::Key(k) = event::read()? else {
            continue;
        };
        if k.kind == event::KeyEventKind::Release {
            continue;
        }
        match k.code {
            KeyCode::Esc | KeyCode::Backspace if details => {
                details = false;
                offset = 0;
                reload = true;
            }
            KeyCode::Char('q') | KeyCode::Esc | KeyCode::Backspace => break,
            code if editable && menu::edit_key(code).is_some() => {
                let name = &rows[selected].key;
                drop(Restore);
                match menu::edit_device(name, menu::edit_key(code).unwrap()) {
                    Ok(Some(change)) => {
                        if name == device {
                            return Ok(Value::Null);
                        }
                        if let menu::Change::Renamed(new) = change {
                            focus = Some(new);
                        }
                    }
                    Ok(None) => (),
                    Err(e) => {
                        menu::notice("Device unchanged", &format!("{e:#}"), menu::Tone::Error)
                    }
                }
                term::enable_raw_mode()?;
                execute!(io::stdout(), term::EnterAlternateScreen, cursor::Hide)?;
                reload = true;
            }
            KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => break,
            KeyCode::Tab | KeyCode::Right => {
                details = false;
                tab = (tab + 1) % labels.len();
                selected = 0;
                offset = 0;
                reload = true;
            }
            KeyCode::Left => {
                details = false;
                tab = (tab + labels.len() - 1) % labels.len();
                selected = 0;
                offset = 0;
                reload = true;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                if details {
                    offset += 1;
                } else if !rows.is_empty() {
                    selected = (selected + 1) % rows.len();
                }
            }
            KeyCode::Up | KeyCode::Char('k') => {
                if details {
                    offset = offset.saturating_sub(1);
                } else if !rows.is_empty() {
                    selected = (selected + rows.len() - 1) % rows.len();
                }
            }
            KeyCode::Char('d' | 'D') => {
                details = !details;
                offset = 0;
                reload = true;
            }
            KeyCode::Char('r' | 'R') => reload = true,
            KeyCode::Enter if !details && error_text.is_none() && !rows.is_empty() => {
                let key = rows[selected].key.clone();
                drop(Restore);
                match tab {
                    0 if key == "local" => {
                        if transport::socket_ready() {
                            menu::notice(
                                "Local receiver",
                                &format!(
                                    "{}\n\nTo inspect local jobs or terminals, press Tab to switch tabs.",
                                    pair::status()
                                ),
                                menu::Tone::Info,
                            );
                        } else {
                            menu::notice(
                                "Local receiver offline",
                                "The local receiver is not running.\n\nChoose Serve from the main menu for Anywhere access, or run `relay serve` for local-only access.",
                                menu::Tone::Warning,
                            );
                        }
                    }
                    0 => {
                        menu::device_menu(key);
                        if device != "local" && !profiles()?.contains_key(device) {
                            return Ok(Value::Null);
                        }
                    }
                    1 => inspect_job(device, &key),
                    _ => {
                        if let Err(e) = terminal::attach(device.to_owned(), key.clone(), 0) {
                            menu::notice(
                                &format!("Could not attach to {key}"),
                                &format_dashboard_error(device, &e),
                                menu::Tone::Error,
                            );
                        }
                    }
                }
                term::enable_raw_mode()?;
                execute!(io::stdout(), term::EnterAlternateScreen, cursor::Hide)?;
                reload = true;
            }
            _ => {}
        }
    }
    Ok(Value::Null)
}
