//! MCP is a controller adapter. Administrative commands and takeover are CLI-only.
use super::*;
use jobs::Action as Job;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt, model::*, service::RequestContext};
use std::sync::{Arc, Mutex};
use uuid::Uuid;
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Profile {
    #[serde(default)]
    pub bindings: BTreeMap<String, String>,
    pub devices: Vec<String>,
    pub workspace: PathBuf,
    pub tools: Option<Vec<String>>,
}
impl Profile {
    pub fn validate(&self, map: &BTreeMap<String, String>) -> Result<()> {
        ensure!(
            self.workspace.is_dir(),
            "Invalid workspace {}",
            self.workspace.display()
        );
        for d in &self.devices {
            ensure!(
                d == "local" || map.contains_key(d),
                "Missing device {d}. Use relay mcp setup to rebind"
            );
            if let Some(host) = self.bindings.get(d) {
                ensure!(
                    Some(host) == map.get(d),
                    "Pairing changed for {d}. Rebind with relay mcp setup"
                )
            }
        }
        Ok(())
    }
}
#[derive(Clone)]
struct Server {
    source: Option<Arc<(PathBuf, String)>>,
    policy: Arc<Profile>,
    identity: String,
    forwards: Arc<Mutex<BTreeMap<String, (String, forward::Forward)>>>,
    leases: Arc<Mutex<BTreeMap<String, (String, String)>>>,
}
const TOOLS: &[(&str, &str, &str)] = &[
    (
        "list_machines",
        "List configured devices allowed by this profile",
        "",
    ),
    (
        "inspect_machine",
        "Probe a device and optionally report hardware",
        "hardware?",
    ),
    ("list_directory", "List directory entries", "path"),
    (
        "search_files",
        "Find filenames by glob under root",
        "root pattern cursor? modified?",
    ),
    (
        "search_content",
        "Find files containing literal UTF-8 text",
        "root pattern cursor? modified?",
    ),
    ("stat_file", "Read metadata and SHA-256 revision", "path"),
    (
        "read_file",
        "Read a UTF-8 byte range with revision and next offset",
        "path offset? limit?",
    ),
    (
        "write_file",
        "Create UTF-8 text or replace an exact revision",
        "path content revision?",
    ),
    (
        "apply_patch",
        "Apply a unified diff against an exact revision",
        "path patch revision",
    ),
    ("create_directory", "Create one directory", "path"),
    ("move_file", "Move without overwriting", "path to"),
    (
        "delete_file",
        "Remove a file or directory",
        "path recursive?",
    ),
    (
        "upload_file",
        "Copy from local workspace to device",
        "local_path path overwrite?",
    ),
    (
        "download_file",
        "Copy from device into local workspace",
        "path local_path overwrite?",
    ),
    (
        "execute_command",
        "Run argv or a shell command. Visible Windows argv returns a launch receipt only",
        "argv? shell? cwd? timeout? visible?",
    ),
    (
        "start_process",
        "Start a background command and return its id",
        "argv cwd?",
    ),
    (
        "run_script",
        "Run source or local_path. Visible Windows mode returns launch status, not completion",
        "interpreter source? local_path? mode? args? cwd? timeout? visible?",
    ),
    (
        "run_sandbox",
        "Run a local import-free WebAssembly module with an i32 value",
        "local_path value",
    ),
    ("list_processes", "List managed jobs", ""),
    (
        "read_output",
        "Read a bounded page of job or PTY output",
        "id cursor? wait?",
    ),
    ("stop_process", "Stop a managed background job", "id"),
    (
        "create_session",
        "Start a persistent shell",
        "name shell? cwd?",
    ),
    ("list_sessions", "List managed terminals", ""),
    (
        "attach_session",
        "Acquire a 30-second renewable writer lease",
        "id",
    ),
    (
        "send_input",
        "Send terminal input with lease. Include carriage return to submit",
        "id lease data",
    ),
    ("detach_session", "Release writer control", "id lease"),
    ("stop_session", "Stop the specified terminal", "id"),
    (
        "open_forward",
        "Bind controller loopback to target loopback over SSH",
        "port local_port?",
    ),
    (
        "close_forward",
        "Close this profile's loopback listener",
        "forward_id",
    ),
];
impl Server {
    fn tools(&self) -> Vec<Tool> {
        let mut tools = Vec::new();
        for &(name, desc, fields) in TOOLS {
            if self
                .policy
                .tools
                .as_ref()
                .is_some_and(|allow| !allow.iter().any(|s| s == name))
            {
                continue;
            }
            let mut props = json!({});
            let mut required = vec![];
            if name != "list_machines" {
                props["device"] = json!({"type":"string","enum":self.policy.devices});
                required.push("device");
            }
            for f in fields.split_whitespace() {
                let k = f.trim_end_matches('?');
                if k == f {
                    required.push(k)
                }
                props[k] = match k {
                    "value" => {
                        json!({"type":"integer","minimum":-2147483648_i64,"maximum":2147483647})
                    }
                    "port" | "local_port" | "cursor" | "offset" | "limit" | "timeout" => {
                        json!({"type":"integer","minimum":0})
                    }
                    "argv" | "args" => json!({"type":"array","items":{"type":"string"}}),
                    "visible" | "wait" | "recursive" | "hardware" | "overwrite" => {
                        json!({"type":"boolean"})
                    }
                    "interpreter" => {
                        json!({"type":"string","enum":["python","node","bash","powershell"]})
                    }
                    "mode" => json!({"type":"string","enum":["stdin","upload"]}),
                    _ => json!({"type":"string"}),
                };
            }
            let schema = json!({"type":"object","properties":props,"required":required,"additionalProperties":false});
            tools.push(Tool::new(name, desc, schema.as_object().unwrap().clone()));
        }
        tools
    }
    fn local(&self, p: &str, output: bool) -> Result<PathBuf> {
        let root = &self.policy.workspace;
        let path = root.join(p);
        ensure!(
            !fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()),
            "Local link denied"
        );
        let path = if output {
            let parent = path.parent().context("Missing parent")?.canonicalize()?;
            parent.join(path.file_name().context("Missing file name")?)
        } else {
            path.canonicalize()?
        };
        ensure!(path.starts_with(root) && path != *root, "OUT_OF_SCOPE");
        Ok(path)
    }
    fn invoke(&self, name: &str, a: Value) -> Result<Value> {
        if let Some(source) = &self.source {
            ensure!(
                fs::read_to_string(&source.0).as_ref().ok() == Some(&source.1),
                "MCP profile changed. Restart the agent before using this connection"
            )
        }
        let mut map = profiles()?;
        map.retain(|k, _| self.policy.devices.contains(k));
        self.policy.validate(&map)?;
        let tool = self.get_tool(name).context("Tool disabled")?;
        let props = &tool.input_schema["properties"];
        for (k, v) in a.as_object().context("Expected object")? {
            let valid = match props[k]["type"].as_str() {
                Some("string") => v.is_string(),
                Some("integer") if k == "value" => v.as_i64().is_some(),
                Some("integer") => v.is_u64(),
                Some("array") => v.as_array().is_some_and(|a| a.iter().all(Value::is_string)),
                Some("boolean") => v.is_boolean(),
                _ => false,
            };
            ensure!(valid, "Unexpected or invalid argument {k}");
            if let Some(allowed) = props[k]["enum"].as_array() {
                ensure!(allowed.contains(v), "OUT_OF_SCOPE: {k}");
            }
        }
        let string = |k: &str| a[k].as_str().map(str::to_owned);
        let required = |k: &str| string(k).with_context(|| format!("Missing {k}"));
        let flag = |k: &str| a[k].as_bool().unwrap_or(false);
        let num = |k: &str, n: u64| a[k].as_u64().unwrap_or(n);
        let args = |k: &str| -> Result<Vec<String>> {
            if a[k].is_null() {
                Ok(vec![])
            } else {
                Ok(serde_json::from_value(a[k].clone())?)
            }
        };
        if name == "list_machines" {
            return Ok(json!({"devices":self.policy.devices,"details":inventory::rows(&map)}));
        }
        let d = required("device")?;
        ensure!(self.policy.devices.contains(&d), "OUT_OF_SCOPE");
        let job = |op| terminal::call(&d, op);
        let id = || required("id");
        let path = || required("path");
        let mut input = None;
        let mut output = None;
        let mut tmp = None;
        let mut stage = |data: String| -> Result<PathBuf> {
            let mut f = tempfile::NamedTempFile::new()?;
            f.write_all(data.as_bytes())?;
            let p = f.path().to_owned();
            tmp = Some(f);
            Ok(p)
        };
        let action = match name {
            "inspect_machine" => Op::Inspect {
                hardware: flag("hardware"),
            },
            "list_directory" => Op::Ls { path: path()? },
            "search_files" | "search_content" => Op::Search {
                root: required("root")?,
                pattern: required("pattern")?,
                cursor: num("cursor", 0).try_into()?,
                modified: string("modified"),
                grep: name == "search_content",
            },
            "stat_file" => Op::Stat { path: path()? },
            "read_file" => Op::Range {
                path: path()?,
                offset: num("offset", 0),
                limit: num("limit", 65536),
            },
            "write_file" => {
                input = Some(stage(required("content")?)?);
                let revision = string("revision");
                Op::Push {
                    path: path()?,
                    overwrite: revision.is_some(),
                    revision,
                }
            }
            "apply_patch" => {
                input = Some(stage(required("patch")?)?);
                Op::Patch {
                    path: path()?,
                    revision: required("revision")?,
                }
            }
            "create_directory" => Op::Mkdir { path: path()? },
            "move_file" => Op::Mv {
                path: path()?,
                to: required("to")?,
            },
            "delete_file" => Op::Rm {
                path: path()?,
                recursive: flag("recursive"),
            },
            "upload_file" => {
                input = Some(self.local(&required("local_path")?, false)?);
                Op::Push {
                    path: path()?,
                    overwrite: flag("overwrite"),
                    revision: None,
                }
            }
            "download_file" => {
                output = Some((
                    self.local(&required("local_path")?, true)?,
                    flag("overwrite"),
                ));
                Op::Pull { path: path()? }
            }
            "execute_command" => {
                let argv = args("argv")?;
                let shell = string("shell");
                ensure!(
                    shell.is_some() == argv.is_empty(),
                    "Supply exactly one of argv or shell"
                );
                if flag("visible") {
                    ensure!(shell.is_none(), "Visible commands require argv");
                    Op::VisibleCommand {
                        argv,
                        cwd: string("cwd"),
                    }
                } else {
                    Op::Exec {
                        argv,
                        shell,
                        cwd: string("cwd"),
                    }
                }
            }
            "run_sandbox" => {
                let module = self.local(&required("local_path")?, false)?;
                ensure!(
                    module.is_file() && module.metadata()?.len() <= 262144,
                    "Expected module up to 256 KiB"
                );
                input = Some(module);
                Op::Wasm {
                    value: a["value"].as_i64().context("Expected value")?.try_into()?,
                }
            }
            "run_script" => {
                let local = string("local_path");
                let source = string("source");
                ensure!(
                    local.is_some() != source.is_some(),
                    "Supply exactly one of source or local_path"
                );
                input = Some(if let Some(src) = source {
                    stage(src)?
                } else {
                    self.local(&local.unwrap(), false)?
                });
                if flag("visible") {
                    ensure!(
                        string("mode").as_deref() != Some("upload"),
                        "Use visible mode without upload"
                    );
                    Op::Visible {
                        cwd: string("cwd"),
                        runtime: required("interpreter")?,
                        args: args("args")?,
                    }
                } else {
                    Op::Run {
                        cwd: string("cwd"),
                        runtime: required("interpreter")?,
                        upload: string("mode").as_deref() == Some("upload"),
                        args: args("args")?,
                    }
                }
            }
            "start_process" => {
                return job(Job::Start {
                    argv: args("argv")?,
                    cwd: string("cwd"),
                });
            }
            "list_processes" | "list_sessions" => {
                return job(Job::List {
                    terminals: name == "list_sessions",
                });
            }
            "read_output" => {
                let mut v = job(Job::Read {
                    id: id()?,
                    cursor: num("cursor", 0),
                    wait: flag("wait"),
                })?;
                v.as_object_mut().unwrap().remove("base64");
                return Ok(v);
            }
            "stop_process" | "stop_session" => return job(Job::Stop { id: id()? }),
            "create_session" => {
                return job(Job::Create {
                    name: required("name")?,
                    shell: string("shell"),
                    cwd: string("cwd"),
                });
            }
            "attach_session" => {
                let id = id()?;
                let v = job(Job::Claim {
                    id: id.clone(),
                    controller: self.identity.clone(),
                })?;
                let key = v["lease"].as_str().context("Lease missing")?.to_string();
                self.leases.lock().unwrap().insert(key, (d, id));
                return Ok(v);
            }
            "send_input" | "detach_session" => {
                let id = id()?;
                let lease = required("lease")?;
                ensure!(
                    self.leases.lock().unwrap().get(&lease) == Some(&(d.clone(), id.clone())),
                    "Invalid profile lease"
                );
                if name == "send_input" {
                    return job(Job::Input {
                        id,
                        lease,
                        data: required("data")?,
                        human: false,
                    });
                }
                self.leases.lock().unwrap().remove(&lease);
                return job(Job::Release { id, lease });
            }
            "open_forward" => {
                let port = num("port", 0).try_into()?;
                let local = num("local_port", 0).try_into()?;
                let f = forward::open(&d, port, local)?;
                let key = Uuid::new_v4().to_string();
                let result = json!({"forward_id":key,"address":"127.0.0.1","local_port":f.port});
                self.forwards.lock().unwrap().insert(key, (d, f));
                return Ok(result);
            }
            "close_forward" => {
                let key = required("forward_id")?;
                let mut map = self.forwards.lock().unwrap();
                ensure!(
                    map.get(&key).is_some_and(|(device, _)| device == &d),
                    "Unknown forward"
                );
                map.remove(&key);
                return Ok(json!({"closed":true}));
            }
            _ => bail!("Unknown tool"),
        };
        transport::call(&d, action, num("timeout", 120), input, output)
    }
}
impl ServerHandler for Server {
    fn get_info(&self) -> ServerInfo {
        ServerInfo::new(ServerCapabilities::builder().enable_tools().build())
    }
    fn get_tool(&self, n: &str) -> Option<Tool> {
        self.tools().into_iter().find(|t| t.name == n)
    }
    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> std::result::Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(self.tools()))
    }
    async fn call_tool(
        &self,
        req: CallToolRequestParams,
        _: RequestContext<RoleServer>,
    ) -> std::result::Result<CallToolResult, ErrorData> {
        let server = self.clone();
        let result = tokio::task::spawn_blocking(move || {
            server.invoke(&req.name, Value::Object(req.arguments.unwrap_or_default()))
        })
        .await;
        Ok(match result {
            Ok(Ok(v)) => CallToolResult::structured(v),
            Ok(Err(e)) => CallToolResult::structured_error(json!({"error":format!("{e:#}")})),
            Err(e) => CallToolResult::structured_error(json!({"error":e.to_string()})),
        })
    }
}
pub fn serve(profile: Option<String>) -> Result<Value> {
    let mut source = None;
    let mut policy = if let Some(ref p) = profile {
        ensure!(
            !p.is_empty()
                && p.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c)),
            "Invalid profile"
        );
        let path = home()?.join("profiles").join(format!("{p}.toml"));
        let raw = fs::read_to_string(&path)
            .with_context(|| format!("Cannot read profile {}", path.display()))?;
        let parsed = toml::from_str(&raw).with_context(|| format!("Invalid profile {p}"))?;
        source = Some(Arc::new((path, raw)));
        parsed
    } else {
        Profile {
            bindings: BTreeMap::new(),
            devices: vec!["local".into()],
            workspace: std::env::current_dir()?,
            tools: None,
        }
    };
    let devices = profiles()?;
    policy
        .validate(&devices)
        .with_context(|| format!("Invalid profile {}", profile.as_deref().unwrap_or("local")))?;
    for name in &policy.devices {
        if let Some(route) = devices.get(name) {
            policy.bindings.insert(name.clone(), route.clone());
        }
    }
    policy.workspace = policy.workspace.canonicalize()?;
    let server = Server {
        source,
        identity: format!("{}-{}", profile.unwrap_or("local".into()), Uuid::new_v4()),
        policy: Arc::new(policy),
        forwards: Default::default(),
        leases: Default::default(),
    };
    tokio::runtime::Runtime::new()?.block_on(async move {
        let running = server.clone().serve(rmcp::transport::stdio()).await?;
        running.waiting().await?;
        server.forwards.lock().unwrap().clear();
        let leases = std::mem::take(&mut *server.leases.lock().unwrap());
        for (lease, (d, id)) in leases {
            let _ = terminal::call(&d, Job::Release { id, lease });
        }
        Ok(Value::Null)
    })
}
