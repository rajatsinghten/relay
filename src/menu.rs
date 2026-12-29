use super::*;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Print, Stylize},
    terminal::{self as term, Clear, ClearType},
};

pub(crate) fn choose(title: &str, entries: &[(&str, &str)]) -> Result<Option<usize>> {
    let mut out = io::stdout();
    term::enable_raw_mode()?;
    let _restore = extensions::Restore;
    execute!(out, term::EnterAlternateScreen, cursor::Hide)?;
    let mut selected = 0;
    let mut previous = None;
    loop {
        let (width, height) = term::size()?;
        let cols = width.saturating_sub(5) as usize;
        let rows = (height.saturating_sub(7) / 2).max(1) as usize;
        let offset = (selected + 1usize).saturating_sub(rows);
        let fit = |s: &str| {
            s.chars()
                .filter(|c| !c.is_control())
                .take(cols)
                .collect::<String>()
        };
        let frame = (width, height, offset);
        let repaint = previous.is_none_or(|(last, _)| last != frame);
        if repaint {
            queue!(
                out,
                Clear(ClearType::All),
                cursor::MoveTo(2, 1),
                Print(fit("RELAY   /   One agent. Every machine.").cyan().bold()),
                cursor::MoveTo(2, 3),
                Print(fit(title).bold())
            )?;
        }
        for (i, (name, hint)) in entries.iter().enumerate().skip(offset).take(rows) {
            if !repaint && i != selected && previous.is_none_or(|(_, old)| old != i) {
                continue;
            }
            let row = 5 + 2 * (i - offset) as u16;
            let label = fit(&format!("{} {name}", if selected == i { "›" } else { " " }));
            queue!(
                out,
                cursor::MoveTo(2, row),
                Print(if selected == i {
                    label.black().on_cyan().bold()
                } else {
                    label.stylize()
                })
            )?;
            if repaint {
                queue!(
                    out,
                    cursor::MoveTo(4, row + 1),
                    Print(fit(hint).dark_grey())
                )?;
            }
        }
        if repaint {
            queue!(
                out,
                cursor::MoveTo(2, height.saturating_sub(1)),
                Print(fit("↑ ↓  Move    Enter  Select    Esc / q  Back").cyan())
            )?;
        }
        previous = Some((frame, selected));
        out.flush()?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
            KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
            KeyCode::Up | KeyCode::Char('k') => {
                selected = (selected + entries.len() - 1) % entries.len()
            }
            KeyCode::Down | KeyCode::Char('j') => selected = (selected + 1) % entries.len(),
            KeyCode::Enter => return Ok(Some(selected)),
            _ => {}
        }
    }
}
fn device() -> Result<Option<String>> {
    let devices = profiles()?;
    let mut rows: Vec<_> = devices
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    rows.push((
        "Add device",
        "Register an existing, verified SSH destination",
    ));
    let Some(i) = choose("Connect  /  Devices", &rows)? else {
        return Ok(None);
    };
    if i < devices.len() {
        return Ok(Some(rows[i].0.to_owned()));
    }
    let ask = |label: &str| -> Result<String> {
        print!("{label}  ");
        io::stdout().flush()?;
        let mut s = String::new();
        io::stdin().read_line(&mut s)?;
        Ok(s.trim().to_owned())
    };
    let name = ask("Device name (e.g. windows-pc)")?;
    let host = ask("SSH alias or user@host")?;
    if name.is_empty() || host.is_empty() {
        return Ok(None);
    }
    profile(name.clone(), Some(host))?;
    Ok(Some(name))
}
fn enable_ssh(server: bool) -> Result<bool> {
    if server
        && !setup::ready(true)
        && choose(
            "Enable SSH access to this computer?",
            &[
                ("Cancel", "Leave system settings unchanged"),
                (
                    "Enable SSH",
                    "Enables remote login. New servers allow private LAN access on port 22.",
                ),
            ],
        )? != Some(1)
    {
        return Ok(false);
    }
    #[cfg(windows)]
    {
        setup::interactive(server)
    }
    #[cfg(not(windows))]
    {
        setup::configure(server)?;
        Ok(true)
    }
}

pub fn setup_menu() -> Result<Value> {
    use std::io::IsTerminal;
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Open Relay in a terminal to set up SSH"
    );
    if let Some(i @ (0 | 1)) = choose(
        "OpenSSH setup  /  How will you use this computer?",
        &[
            ("Connect", "Check or install the SSH client only"),
            (
                "Serve and connect",
                "Install missing components and start the SSH server",
            ),
            ("Skip", "Keep Relay installed without changing SSH"),
        ],
    )? {
        enable_ssh(i == 1)?;
    }
    Ok(Value::Null)
}

pub fn run() -> Result<()> {
    #[cfg(windows)]
    if !setup::offer_install()? {
        return Ok(());
    }
    loop {
        match choose(
            "What would you like to do?",
            &[
                ("Serve", "Receive commands on this computer"),
                ("Connect", "Sign in or open a remote terminal"),
                ("Dashboard", "Browse devices, processes and terminals"),
                (
                    "Set up SSH",
                    "Install or check remote access on this computer",
                ),
                ("Quit", "Return to your shell"),
            ],
        )? {
            Some(0) => {
                let auto = match choose(
                    "Serve  /  Full account access",
                    &[
                        ("Ask each time", "Review each operation before it runs"),
                        (
                            "Auto until stopped",
                            "All requests run with your account privileges",
                        ),
                    ],
                )? {
                    Some(0) => false,
                    Some(1) => match choose(
                        "Auto approves ALL clients that can reach this receiver",
                        &[
                            ("Cancel", "Keep the receiver off"),
                            (
                                "Start auto mode",
                                "Full account access until Ctrl+C. Trusted systems only.",
                            ),
                        ],
                    )? {
                        Some(1) => true,
                        _ => continue,
                    },
                    _ => continue,
                };
                if !setup::ready(true) {
                    match choose(
                        "SSH server unavailable  /  Choose access",
                        &[
                            ("Local only", "Use Relay on this computer without SSH"),
                            ("Remote access", "Set up OpenSSH for incoming connections"),
                        ],
                    )? {
                        Some(0) => (),
                        Some(1) if enable_ssh(true)? => (),
                        _ => continue,
                    }
                }
                transport::serve(auto)?;
                return Ok(());
            }
            Some(1) => {
                if !setup::ready(false) {
                    if choose(
                        "SSH client unavailable",
                        &[
                            ("Install OpenSSH client", "May require administrator access"),
                            ("Cancel", "Return to the main menu"),
                        ],
                    )? != Some(0)
                    {
                        continue;
                    }
                    if !enable_ssh(false)? {
                        continue;
                    }
                }
                let Some(d) = device()? else { continue };
                let mut actions = vec![
                    ("Open shell", "Start a terminal using existing SSH access"),
                    ("Resume shell", "Reattach to a running terminal"),
                    ("Dashboard", "Inspect this device"),
                ];
                if cfg!(unix) {
                    actions.extend([
                        (
                            "Sign in once",
                            "Reuse OpenSSH for CLI and MCP until idle for 1 hour",
                        ),
                        (
                            "Sign in once · Windows",
                            "Use the Windows per-user installer with cmd.exe",
                        ),
                        (
                            "Sign out",
                            "Close this shared connection and active channels",
                        ),
                    ]);
                }
                let mut title = format!("Connect  /  {d}");
                loop {
                    match choose(&title, &actions)? {
                        Some(0) => {
                            let name =
                                format!("live-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
                            terminal::call(
                                &d,
                                jobs::Action::Create {
                                    name: name.clone(),
                                    shell: None,
                                    cwd: None,
                                },
                            )?;
                            eprintln!("Reattach with relay attach {d}:{name}");
                            terminal::attach(d, name, 0)?;
                            return Ok(());
                        }
                        Some(1) => {
                            let listing =
                                terminal::call(&d, jobs::Action::List { terminals: true })?;
                            let shells: Vec<_> = listing["jobs"]
                                .as_array()
                                .context("Invalid terminal list")?
                                .iter()
                                .filter(|job| job["state"] == "running")
                                .filter_map(|job| {
                                    Some((job["name"].as_str()?, job["id"].as_str()?))
                                })
                                .collect();
                            if shells.is_empty() {
                                title = format!("{d}  /  No running shells. Choose Open shell.");
                                continue;
                            }
                            if let Some(i) = choose("Resume shell", &shells)? {
                                terminal::attach(d, shells[i].1.to_owned(), 0)?;
                                return Ok(());
                            }
                        }
                        Some(2) => {
                            extensions::dashboard(&d)?;
                        }
                        Some(i @ (3 | 4)) => {
                            login::session(&d, Some(i == 4))?;
                            title = format!("{d}  /  Signed in · 1 hour idle timeout");
                        }
                        Some(5) => {
                            login::session(&d, None)?;
                            title = format!("{d}  /  Signed out");
                        }
                        _ => break,
                    }
                }
            }
            Some(2) => {
                extensions::dashboard("local")?;
            }
            Some(3) => {
                setup_menu()?;
            }
            _ => return Ok(()),
        }
    }
}
