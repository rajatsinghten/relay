use super::*;
use base64::{Engine, engine::general_purpose::STANDARD};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers as Mods},
    terminal,
};
use jobs::Action::*;
use std::time::Duration;
#[derive(Subcommand)]
pub enum Session {
    /// Start a new managed shell
    Create {
        device: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        shell: Option<String>,
        #[arg(long)]
        cwd: Option<String>,
    },
    /// Submit a line to an unpaused shell
    Send {
        device: String,
        id: String,
        #[arg(long)]
        line: String,
    },
    /// Allow automated input again after manual control
    Resume { device: String, id: String },
    /// Request that the shell stop
    Stop { device: String, id: String },
}
pub fn call(d: &str, a: jobs::Action) -> Result<Value> {
    transport::call(d, Op::Job { action: a }, 120, None, None)
}
pub fn session(s: Session) -> Result<Value> {
    match s {
        Session::Create {
            device,
            name,
            shell,
            cwd,
        } => call(&device, Create { name, shell, cwd }),
        Session::Send { device, id, line } => {
            let claim = call(
                &device,
                Claim {
                    id: id.clone(),
                    controller: "cli".into(),
                },
            )?;
            let lease = claim["lease"].as_str().context("Lease")?.to_owned();
            let result = call(
                &device,
                Input {
                    id: id.clone(),
                    lease: lease.clone(),
                    human: false,
                    data: format!("{line}\r"),
                },
            );
            let _ = call(&device, Release { id, lease });
            result
        }
        Session::Resume { device, id } => call(&device, Resume { id }),
        Session::Stop { device, id } => call(&device, Stop { id }),
    }
}
fn print_page(v: &Value) -> Result<()> {
    if v["gap"] == true {
        eprintln!("[Relay: older output expired]")
    }
    let bytes = STANDARD.decode(v["base64"].as_str().context("Missing output")?)?;
    io::stdout().write_all(&bytes)?;
    io::stdout().flush()?;
    Ok(())
}
pub fn logs(d: &str, id: String, mut cursor: u64, follow: bool, json: bool) -> Result<Value> {
    if follow {
        return transport::call(
            d,
            Op::View {
                id,
                cursor,
                interactive: false,
                json,
            },
            120,
            None,
            None,
        );
    }
    loop {
        let page = call(
            d,
            jobs::Action::Read {
                id: id.clone(),
                cursor,
                wait: follow,
            },
        )?;
        cursor = page["next_cursor"].as_u64().context("Missing cursor")?;
        if json {
            println!("{page}")
        } else {
            print_page(&page)?
        }
        if page["more"] != true
            && (!follow || matches!(page["job"]["state"].as_str(), Some("exited" | "lost")))
        {
            return Ok(Value::Null);
        }
    }
}
struct Raw;
impl Drop for Raw {
    fn drop(&mut self) {
        let _ = terminal::disable_raw_mode();
    }
}
pub fn attach(d: String, id: String, cursor: u64) -> Result<Value> {
    use std::io::IsTerminal;
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Attach requires a terminal"
    );
    transport::call(
        &d,
        Op::View {
            id,
            cursor,
            interactive: true,
            json: false,
        },
        120,
        None,
        None,
    )
}
#[derive(Serialize, Deserialize)]
enum EventFrame {
    Next,
    Detach,
    Keys(String),
    Resume,
    Resize(u16, u16),
}
// A viewer uses one approved, backpressured connection for its entire lifetime.
pub fn stream(
    conn: &mut (impl io::Read + Write),
    mut id: String,
    mut cursor: u64,
    interactive: bool,
) -> Result<()> {
    loop {
        let page = jobs::run(jobs::Action::Read {
            id: id.clone(),
            cursor,
            wait: !interactive,
        })?;
        id = page["job"]["id"]
            .as_str()
            .context("Missing id")?
            .to_string();
        ensure!(
            !interactive || page["job"]["name"].is_string(),
            "Use logs for background jobs"
        );
        cursor = page["next_cursor"].as_u64().context("Missing cursor")?;
        transport::send(conn, &page)?;
        if finished(&page) {
            return Ok(());
        }
        let frame: EventFrame = transport::recv(conn)?;
        match frame {
            EventFrame::Detach => return Ok(()),
            EventFrame::Next => {}
            EventFrame::Keys(data) if interactive => {
                jobs::run(Input {
                    id: id.clone(),
                    data,
                    lease: String::new(),
                    human: true,
                })?;
            }
            EventFrame::Resume if interactive => {
                jobs::run(Resume { id: id.clone() })?;
            }
            EventFrame::Resize(cols, rows) if interactive => {
                jobs::resize_viewer(&id, cols, rows)?;
            }
            _ => bail!("Read-only viewer"),
        }
    }
}
fn finished(page: &Value) -> bool {
    page["more"] != true && matches!(page["job"]["state"].as_str(), Some("exited" | "lost"))
}
pub fn viewer(
    r: &mut impl io::Read,
    w: &mut impl Write,
    interactive: bool,
    json: bool,
) -> Result<Value> {
    let mut raw = None;
    loop {
        let page = transport::response(r)?;
        if json {
            println!("{page}")
        } else {
            print_page(&page)?
        }
        if finished(&page) {
            break;
        }
        let frame = if !interactive || page["more"] == true {
            EventFrame::Next
        } else if raw.is_none() {
            eprintln!(
                "\r\n[Relay] F10 or Ctrl+]  Back (keep shell running)   exit  End shell   Ctrl+G  Resume agent input"
            );
            terminal::enable_raw_mode()?;
            raw = Some(Raw);
            let (cols, rows) = terminal::size()?;
            EventFrame::Resize(cols, rows)
        } else {
            keyboard()?
        };
        transport::send(w, &frame)?;
        if matches!(frame, EventFrame::Detach) {
            break;
        }
    }
    Ok(Value::Null)
}
fn keyboard() -> Result<EventFrame> {
    if !event::poll(Duration::from_millis(35))? {
        return Ok(EventFrame::Next);
    }
    let e = event::read()?;
    if let Event::Resize(cols, rows) = e {
        return Ok(EventFrame::Resize(cols, rows));
    }
    let Event::Key(key) = e else {
        return Ok(EventFrame::Next);
    };
    if key.kind == KeyEventKind::Release {
        return Ok(EventFrame::Next);
    }
    let ctrl = key.modifiers.contains(Mods::CONTROL);
    let data = match key.code {
        KeyCode::F(10) => return Ok(EventFrame::Detach),
        KeyCode::Char(']' | '5') if ctrl => return Ok(EventFrame::Detach),
        KeyCode::Char('g') if ctrl => return Ok(EventFrame::Resume),
        KeyCode::Char(c) if ctrl && c.is_ascii() => ((c as u8 & 31) as char).to_string(),
        KeyCode::Char(c) => c.to_string(),
        KeyCode::Enter => "\r".into(),
        KeyCode::Backspace => "\x7f".into(),
        KeyCode::Tab => "\t".into(),
        KeyCode::Esc => "\x1b".into(),
        KeyCode::Up => "\x1b[A".into(),
        KeyCode::Down => "\x1b[B".into(),
        KeyCode::Left => "\x1b[D".into(),
        KeyCode::Right => "\x1b[C".into(),
        _ => return Ok(EventFrame::Next),
    };
    Ok(EventFrame::Keys(data))
}
