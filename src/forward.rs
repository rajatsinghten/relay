//! Controller-owned listeners. No public binds or arbitrary destinations.
use super::*;
use std::{
    net::{Shutdown, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
type Connections = Arc<Mutex<Vec<std::sync::Weak<TcpStream>>>>;
pub struct Forward {
    pub port: u16,
    done: Arc<AtomicBool>,
    sockets: Connections,
}
impl Drop for Forward {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Release);
        for s in self
            .sockets
            .lock()
            .unwrap()
            .iter()
            .filter_map(|v| v.upgrade())
        {
            let _ = s.shutdown(Shutdown::Both);
        }
    }
}
fn tunnel(client: Arc<TcpStream>, host: Option<String>, port: u16) -> Result<()> {
    let mut output = client.as_ref();
    let peer = client.clone();
    if let Some(host) = host {
        let mut child = Command::new("ssh")
            .args([
                "-T",
                "-oBatchMode=yes",
                "-oStrictHostKeyChecking=yes",
                "-oConnectTimeout=10",
                "-oForwardAgent=no",
                "-W",
                &format!("127.0.0.1:{port}"),
                "--",
                &host,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut stdin = child.stdin.take().unwrap();
        thread::spawn(move || {
            let _ = io::copy(&mut peer.as_ref(), &mut stdin);
        });
        let _ = io::copy(&mut child.stdout.take().unwrap(), &mut output);
        let _ = child.kill();
        let _ = child.wait();
    } else {
        let mut remote = TcpStream::connect(("127.0.0.1", port))?;
        let mut other = remote.try_clone()?;
        thread::spawn(move || {
            let _ = io::copy(&mut peer.as_ref(), &mut other);
            let _ = other.shutdown(Shutdown::Write);
        });
        let _ = io::copy(&mut remote, &mut output);
    }
    let _ = client.shutdown(Shutdown::Both);
    Ok(())
}
pub fn open(d: &str, port: u16, local: u16) -> Result<Forward> {
    ensure!(port > 0, "Invalid destination port");
    let listener = TcpListener::bind(("127.0.0.1", local))?;
    let local = listener.local_addr()?.port();
    ensure!(
        d != "local" || local != port,
        "Local forward needs a different local port"
    );
    let host = if d == "local" {
        None
    } else {
        let host = profiles()?.remove(d).context("Unknown device")?;
        transport::validate(&host)?;
        Some(host)
    };
    transport::call(d, Op::Forward { port }, 120, None, None)?;
    listener.set_nonblocking(true)?;
    let done = Arc::new(AtomicBool::new(false));
    let sockets: Connections = Default::default();
    let f = Forward {
        port: local,
        done: done.clone(),
        sockets: sockets.clone(),
    };
    thread::spawn(move || {
        while !done.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((s, _)) => {
                    let mut list = sockets.lock().unwrap();
                    if done.load(Ordering::Acquire) {
                        break;
                    }
                    list.retain(|s| s.strong_count() > 0);
                    if list.len() >= 64 {
                        continue;
                    }
                    let _ = s.set_nonblocking(false);
                    let s = Arc::new(s);
                    list.push(Arc::downgrade(&s));
                    let host = host.clone();
                    thread::spawn(move || {
                        if let Err(e) = tunnel(s, host, port) {
                            eprintln!("Forward: {e}")
                        }
                    });
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(20))
                }
                Err(_) => break,
            }
        }
    });
    Ok(f)
}
pub fn cli(d: String, port: u16, local: u16) -> Result<Value> {
    let f = open(&d, port, local)?;
    let (tx, rx) = std::sync::mpsc::channel();
    ctrlc::set_handler(move || {
        let _ = tx.send(());
    })?;
    println!(
        "{}",
        json!({"device":d,"address":"127.0.0.1","local_port":f.port,"remote_port":port})
    );
    io::stdout().flush()?;
    rx.recv()?;
    Ok(Value::Null)
}
