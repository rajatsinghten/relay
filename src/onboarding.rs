//! Opt-in MCP client configuration. Never infer authorization from a hostname.
use super::*;
use sha2::{Digest, Sha256};
use std::io::BufRead;
use toml_edit::{DocumentMut, table, value};

const AG_CONFIG: &str = ".gemini/config/mcp_config.json";
const OLD_IDE_CONFIG: &str = ".gemini/antigravity-ide/mcp_config.json";
const CLIENTS: &[(&str, &str)] = &[
    ("codex", ".codex/config.toml"),
    ("claude", ".claude.json"),
    ("antigravity", AG_CONFIG),
    ("antigravity-ide", AG_CONFIG),
    ("antigravity-legacy", ".gemini/antigravity/mcp_config.json"),
    ("antigravity-ide-legacy", OLD_IDE_CONFIG),
    ("commandcode", ".commandcode/mcp.json"),
    ("cursor", ".cursor/mcp.json"),
    ("generic", "Print JSON config to copy into any MCP client"),
];
#[derive(Subcommand)]
pub enum Action {
    /// Inspect local MCP bindings. Probe paired devices only when requested.
    Status {
        #[arg(long)]
        probe: bool,
    },
    /// Preview an MCP binding. Use --apply to write it.
    Setup {
        #[arg(long)]
        client: String,
        #[arg(long)]
        device: String,
        #[arg(long, default_value = ".")]
        workspace: PathBuf,
        #[arg(long,default_value="inspect",value_parser=["inspect","coding","all"])]
        access: String,
        #[arg(long)]
        apply: bool,
        #[arg(long)]
        replace: bool,
    },
    /// Restore the previous config and profile if neither has changed.
    Undo {
        #[arg(long)]
        client: String,
    },
    /// Verify MCP discovery and authenticated inspection over stdio.
    Check {
        #[arg(long)]
        profile: String,
        #[arg(long)]
        device: String,
    },
}
fn location(client: &str) -> Result<Option<PathBuf>> {
    let (_, rel) = CLIENTS.iter().find(|x| x.0 == client).context(
        "Choose codex, claude, antigravity, antigravity-ide, antigravity-legacy, antigravity-ide-legacy, commandcode, cursor or generic",
    )?;
    let base = dirs::home_dir().context("No user home")?;
    Ok(match client {
        "generic" => None,
        "codex" => Some(
            std::env::var_os("CODEX_HOME")
                .map_or_else(|| base.join(rel), |p| PathBuf::from(p).join("config.toml")),
        ),
        _ => Some(base.join(rel)),
    })
}
fn read(path: &Path) -> Result<Option<String>> {
    if !path.try_exists()? {
        return Ok(None);
    }
    ensure!(
        path.is_file() && !path.is_symlink(),
        "Expected regular config file {}",
        path.display()
    );
    Ok(Some(fs::read_to_string(path).with_context(|| {
        format!("Cannot read {}", path.display())
    })?))
}
fn write(path: &Path, content: Option<&str>) -> Result<()> {
    if let Some(content) = content {
        let dir = path.parent().context("Missing config directory")?;
        fs::create_dir_all(dir).with_context(|| format!("Cannot create {}", dir.display()))?;
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        file.write_all(content.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(path)
            .with_context(|| format!("Cannot save {}", path.display()))?;
    } else if path.try_exists()? {
        fs::remove_file(path)?
    }
    Ok(())
}
fn current_antigravity(client: &str) -> bool {
    matches!(client, "antigravity" | "antigravity-ide")
}

// Antigravity normally fetches schemas lazily. Register a small discovery path
// up front. Keep client-side restrictions even when replacing a Relay profile.
fn antigravity_spec(spec: &mut Value, before: Option<&str>, coding: bool) -> Result<()> {
    let doc: Value = serde_json::from_str(before.unwrap_or("{}"))?;
    let old = &doc["mcpServers"]["relay"];
    for key in [
        "enabledTools",
        "disabledTools",
        "disabled",
        "enabled",
        "timeoutSeconds",
    ] {
        if let Some(v) = old.get(key) {
            spec[key] = v.clone();
        }
    }
    if let Some(tools) = old.get("tools") {
        ensure!(
            tools.is_object(),
            "Expected Antigravity tools to be an object"
        );
        spec["tools"] = tools.clone();
    }
    for name in [
        "list_machines",
        "inspect_machine",
        "execute_command",
        "run_script",
    ] {
        if !coding && matches!(name, "execute_command" | "run_script") {
            continue;
        }
        let tool = &mut spec["tools"][name];
        if tool.is_null() {
            *tool = json!({});
        }
        ensure!(
            tool.is_object(),
            "Expected Antigravity settings for {name} to be an object"
        );
        if tool.get("eager").is_none() {
            tool["eager"] = json!(true);
        }
    }
    Ok(())
}

fn registration(client: &str, s: &str) -> Result<Value> {
    let doc: Value = if client == "codex" {
        toml::from_str(s).map_err(|_| anyhow::anyhow!("Invalid Codex configuration"))?
    } else {
        serde_json::from_str(s)?
    };
    let key = if client == "codex" {
        "mcp_servers"
    } else {
        "mcpServers"
    };
    let entry = &doc[key]["relay"];
    if entry.is_null() {
        return Ok(Value::Null);
    }
    let profile = entry["args"]
        .as_array()
        .and_then(|a| a.windows(2).find(|v| v[0] == "--profile"))
        .map(|v| &v[1]);
    let enabled = entry["disabled"] != true && entry["enabled"] != false;
    let mut info =
        json!({"configured":true, "binary":entry["command"],"profile":profile,"enabled":enabled});
    if current_antigravity(client) {
        info["eager_discovery"] = json!(entry["tools"]["list_machines"]["eager"] == true);
        info["tool_filters"] = json!(
            ["enabledTools", "disabledTools"]
                .iter()
                .any(|key| entry[key].as_array().is_some_and(|a| !a.is_empty()))
        );
        let missing = entry["command"].as_str().is_some_and(|cmd| {
            let path = Path::new(cmd);
            path.is_absolute() && !path.is_file()
        });
        info["next"] = json!(if missing {
            "Configured Relay executable is missing. Run MCP setup again from the current installation."
        } else if !enabled {
            "Relay is disabled. Enable it in Antigravity MCP Servers."
        } else if info["tool_filters"] == true {
            "Check enabledTools and disabledTools in Antigravity, then reload MCP Servers."
        } else {
            "Check that relay is connected in Antigravity MCP Servers or /mcp, then try list_machines."
        });
    }
    Ok(info)
}
fn merge(client: &str, old: Option<&str>, spec: &Value) -> Result<String> {
    if client == "codex" {
        let mut doc = old
            .unwrap_or("")
            .parse::<DocumentMut>()
            .map_err(|_| anyhow::anyhow!("Invalid Codex TOML. No changes made"))?;
        if !doc.contains_key("mcp_servers") {
            doc["mcp_servers"] = table()
        }
        let map = doc["mcp_servers"]
            .as_table_mut()
            .context("Expected [mcp_servers] table")?;
        let mut row = toml_edit::Table::new();
        row.insert("command", value(spec["command"].as_str().unwrap()));
        let mut args = toml_edit::Array::new();
        for a in spec["args"].as_array().unwrap() {
            args.push(a.as_str().unwrap())
        }
        row.insert("args", value(args));
        if let Some(dir) = spec["env"]["RELAY_HOME"].as_str() {
            let mut env = toml_edit::InlineTable::new();
            env.insert("RELAY_HOME", dir.into());
            row.insert("env", value(env));
        }
        map.insert("relay", toml_edit::Item::Table(row));
        Ok(doc.to_string())
    } else {
        let mut doc: Value = serde_json::from_str(old.unwrap_or("{}"))?;
        let root = doc.as_object_mut().context("Expected JSON object")?;
        let map = root
            .entry("mcpServers")
            .or_insert(json!({}))
            .as_object_mut()
            .context("Expected mcpServers object")?;
        map.insert("relay".into(), spec.clone());
        Ok(serde_json::to_string_pretty(&doc)? + "\n")
    }
}
fn status(probe: bool) -> Result<Value> {
    let list = inventory::list(probe)?;
    let mut clients = json!({});
    for &(name, _) in CLIENTS {
        if let Some(path) = location(name)? {
            // Migrated clients can leave a symlink to the shared global file.
            // Resolve its target without reading config through the link.
            if name.ends_with("-legacy") && path.is_symlink() {
                let global = dirs::home_dir().context("No user home")?.join(AG_CONFIG);
                if let (Ok(target), Ok(active)) = (path.canonicalize(), global.canonicalize())
                    && target == active
                {
                    clients[name] = json!({"path":path,"shared_with":"antigravity","relay":clients["antigravity"]["relay"]});
                    continue;
                }
            }
            let state = match read(&path)
                .and_then(|s| s.map(|s| registration(name, &s)).transpose())
            {
                Ok(Some(v)) if !v.is_null() => v,
                Ok(_) => json!({"configured":false,"next":"relay mcp setup"}),
                Err(_) => {
                    json!({"error":"Cannot read client configuration. Check permissions and syntax"})
                }
            };
            clients[name] = json!({"path":path,"relay":state});
        }
    }
    let mut configured = json!({});
    let dir = home()?.join("profiles");
    if dir.is_dir() {
        for entry in fs::read_dir(dir)? {
            let path = entry?.path();
            if path.extension().is_none_or(|e| e != "toml") {
                continue;
            }
            let name = path.file_stem().unwrap().to_string_lossy();
            configured[name.as_ref()] = match fs::read_to_string(&path)
                .ok()
                .and_then(|t| toml::from_str::<mcp::Profile>(&t).ok())
            {
                Some(p) => {
                    let problem = p.validate(&profiles()?).err().map(|e| e.to_string());
                    json!({"devices":p.devices,"tools":p.tools.map_or(json!("all"),|v|json!(v)),"workspace":p.workspace,"workspace_valid":p.workspace.is_dir(),"issue":problem,"next":if problem.is_some(){"relay mcp setup"}else{"relay mcp check"}})
                }
                None => json!({"error":"Unreadable or invalid profile","path":path}),
            }
        }
    }
    Ok(json!({"clients":clients,"profiles":configured,"devices":list["details"],"probed":probe}))
}

fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}
fn paths(client: &str) -> Result<(PathBuf, Option<PathBuf>, PathBuf)> {
    let config = location(client)?;
    let dir = home()?;
    Ok((
        dir.join(format!("profiles/agent-{client}.toml")),
        config,
        dir.join(format!("backup-{client}.json")),
    ))
}
pub fn dispatch(action: Action) -> Result<Value> {
    match action {
        Action::Status { probe } => status(probe),
        Action::Check { profile, device } => check(&profile, &device),
        Action::Undo { client } => {
            let (profile, config, backup) = paths(&client)?;
            let saved: Value = serde_json::from_str(&read(&backup)?.context("No setup backup")?)?;
            // Preserve undo for an IDE backup made before the global path migration.
            let config = if client == "antigravity-ide"
                && saved["path"] == json!(location("antigravity-ide-legacy")?)
            {
                location("antigravity-ide-legacy")?
            } else {
                config
            };
            ensure!(saved["path"] == json!(config), "Client location changed");
            ensure!(
                saved["profile_hash"] == digest(&read(&profile)?.context("Profile removed")?),
                "Profile changed since setup"
            );
            if let Some(path) = config {
                ensure!(
                    saved["config_hash"] == digest(&read(&path)?.context("Config removed")?),
                    "Config changed since setup. Restore manually from {}",
                    backup.display()
                );
                write(&path, saved["config"].as_str())?;
            }
            write(&profile, saved["profile"].as_str())?;
            fs::remove_file(backup)?;
            Ok(json!({"restored":true,"restart_client":true}))
        }
        Action::Setup {
            client,
            device,
            workspace,
            access,
            apply,
            replace,
        } => {
            let (profile, config, backup) = paths(&client)?;
            let alias = format!("agent-{client}");
            let map = profiles()?;
            let route = map
                .get(&device)
                .filter(|h| pair::paired(h))
                .context("Choose a paired device from relay devices")?;
            let workspace = workspace
                .canonicalize()
                .with_context(|| format!("Cannot open workspace {}", workspace.display()))?;
            ensure!(workspace.is_dir(), "Not a directory");
            let tools = match access.as_str() {
                "all" => None,
                "coding" => Some(vec![
                    "list_machines",
                    "inspect_machine",
                    "execute_command",
                    "run_script",
                    "read_file",
                    "write_file",
                    "stat_file",
                    "list_directory",
                    "apply_patch",
                    "upload_file",
                    "download_file",
                ]),
                _ => Some(vec!["list_machines", "inspect_machine"]),
            };
            let policy = mcp::Profile {
                devices: vec![device.clone()],
                workspace,
                tools: tools.map(|v| v.into_iter().map(String::from).collect()),
                bindings: BTreeMap::from([(device.clone(), route.clone())]),
            };
            let body = toml::to_string(&policy)?;
            let exe = std::env::current_exe()?;
            let binary = exe.to_str().context("Invalid executable path")?;
            let mut spec = json!({"command":binary.strip_prefix(r"\\?\").unwrap_or(binary),"args":["mcp","--profile",alias]});
            if std::env::var_os("RELAY_HOME").is_some() {
                spec["env"] = json!({"RELAY_HOME":home()?.canonicalize()?});
            }
            if client == "commandcode" {
                spec["transport"] = json!("stdio");
                spec["enabled"] = json!(true)
            }
            if client == "claude" {
                spec["type"] = json!("stdio")
            }
            let old = read(&profile)?;
            let previous = old
                .as_ref()
                .and_then(|s| toml::from_str::<mcp::Profile>(s).ok());
            let before = config.as_deref().map(read).transpose()?.flatten();
            if current_antigravity(&client) {
                antigravity_spec(&mut spec, before.as_deref(), access != "inspect")?;
            }
            let after = config
                .as_ref()
                .map(|_| merge(&client, before.as_deref(), &spec))
                .transpose()?;
            let previous_server = before
                .as_deref()
                .map(|s| registration(&client, s))
                .transpose()?
                .unwrap_or_default();
            let changed = old.as_deref() != Some(&body) || before != after;
            let replacing = changed && (old.is_some() || !previous_server.is_null());
            let mut report = json!({"tools":policy.tools,"previous_workspace":previous.as_ref().map(|p|&p.workspace),"previous_tools":previous.as_ref().map(|p|&p.tools),"device":device,"profile":alias,"client":client,"client_path":config,"workspace":policy.workspace,"access":access,"previous_devices":previous.map(|p|p.devices),"previous_server":previous_server,"requires_replace":replacing,"mcpServers":{"relay":spec},"applied":false,"changed":changed});
            if !apply {
                return Ok(report);
            }
            ensure!(
                !replacing || replace,
                "Existing binding. Review the preview and confirm with --replace"
            );
            if changed {
                let snapshot = json!({"profile":old,"profile_hash":digest(&body),"path":config,"config":before,"config_hash":after.as_deref().map(digest)});
                ensure!(
                    read(&profile)? == old
                        && config.as_deref().map(read).transpose()?.flatten() == before,
                    "Configuration changed. Retry setup"
                );
                write(&backup, Some(&serde_json::to_string(&snapshot)?))?;
                write(&profile, Some(&body))?;
                if let Some(path) = &config
                    && let Err(err) = write(path, after.as_deref())
                {
                    write(&profile, old.as_deref())?;
                    return Err(err);
                }
            }
            report["applied"] = json!(true);
            report["restart_client"] = json!(true);
            report["verification"] = match check(&alias, &device) {
                Ok(v) => v,
                Err(e) => {
                    json!({"error":format!("{e:#}"),"next":"Start Serve and retry relay mcp check"})
                }
            };
            Ok(report)
        }
    }
}
fn check(profile: &str, device: &str) -> Result<Value> {
    let mut child = Command::new(std::env::current_exe()?)
        .args(["mcp", "--profile", profile])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let mut lines = io::BufReader::new(child.stdout.take().unwrap()).lines();
    let result = (|| {
        // Exercise the same pre-initialize probe used by Antigravity. A
        // successful ordinary handshake alone missed incompatible servers.
        let discovery = profile.starts_with("agent-antigravity");
        if discovery {
            let request = json!({"jsonrpc":"2.0","id":0,"method":"server/discover","params":{}});
            writeln!(input, "{request}")?;
            let line = lines
                .next()
                .context("Server exited during Antigravity discovery")??;
            let response: Value = serde_json::from_str(&line)?;
            ensure!(
                response["id"] == 0 && response["error"]["code"] == -32601,
                "Expected Antigravity discovery fallback before initialization"
            );
        }
        let mut seq = 0;
        let mut rpc = |method: &str, params: Value| -> Result<Value> {
            seq += 1;
            let mut req = json!({"jsonrpc":"2.0","method":method,"params":params});
            if method != "notifications/initialized" {
                req["id"] = json!(seq)
            }
            writeln!(input, "{req}")?;
            if req["id"].is_null() {
                return Ok(Value::Null);
            }
            for line in lines.by_ref() {
                let response: Value = serde_json::from_str(&line?)?;
                if response["id"] != seq {
                    continue;
                }
                ensure!(
                    response["error"].is_null() && response["result"]["isError"] != true,
                    "{method} failed: {}",
                    response
                        .get("error")
                        .unwrap_or(&response["result"]["structuredContent"])
                );
                return Ok(response["result"].clone());
            }
            bail!("MCP server exited. Check profile {profile} using relay mcp status")
        };
        rpc(
            "initialize",
            json!({"protocolVersion":if discovery {"2025-11-25"} else {"2025-06-18"},"capabilities":{},"clientInfo":{"name":"relay-check","version":"1"}}),
        )?;
        rpc("notifications/initialized", json!({}))?;
        let tools = rpc("tools/list", json!({}))?;
        let list = rpc("tools/call", json!({"name":"list_machines","arguments":{}}))?;
        ensure!(
            list["structuredContent"]["devices"]
                .as_array()
                .is_some_and(|v| v.contains(&json!(device))),
            "Device outside profile"
        );
        let info = rpc(
            "tools/call",
            json!({"name":"inspect_machine","arguments":{"device":device}}),
        )?;
        Ok(
            json!({"handshake":true,"discovery_fallback_checked":discovery,"tools":tools["tools"].as_array().map(Vec::len),"device":device,"hostname":info["structuredContent"]["hostname"],"inspection":true}),
        )
    })();
    drop(input);
    let _ = child.kill();
    let _ = child.wait();
    result
}
pub fn interactive(device: &str) -> Result<()> {
    let Some(i) = menu::choose(
        "Connect to AI agent",
        &CLIENTS
            .iter()
            .map(|&(name, path)| match name {
                "antigravity" => (
                    name,
                    "Current App, CLI and IDE · shared global configuration",
                ),
                "antigravity-ide" => (name, "Same global configuration as antigravity"),
                _ => (name, path),
            })
            .collect::<Vec<_>>(),
    )?
    else {
        return Ok(());
    };
    let client = CLIENTS[i].0;
    let Some(level) = menu::choose(
        "Agent tools",
        &[
            ("Inspect", "List and inspect this device"),
            (
                "Coding",
                "Commands, scripts and files · full receiver privileges",
            ),
            ("All", "All tools including sessions and forwarding"),
        ],
    )?
    else {
        return Ok(());
    };
    let cwd = std::env::current_dir()?;
    let default_ws = cwd.display().to_string();
    let Some(input) = menu::prompt(
        "Local workspace",
        "Folder allowed for local file uploads and downloads. Leave as-is or type a path.",
        "Workspace path",
        Some(&default_ws),
    )?
    else {
        return Ok(());
    };
    let workspace = if input.trim().is_empty() {
        cwd
    } else {
        PathBuf::from(input.trim())
    };
    let access = ["inspect", "coding", "all"][level];
    let action = |apply| Action::Setup {
        client: client.into(),
        device: device.into(),
        access: access.into(),
        workspace: workspace.clone(),
        apply,
        replace: apply,
    };
    let preview = match dispatch(action(false)) {
        Ok(v) => v,
        Err(e) => {
            menu::notice(
                "Could not prepare MCP setup",
                &format!(
                    "{e:#}\n\nCheck that the workspace folder exists and the device is still paired."
                ),
                menu::Tone::Error,
            );
            return Ok(());
        }
    };
    let tools_summary = match preview["tools"].as_array() {
        Some(list) => format!("{} tools ({access})", list.len()),
        None => "All tools".into(),
    };
    let target_path = preview["client_path"]
        .as_str()
        .unwrap_or("(copy snippet manually)");
    let replacing = if preview["requires_replace"] == true {
        "Yes — existing Relay entry will be replaced (undo backup saved)."
    } else {
        "No — adding a new Relay entry."
    };
    let confirm_body = format!(
        "Client     {client}\nConfig     {target_path}\nDevice     {device}\nProfile    {}\nTools      {tools_summary}\nWorkspace  {}\nReplace    {replacing}",
        preview["profile"].as_str().unwrap_or("-"),
        preview["workspace"].as_str().unwrap_or("-")
    );
    if menu::choose_with_body(
        "Confirm MCP setup",
        &confirm_body,
        &[
            ("Cancel", "Leave configuration unchanged"),
            (
                "Save and verify",
                "Write the binding, keep an undo backup and check the device",
            ),
        ],
    )? != Some(1)
    {
        return Ok(());
    }
    let (client_arg, device_arg, access_arg, ws_arg) = (
        client.to_owned(),
        device.to_owned(),
        access.to_owned(),
        workspace.clone(),
    );
    let report = match menu::with_spinner(
        &format!("Verifying {device}"),
        "Saving config and checking device over Iroh…",
        move || {
            dispatch(Action::Setup {
                client: client_arg,
                device: device_arg,
                access: access_arg,
                workspace: ws_arg,
                apply: true,
                replace: true,
            })
        },
    ) {
        Ok(v) => v,
        Err(e) => {
            menu::notice(
                "MCP setup failed",
                &format!("{e:#}\n\nNo changes were completed. You can retry from the device menu."),
                menu::Tone::Error,
            );
            return Ok(());
        }
    };
    let verification = &report["verification"];
    if verification["inspection"] == true {
        let mut msg = format!(
            "Saved and verified.\n\nClient     {client}\nConfig     {target_path}\nDevice     {device} ({})\nTools      {}\n\nRestart {client} to refresh its Relay tools.",
            verification["hostname"].as_str().unwrap_or("online"),
            verification["tools"]
        );
        if current_antigravity(client) {
            let spec = &report["mcpServers"]["relay"];
            if spec["disabled"] == true || spec["enabled"] == false {
                msg.push_str("\n\nRelay is disabled in Antigravity. Enable it in MCP Servers.");
            }
            msg.push_str("\n\nCheck relay in MCP Servers or /mcp. Start a new chat and ask for list_machines. Client tool filters and permissions still apply.");
        }
        if client == "generic" {
            msg.push_str(&format!(
                "\n\nCopy this into your MCP client config:\n{}",
                serde_json::to_string_pretty(&report["mcpServers"])?
            ));
        }
        menu::notice("MCP setup complete", &msg, menu::Tone::Success);
    } else {
        let err = verification["error"]
            .as_str()
            .unwrap_or("Device did not respond to verification");
        let mut msg = format!(
            "Configuration was saved, but {device} could not be reached to verify:\n{err}\n\nNext step: start Serve on {device}, then run:\n  relay mcp check --profile {} --device {device}\n\nRestart {client} once the device is online.",
            report["profile"].as_str().unwrap_or("agent")
        );
        if client == "generic" {
            msg.push_str(&format!(
                "\n\nCopy this into your MCP client config:\n{}",
                serde_json::to_string_pretty(&report["mcpServers"])?
            ));
        }
        menu::notice("MCP saved · Device offline", &msg, menu::Tone::Warning);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn antigravity_shared_config_keeps_restrictions() {
        assert_eq!(
            location("antigravity").unwrap(),
            location("antigravity-ide").unwrap()
        );
        let old = json!({"mcpServers": {
            "other":{"command":"leave-intact"},
            "relay":{"disabled":true,"disabledTools":["run_script"],"tools":{"list_machines":{"eager":false}}}
        }}).to_string();
        let mut spec = json!({"command":"relay","args":["mcp","--profile","agent-antigravity"]});
        antigravity_spec(&mut spec, Some(&old), true).unwrap();
        let body = merge("antigravity", Some(&old), &spec).unwrap();
        let doc: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(doc["mcpServers"]["other"]["command"], "leave-intact");
        assert_eq!(spec["tools"]["execute_command"]["eager"], true);
        let info = registration("antigravity", &body).unwrap();
        assert_eq!(info["tool_filters"], true);
        assert_eq!(info["enabled"], false);
        assert_eq!(info["eager_discovery"], false);
        let mut inspect = json!({});
        antigravity_spec(&mut inspect, None, false).unwrap();
        assert!(inspect["tools"]["execute_command"].is_null());
        assert_eq!(inspect["tools"]["list_machines"]["eager"], true);
    }
}
