use super::*;
use files::{digest, path, text};
use std::time::Duration;
use wait_timeout::ChildExt;

fn execute(
    mut cmd: Command,
    cwd: Option<String>,
    stdin: Option<&Path>,
    timeout: u64,
) -> Result<Value> {
    ensure!((1..=86400).contains(&timeout), "Invalid timeout");
    if let Some(dir) = cwd {
        let resolved = path(&dir)?;
        ensure!(
            resolved.is_dir(),
            "Working directory {} does not exist or is inaccessible",
            resolved.display()
        );
        cmd.current_dir(resolved);
    }
    let out = tempfile::tempfile()?;
    let err = tempfile::tempfile()?;
    cmd.stdout(out.try_clone()?).stderr(err.try_clone()?);
    cmd.stdin(match stdin {
        Some(p) => Stdio::from(fs::File::open(p)?),
        None => Stdio::null(),
    });
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let program = cmd.get_program().to_string_lossy().into_owned();
    let mut child = cmd.spawn().with_context(|| {
        format!(
            "Cannot launch {program} in {}. Available runtimes: {}",
            cmd.get_current_dir().unwrap_or(Path::new(".")).display(),
            runtime::available()
        )
    })?;
    let status = child.wait_timeout(Duration::from_secs(timeout))?;
    if status.is_none() {
        #[cfg(unix)]
        {
            let _ = Command::new("/bin/kill")
                .args(["-KILL", "--", &format!("-{}", child.id())])
                .status();
        }
        let _ = child.kill();
        child.wait()?;
    }
    fn capture(mut f: fs::File) -> Result<(String, bool)> {
        use std::io::Seek;
        f.rewind()?;
        let mut b = Vec::new();
        f.take(65537).read_to_end(&mut b)?;
        Ok((
            String::from_utf8_lossy(&b[..b.len().min(65536)]).into_owned(),
            b.len() > 65536,
        ))
    }
    let (stdout, a) = capture(out)?;
    let (stderr, b) = capture(err)?;
    let error_code = if status.is_none() {
        Some("TIMEOUT")
    } else if status.is_some_and(|s| !s.success()) {
        Some(if stderr.contains("EXECUTION_POLICY:") {
            "EXECUTION_POLICY"
        } else {
            "PROCESS_FAILED"
        })
    } else {
        None
    };
    Ok(
        json!({"error_code":error_code,"runtime_used":program,"timed_out":status.is_none(),"stdout":stdout,"stderr":stderr,"truncated":a||b,"timeout":status.is_none(),"exit_code":status.map(|s|s.code().unwrap_or(1)).unwrap_or(124)}),
    )
}
pub fn run(req: Request, input: Option<PathBuf>) -> Result<Value> {
    use Op::*;
    let source = || input.as_deref().context("Missing upload");
    let changed = |path: String| Ok(json!({"path":path,"changed":true}));
    match req.action {
        Catalog => extensions::catalog(),
        Probe { path: p } => crate::sync::probe(&path(&p)?),
        Wasm { value } => sandbox::evaluate(&fs::read(source()?)?, value),
        TmuxList => extensions::capture(None),
        TmuxCapture { pane } => extensions::capture(Some(pane)),
        Op::View { .. } => bail!("Unexpected viewer operation"),
        Range {
            path: p,
            offset,
            limit,
        } => {
            use std::io::Seek;
            let p = path(&p)?;
            ensure!(
                p.is_file() && (4..=65536).contains(&limit),
                "Expected file and 4..65536 bytes"
            );
            let mut f = fs::File::open(&p)?;
            let size = f.metadata()?.len();
            ensure!(offset <= size, "Invalid offset");
            f.seek(io::SeekFrom::Start(offset))?;
            let mut buf = vec![];
            f.take(limit).read_to_end(&mut buf)?;
            if let Err(e) = std::str::from_utf8(&buf) {
                ensure!(
                    e.error_len().is_none() && e.valid_up_to() > 0 && offset + limit < size,
                    "Invalid UTF-8 range"
                );
                buf.truncate(e.valid_up_to());
            }
            let next = offset + buf.len() as u64;
            Ok(
                json!({"content":String::from_utf8(buf)?,"revision":digest(&p)?,"next_offset":(next<size).then_some(next)}),
            )
        }
        Job { action } => jobs::run(action),
        Forward { port } => Ok(json!({"port":port})),
        Inspect { hardware } => {
            let mut info = json!({"runtimes":runtime::available(),"desktop":dirs::desktop_dir(),"visible_enabled":runtime::permitted(),"hostname":sysinfo::System::host_name(),"os":sysinfo::System::long_os_version(),"arch":std::env::consts::ARCH,"cwd":std::env::current_dir()?});
            if hardware {
                let mut sys = sysinfo::System::new();
                sys.refresh_memory();
                sys.refresh_cpu_all();
                info["hardware"] = json!({"cpu":sys.cpus().first().map(|c|c.brand()),"logical_cpus":sys.cpus().len(),"ram_bytes":sys.total_memory(),"gpu":null,"disks":sysinfo::Disks::new_with_refreshed_list().iter().map(|d|json!({"mount":d.mount_point(),"free_bytes":d.available_space()})).collect::<Vec<_>>()});
            }
            Ok(info)
        }
        Exec { cwd, argv, shell } => {
            let mut cmd = if let Some(s) = shell {
                #[cfg(windows)]
                let mut c = Command::new("powershell.exe");
                #[cfg(windows)]
                c.args(["-NoProfile", "-Command", &s]);
                #[cfg(unix)]
                let mut c = Command::new("/bin/sh");
                #[cfg(unix)]
                c.args(["-c", &s]);
                c
            } else {
                let name = argv.first().context("Empty argv")?;
                let mut c = Command::new(
                    if cfg!(windows)
                        && matches!(name.as_str(), "python" | "node" | "bash" | "powershell")
                    {
                        runtime::program(name)?
                    } else {
                        PathBuf::from(name)
                    },
                );
                c.args(&argv[1..]);
                c
            };
            cmd.env("RELAY_TARGET", "1");
            execute(cmd, cwd, None, req.timeout)
        }
        VisibleCommand { cwd, argv } => runtime::visible(cwd, None, argv),
        Visible { cwd, runtime, args } => runtime::visible(cwd, Some((&runtime, source()?)), args),
        Run {
            cwd,
            runtime,
            upload,
            args,
        } => {
            let program = runtime::program(&runtime)?;
            let mut cmd = Command::new(program);
            let src = source()?;
            ensure!(src.is_file(), "Expected script");
            let staged = src.with_extension(match runtime.as_str() {
                "python" => "py",
                "node" => "js",
                "bash" => "sh",
                _ => "ps1",
            });
            if upload {
                fs::rename(src, &staged)?
            }
            if runtime == "powershell" {
                runtime::powershell(&mut cmd, &staged, &args, upload)?;
            } else {
                cmd.arg(if upload { &staged } else { Path::new("-") })
                    .args(args);
            }
            execute(cmd, cwd, (!upload).then_some(src), req.timeout)
        }
        Search {
            root,
            pattern,
            modified,
            cursor,
            grep,
        } => files::search(&root, &pattern, modified, cursor, grep),
        Ls { path: p } => {
            let mut entries = fs::read_dir(path(&p)?)?
                .take(1001)
                .map(|e| e.map(|v| v.path()))
                .collect::<io::Result<Vec<_>>>()?;
            let truncated = entries.len() > 1000;
            entries.truncate(1000);
            entries.sort();
            Ok(json!({"entries":entries,"truncated":truncated}))
        }
        Cat { path: p } => {
            let data = text(&path(&p)?, 128 * 1024)?;
            Ok(json!({"stdout":data}))
        }
        Stat { path: p } => {
            let f = path(&p)?;
            let m = fs::symlink_metadata(&f)?;
            let revision = if m.is_file() { Some(digest(&f)?) } else { None };
            Ok(
                json!({"path":f,"directory":m.is_dir(),"bytes":m.len(),"revision":revision,"modified":chrono::DateTime::<chrono::Local>::from(m.modified()?)}),
            )
        }
        Touch { path: p } => {
            fs::File::create_new(path(&p)?)?;
            changed(p)
        }
        Mkdir { path: p } => {
            fs::create_dir(path(&p)?)?;
            changed(p)
        }
        Mv { path: p, to } => {
            let dest = path(&to)?;
            ensure!(fs::symlink_metadata(&dest).is_err(), "Destination exists");
            fs::rename(path(&p)?, dest)?;
            changed(to)
        }
        Rm { path: p, recursive } => {
            let f = path(&p)?;
            if fs::symlink_metadata(&f)?.is_dir() {
                if recursive {
                    let canonical = f.canonicalize()?;
                    ensure!(
                        canonical.parent().is_some()
                            && Some(&canonical) != dirs::home_dir().as_ref()
                            && !std::env::current_dir()?.starts_with(&canonical),
                        "Refusing critical directory"
                    );
                    fs::remove_dir_all(f)?
                } else {
                    fs::remove_dir(f)?
                }
            } else {
                fs::remove_file(f)?
            }
            changed(p)
        }
        Patch { path: p, revision } => files::patch(&path(&p)?, source()?, &revision),
        Push { .. } | Pull { .. } => bail!("Unexpected transfer"),
    }
}
