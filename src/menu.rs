use super::*;
use crossterm::{
    cursor,
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute, queue,
    style::{Print, Stylize},
    terminal::{self as term, Clear, ClearType},
};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub(crate) const BANNER: [&str; 4] = [
    "              ▀██                  ",
    "██▄▀▀█ ▄█▀▀█▄  ██   ▀▀▀█▄ ██  ██   ",
    "██     ██▀▀▀▀  ██  ▄█▀▀██ ▀█▄▄██   ",
    "██     ▀█▄▄█▀ ▄██▄ ▀█▄▄██  ▄▄▄█▀ ██",
];
const BANNER_WIDTH: u16 = 35;
const TAGLINE: &str = "One agent. Every machine.";
const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
const SPINNER: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

#[derive(Clone, Copy)]
pub(crate) enum Tone {
    Info,
    Success,
    Warning,
    Error,
}

fn draw_header(
    out: &mut impl Write,
    width: u16,
    big: bool,
    title: &str,
    tone: Option<Tone>,
) -> Result<()> {
    let cols = width.saturating_sub(4) as usize;
    let fit = |s: &str| fit_cells(s, cols);
    let styled_title = match tone {
        Some(Tone::Info) => fit(title).cyan().bold(),
        Some(Tone::Success) => fit(title).green().bold(),
        Some(Tone::Warning) => fit(title).yellow().bold(),
        Some(Tone::Error) => fit(title).red().bold(),
        None => fit(title).bold(),
    };
    if big {
        let bx = center(width, BANNER_WIDTH);
        for (idx, line) in BANNER.iter().enumerate() {
            queue!(
                out,
                cursor::MoveTo(bx, 1 + idx as u16),
                Print((*line).bold())
            )?;
        }
        let ver_len = VERSION.chars().count() as u16;
        if width >= BANNER_WIDTH + ver_len * 2 + 6 {
            queue!(
                out,
                cursor::MoveTo(width.saturating_sub(ver_len + 2), 1),
                Print(VERSION.dark_grey())
            )?;
        }
        let tx = center(width, TAGLINE.chars().count() as u16);
        queue!(
            out,
            cursor::MoveTo(tx, 5),
            Print("One agent. ".white()),
            Print("Every machine.".cyan().italic()),
            cursor::MoveTo(2, 7),
            Print(styled_title)
        )?;
    } else {
        let ver_len = VERSION.chars().count() as u16;
        queue!(
            out,
            cursor::MoveTo(2, 1),
            Print(fit("relay.").bold()),
            Print(fit("   One agent. Every machine.").cyan())
        )?;
        if width >= 38 + ver_len + 2 {
            queue!(
                out,
                cursor::MoveTo(width.saturating_sub(ver_len + 2), 1),
                Print(VERSION.dark_grey())
            )?;
        }
        queue!(out, cursor::MoveTo(2, 3), Print(styled_title))?;
    }
    Ok(())
}

fn center(width: u16, span: u16) -> u16 {
    width.saturating_sub(span) / 2
}

fn sanitize(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).collect()
}

fn wrap_lines(text: &str, max_width: usize) -> Vec<String> {
    let limit = max_width.max(12);
    let mut out = Vec::new();
    for raw in text.lines() {
        let clean = sanitize(raw);
        if clean.is_empty() {
            out.push(String::new());
            continue;
        }
        if clean.chars().count() <= limit {
            out.push(clean);
            continue;
        }
        let leading: String = clean.chars().take_while(|c| *c == ' ').collect();
        let mut current = String::new();
        for word in clean.split_whitespace() {
            let word_len = word.chars().count();
            if current.is_empty() {
                current.push_str(&leading);
                if leading.chars().count() + word_len <= limit {
                    current.push_str(word);
                } else {
                    let mut chars = word.chars().peekable();
                    while chars.peek().is_some() {
                        let avail = limit.saturating_sub(leading.chars().count()).max(1);
                        let chunk: String = chars.by_ref().take(avail).collect();
                        out.push(format!("{leading}{chunk}"));
                    }
                    current.clear();
                }
            } else if current.chars().count() + 1 + word_len <= limit {
                current.push(' ');
                current.push_str(word);
            } else {
                out.push(current);
                current = leading.clone();
                if leading.chars().count() + word_len <= limit {
                    current.push_str(word);
                } else {
                    let mut chars = word.chars().peekable();
                    while chars.peek().is_some() {
                        let avail = limit.saturating_sub(leading.chars().count()).max(1);
                        let chunk: String = chars.by_ref().take(avail).collect();
                        out.push(format!("{leading}{chunk}"));
                    }
                    current.clear();
                }
            }
        }
        if !current.is_empty() {
            out.push(current);
        }
    }
    out
}

pub(crate) fn fit_cells(text: &str, limit: usize) -> String {
    let mut used = 0;
    text.chars()
        .filter(|c| !c.is_control())
        .take_while(|c| {
            used += c.width().unwrap_or(0);
            used <= limit
        })
        .collect()
}

// Keep a one-cell margin so the last box corner never wraps.
pub(crate) fn draw_option(
    out: &mut impl Write,
    width: u16,
    y: u16,
    name: &str,
    hint: Option<&str>,
    active: bool,
) -> Result<()> {
    let span = width.saturating_sub(4).min(96) as usize;
    let inner = span.saturating_sub(4);
    if active {
        let edge = "─".repeat(span.saturating_sub(2));
        queue!(
            out,
            cursor::MoveTo(2, y),
            Print(format!("╭{edge}╮").cyan()),
            cursor::MoveTo(2, y + 2 + u16::from(hint.is_some())),
            Print(format!("╰{edge}╯").cyan())
        )?;
    }
    for (i, value) in std::iter::once(name).chain(hint).enumerate() {
        let text = fit_cells(value, inner);
        let padding = " ".repeat(inner.saturating_sub(text.width()));
        let side = if active { "│" } else { " " };
        queue!(
            out,
            cursor::MoveTo(2, y + i as u16 + u16::from(active)),
            Print(side.cyan()),
            Print(" "),
            Print(if i == 1 {
                text.dark_grey()
            } else if active {
                text.cyan().bold()
            } else {
                text.white()
            }),
            Print(padding),
            Print(" "),
            Print(side.cyan())
        )?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(crate) enum Edit {
    Rename,
    Delete,
}

pub(crate) enum Change {
    Renamed(String),
    Deleted,
}
pub(crate) fn edit_device(name: &str, action: Edit) -> Result<Option<Change>> {
    ensure!(name != "local", "The local receiver is built in");
    match action {
        Edit::Rename => {
            let hint = if name.starts_with("admin-") {
                "The admin- prefix stays. Update any scripts and reconnect MCP agents using the old alias."
            } else {
                "Use letters, digits, dots, underscores or hyphens. Update scripts and reconnect MCP agents using the old alias."
            };
            let Some(input) = prompt(&format!("Rename {name}"), hint, "New alias", None)? else {
                return Ok(None);
            };
            Ok(Some(Change::Renamed(rename_profile(name, &input)?)))
        }
        Edit::Delete => {
            if choose_with_body(
                &format!("Delete {name}?"),
                "Remove this saved connection and its key from this computer. Pair again to reconnect. This does not revoke access on the receiver.",
                &[
                    ("Cancel", "Keep this device"),
                    ("Delete device", "Remove the local pairing"),
                ],
            )? == Some(1)
            {
                profile(name.to_owned())?;
                return Ok(Some(Change::Deleted));
            }
            Ok(None)
        }
    }
}

pub(crate) fn edit_key(key: KeyCode) -> Option<Edit> {
    match key {
        KeyCode::Char('n' | 'N') => Some(Edit::Rename),
        KeyCode::Delete | KeyCode::Char('x' | 'X') => Some(Edit::Delete),
        _ => None,
    }
}

pub(crate) fn choose(title: &str, entries: &[(&str, &str)]) -> Result<Option<usize>> {
    choose_with_body(title, "", entries)
}

pub(crate) fn choose_with_body(
    title: &str,
    body: &str,
    entries: &[(&str, &str)],
) -> Result<Option<usize>> {
    Ok(select_entry(title, body, entries, 0, 0)?.map(|(i, _)| i))
}

fn select_entry(
    title: &str,
    body: &str,
    entries: &[(&str, &str)],
    editable: usize,
    initial: usize,
) -> Result<Option<(usize, Option<Edit>)>> {
    if entries.is_empty() {
        notice(title, body, Tone::Info);
        return Ok(None);
    }
    let mut out = io::stdout();
    term::enable_raw_mode()?;
    let _restore = extensions::Restore;
    execute!(out, term::EnterAlternateScreen, cursor::Hide)?;
    let mut selected = initial.min(entries.len() - 1);
    let mut previous = None;
    loop {
        let (width, height) = term::size()?;
        let cols = width.saturating_sub(5) as usize;
        let body_lines = if body.is_empty() {
            Vec::new()
        } else {
            wrap_lines(body, cols)
        };
        let body_rows = if body_lines.is_empty() {
            0usize
        } else {
            body_lines.len() + 1
        };
        let big = width >= BANNER_WIDTH + 4
            && height as usize >= entries.len() * 2 + body_rows + 14
            && body_lines.len() <= 8;
        let base_header: u16 = if big { 9 } else { 5 };
        let max_body = height.saturating_sub(base_header + 8) as usize;
        let visible_body: Vec<_> = body_lines.iter().take(max_body).collect();
        let body_extra: u16 = if visible_body.is_empty() {
            0
        } else {
            visible_body.len() as u16 + 1
        };
        let header_rows = base_header + body_extra;
        let rows = (height.saturating_sub(header_rows + 5) / 2).max(1) as usize;
        let offset = (selected + 1usize).saturating_sub(rows);
        let fit = |s: &str| fit_cells(s, cols);
        let frame = (width, height, offset, big, visible_body.len());
        let repaint = previous != Some(frame);
        if repaint {
            queue!(out, Clear(ClearType::All))?;
            draw_header(&mut out, width, big, title, None)?;
            for (i, line) in visible_body.iter().enumerate() {
                queue!(
                    out,
                    cursor::MoveTo(2, base_header + i as u16),
                    Print(line.as_str().white())
                )?;
            }
        }
        for (i, (name, hint)) in entries.iter().enumerate().skip(offset).take(rows) {
            let row = header_rows + 2 * (i - offset) as u16 + 2 * u16::from(i > selected);
            draw_option(&mut out, width, row, name, Some(hint), selected == i)?;
        }
        let footer = format!(
            "Esc Back   ↑↓ Move   Enter Select   {}/{}",
            selected + 1,
            entries.len()
        );
        queue!(
            out,
            cursor::MoveTo(2, height.saturating_sub(2)),
            Clear(ClearType::CurrentLine)
        )?;
        if selected < editable {
            queue!(out, Print(fit("N Rename   X / Del Delete").cyan()))?;
        }
        queue!(
            out,
            cursor::MoveTo(2, height.saturating_sub(1)),
            Clear(ClearType::CurrentLine),
            Print(fit(&footer).cyan())
        )?;
        previous = Some(frame);
        out.flush()?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Left | KeyCode::Backspace => {
                return Ok(None);
            }
            KeyCode::Up | KeyCode::Char('k') => {
                selected = (selected + entries.len() - 1) % entries.len();
            }
            KeyCode::Down | KeyCode::Char('j') => selected = (selected + 1) % entries.len(),
            KeyCode::Enter => return Ok(Some((selected, None))),
            code if selected < editable && edit_key(code).is_some() => {
                return Ok(Some((selected, edit_key(code))));
            }
            _ => {}
        }
    }
}

pub(crate) fn notice(title: &str, message: &str, tone: Tone) {
    let run = || -> Result<()> {
        let mut out = io::stdout();
        term::enable_raw_mode()?;
        let _restore = extensions::Restore;
        execute!(out, term::EnterAlternateScreen, cursor::Hide)?;
        let mut offset = 0usize;
        loop {
            let (width, height) = term::size()?;
            let cols = width.saturating_sub(4) as usize;
            let lines = wrap_lines(message, cols);
            let big = width >= BANNER_WIDTH + 4 && height as usize >= lines.len() + 12;
            let body_start: u16 = if big { 9 } else { 5 };
            let avail = height.saturating_sub(body_start + 2).max(1) as usize;
            let max_offset = lines.len().saturating_sub(avail);
            offset = offset.min(max_offset);
            let fit = |s: &str| fit_cells(s, cols);
            queue!(out, Clear(ClearType::All))?;
            draw_header(&mut out, width, big, title, Some(tone))?;
            for (i, line) in lines.iter().skip(offset).take(avail).enumerate() {
                queue!(
                    out,
                    cursor::MoveTo(2, body_start + i as u16),
                    Print(line.as_str())
                )?;
            }
            let footer = if max_offset > 0 {
                "Esc Back   ↑↓ Scroll   Enter Close"
            } else {
                "Esc Back   Enter Close"
            };
            queue!(
                out,
                cursor::MoveTo(2, height.saturating_sub(1)),
                Print(fit(footer).cyan())
            )?;
            out.flush()?;
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind == KeyEventKind::Release {
                continue;
            }
            match key.code {
                KeyCode::Down | KeyCode::Char('j') => offset = (offset + 1).min(max_offset),
                KeyCode::Up | KeyCode::Char('k') => offset = offset.saturating_sub(1),
                KeyCode::Enter
                | KeyCode::Esc
                | KeyCode::Char('q')
                | KeyCode::Char(' ')
                | KeyCode::Backspace
                | KeyCode::Left => return Ok(()),
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    return Ok(());
                }
                _ => {}
            }
        }
    };
    if run().is_err() {
        eprintln!("\n  {title}\n  {message}\n  Press Enter to return to the menu.");
        let _ = io::stdin().read_line(&mut String::new());
    }
}

pub(crate) fn prompt(
    title: &str,
    hint: &str,
    label: &str,
    default: Option<&str>,
) -> Result<Option<String>> {
    let mut out = io::stdout();
    term::enable_raw_mode()?;
    let _restore = extensions::Restore;
    execute!(out, term::EnterAlternateScreen, cursor::Show)?;
    let mut value = default.unwrap_or("").to_owned();
    loop {
        let (width, height) = term::size()?;
        let cols = width.saturating_sub(4) as usize;
        let hint_lines = wrap_lines(hint, cols);
        let big = width >= BANNER_WIDTH + 4 && height as usize >= hint_lines.len() + 14;
        let start: u16 = if big { 9 } else { 5 };
        let fit = |s: &str| fit_cells(s, cols);
        queue!(out, Clear(ClearType::All))?;
        draw_header(&mut out, width, big, title, None)?;
        for (i, line) in hint_lines.iter().enumerate() {
            queue!(
                out,
                cursor::MoveTo(2, start + i as u16),
                Print(line.as_str().dark_grey())
            )?;
        }
        let input_row = start + hint_lines.len() as u16 + 1;
        queue!(
            out,
            cursor::MoveTo(2, input_row),
            Print(fit(label).cyan().bold())
        )?;
        let max_display = cols.saturating_sub(4).max(1);
        let shown: String = if value.chars().count() > max_display {
            value
                .chars()
                .rev()
                .take(max_display)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect()
        } else {
            value.clone()
        };
        queue!(
            out,
            cursor::MoveTo(2, input_row + 1),
            Print("› ".cyan().bold()),
            Print(shown.as_str().white()),
            cursor::MoveTo(2, height.saturating_sub(1)),
            Print(fit("Esc Back   Enter Submit   Ctrl+U Clear").cyan()),
            cursor::MoveTo(4 + shown.chars().count() as u16, input_row + 1)
        )?;
        out.flush()?;
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind == KeyEventKind::Release {
            continue;
        }
        match key.code {
            KeyCode::Esc => return Ok(None),
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(None),
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => value.clear(),
            KeyCode::Backspace => {
                value.pop();
            }
            KeyCode::Enter => return Ok(Some(value)),
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => value.push(c),
            _ => {}
        }
    }
}

pub(crate) fn with_spinner<T, F>(title: &str, detail: &str, work: F) -> T
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::time::{Duration, Instant};

    let (tx, rx) = mpsc::channel();
    let handle = std::thread::spawn(move || {
        let _ = tx.send(work());
    });
    let start = Instant::now();
    let setup = || -> Result<io::Stdout> {
        let mut out = io::stdout();
        term::enable_raw_mode()?;
        execute!(out, term::EnterAlternateScreen, cursor::Hide)?;
        Ok(out)
    };
    let mut out = match setup() {
        Ok(o) => o,
        Err(_) => {
            eprintln!("  {title} — {detail}");
            return rx.recv().unwrap_or_else(|_| {
                let _ = handle.join();
                panic!("worker panicked")
            });
        }
    };
    let _restore = extensions::Restore;
    let mut tick = 0usize;
    let mut painted_size = None;
    loop {
        if let Ok((width, height)) = term::size() {
            let cols = width.saturating_sub(4) as usize;
            let big = width >= BANNER_WIDTH + 4 && height >= 14;
            let row = if big { 10 } else { 6 };
            let fit = |s: &str| fit_cells(s, cols);
            if painted_size != Some((width, height, big)) {
                let _ = queue!(out, Clear(ClearType::All));
                let _ = draw_header(&mut out, width, big, title, Some(Tone::Info));
                let _ = queue!(
                    out,
                    cursor::MoveTo(2, height.saturating_sub(1)),
                    Print(fit("Connecting over Iroh · Please wait…").dark_grey())
                );
                painted_size = Some((width, height, big));
            }
            let elapsed = start.elapsed().as_secs_f32();
            let line = format!(
                "{}  {}  ({elapsed:.1}s)",
                SPINNER[tick % SPINNER.len()],
                detail
            );
            let _ = queue!(
                out,
                cursor::MoveTo(2, row),
                Print(fit(&line).cyan().bold()),
                term::Clear(ClearType::UntilNewLine)
            );
            let _ = out.flush();
        }
        tick = tick.wrapping_add(1);
        match rx.recv_timeout(Duration::from_millis(80)) {
            Ok(value) => return value,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => {
                let _ = handle.join();
                panic!("worker panicked");
            }
        }
    }
}

fn friendly_connection_error(device: &str, err: &anyhow::Error) -> String {
    let raw = format!("{err:#}");
    if device == "local" && raw.contains("RECEIVER_OFFLINE") {
        "The local receiver is not running on this computer.\n\nChoose Serve from the main menu for Anywhere access, or run `relay serve` for local-only access.".into()
    } else if raw.contains("No addressing information available")
        || raw.contains("All address lookup services failed")
    {
        format!(
            "Could not reach {device}.\n\nNo online address was found for this device via Iroh discovery.\n\nCheck that:\n  • Serve is open on {device}\n  • Both computers have internet access\n  • {device} has not been revoked with R + Enter"
        )
    } else if raw.contains("no longer trusted") || raw.contains("Device not trusted") {
        format!(
            "{device} no longer accepts this pairing.\n\nIf pairings were revoked or this was an administrator session, pair again using a new R6- code from the receiver."
        )
    } else if raw.contains("Cannot reach") || raw.contains("timed out") || raw.contains("Iroh") {
        format!(
            "Could not reach {device}.\n\nThe connection timed out or failed before the receiver responded.\n\nCheck that:\n  • Serve is open on {device}\n  • Both computers have internet access\n  • {device} has not been revoked with R + Enter"
        )
    } else {
        raw
    }
}

fn device_picker() -> Result<()> {
    let mut initial = 0;
    loop {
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
        let Some((i, action)) =
            select_entry("Connect  /  Devices", "", &rows, devices.len(), initial)?
        else {
            return Ok(());
        };
        if let Some(action) = action {
            initial = i;
            match edit_device(rows[i].0, action) {
                Ok(Some(Change::Renamed(new))) => {
                    initial = profiles()?.keys().position(|n| n == &new).unwrap_or(i)
                }
                Ok(_) => (),
                Err(e) => notice("Device unchanged", &format!("{e:#}"), Tone::Error),
            }
            continue;
        }
        initial = i;
        if i < devices.len() {
            device_menu(rows[i].0.to_owned());
        } else if let Some(name) = pair_new_device()? {
            device_menu(name);
        }
    }
}
fn pair_new_device() -> Result<Option<String>> {
    let Some(code) = prompt(
        "Pair new PC",
        "Start Serve on the other computer and paste the 68-character R6- code (or ADMIN-R6- for administrator sessions). Leave blank or press Esc to go back.",
        "Relay code",
        None,
    )?
    else {
        return Ok(None);
    };
    let code = code.trim().to_owned();
    if code.is_empty() {
        return Ok(None);
    }
    let Some(alias_input) = prompt(
        "Device alias",
        "Give this computer a friendly name (e.g. windows-pc or home-mac). Letters, numbers, '.', '_' and '-' are allowed. Leave blank for the default name, or press Esc to cancel.",
        "Alias (optional)",
        None,
    )?
    else {
        return Ok(None);
    };
    let alias = {
        let trimmed = alias_input.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_owned())
    };
    let result = with_spinner(
        "Connecting to Anywhere receiver",
        "Verifying pairing code over Iroh…",
        move || pair::pair_with_info(&code, alias.as_deref()),
    );
    match result {
        Ok((name, info)) => {
            notice(
                "Paired successfully",
                &format!(
                    "Connected to {name}.\n\nHostname   {}\nOS         {}\n\nYou can now open a shell, browse the dashboard, or connect an AI agent.",
                    info["hostname"].as_str().unwrap_or("unknown"),
                    info["os"].as_str().unwrap_or("unknown"),
                ),
                Tone::Success,
            );
            Ok(Some(name))
        }
        Err(e) => {
            notice(
                "Pairing failed",
                &format!(
                    "{e:#}\n\nCheck that:\n  • You pasted the full R6- code without extra spaces\n  • The code has not expired (5 min limit) or already been used\n  • Serve is open on the other computer and both have internet access\n\nPress P then Enter on the receiver for a fresh code."
                ),
                Tone::Error,
            );
            Ok(None)
        }
    }
}

pub(crate) fn device_menu(d: String) {
    let actions = [
        (
            "Open shell",
            "F10 or Ctrl+] returns here. Type exit to end the shell.",
        ),
        (
            "Resume shell",
            "Reattach to a running terminal. F10 or Ctrl+] goes back.",
        ),
        ("Check connection", "Verify online status, OS and runtimes"),
        ("Dashboard", "Browse devices, jobs and terminals"),
        (
            "Connect to AI agent (MCP)",
            "Choose client, workspace and allowed tools",
        ),
        ("Rename device", "Change the saved alias on this computer"),
        ("Delete device", "Remove only this saved connection"),
    ];
    let title = format!("Paired  /  {d}  ·  Passwordless");
    loop {
        let choice = match choose(&title, &actions) {
            Ok(Some(i)) => i,
            Ok(None) => return,
            Err(e) => {
                notice("Menu error", &format!("{e:#}"), Tone::Error);
                return;
            }
        };
        match choice {
            0 => {
                let name = format!("live-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
                let dev = d.clone();
                let session_name = name.clone();
                if let Err(e) = with_spinner(
                    &format!("Connecting to {d}"),
                    "Starting remote shell session…",
                    move || {
                        terminal::call(
                            &dev,
                            jobs::Action::Create {
                                name: session_name,
                                shell: None,
                                cwd: None,
                            },
                        )
                    },
                ) {
                    notice(
                        &format!("Could not open shell on {d}"),
                        &friendly_connection_error(&d, &e),
                        Tone::Error,
                    );
                    continue;
                }
                match terminal::attach(d.clone(), name.clone(), 0) {
                    Ok(_) => {}
                    Err(e) => {
                        notice(
                            "Shell connection interrupted",
                            &friendly_connection_error(&d, &e),
                            Tone::Error,
                        );
                    }
                }
            }
            1 => {
                let dev = d.clone();
                let listing = match with_spinner(
                    &format!("Connecting to {d}"),
                    "Fetching running shells…",
                    move || terminal::call(&dev, jobs::Action::List { terminals: true }),
                ) {
                    Ok(v) => v,
                    Err(e) => {
                        notice(
                            &format!("Could not list shells on {d}"),
                            &friendly_connection_error(&d, &e),
                            Tone::Error,
                        );
                        continue;
                    }
                };
                let shells: Vec<_> = listing["jobs"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|job| job["state"] == "running")
                    .filter_map(|job| Some((job["name"].as_str()?, job["id"].as_str()?)))
                    .collect();
                if shells.is_empty() {
                    notice(
                        "No running shells",
                        &format!(
                            "There are no active shells on {d} right now.\n\nChoose Open shell to start a new terminal session."
                        ),
                        Tone::Info,
                    );
                    continue;
                }
                match choose("Resume shell", &shells) {
                    Ok(Some(i)) => {
                        let shell_id = shells[i].1.to_owned();
                        match terminal::attach(d.clone(), shell_id, 0) {
                            Ok(_) => {}
                            Err(e) => {
                                notice(
                                    "Shell connection interrupted",
                                    &friendly_connection_error(&d, &e),
                                    Tone::Error,
                                );
                            }
                        }
                    }
                    Ok(None) => continue,
                    Err(e) => notice("Menu error", &format!("{e:#}"), Tone::Error),
                }
            }
            2 => {
                let dev = d.clone();
                match with_spinner(
                    &format!("Connecting to {d}"),
                    "Probing device status and runtimes…",
                    move || transport::call(&dev, Op::Inspect { hardware: false }, 15, None, None),
                ) {
                    Ok(info) => {
                        let runtimes = info["runtimes"]
                            .as_object()
                            .map(|map| {
                                let found: Vec<&str> = map
                                    .iter()
                                    .filter(|(_, v)| v.is_string())
                                    .map(|(k, _)| k.as_str())
                                    .collect();
                                if found.is_empty() {
                                    "none detected".into()
                                } else {
                                    found.join(", ")
                                }
                            })
                            .unwrap_or_else(|| "unknown".into());
                        notice(
                            &format!("{d} is online"),
                            &format!(
                                "Hostname   {}\nOS         {}\nArch       {}\nDesktop    {}\nRuntimes   {runtimes}",
                                info["hostname"].as_str().unwrap_or("unknown"),
                                info["os"].as_str().unwrap_or("unknown"),
                                info["arch"].as_str().unwrap_or("unknown"),
                                info["desktop"].as_str().unwrap_or("unknown"),
                            ),
                            Tone::Success,
                        );
                    }
                    Err(e) => notice(
                        &format!("{d} is unreachable"),
                        &friendly_connection_error(&d, &e),
                        Tone::Error,
                    ),
                }
            }
            3 => {
                let before = profiles().ok().and_then(|p| p.get(&d).cloned());
                if let Err(e) = extensions::dashboard(&d) {
                    notice(
                        "Dashboard error",
                        &friendly_connection_error(&d, &e),
                        Tone::Error,
                    );
                }
                if profiles().ok().and_then(|p| p.get(&d).cloned()) != before {
                    return;
                }
            }
            4 => {
                if let Err(e) = onboarding::interactive(&d) {
                    notice("MCP setup failed", &format!("{e:#}"), Tone::Error);
                }
            }
            5 | 6 => match edit_device(
                &d,
                if choice == 5 {
                    Edit::Rename
                } else {
                    Edit::Delete
                },
            ) {
                Ok(Some(_)) => return,
                Ok(None) => (),
                Err(e) => notice("Device unchanged", &format!("{e:#}"), Tone::Error),
            },
            _ => return,
        }
    }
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
        let choice = choose(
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
        )?;
        match choice {
            Some(0) => {
                if transport::socket_ready() {
                    notice(
                        "Receiver is running",
                        &format!(
                            "{status}\n\nKeep the original Serve window open.\n  • P + Enter  Generate a new pairing code\n  • R + Enter  Revoke all pairings and stop\n  • Ctrl+C     Stop receiving (keeps pairings)"
                        ),
                        Tone::Success,
                    );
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
                    notice(
                        "Could not start receiver",
                        &format!(
                            "{e:#}\n\nCheck your internet connection and try again. Administrator mode also requires approving the sudo or UAC prompt."
                        ),
                        Tone::Error,
                    );
                }
            }
            Some(1) => {
                if let Err(e) = device_picker() {
                    notice("Could not open devices", &format!("{e:#}"), Tone::Error)
                }
            }
            Some(2) => {
                if let Err(e) = extensions::dashboard("local") {
                    notice(
                        "Dashboard error",
                        &friendly_connection_error("local", &e),
                        Tone::Error,
                    );
                }
            }
            _ => return Ok(()),
        }
    }
}
