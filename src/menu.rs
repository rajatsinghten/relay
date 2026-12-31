use super::*;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Print, Stylize},
    terminal::{self as term, Clear, ClearType},
};

pub(crate) const BANNER: [&str; 4] = [
    "              ▀██                  ",
    "██▄▀▀█ ▄█▀▀█▄  ██   ▀▀▀█▄ ██  ██   ",
    "██     ██▀▀▀▀  ██  ▄█▀▀██ ▀█▄▄██   ",
    "██     ▀█▄▄█▀ ▄██▄ ▀█▄▄██  ▄▄▄█▀ ██",
];
const BANNER_WIDTH: u16 = 35;
const TAGLINE: &str = "One agent. Every machine.";

fn center(width: u16, span: u16) -> u16 {
    width.saturating_sub(span) / 2
}

pub(crate) fn choose(title: &str, entries: &[(&str, &str)]) -> Result<Option<usize>> {
    let mut out = io::stdout();
    term::enable_raw_mode()?;
    let _restore = extensions::Restore;
    execute!(out, term::EnterAlternateScreen, cursor::Hide)?;
    let mut selected = 0;
    let mut previous = None;
    loop {
        let (width, height) = term::size()?;
        let big = width >= BANNER_WIDTH + 4 && height as usize >= entries.len() * 2 + 11;
        let header_rows: u16 = if big { 9 } else { 5 };
        let cols = width.saturating_sub(5) as usize;
        let rows = (height.saturating_sub(header_rows + 2) / 2).max(1) as usize;
        let offset = (selected + 1usize).saturating_sub(rows);
        let fit = |s: &str| {
            s.chars()
                .filter(|c| !c.is_control())
                .take(cols)
                .collect::<String>()
        };
        let frame = (width, height, offset, big);
        let repaint = previous.is_none_or(|(last, _)| last != frame);
        if repaint {
            queue!(out, Clear(ClearType::All))?;
            if big {
                let bx = center(width, BANNER_WIDTH);
                for (idx, line) in BANNER.iter().enumerate() {
                    queue!(
                        out,
                        cursor::MoveTo(bx, 1 + idx as u16),
                        Print((*line).bold())
                    )?;
                }
                let tx = center(width, TAGLINE.chars().count() as u16);
                queue!(
                    out,
                    cursor::MoveTo(tx, 5),
                    Print("One agent. ".white()),
                    Print("Every machine.".cyan().italic()),
                    cursor::MoveTo(2, 7),
                    Print(fit(title).bold())
                )?;
            } else {
                queue!(
                    out,
                    cursor::MoveTo(2, 1),
                    Print(fit("relay.").bold()),
                    Print(fit("   One agent. Every machine.").cyan()),
                    cursor::MoveTo(2, 3),
                    Print(fit(title).bold())
                )?;
            }
        }
        for (i, (name, hint)) in entries.iter().enumerate().skip(offset).take(rows) {
            if !repaint && i != selected && previous.is_none_or(|(_, old)| old != i) {
                continue;
            }
            let row = header_rows + 2 * (i - offset) as u16;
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
                selected = (selected + entries.len() - 1) % entries.len();
            }
            KeyCode::Down | KeyCode::Char('j') => selected = (selected + 1) % entries.len(),
            KeyCode::Enter => return Ok(Some(selected)),
            _ => {}
        }
    }
}

fn device() -> Result<Option<String>> {
    let devices = profiles()?;
    let details = inventory::rows(&devices);
    let labels: BTreeMap<_, _> = details
        .iter()
        .map(|(n, r)| {
            (
                n.clone(),
                format!(
                    "{} · {} · last seen {}",
                    r["hostname"].as_str().unwrap_or("Paired"),
                    r["privilege"].as_str().unwrap_or("standard"),
                    r["last_seen"].as_str().unwrap_or("unknown")
                ),
            )
        })
        .collect();
    let mut rows: Vec<_> = devices
        .keys()
        .map(|name| (name.as_str(), labels[name].as_str()))
        .collect();
    rows.push(("Pair new PC", "Paste a one-time Anywhere code"));
    let Some(i) = choose("Connect  /  Devices", &rows)? else {
        return Ok(None);
    };
    if i + 1 < rows.len() {
        return Ok(Some(rows[i].0.to_owned()));
    }
    pair::ask(None).map(Some)
}

pub(crate) fn pause(message: &str) {
    eprintln!("\n  {message}\n  Press Enter to return to the menu.");
    let _ = io::stdin().read_line(&mut String::new());
}

pub fn run() -> Result<()> {
    #[cfg(windows)]
    if !transport::socket_ready() && !setup::offer_install()? {
        return Ok(());
    }
    loop {
        let active = transport::socket_ready();
        let status = if active {
            pair::status()
        } else {
            String::new()
        };
        match choose(
            if active {
                "Receiver running  /  What would you like to do?"
            } else {
                "What would you like to do?"
            },
            &[
                (
                    if active { "Receiver status" } else { "Serve" },
                    if active {
                        status.as_str()
                    } else {
                        "Share this computer over Anywhere · standard or admin"
                    },
                ),
                ("Connect", "Saved devices or pair with a one-time code"),
                ("Dashboard", "Browse devices, processes and terminals"),
                ("Quit", "Return to your shell"),
            ],
        )? {
            Some(0) => {
                if transport::socket_ready() {
                    pause(&format!(
                        "{status}\n  Keep the original window open. For a new code press P then Enter there."
                    ));
                    continue;
                }
                let Some(level) = choose(
                    "Serve  /  Access level",
                    &[
                        ("Standard user", "Full access to your current user account"),
                        (
                            "Administrator",
                            "Request elevation and require a new pairing",
                        ),
                    ],
                )?
                else {
                    continue;
                };
                #[cfg(windows)]
                {
                    let Some(choice) = choose(
                        "Visible desktop launches",
                        &[
                            ("Off", "Use normal background execution"),
                            (
                                "Allow visible windows",
                                "Permit explicit launches in this Windows session",
                            ),
                        ],
                    )?
                    else {
                        continue;
                    };
                    runtime::permit(choice == 1);
                }
                if let Err(e) = admin::receive(level == 1) {
                    pause(&format!("Could not start receiver. {e:#}"));
                }
            }
            Some(1) => {
                let d = match device() {
                    Ok(Some(name)) => name,
                    Ok(None) => continue,
                    Err(e) => {
                        pause(&format!("Could not connect. {e:#}"));
                        continue;
                    }
                };
                let actions = [
                    ("Open shell", "Start an interactive terminal on this device"),
                    ("Resume shell", "Reattach to a running terminal"),
                    ("Dashboard", "Inspect this device"),
                    (
                        "Connect to AI agent (MCP)",
                        "Choose client, workspace and allowed tools",
                    ),
                    ("Forget device", "Remove only this saved connection"),
                ];
                let mut title = format!("Paired  /  {d}  ·  Passwordless");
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
                        Some(3) => match onboarding::interactive(&d) {
                            Ok(()) => (),
                            Err(e) => pause(&format!("Setup failed: {e:#}")),
                        },
                        Some(4) => {
                            if choose(
                                &format!("Forget {d}?"),
                                &[
                                    ("Cancel", "Keep device"),
                                    ("Forget", "Profiles using it will require rebinding"),
                                ],
                            )? == Some(1)
                            {
                                profile(d.clone())?;
                                break;
                            }
                        }
                        _ => break,
                    }
                }
            }
            Some(2) => {
                extensions::dashboard("local")?;
            }
            _ => return Ok(()),
        }
    }
}
