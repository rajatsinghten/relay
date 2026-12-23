use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Child, Command},
    time::Duration,
};
const RELAY: &str = env!("CARGO_BIN_EXE_relay");
struct Receiver(Child);
impl Drop for Receiver {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn cli(root: &Path) -> Command {
    let mut cmd = Command::new(RELAY);
    cmd.current_dir(root)
        .env("RELAY_HOME", root.join("state"))
        .arg("--json");
    cmd
}
#[test]
fn controller_receiver() {
    let temp = tempfile::Builder::new()
        .prefix("r")
        .tempdir_in(if cfg!(target_os = "macos") {
            std::path::PathBuf::from("/tmp")
        } else {
            std::env::temp_dir()
        })
        .unwrap();
    let root = temp.path();
    let call = |args: &[&str], code: i32| -> Value {
        let output = cli(root).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(code), "{args:?}: {output:?}");
        serde_json::from_slice(&output.stdout).unwrap()
    };
    assert!(
        call(&["doctor", "local"], 1)["error"]
            .as_str()
            .unwrap()
            .contains("OFFLINE")
    );
    let _guard = Receiver(cli(root).args(["serve", "--auto"]).spawn().unwrap());
    for _ in 0..200 {
        if root.join("state/endpoint").exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    call(&["add", "bad", "--ssh=-x"], 1);
    call(&["add", "test", "--ssh", "example.org"], 0);
    call(&["remove", "test"], 0);
    call(&["exec", "unknown", "--", "whoami"], 1);
    assert_eq!(call(&["doctor", "local"], 0)["protocol"]["version"], 2);
    let script = "import sys; print(sys.argv[1]); print('oops',file=sys.stderr);sys.exit(7)";
    let python = if cfg!(windows) { "python" } else { "python3" };
    let result = call(&["exec", "local", "--", python, "-c", script, "a ; $ b"], 7);
    assert_eq!(result["stdout"].as_str().unwrap().trim(), "a ; $ b");
    assert_eq!(result["stderr"].as_str().unwrap().trim(), "oops");
    assert_eq!(
        call(
            &[
                "exec",
                "local",
                "--timeout",
                "1",
                "--",
                python,
                "-c",
                "import time; time.sleep(5)"
            ],
            124
        )["timeout"],
        true
    );
    fs::write(
        root.join("report.py"),
        "from pathlib import Path\nPath('report.txt').write_bytes(b'hello\\n')",
    )
    .unwrap();
    call(&["run", "local", "--python", "report.py"], 0);
    call(&["run", "local", "--python", "report.py", "--upload"], 0);
    call(&["find", "local", "*.txt", "--modified", "today"], 0);
    let rev = call(&["stat", "local", "report.txt"], 0);
    fs::write(
        root.join("diff"),
        "--- a\n+++ b\n@@ -1 +1 @@\n-hello\n+updated\n",
    )
    .unwrap();
    let patch = [
        "patch",
        "local",
        "report.txt",
        "--from",
        "diff",
        "--revision",
        rev["revision"].as_str().unwrap(),
    ];
    call(&patch, 0);
    assert!(
        call(&patch, 1)["error"]
            .as_str()
            .unwrap()
            .contains("CONFLICT")
    );
    assert_eq!(
        call(&["cat", "local", "report.txt"], 0)["stdout"],
        "updated\n"
    );
    call(&["mkdir", "local", "input"], 0);
    call(&["touch", "local", "input/empty"], 0);
    call(&["mv", "local", "report.txt", "input/report"], 0);
    fs::write(root.join("input/blob"), vec![253; 200000]).unwrap();
    call(&["push", "input", "local:copy"], 0);
    call(&["push", "input", "local:copy"], 1);
    call(&["pull", "local:copy", "download"], 0);
    assert_eq!(
        fs::read(root.join("download/blob")).unwrap(),
        vec![253; 200000]
    );
    assert_eq!(
        call(&["grep", "local", "updated", "--root", "download"], 0)["entries"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    call(&["rm", "local", "copy"], 1);
    call(&["rm", "local", "copy", "--recursive"], 0);
    assert!(!root.join("copy").exists());
}

#[test]
fn pty_feasibility() {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};
    let pair = native_pty_system().openpty(PtySize::default()).unwrap();
    let mut cmd = CommandBuilder::new(if cfg!(windows) { "python" } else { "python3" });
    cmd.args(["-c", "print('relay-ready',flush=True)"]);
    let mut reader = pair.master.try_clone_reader().unwrap();
    #[cfg(windows)]
    let mut writer = pair.master.take_writer().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    // ConPTY may flush its final output only when its owner closes the console.
    std::thread::spawn(move || {
        let mut output = Vec::new();
        let mut buf = [0; 4096];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            #[cfg(windows)]
            let start = output.len().saturating_sub(3);
            output.extend_from_slice(&buf[..n]);
            // portable-pty enables PSEUDOCONSOLE_INHERIT_CURSOR. Emulate a
            // terminal at row 1, column 1 even if the query spans reads.
            #[cfg(windows)]
            if output[start..].windows(4).any(|w| w == b"\x1b[6n") {
                use std::io::Write;
                writer.write_all(b"\x1b[1;1R").unwrap();
                writer.flush().unwrap();
            }
        }
        let _ = tx.send(output);
    });
    let mut child = pair.slave.spawn_command(cmd).unwrap();
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        if start.elapsed() > Duration::from_secs(15) {
            let _ = child.kill();
            panic!("PTY child failed to exit");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(child);
    drop(pair);
    let output = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("PTY reader did not close");
    let text = String::from_utf8_lossy(&output);
    assert!(text.contains("relay-ready"), "{text:?}");
}

#[test]
#[cfg(unix)]
fn receiver_denies_unapproved_request() {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};
    use std::io::Write;
    let temp = tempfile::Builder::new()
        .prefix("r")
        .tempdir_in("/tmp")
        .unwrap();
    let root = temp.path();
    let pair = native_pty_system().openpty(PtySize::default()).unwrap();
    let mut cmd = CommandBuilder::new(RELAY);
    cmd.args(["serve"]);
    cmd.cwd(root);
    cmd.env("RELAY_HOME", root.join("state"));
    let mut server = pair.slave.spawn_command(cmd).unwrap();
    let mut writer = pair.master.take_writer().unwrap();
    for _ in 0..200 {
        if root.join("state/endpoint").exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    writer.write_all(b"no\n").unwrap();
    let out = cli(root)
        .args(["touch", "local", "denied"])
        .output()
        .unwrap();
    drop(writer);
    drop(pair);
    let _ = server.kill();
    let _ = server.wait();
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("DENIED"),
        "{out:?}"
    );
    assert!(!root.join("denied").exists());
}
