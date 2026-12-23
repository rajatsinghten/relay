# Relay

Run a command, move a project, or execute a local script on a trusted computer over SSH. Relay is a Rust CLI with a per-user receiver. It works locally over IPC and across reachable networks through your existing SSH configuration.

**Phase 4 developer preview (0.2.0).** Use only on accounts you control. Every accepted request has the receiver user's full privileges. SSH users with normal shell access can bypass Relay prompts. No sandbox, folder-only grants, agent identity isolation, or elevation controls are provided.

## Try it locally

Install current stable Rust. Build on each machine from the same commit.

```sh
cargo install --locked --path .
relay serve
```

Leave the receiver running. In another terminal run the following, approving each operation in the first terminal.

```sh
relay doctor local
relay exec local -- whoami
relay find local '*.rs' --root .
relay inspect local --hardware
```

The receiver uses its startup directory for relative paths. Use absolute target paths or `--cwd` for execution. The default receiver serializes approval prompts and waits for an explicit `yes`. Use `relay serve --auto` only in a trusted environment to approve all incoming requests concurrently. Stop it with Ctrl+C. The receiver must keep running for operations to continue after disconnect.

## Connect another machine

1. Enable OpenSSH on the target. Make sure the native `relay` binary is available in the SSH user's **noninteractive** PATH. Run `relay serve` as that user in a separate target terminal.
2. Set up key authentication and verify the host fingerprint independently. Confirm `ssh office-ssh relay --version` works using your SSH alias. Relay requires a known host key and noninteractive authentication. An existing VPN, routed IP or SSH jump host can provide reachability across Wi-Fi networks.
3. On the controller, register the SSH alias and try a request.

```sh
relay add office --ssh office-ssh
relay devices
relay connect office
relay exec office -- whoami
relay exec office --json --timeout 30 -- python --version
relay exec office --shell 'echo hello'
```

Keep the alias registered for the examples below. Use `relay remove office` to forget it when finished. Each invocation opens its own connection. In this preview `connect` and `doctor` both probe the receiver. Removing an alias forgets the profile on this computer. Revoke SSH credentials on the target to remove access.

## Files and scripts

Examples use POSIX shell quoting. Substitute Windows paths such as `'office:C:\Projects\report.csv'` when appropriate.

```sh
relay ls office '~/Documents'
relay find office '*.pdf' --root '~/Documents' --modified yesterday
relay grep office TODO --root '~/project'
relay stat office '~/project/main.py'
relay cat office '~/project/main.py'
relay push ./project 'office:~/project-copy'
relay run office --python ./report.py --cwd '~/project-copy'
relay run office --python ./report.py --upload -- arg1
relay pull 'office:~/project-copy/report.csv' ./report.csv
relay patch office '~/project/main.py' --from fix.diff --revision SHA256_FROM_STAT
```

Use `relay --help` and `relay <command> --help` for the complete interface, including mkdir, touch, mv, rm, and edit. Set EDITOR to a single executable for edit. Check revisions before writing. Concurrent filesystem changes can still race the revision check. Transfers stage and verify SHA-256 before committing. File replacement requires `--overwrite`. Directory destinations must be new. Metadata and executable bits are not transferred. Links and special files are unsupported.

Scripts require the interpreter on the target. Python uses python3 on Unix and python on Windows. Node, Bash and PowerShell have dedicated flags. Both modes verify bytes in temporary storage. Default execution feeds the script to interpreter stdin. With `--upload`, Relay runs a temporary file with the appropriate extension. For sibling imports, push the entire project and execute its entry point with `exec`. Shell mode uses /bin/sh or Windows PowerShell. Prefer argument vectors.

## Operating limits

- Use `--json` for automation. Foreground output is collected in temporary files and returned at completion with 64 KiB per stream. Large outputs can exhaust temporary disk space. Use pull for binary data. Terminal output is untrusted.
- Foreground timeout defaults to 120 seconds and returns 124. Descendants may survive termination. Approval and transport waits have no deadline. Disconnected commands may finish without a retrievable result. Check effects before retrying.
- Search pages contain up to 100 paths. Pass the returned cursor with `--cursor`. Grep is a literal UTF-8 search up to 4 MiB per file. Cat reads up to 128 KiB. Transfers use 64 KiB chunks and a 1 MiB manifest frame limit with at most 3,000 entries.
- State lives under the platform config directory in `relay`, or a dedicated private directory set by RELAY_HOME. Use a short path for Unix sockets. The receiver and bridge need the same location. Audit metadata is appended to audit.jsonl without automatic rotation.
- Protocol 2 requires matching preview builds on controller and target. See [DESIGN.md](DESIGN.md) for future work, including enforced restricted access.

## Persistent processes and terminals

Start the receiver independently of SSH. Background commands accept a program and its arguments after `--`. They keep running after the controller disconnects.

```sh
relay run office --background --cwd '~/app' -- npm run dev
relay ps office
relay logs office JOB_ID --follow --cursor 0
relay stop office JOB_ID
```

Save the returned ID. With `--json`, output pages include `next_cursor` (a byte offset), `gap`, `more`, and the job state. Use the last cursor to reconnect. History retains up to 4 MiB or 32,768 chunks per job, with 64 KiB pages. Segments mark stdout and stderr in observation order. PTYs have one combined stream. Completed sessions retain output and reserve their names for approximately 15 minutes. At most 256 live and retained jobs share a receiver. Running jobs at receiver restart appear as lost in SQLite metadata. Stop them before stopping the receiver. Stop requests are asynchronous and process-tree cleanup is best effort.

```sh
relay session create office --name app --cwd '~/app'
relay session send office app --line 'npm run dev'
relay sessions office
relay attach office:app
relay session resume office app
relay session stop office app
```

On the target, watch with `relay attach local:app` or create a visible shell from your project with `relay share --name demo`. Share starts a new managed shell in that directory using the receiver environment. It cannot adopt a shell already running in another program. Only attach to trusted devices because viewers render raw terminal output.

- **Ctrl+]** detaches without stopping the shell. Reattach by ID or name, optionally with `--cursor`.
- **Typing** revokes the agent writer lease and pauses automated input. Commands already running continue. Ctrl+C sends an interrupt through the terminal.
- **Ctrl+G** resumes access. Agents must acquire a new lease. A lease expires after 30 seconds without input. Acknowledged input means delivery to the shell, not successful command execution.

## Preview a remote server locally

```sh
relay forward office 5173 --local-port 5173
```

Open http://127.0.0.1:5173 on the controller. Relay binds IPv4 loopback and uses OpenSSH direct TCP forwarding to target loopback for each connection. The SSH server must permit forwarding. Choose local port 0 for an available port. Ctrl+C closes the CLI listener. For `local`, choose a different local port. A successful bind does not prove the remote app is ready. Other local users may also access the listener.

## MCP integration

Run `relay mcp` over stdio for local-only operation from the current workspace. To expose remote machines, register them first and create a profile in the controller's Relay state directory. Run `relay devices` once to create the private parent directory. Use the appropriate path for the `coding` profile.

- macOS — `~/Library/Application Support/relay/profiles/coding.toml`
- Linux — `~/.config/relay/profiles/coding.toml` unless XDG_CONFIG_HOME is set
- Windows — `%APPDATA%\relay\profiles\coding.toml`

```toml
devices = ["office"]
workspace = "/absolute/path/to/project"
# Optional tool allowlist. Omit this key to expose all 27 tools.
# tools = ["list_machines", "inspect_machine", "list_directory", "read_file"]
```

Use the following Codex configuration, substituting the absolute executable path if the client cannot find Relay.

```toml
[mcp_servers.relay]
command = "relay"
args = ["mcp", "--profile", "coding"]
```

Clients with an MCP server map can use this equivalent configuration.

```json
{"mcpServers":{"relay":{"command":"relay","args":["mcp","--profile","coding"]}}}
```

Start with `list_machines`, then `inspect_machine`. Use `start_process` and `read_output` for long-running commands. For an interactive shell, use `create_session`, `attach_session`, then `send_input` with the returned lease and a carriage return to submit a command. `detach_session` releases control. Use the same session ID throughout. Stop via `stop_session`. The complete tool definitions are in [src/mcp.rs](src/mcp.rs).

Use a separate profile per agent. Each MCP server owns its leases and forwards. Profiles filter devices and tools, and restrict explicit controller-side transfers to the workspace. They do **not** isolate the target filesystem, distinguish trusted OS users, or sandbox commands. Any tool with shell access can exercise the account's other privileges. Manual approval is per request, including MCP polls. A viewer is approved for its whole connection. Avoid granting access to untrusted agents. Shell output can include secrets or untrusted instructions.

## Optional login service

Use a stable native executable path. Stop the manual receiver first. Login services require the default state directory and **automatically approve full-account requests**. Install only on trusted systems.

```sh
relay service install --on-login --auto
relay service status
relay service uninstall
```

Relay registers a LaunchAgent on macOS, a systemd user service on Linux, or a scheduled task on Windows. Service privileges, PATH and working directory can differ from a terminal. Use absolute paths. Windows may require administrative rights to register a logon trigger.

## Preview packages and tests

GitHub Actions produces a standalone binary, a platform-specific npm tarball, and SHA256SUMS for each passing native runner. Download the artifact for your OS and CPU. Verify the checksum before installing. On Unix, restore executable permissions with `chmod +x relay` if needed. Install the tarball with `npm install -g ./FILE.tgz`. These private preview builds are unsigned and unpublished. The npm launcher requires Node 18 or newer. The native CLI has no Node dependency.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
python3 tests/preview.py target/debug/relay
python3 tests/takeover.py target/debug/relay  # Unix
python3 tests/login.py target/debug/relay     # macOS/Linux, stub service manager
cargo build --locked --release
node packages/npm/pack.mjs
node packages/npm/test.mjs
```

The opt-in SSH test requires a disposable POSIX receiver with Python 3 and a configured MCP profile. It creates a temporary project, edits and serves an HTML file, reconnects, verifies a forwarded HTTP request, and removes the project.

```sh
python3 tests/remote.py target/debug/relay coding office
```
