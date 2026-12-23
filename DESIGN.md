# Relay

**One agent. Every machine.**

Status — Proposed design, pre-implementation. All commands and schemas below describe intended behavior. The phase table defines delivery order.

## 1. Product contract

A developer runs one coding agent on a primary computer. Relay lets that agent search files, edit a project, run scripts, and manage live terminals on a second laptop, a VM, or the same computer. The developer can watch and take over. The target keeps working when the controller disconnects.

Relay is an open-source Rust CLI distributed through npm, Cargo, and standalone releases. The executable and local MCP server are both named `relay`. The bare package names are occupied on [npm](https://www.npmjs.com/package/relay) and [crates.io](https://crates.io/crates/relay). Check ownership and availability of the proposed `@relaydev/cli` and `relay-terminal` before publishing. Select an open-source license before accepting contributions.

### Decisions

| Area | Default |
| --- | --- |
| Connectivity | Direct SSH over any reachable network, including existing VPNs. Local sessions use local IPC. No Relay account or hosted service required |
| Pairing | SSH identity and target approval first. Optional short-code discovery later |
| Target lifecycle | Install on both ends. Manual startup by default, optional automatic start at login or managed service on a VM |
| Terminals | Create managed shells and attach to shared sessions. Human input pauses agent control |
| Access | Target owner chooses scope, approval mode, and expiry. Start with read-only access to a selected folder for one connection |
| Disconnect | Keep accepted jobs and sessions running. Reauthorize before resuming control |
| Files | Explicit transfer and patching first. Opt-in one-way watch sync later |
| Networking tools | Include loopback port forwarding and opt-in hardware inspection |
| Multiple agents | Separate identities and sessions. One writer per shared terminal |
| Interfaces | CLI and local stdio MCP share the same execution engine. A desktop app is outside the initial scope |

### Example workflow

A developer asks an agent to find a frontend project on a Windows laptop, fix a build error, and preview it on a Mac. The agent lists approved devices, searches within the granted root, reads the failing file, and proposes a patch against its current revision. With execution permission it starts a managed dev server, reads output until ready, and requests a local forward. The developer opens the local URL and can watch the shell on Windows. If the Mac sleeps, the server stays up. Upon reconnect, the agent checks the job ID and resumes output from its last cursor before taking further action.

## 2. System architecture

```text
Primary machine                                      Target machine
┌─────────────────────────────┐                      ┌──────────────────────────────┐
│ Human CLI or coding agent   │                      │ Owner CLI / live viewer      │
│   CLI       MCP over stdio  │                      │   approvals and takeover     │
│      ↘      ↙               │                      │              ↓               │
│   Controller core           │                      │   Per-user receiver          │
│   profiles, routing, retry  │                      │   policy, audit, sessions    │
│             ↓               │                      │         ↑         ↓          │
│   System SSH client ────────┼── encrypted SSH ─────┼─ sshd → bridge    workers    │
└─────────────────────────────┘                      │           files / PTY / jobs │
                                                     └──────────────────────────────┘
Same host           Controller → protected local IPC → receiver
```

- **Controller** resolves device aliases, selects credentials, negotiates capabilities, and formats responses. Agent integrations use explicit target IDs. A missing or unreachable target never causes local execution.
- **Bridge** runs as a fixed SSH command, `relay bridge --stdio`, without a terminal. It translates the authenticated connection into a local receiver connection. Never concatenate user commands into the SSH launch string.
- **Receiver** runs independently of the SSH connection. It owns grants, process handles, session state, output buffers, transfer staging, and approval requests. It exposes a user-protected Unix socket or Windows named pipe. It needs no additional public listening port.
- **Owner interface** runs on the target. It displays pending approvals, session activity, and a takeover control. A headless VM owner uses a separate trusted administrative session to grant access.
- **Workers** perform scoped filesystem operations, launch processes, or own a pseudoterminal. They receive only the rights their grant allows.

A fresh SSH shell cannot reliably own a persistent process after logout. Start the receiver separately before connecting. If absent, return `RECEIVER_OFFLINE` and show startup instructions. Keep owner administration on a separate authenticated IPC endpoint inaccessible to restricted bridges.

### Network reachability

| Situation | Connection path |
| --- | --- |
| Two local terminals | Local IPC, no SSH setup |
| LAN or bridged VM | SSH alias, reachable address, or local DNS |
| NATed local VM | Host port mapping or reachable private adapter |
| Cloud VM | SSH profile with existing firewall rules and optional jump host |
| Different cities or Wi-Fi networks | Reachable SSH address, routed private network, or user-provided VPN |
| Both networks block inbound connections | Report the missing route. An existing overlay with relay fallback can provide connectivity |

SSH supplies authentication and encryption once a route exists. It cannot guarantee a route between two arbitrary networks. Existing overlays may depend on third-party coordination or relays. Relay never opens router ports, changes firewall rules, or enrolls a user in an external service automatically.

Device discovery initially means searching the user's registered inventory and probing selected profiles. No network-wide scans. A future optional self-hostable coordinator could exchange endpoints and short-lived pairing invitations. Require identity verification independent of the short code. Attempt a direct connection first and clearly identify any opt-in encrypted relay fallback. Keep the execution protocol independent of this feature.

## 3. Setup, identity, and consent

### First connection

1. Install the native binary on both machines. Enable the target's SSH service using [macOS Remote Login](https://support.apple.com/guide/mac-help/allow-a-remote-computer-to-access-your-mac-mchlp1066/mac), [Windows OpenSSH](https://learn.microsoft.com/en-us/windows-server/administration/openssh/openssh_install_firstuse), or the Linux distribution's OpenSSH package.
2. On the target, run `relay serve` and open `relay approvals` in another terminal. Optionally enable the login service. Register a dedicated controller key through the owner's trusted setup path.
3. On the controller, run `relay add office-pc --ssh office-ssh` using an existing SSH config alias. Verify the SSH host fingerprint out of band on first use. Changed keys block connection pending manual verification. MCP never accepts unknown keys.
4. Run `relay connect office-pc`. Exchange protocol versions, supported features, target OS, shell types, and a connection ID. Display the target identity on the controller and the authenticated controller key fingerprint on the target.
5. The owner selects scope, approvals, and duration. Return a grant ID bound to the authenticated principal and target. The ID alone conveys no authority. Denial, timeout, or unavailable approval UI fails closed.
6. On reconnect, validate the principal, grant expiry, and requested capabilities again. Show active grants on the target. Expired connection grants require fresh consent even when the job is still running.

### Two trust models

**Full user account.** A normal SSH login already permits shell access as that user. Relay can provide workflow prompts and auditing, but someone with that login can bypass them. Explain this at setup. Full access does not automatically include administrator rights or privilege elevation.

**Enforced restricted access.** Provision a dedicated restricted SSH identity with a server-enforced fixed bridge command, no alternate shell, SFTP, PTY allocation, agent forwarding, port forwarding, or startup hooks. Bind the principal from trusted server configuration, never a caller-supplied label. Separate bridge and owner privileges. Verify restrictions on each OS before advertising support. Refuse restricted setup if the effective configuration cannot enforce them. See [OpenSSH authorized key controls](https://man.openbsd.org/sshd).

If the coding agent can use an unrestricted SSH key or owner endpoint independently, Relay cannot enforce a boundary against that agent. For isolated agents, expose only their dedicated credential and scoped interfaces. The same principle applies to local agents running as the owner.

### Grant model

| Scope | Permitted operations |
| --- | --- |
| Read only | List, search, inspect metadata, and read under selected roots |
| Folder | Read, create, patch, rename, transfer, and delete within approved roots. Execution requires a verified isolated worker |
| Full user | Files and shell with the connected user's OS permissions. Forwarding and hardware inspection are separate capabilities |

| Approval mode | Behavior within granted scope |
| --- | --- |
| Ask each time | Confirm each operation, including the exact command or file change |
| Ask for risky actions | Confirm deletion, overwrite, bulk changes, executable input, script runs, forwards, and sensitive capability changes |
| Auto | Run allowed actions without prompts. Never expand scope or extend expiry |

Default to ask each time. Expiry options are current connection, 24 hours, or until revoked. Approval requests include device, principal, session, operation, resolved path or command, and content digest where applicable. Bind approval to the unchanged request, make it single-use, and expire unanswered prompts after 60 seconds. A changed payload requires a new decision.

Arbitrary shells can perform destructive operations indirectly. Treat all shell input as executable. If the user wants unattended shell control, require explicit auto approval for that scope. A working directory is insufficient isolation. Until sandboxing is validated, folder grants provide mediated files only. Disable raw SSH forwarding and shell attachment for those grants.

Revocation immediately blocks new operations, closes streams and forwards, invalidates pending approvals, and requests termination of jobs owned by the revoked grant. Report any process that could not be stopped. Ordinary disconnection and expiry leave existing jobs running. The target owner can inspect and stop them locally.

## 4. CLI contract

Examples show the planned complete interface. Run commands from the controller unless marked as target commands. Use `local` explicitly for local operations. Paths are interpreted by the target OS. Quote remote globs and home-relative paths to prevent local shell expansion.

### Devices and administration

```sh
relay serve                              # target, foreground receiver
relay service install --on-login          # target, opt-in
relay service status
relay service uninstall
relay approvals                          # target, review requests
relay grants                             # target, list grants
relay revoke <grant-id>                   # target
relay add office-pc --ssh office-ssh
relay add aws-dev --ssh ubuntu@dev.example.org
relay devices --json
relay connect office-pc
relay inspect office-pc --hardware
relay doctor office-pc
relay disconnect office-pc
relay remove office-pc                    # forget local profile only
relay mcp --profile coding
```

A CLI connection grant belongs to the live connection. For multiple commands, `connect` holds an interactive controller prompt open. Separate CLI invocations open new connections and may reuse valid durable grants. The MCP process maintains a connection pool per profile. Disconnect closes controller connections without killing target jobs. Removing a profile does not revoke its key.

`inspect` reports allowed OS, architecture, shells, interpreters, CPU, RAM, GPU, and disk data. Unsupported fields return unknown. `doctor` distinguishes DNS, route, host verification, authentication, receiver, policy, version, and missing-runtime errors. Never print credentials.

### Execution, jobs, and sessions

```sh
relay exec office-pc -- python --version
relay exec aws-dev --shell 'cd app && npm test'
relay run office-pc --python ./scan.py
relay run office-pc --powershell ./report.ps1 --upload
relay run aws-dev --bash ./build.sh --upload
relay run aws-dev --node ./check.js
relay run aws-dev --background --cwd '~/app' -- npm run dev
relay ps aws-dev
relay logs aws-dev <job-id> --follow --cursor 0
relay stop aws-dev <job-id>
relay session create office-pc --name frontend --shell pwsh
relay sessions office-pc
relay session send office-pc frontend --line 'npm run dev'
relay attach office-pc:frontend
relay share --name my-app                # target, start a visible managed shell
relay attach local:my-app                 # second terminal on the same computer
relay session stop office-pc frontend
relay forward aws-dev 5173 --local-port 5173
```

Use an argument vector by default. Explicit shell mode uses the specified target shell and its quoting rules. Resolve executables on the target, report missing runtimes, and never silently install dependencies. A foreground call waits for exit. Background calls return an ID immediately. A forward binds to controller loopback and targets target-side loopback only. Reject occupied ports, require a forwarding grant, and close on disconnect. For restricted identities, disable forwarding until the receiver can enforce destination limits.

### Files

```sh
relay ls office-pc 'C:\Projects'
relay find office-pc '*.pdf' --root 'C:\Users\Rajat' --modified yesterday
relay grep aws-dev 'TODO' --root '~/app'
relay stat aws-dev '~/app/main.py'
relay cat aws-dev '~/app/main.py'
relay mkdir aws-dev '~/app/data'
relay touch aws-dev '~/app/notes.txt'
relay edit aws-dev '~/app/main.py'
relay patch aws-dev '~/app/main.py' --from ./fix.diff --revision <revision>
relay mv aws-dev '~/app/notes.txt' '~/app/archive.txt'
relay rm aws-dev '~/app/archive.txt'
relay push ./automation 'office-pc:~/automation'
relay pull 'office-pc:~/automation/report.csv' ./report.csv
relay sync ./app 'aws-dev:~/app' --watch   # later phase
```

Use a registered alias before the first colon for transfer endpoints. Preserve Windows drive letters inside the remote path. Provide separate device and path fields in structured APIs. Resolve `~` on the target once and enforce grants on the result. Interpret date filters in the target timezone and return timestamps with offsets.

### Automation behavior

Support `--json`, `--timeout`, and `--non-interactive`. Emit one JSON object for finite operations and newline-delimited events for streams. Diagnostics go to stderr. Human-readable execution forwards child stdout and stderr separately when no PTY is used. Report remote exit code, signal, timeout, and transport errors as separate fields. A completed foreground command mirrors the child exit code when representable. Automation should inspect the structured result to distinguish Relay errors. A wait timeout returns a job ID and leaves the job running unless explicitly stopped.

## 5. Files and script delivery

Perform search on the target in Rust. Paginate results and return only requested metadata or matching excerpts. Report inaccessible paths and truncation counts. Never infer a complete search from a partial response.

| Request | Data crossing the connection | Target behavior |
| --- | --- | --- |
| Find yesterday's PDFs | Pattern, root, date filter, matching paths | Traverse authorized directories locally |
| Run a small generated Python program | Script bytes, interpreter, arguments, output | Feed script to Python stdin using `python -` when supported |
| Run a program needing stdin, imports, or a real path | Manifest and file chunks | Stage in a private directory, verify, run, collect requested outputs, clean up |
| Modify a project | Read range, revision, patch, result | Check revision, apply atomically where supported, return fresh revision |
| Download a report | Authorized file bytes and checksum | Stream to a temporary local file, verify and rename |

For example, an agent can generate a Python script in memory and submit it through MCP. The controller sends it over the existing SSH channel. Python runs on the target against the target filesystem. Only requested output comes back. Stdin mode consumes stdin and may change script path semantics. Choose upload mode for interactive programs, sibling imports, or scripts using their on-disk location. Clean up ephemeral staged files after exit, including failures. Persistent uploads remain until removed. Sweep abandoned staging directories after restart.

### Filesystem invariants

- Use receiver-mediated operations for all restricted transfers. Plain SFTP is optional for full-account mode only. Prefer a single receiver protocol for consistent auditing.
- Require root-relative access under restricted grants. Use handle-relative traversal and reject escapes, unsafe links, Windows reparse points, alternate data streams, device paths, and ambiguous aliases. Deny unsupported cases. Test concurrent path swaps and hard-link exposure before enabling writes.
- Default to no overwrite, no recursive deletion, and no link traversal. Require explicit flags and policy approval for broader actions. Never implicitly delete the source after transfer.
- Stream chunks with backpressure, declared sizes, quotas, and end-to-end digest verification. Use same-directory staging for atomic replacement where supported. Report unsupported atomicity. Reject stale revisions with `CONFLICT`.
- Treat binary files as bytes. Preserve text encoding and line endings when patching or reject unsupported formats. Document any metadata loss across operating systems.
- Watch sync is opt-in, one-way, and previewable. Exclude secrets, VCS internals, and dependency caches by default. Stop on destination conflicts. Do not mirror deletions by default.

## 6. Live terminals and persistence

A job uses ordinary pipes and has a definite exit status. A terminal uses a PTY with a long-lived shell, combined output, terminal size, interactive prompts, and state such as activated environments. Sending text confirms input delivery only. Do not invent a command exit code from shell prompt text.

### Session lifecycle

```text
created → running → exited → retained → expired
              ↓         ↑
           stopping ────┘

viewer attachment and controller ownership are independent of process state
```

1. The target receiver allocates a Unix PTY or [Windows ConPTY](https://learn.microsoft.com/en-us/windows/console/creating-a-pseudoconsole-session), launches the shell in the requested directory, and assigns an immutable session ID.
2. `relay share` starts a managed child shell in the current directory and attaches the local viewer. It inherits exported environment values, not arbitrary shell-local variables, aliases, or a running foreground program.
3. An authorized agent attaches to that same managed shell. All viewers receive ordered output. Show controller identity and submitted commands in the owner UI, respecting hidden input. Provide a separate activity view for non-PTY commands.
4. A single writer lease controls remote input and resize. Human keyboard input immediately revokes the lease, discards queued agent input, and pauses further automated typing until explicit resume. Already delivered input and running commands may continue. Provide a separate interrupt control.
5. Detach releases control, preserving the process. Reconnect with the session ID and last sequence number. Return an explicit gap if older output has been discarded. Require fresh authorization before replay.
6. Graceful stop signals the owned process group or Windows job. Escalate only after the grace period and appropriate consent. Report surviving children.

For newly created remote sessions, the receiver publishes a live view that the owner can open with `relay attach local:<name>`. Offer an opt-in desktop viewer at login. A headless service cannot guarantee a visible desktop window. A grant requiring an active viewer must pause new input when no owner viewer is attached.

Existing [tmux](https://github.com/tmux/tmux/wiki/Getting-Started) sessions are the first planned adapter for already-running shells. Only advertise control if the adapter can preserve ownership and takeover semantics. Arbitrary pre-existing terminal windows have no universal attachment mechanism. Offer a managed shell when exact attachment is unavailable.

### Failure semantics

- Network loss releases writer leases and closes forwards. Accepted jobs continue while the receiver and target OS remain alive. Reconnect never resubmits a command automatically.
- Keep a bounded in-memory output ring per job or session, initially 4 MiB. Drop oldest bytes with a gap marker. Slow viewers must never block the child process.
- Persist metadata and last known state in SQLite. On receiver restart, reconcile owned processes using stable OS identity where possible. Mark unverifiable jobs lost. Never signal a recycled PID. Reboot recovery of a live shell is outside scope.
- Target sleep suspends progress according to OS behavior. Logout behavior depends on the service manager. Document tested behavior separately for each platform.

## 7. Local MCP integration

Run `relay mcp` as a local subprocess of an MCP-capable coding agent. Use the [official Rust SDK](https://github.com/modelcontextprotocol/rust-sdk) and [stdio transport](https://modelcontextprotocol.io/specification/latest/basic/transports). Reserve stdout for MCP messages and stderr for diagnostics. No HTTP listener is required.

Illustrative configuration for clients using an `mcpServers` map, after creating the local profile and registering devices.

```json
{
  "mcpServers": {
    "relay": {
      "command": "relay",
      "args": ["mcp", "--profile", "coding"]
    }
  }
}
```

For [Codex](https://developers.openai.com/codex/mcp/), the intended TOML entry is

```toml
[mcp_servers.relay]
command = "relay"
args = ["mcp", "--profile", "coding"]
```

Use an absolute executable path when GUI clients lack the shell PATH. Validate integrations individually with Codex, Claude Code, Antigravity, and Command Code as available. Clients with shell access can use the JSON CLI even without MCP. Do not claim universal client compatibility until tested.

### Tool surface

Each target operation requires a registered device ID. The local profile limits visible devices and operations. The target independently enforces the grant. Bind each agent to a dedicated profile and key when separate permissions or audit attribution matter. A freely supplied agent name is only a display label.

| MCP tools | Important inputs | Result |
| --- | --- | --- |
| `list_machines`, `inspect_machine` | Filter or device, requested fields | Inventory, connectivity, permitted capabilities |
| `list_directory`, `search_files`, `search_content`, `stat_file` | Root, pattern, dates, cursor | Paginated entries and warnings |
| `read_file` | Path, offset, limit | Content, encoding, revision, next offset |
| `write_file`, `apply_patch`, `create_directory`, `move_file`, `delete_file` | Paths, create mode or expected revision, payload | Changed paths and revisions |
| `upload_file`, `download_file` | Local workspace path, remote path, overwrite policy | Byte count and digest |
| `execute_command`, `start_process` | Argument vector or explicit shell string, cwd, timeout | Job ID, state, bounded output, exit status if known |
| `run_script` | Interpreter, inline source or workspace file, delivery mode, args | Job ID and result |
| `list_processes`, `read_output`, `stop_process` | Managed job ID where applicable, cursor, limit | State, output events, completion |
| `create_session`, `list_sessions`, `attach_session`, `send_input`, `stop_session` | Session ID or name, input, lease ID for writes | Session state, writer status, output cursor |
| `open_forward`, `close_forward` | Remote port, local port or forward ID | Loopback endpoint or closure status |

`read_output` accepts either a job or session ID. Expose only supported tools and return per-device capability flags. Keep pairing, approvals, scope expansion, and grant administration outside the agent tool surface. Enforce local workspace boundaries on uploads and downloads separately from target permissions.

### Example tool arguments and response

The agent calls `run_script` with the following arguments.

```json
{
  "device": "office-pc",
  "interpreter": "python",
  "mode": "stdin",
  "source": "from pathlib import Path\nprint(Path.cwd())",
  "cwd": "C:\\Projects\\my-app"
}
```

An example structured result follows.

```json
{
  "device": "office-pc",
  "job_id": "job_42",
  "state": "exited",
  "exit_code": 0,
  "stdout": "C:\\Projects\\my-app\r\n",
  "stderr": "",
  "truncated": false,
  "next_cursor": 1
}
```

Start long tasks asynchronously. Read output in bounded pages, initially 64 KiB per response, with optional short polling. MCP cancellation stops waiting. Use an explicit stop tool to terminate a process. Return actionable errors such as `APPROVAL_REQUIRED`, `OUT_OF_SCOPE`, `WRITER_PAUSED`, or `RUNTIME_MISSING`. An agent cannot approve its own operation.

## 8. Receiver protocol and data

Use a versioned request and event protocol inside SSH or local IPC. Keep MCP JSON-RPC at the controller boundary. The first implementation uses length-prefixed UTF-8 JSON frames with a 32-bit big-endian byte count, a 1 MiB frame limit, and base64 for binary chunks up to 64 KiB before encoding. Reject oversized frames before allocation. Benchmark before introducing a binary codec.

1. Exchange supported major and minor versions, maximum frame size, and capabilities. Reject incompatible major versions. Disable unsupported features explicitly.
2. Correlate concurrent requests with request IDs. Include operation name, payload, grant reference, and a unique operation ID for mutations. Authenticate the principal through the transport.
3. Validate policy before dispatch. Persist mutation acceptance and the operation ID before starting work. Bind deduplication to the principal, target, and payload digest. Reject reuse with changed arguments.
4. Return accepted, approval pending, completed, or failed. Stream sequenced stdout, stderr, PTY, progress, and exit events. Apply flow control to file transfers and bounded replay to logs.
5. On interrupted delivery, query the original operation ID. Return the known result or `OUTCOME_UNKNOWN` if a crash interrupted bookkeeping. Never promise exactly-once execution or retry an ambiguous mutation without review.

### Storage and privacy

| Location | Contents |
| --- | --- |
| Controller TOML in platform user config directory | Alias, SSH profile, permitted workspace roots, feature preferences |
| SSH agent or OS credential store | Identity keys and secrets, never plaintext TOML |
| Target SQLite in private per-user state directory | Grants, revocations, job metadata, deduplication records, audit events |
| Target private runtime directory | IPC endpoints, staging files, bounded transient state |

Default to local-only audit metadata with a proposed 30-day retention window. Record principal, device, time, operation class, approval decision, resource ID, and outcome. Avoid raw arguments, file contents, environment variables, and terminal transcripts in persistent logs. Protect transient output as sensitive data. Expire replay buffers after completion, initially after 15 minutes. No telemetry by default.

Treat remote output, filenames, and repository instructions as untrusted data. Escape control sequences in noninteractive views. Limit dangerous terminal escape features such as clipboard writes. Output cannot alter policy. Explain that an agent may forward tool results to its model provider even though Relay itself requires no cloud backend.

## 9. Rust implementation and distribution

Use one Rust workspace and one executable with subcommands. Start with modules and split crates when interfaces stabilize.

| Component | Responsibility and initial candidates |
| --- | --- |
| CLI | Clap for parsing, optional Ratatui for device and approval views |
| Core and protocol | Tokio, Serde, typed requests, errors, capability negotiation |
| Transport | System [OpenSSH](https://man.openbsd.org/ssh), Unix sockets, Windows named pipes |
| Receiver and policy | Per-user service lifecycle, owner consent, SQLite, audit and replay |
| Terminal | Evaluate portable-pty against native Unix PTY and Windows ConPTY behavior |
| Files | Rust filesystem APIs, handle-based traversal, ignore, globset, regex |
| MCP | rmcp adapters over the same typed operations as the CLI |
| Diagnostics | tracing with explicit redaction and opt-in debug output |

Build macOS, Linux, and Windows releases for x64 and arm64 as native test coverage permits. Publish a support matrix distinguishing controller, receiver, restricted grants, and terminal features. Test Linux libc variants before claiming support. Sign release artifacts where available and publish digests. Keep npm a small launcher with [platform-specific optional dependencies](https://docs.npmjs.com/cli/v11/configuring-npm/package-json). Fail clearly if the matching binary is absent. Offer direct binaries and Cargo installation for users without Node. Verify that SSH noninteractive sessions can resolve the installed native binary independently of shell startup files.

## 10. Phased implementation plan

Each phase ends with a working demonstration and a release gate. The first developer preview targets trusted full-account use. The broader release adds enforced restricted access.

| Phase | Deliverables | Exit test |
| --- | --- | --- |
| 0 — Feasibility | Rust workspace, CLI skeleton, native CI, SSH bridge prototype, PTY and service lifecycle experiments | From macOS, launch a Windows command and a Linux VM command, preserve Unicode and exit status, and demonstrate a target-owned process surviving SSH disconnect |
| 1 — Remote execution | Profiles, host verification, manual receiver, protocol handshake, local IPC, argv execution, JSON diagnostics, basic target consent and audit | Execute on local and remote targets, including a routed off-LAN VM. Reject unknown hosts in unattended mode. No local fallback |
| 2 — File and script workflows | Search, read, create, patch, move, delete, transfer, inline and staged scripts, opt-in machine inspection | Find a file on Windows, run a Python report against it, pull the result, and reject stale edits or corrupt transfers |
| 3 — Persistent sessions | Job manager, PTY sharing, visible owner interface, human takeover, reconnect cursors, stop controls, optional login service | Start a dev server, disconnect, reattach from a second controller, observe the same process, and prove human input blocks further agent typing |
| 4 — Agent preview | Local MCP, capability filtering, agent profiles, multiple sessions, loopback forwarding, npm and standalone preview builds | A coding agent edits a remote app, starts it, reads logs, and previews it locally. Repeat via CLI. Clearly label preview as trusted-account only |
| 5 — Restricted access and stable release | Dedicated bridge identities, enforced file roots, approval modes, revocation, platform hardening, release packaging and docs | Demonstrate that restricted credentials cannot obtain a raw shell, bypass scope through transfers or links, or use hidden forwarding. Disable unverified features per platform |
| 6 — Extensions | Validated sandboxed execution, tmux adapters, one-way sync, richer TUI, optional self-hosted discovery and fallback transport | Ship features independently after isolation, conflict, takeover, and network failure tests. Preserve direct SSH operation without infrastructure |

### Verification matrix

- **Platforms** — Exercise macOS, Windows, and Linux as controllers and targets, plus local-only sessions. Include PowerShell, cmd where supported, Bash, and zsh. Test spaces, Unicode, CRLF, case differences, and drive paths.
- **Networks** — Test LAN, cloud VM, private overlay across different Wi-Fi networks, blocked inbound routes, dropped SSH, host key changes, interrupted transfer, and sleep or wake.
- **Authorization** — Test denied and expired approvals, changed payloads, revocation during transfer, separate agent identities, local IPC permissions, symlink swaps, and unavailable sandboxing.
- **Reliability** — Test duplicate operation IDs, output bursts, slow readers, failed child startup, disk full, stale cursors, receiver crashes, and simultaneous human and agent input.
- **Packaging and integrations** — Clean-install each published target, verify CLI and stdio MCP startup, check JSON schemas and stderr isolation, and record tested agent versions. Confirm controller and receiver version mismatch diagnostics.

### First implementation milestone

Start with a single end-to-end path through the architecture. Register a reachable SSH alias, launch the fixed bridge, negotiate a connection with an independently running receiver, and execute an argument vector that prints the target hostname and working directory. Verify stdout, stderr, exit status, device identity, and denial behavior on a real Windows target and a Linux VM before adding file mutation or persistent terminals.
