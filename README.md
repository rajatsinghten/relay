<img src="assets/relay.png" width="112" height="112" alt="Relay fuse icon">

# Relay

Relay lets you run commands, edit files, and share live terminals across computers from one CLI or coding agent. Choose Anywhere for different networks, Local network for direct LAN pairing, SSH for existing servers, or local IPC on one machine. No Relay account is required.

**Choose the access level before connecting.** The quick start uses the receiver’s full user account. For read-only or folder access, use the [restricted Linux receiver](SECURITY.md) with a dedicated SSH identity. An MCP profile controls which tools an agent sees. It cannot limit the operating system permissions of a shell.

[Quick start](#try-it-locally) · [Remote setup](#connect-another-machine) · [MCP setup](#mcp-integration) · [Shared terminals](#persistent-processes-and-terminals) · [Security](SECURITY.md)

| Feature | Verified target scope |
| --- | --- |
| Trusted receiver, CLI, MCP, sync, compute sandbox | macOS, Windows and Linux native builds |
| Restricted SSH hosting | Linux with openat2 and procfs, dedicated identity required |
| Managed tmux and existing pane inspection | Linux with tmux installed |
| Terminal takeover and dashboard UI tests | macOS and Linux |
| Direct SSH, catalog and optional jump fallback | Tested from macOS to Linux |

## Pair two computers

Use preview.7 on both computers. Neither pairing mode requires OpenSSH or a Windows login password.

1. On the receiving PC open **Relay → Serve → Standard user**. Select a network mode below. Keep the receiver window open.
2. On the controller open **Relay → Connect → Pair new PC**. Paste the complete code for Anywhere, or enter the LAN address followed by the short code for Local network. Relay verifies the connection, saves the device and offers **Open shell**.
3. To reconnect, start the same receiver mode and select the saved device under **Connect**. Use its name in CLI commands and MCP profiles. Existing LAN and SSH entries stay separate.

| Mode | What to share privately | Connection |
| --- | --- | --- |
| **Anywhere** | One 68-character code beginning with `R6-` | Uses Iroh public discovery and encrypted forwarding, attempts a direct path when available. Both computers need internet access. |
| **Local network** | Private IPv4 address and 10 digits | Direct TCP 47821 on your subnet. No public service. Pair again if the address changes. |

**Anyone with the code can take control of the receiving account.** Codes expire after five minutes, one use or five attempts. In the receiver window press **P** then Enter to replace a code, **R** then Enter to revoke all controllers for the active mode and stop, or **Ctrl+C** to stop. Standard pairings survive restarts. The standard local IPC endpoint also auto-approves while serving. Removing the controller alias alone does not revoke receiver trust.

### Administrator sessions

On the receiver choose **Serve → Administrator**, select the network, approve Windows UAC or the macOS/Linux sudo prompt and choose **Start administrator session** in the elevated terminal. Always include the `ADMIN-` prefix when pairing. Only controllers paired in this session get elevated access. Stop the receiver to discard its trust and pair again next time. Remove stale `admin-` entries with `relay remove NAME`. Stopping Relay cannot undo commands or guarantee child processes have stopped.

### Network details

Anywhere publishes an endpoint identity and routing information through Iroh's public infrastructure. Connections may be blocked by network policy or service outages. No router configuration or inbound LAN firewall rule is required for Anywhere. Relay authenticates the controller separately with SPAKE2 and Noise. See [security and trust boundaries](SECURITY.md).

Local network on Windows requests permission to allow Relay on TCP 47821 from the local subnet for all network profiles, including Public Wi-Fi. The rule persists after exit. Check guest isolation and firewall policy if the controller cannot connect.

CLI equivalents are `relay receive --anywhere` and `relay pair` for Anywhere, or `relay receive` and `relay pair 192.168.1.8` for LAN. Add `--admin` to the receiver for an elevated session. Paste codes at the prompt to keep secrets out of shell history.

## Install Relay and optional OpenSSH

Close running Relay sessions before upgrading. OpenSSH remains a separate system component after you remove Relay.

- **Windows x64** — download just `relay.exe` and double-click it as your regular user. Choose **Install for me** to copy it to `%LOCALAPPDATA%\Programs\Relay` and update your user PATH, or **Run portable** to skip that copy. Use **Serve** to pair directly. OpenSSH is optional. Open a new terminal after installation.
- **macOS and Linux** — run `sh install.sh` from the extracted folder. The installer uses `~/.local/bin`. If this directory is outside your PATH, the installer prints the line to add to your shell profile.

Only for the optional SSH workflow, open **Set up SSH** and choose **Connect** on the controlling machine to check or install the SSH client. Choose **Serve and connect** on the receiving machine and confirm **Enable SSH** to allow remote sign-in. **Skip** leaves SSH unchanged. Return to this screen anytime with **relay → Set up SSH**. Noninteractive installs defer setup. For npm, use a foreground install to see the setup screen during installation.

| System | What happens when SSH is missing or stopped |
| --- | --- |
| Windows | The EXE embeds the [Microsoft OpenSSH 10.4 preview ZIP](https://github.com/PowerShell/Win32-OpenSSH/releases/tag/10.4.0.0p1-Preview). Setup verifies the ZIP before extracting it under Program Files. New servers use a manual-start sshd service and allow incoming TCP 22 from the local subnet on private networks. Existing services and firewall rules are preserved. Portable mode still requires administrator approval for machine-wide SSH setup. |
| macOS | Relay uses built-in OpenSSH and requests admin access to enable Remote Login. If macOS blocks this, use System Settings → General → Sharing → Remote Login and choose allowed users. |
| Linux | Relay uses apt, dnf, pacman or zypper. Automatic server startup requires systemd. On other distributions install OpenSSH with your system package manager. |

Enabling SSH can leave remote sign-in available after Relay exits. Review allowed users and firewall rules. Relay does not replace your SSH keys or configure router ports. Stopping the Relay receiver ends Relay access without disabling SSH.

### Windows setup diagnostics

If setup fails, the window stays open. Press **R** to retry, **L** to read the latest log entries, **Enter** to return to the menu or **Q** to quit. Returning after a failed user install continues in portable mode. Open `%LOCALAPPDATA%\Relay\logs\install.log` for timestamps, version, installation steps, failures and exit codes. The administrator helper also records setup steps in `%ProgramFiles%\Relay OpenSSH Setup.log`. Both logs rotate at approximately 1 MiB. Review paths and Windows error messages before sharing a log.

## Interactive menu

Run `relay` in a terminal. Use ↑ and ↓ to move, Enter to select and Esc to go back.

- **Advanced receiver → Auto until stopped → Start auto mode** skips individual approvals until Ctrl+C. Manual review is the default. Auto mode requires confirmation and grants **every client reaching this receiver full access as your user**.
- **Connect** lets you pair by IP and code, add a verified SSH destination, sign in on a Mac or Linux controller, open a shell or resume one. Press Ctrl+] in the attached terminal to detach without ending it.
- **Dashboard** shows local status. For remote status choose Connect, a device and Dashboard.

## Try it locally

From the repository root, use stable Rust to install Relay on each machine. Run the same build on both ends.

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

1. On the target open `relay`, select **Advanced receiver** and choose an approval mode as the SSH user. Make Relay available in that user's noninteractive PATH or use the Windows installer option below.
2. Verify the host fingerprint independently before accepting it in OpenSSH. Test `ssh office-ssh` using your SSH alias and exit. Across networks, use an existing VPN, routed address or SSH jump host.
3. Register the alias on the controller. For key-based access with an SSH agent, skip the login command.

```sh
relay add office --ssh office-ssh
relay login office
relay connect office
relay exec office -- whoami
relay logout office
```

### Sign in once from macOS or Linux

`relay login` lets OpenSSH prompt for credentials and share the authenticated connection across Relay CLI and MCP processes using the same state directory. Relay does not save your password. Sign in again after a disconnect or one hour without an active SSH channel. For unattended access after restart, use an SSH key and agent. Windows controllers require noninteractive SSH authentication.

For a Windows target with the per-user installer and cmd.exe as the SSH shell, use the following commands after registering `windows-pc`. This mode uses the executable under `%LOCALAPPDATA%\Programs\Relay` even if SSH cannot find `relay` on PATH.

```sh
relay login windows-pc --windows
relay exec windows-pc -- hostname.exe
relay exec windows-pc -- whoami.exe
```

The Windows option lasts for this connection. Repeat the same login command after it expires. Sign out before changing SSH destinations or bridge modes. `relay logout windows-pc` closes the shared connection including active channels. It leaves the receiver and its managed shells running. `relay remove windows-pc` also forgets the local profile. Revoke SSH credentials on the target to remove access.

Receiver approval is separate from sign-in. On a trusted machine, start `relay serve --auto` to skip individual approvals for all clients until Ctrl+C. Stop active work before restarting the receiver.

The examples below use `office` as the device name. Both `connect` and `doctor` probe the receiver.

### Find a device

Run `relay devices` to see each hostname, stable CLI alias, network, privilege level and last successful contact. Use `relay devices --json` for the original route map and additional `details`. Existing entries gain hostname and OS information on their next successful inspection. The original pairing date of older entries may be unknown.

`relay devices --probe` checks paired receivers concurrently for up to three seconds. Unknown means the check was inconclusive. SSH entries are never probed automatically. Use `relay doctor DEVICE --json` for the full inspection, including executable paths, desktop folder and visible launch settings. Use the exact alias in commands. Two machines can share a hostname.

## Files and scripts

Use `@desktop` to resolve the signed-in receiver account's desktop, including redirected folders. Use `--script FILE --lang NAME` with `powershell`, `bash`, `python` or `node`. Existing interpreter flags remain available.

```sh
relay run office --script ./check.ps1 --lang powershell
relay run office --upload --lang bash --script ./count.sh
relay push ./count.sh office:@desktop/count.sh
```

PowerShell reads the entire UTF-8 input before invoking a script block. Upload mode executes the file under the receiver's execution policy. If Windows blocks a file, review the reported policy and use a script permitted on that computer. Relay does not automatically retry. Foreground JSON results include `runtime_used`, `exit_code`, `stdout`, `stderr`, `truncated`, `error_code`, `timeout` and `timed_out`.

### Show a Windows console

On the Windows receiver choose **Allow visible windows** when starting Serve or add `--allow-visible` to `relay receive`. This is an explicit request for a local console, separate from terminal streaming.

```sh
relay run office --visible --bash ./count.sh
relay exec office --visible -- hostname.exe
```

For MCP set `visible` to `true` on `run_script` or `execute_command` with argv. A successful launch returns the console PID, session ID and window handle. The console stays open. The receipt confirms launch only. Use regular execution for captured output and exit status. Session 0, noninteractive desktops and console hosts without a verifiable visible window are unsupported. This option does not restrict what full account commands can launch.

### Other examples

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

## Restricted files and sandboxed computation

On Linux, `relay gate` accepts requests from a dedicated SSH account. Follow the [deployment guide](SECURITY.md) to configure the forced command and file root. The owner uses `relay grant` to select the directory, access level, approval policy and duration. Use `relay grants` to inspect active grants and `relay approvals` to review pending requests.

For a device named `limited` with a grant that includes `--wasm`, run a local WebAssembly module on the target with the following command.

```sh
relay sandbox limited ./module.wasm --value 42
```

The module must export `run(i32) -> i32` and have no imports. Relay limits execution to one million fuel units and 16 MiB of linear memory. Native shells and scripts require a trusted receiver.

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

## Dashboard and tmux

Run `relay dashboard office` for the registered device inventory, remote jobs, remote terminals, local owner grants and local approvals. Use Tab or arrow keys to navigate, d for details, r to refresh and q to quit. Administrative decisions use the separate owner CLI.

On a Linux receiver with tmux installed, `relay tmux list office` and `relay tmux capture office '%0'` inspect the default tmux server. Existing third-party panes support read-only snapshots because Relay cannot mediate input from their other clients. For interactive control, `relay tmux create office --name review` starts a new isolated tmux server inside a managed PTY. Use `relay attach office:review` and the normal session commands. Detach using Ctrl+] to keep the managed session active. Stopping the managed client also shuts down its private tmux server.

## One-way sync

```sh
relay sync ./app 'office:~/app' --dry-run
relay sync ./app 'office:~/app'
relay sync ./app 'office:~/app' --watch
```

The destination parent must exist. Use absolute destinations for local sync and grant-relative paths for restricted devices. Sync checks revisions before replacing previously synchronized files, refuses unrelated destination changes and never mirrors deletions. The first pass accepts identical files. Conflicts stop the run. Inspect both copies and reconcile manually before retrying. Each file commits independently. A failed pass can leave earlier files updated. Watch polls every two seconds after the previous pass finishes. For remote devices each metadata check opens a connection, so start with small projects.

Review the dry run for secrets. Common VCS, dependency and cache directories, .env variants, several credentials files and private key extensions are skipped. This heuristic cannot identify arbitrary credentials. Symlinks and special files stop the operation. Use trusted source and destination trees without concurrent path manipulation. File metadata is not mirrored. Restricted devices require durable grants for multi-request workflows.

## Discovery and fallback

Direct SSH remains the default. Optionally put a `catalog.json` map such as `{"builder":"dev@builder.example"}` in the Relay state directory of a trusted reachable receiver. Run `relay discover office` to retrieve it over authenticated SSH. Verify the advertised identity independently, enroll its host key, and register the chosen alias with `relay add`. Discovery never enrolls keys or modifies profiles.

```sh
relay route office --fallback my-jump
relay doctor office
relay route office --clear
```

Use an existing SSH config alias for the jump host, with its own verified key, StrictHostKeyChecking yes and BatchMode yes. It must reach the target and allow TCP forwarding to its SSH port. The primary alias must have a direct route configuration without ProxyCommand or ProxyJump. With fallback enabled, Relay checks TCP reachability first and uses OpenSSH ProxyJump only when the direct TCP path fails. It reports fallback on stderr. Authentication, host key failures and ambiguous command results never trigger an automatic retry. The target host key is still checked end to end. The jump host must be reachable from the controller.

## Preview a remote server locally

```sh
relay forward office 5173 --local-port 5173
```

Open http://127.0.0.1:5173 on the controller. Relay binds IPv4 loopback and uses OpenSSH direct TCP forwarding to target loopback for each connection. The SSH server must permit forwarding. Choose local port 0 for an available port. Ctrl+C closes the CLI listener. For `local`, choose a different local port. A successful bind does not prove the remote app is ready. Other local users may also access the listener.

## MCP integration

After pairing, select **Connect to AI agent (MCP)**. Choose Codex, Claude Code, Antigravity, Antigravity IDE, Command Code, Cursor or generic stdio. Select tools, enter the local workspace and review the changes. Saving writes one profile per client. Generic mode prints the client configuration for you to install. Restart the client to refresh its tool list.

The equivalent CLI flow uses the device alias from `relay devices`. The first setup command previews the change.

```sh
relay mcp status --json
relay mcp setup --client codex --device pc-192-168-1-8 --access coding
relay mcp setup --client codex --device pc-192-168-1-8 --access coding --apply
relay mcp check --profile agent-codex --device pc-192-168-1-8
```

Use `--workspace PATH` to change the default workspace from the current directory. Access defaults to `inspect`. The `coding` preset adds scripts, commands and common file tools. The `all` preset includes sessions and forwarding. Commands have the receiver account's full permissions.

Setup checks the generated server over stdio, discovers tools and inspects the approved target. This verifies the Relay server independently of whether your AI client has reloaded. Ask the agent to call `list_machines` and then `inspect_machine` to verify the client connection. Use `relay mcp status --probe` for an optional network check.

Generated profiles pin a specific pairing. After an administrator restart, pair again and explicitly select the new device. CLI replacements require `--replace --apply`. An existing MCP process rejects a changed profile until restarted. Use `relay mcp undo --client codex` to restore the last setup if both files are unchanged. Each backup can include other client secrets. Protect the Relay state directory. The setup editor expects standard JSON or Codex TOML. For custom client locations use generic mode.

### Manual profiles

Run `relay mcp` over stdio for local-only operation from the current workspace. To expose remote machines, register them first and create a profile in the controller's Relay state directory. Run `relay devices` once to create the private state directory, then create its `profiles` subdirectory. Use the appropriate path for the `coding` profile.

- macOS — `~/Library/Application Support/relay/profiles/coding.toml`
- Linux — `~/.config/relay/profiles/coding.toml` unless XDG_CONFIG_HOME is set
- Windows — `%APPDATA%\relay\profiles\coding.toml`

```toml
devices = ["office"]
workspace = "/absolute/path/to/project"
# Optional tool allowlist. Omit this key to expose all 28 tools.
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

## Operating limits

- Use `--json` for automation. Foreground output is collected in temporary files and returned at completion with 64 KiB per stream. Large outputs can exhaust temporary disk space. Use pull for binary data. Terminal output is untrusted.
- Foreground timeout defaults to 120 seconds and returns 124. Descendants may survive termination. Trusted receiver prompts have no deadline. Restricted approval requests expire after 60 seconds. Disconnected commands may finish without a retrievable result. Check effects before retrying.
- Search pages contain up to 100 paths. Pass the returned cursor with `--cursor`. Grep is a literal UTF-8 search up to 4 MiB per file. Cat reads up to 128 KiB. Transfers use 64 KiB chunks and a 1 MiB manifest frame limit with at most 3,000 entries.
- State lives under the platform config directory in `relay`, or a dedicated private directory set by RELAY_HOME. Use a short path for Unix sockets. The receiver and bridge need the same location. Audit metadata is appended to audit.jsonl without automatic rotation.
- Protocol 2 requires matching builds on controller and target. See [SECURITY.md](SECURITY.md) for access controls and deployment requirements.

## Release packages and tests

GitHub Actions produces a standalone binary, a platform-specific npm tarball, and SHA256SUMS for each passing native runner. Download the artifact for your OS and CPU. Verify the checksum before installing. On Unix, restore executable permissions with `chmod +x relay` if needed. Install the tarball with `npm install -g --foreground-scripts ./FILE.tgz`. Native previews are unsigned. The npm tarballs are not published to the registry. The npm launcher requires Node 18 or newer. The native CLI has no Node dependency.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
python3 tests/pair.py target/debug/relay
python3 tests/polish.py target/debug/relay
python3 tests/anywhere.py target/debug/relay  # opt-in, uses public Iroh services
RELAY_RELAY_ONLY=1 python3 tests/anywhere.py target/debug/relay  # disable direct paths
python3 tests/preview.py target/debug/relay
python3 tests/extensions.py target/debug/relay
python3 tests/dashboard.py target/debug/relay  # Unix
tests/isolation.sh  # Linux with Docker, disposable restricted SSH and tmux tests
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
