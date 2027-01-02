//! Metadata is a display cache. Only authenticated routes authorize a request.
use super::*;
use std::time::{Duration, Instant};
use uuid::Uuid;

fn cache(host: &str) -> Result<PathBuf> {
    let id = host
        .rsplit_once('/')
        .context("Invalid device route")?
        .1
        .parse::<Uuid>()?;
    Ok(home()?.join(format!("device-{id}.json")))
}

fn metadata(name: &str, host: &str) -> Value {
    let admin = pair::paired(host) && name.starts_with("admin-");
    let mut row = json!({
        "device": name,
        "network": "anywhere",
        "ephemeral": admin,
        "privilege": if admin { "administrator" } else { "standard" },
        "status": "unknown",
        "hostname": null,
        "os": null,
        "paired_at": null,
        "last_seen": null
    });
    if let Some(saved) = cache(host)
        .ok()
        .and_then(|p| fs::read(p).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    {
        for key in ["hostname", "os", "paired_at", "last_seen"] {
            row[key] = saved[key].clone();
        }
    }
    row
}

pub fn record(name: &str, host: &str, info: Option<&Value>) -> Result<()> {
    let mut row = metadata(name, host);
    if let Some(info) = info {
        row["hostname"] = info["hostname"].clone();
        row["os"] = info["os"].clone();
    }
    let now = json!(chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
    row["last_seen"] = now;
    store(host, &row)
}

fn store(host: &str, row: &Value) -> Result<()> {
    let mut f = tempfile::NamedTempFile::new_in(home()?)?;
    serde_json::to_writer(&mut f, row)?;
    f.flush()?;
    f.persist(cache(host)?)?;
    Ok(())
}

pub fn forget(host: &str) -> Result<()> {
    let path = cache(host)?;
    if path.try_exists()? {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn rows(map: &BTreeMap<String, String>) -> BTreeMap<String, Value> {
    map.iter()
        .map(|(name, host)| (name.clone(), metadata(name, host)))
        .collect()
}

pub fn hint(name: &str) -> String {
    let mut hint = format!("Cannot reach {name}. Check Serve or run relay devices --probe");
    if let Ok(map) = profiles() {
        let list = rows(&map);
        if let Some(row) = list
            .get(name)
            .filter(|r| r["ephemeral"] == true && r["hostname"].is_string())
        {
            for (other, candidate) in &list {
                if candidate["hostname"] == row["hostname"]
                    && candidate["ephemeral"] == true
                    && candidate["paired_at"].as_str() > row["paired_at"].as_str()
                {
                    hint.push_str(&format!(
                        ". Newer pairing with the same hostname: {other}. Verify before rebinding"
                    ));
                }
            }
        }
    }
    hint
}

pub fn list(probe: bool) -> Result<Value> {
    let map = profiles()?;
    let mut details = rows(&map);
    if probe {
        // Cold Iroh discovery can take several seconds even for a healthy peer.
        const PROBE_SECONDS: u64 = 10;
        let deadline = Instant::now() + Duration::from_secs(PROBE_SECONDS);
        for (name, row) in &mut details {
            row["probe_hint"] = json!(format!(
                "No result within {PROBE_SECONDS}s. Try relay doctor {name} for a full check."
            ));
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let targets = map
            .iter()
            .filter(|(_, h)| pair::paired(h))
            .map(|(n, h)| (n.clone(), h.clone()))
            .collect::<Vec<_>>();
        let queue = std::sync::Arc::new(std::sync::Mutex::new(targets));
        for _ in 0..map.len().min(8) {
            let (tx, queue) = (tx.clone(), queue.clone());
            std::thread::spawn(move || {
                while Instant::now() < deadline {
                    let Some((name, host)) = queue.lock().unwrap().pop() else {
                        break;
                    };
                    if let Ok(info) = transport::call(
                        &name,
                        Op::Inspect { hardware: false },
                        PROBE_SECONDS,
                        None,
                        None,
                    ) {
                        let mut row = metadata(&name, &host);
                        row["status"] = json!("online");
                        row["hostname"] = info["hostname"].clone();
                        let _ = tx.send((name, row));
                    } else {
                        let mut row = metadata(&name, &host);
                        row["probe_hint"] = json!(format!(
                            "Connection failed. Check Serve, then try relay doctor {name}."
                        ));
                        let _ = tx.send((name, row));
                    }
                }
            });
        }
        drop(tx);
        while let Ok((name, row)) =
            rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            details.insert(name, row);
        }
    }
    Ok(json!({"local":true,"profiles":map,"details":details}))
}

pub fn paired(name: &str, info: &Value) -> Result<()> {
    let map = profiles()?;
    let host = map.get(name).context("Pairing no longer registered")?;
    let mut row = metadata(name, host);
    row["paired_at"] = row["last_seen"].clone();
    row["hostname"] = info["hostname"].clone();
    store(host, &row)
}

pub fn display(probe: bool) -> Result<Value> {
    let data = list(probe)?;
    let rows = data["details"]
        .as_object()
        .context("Missing device details")?;
    if rows.is_empty() {
        println!("No remote devices. Run relay pair to connect a PC.");
    }
    for (alias, row) in rows {
        let get = |key: &str| {
            row[key]
                .as_str()
                .unwrap_or("unknown")
                .chars()
                .filter(|c| !c.is_control())
                .collect::<String>()
        };
        println!(
            "{}  ·  {}  ·  {}  ·  {}",
            get("hostname"),
            get("network"),
            get("privilege"),
            if probe {
                get("status")
            } else {
                "unchecked".into()
            }
        );
        println!("  {alias}  ·  last seen {}", get("last_seen"));
        if row["probe_hint"].is_string() {
            println!("  {}", get("probe_hint"))
        }
    }
    Ok(Value::Null)
}
