# Relay CLI reference

Most tasks start with the interactive menu (`relay`). Use the CLI when scripting, checking status, or working from another terminal.

Replace placeholders such as `DEVICE`, `JOB_ID`, `NAME`, and `PATH` with values from `relay devices`, `relay ps`, or `relay sessions`.

## Global options

Available on CLI subcommands:

- `--json` — emit machine-readable JSON.
- `--timeout <SECONDS>` — foreground command timeout from `1` to `86400` (default `120`).
- `-h`, `--help` — show help for Relay or a subcommand.
- `-V`, `--version` — show the Relay version.

## Pairing and devices

| Command | What it does |
| --- | --- |
| `relay receive [--admin] [--allow-visible]` | Accept Anywhere connections over Iroh until stopped. `--admin` starts an elevated session stored only in memory. `--allow-visible` permits explicit Windows console launches. |
| `relay serve [--auto] [--allow-visible]` | Start a local-only receiver for this computer (Unix socket or Windows named pipe). |
| `relay pair [CODE] [--name ALIAS]` | Pair with an Anywhere receiver using its one-time code. Omit `CODE` to paste it at a prompt. `--name` sets a friendly alias (admin pairings keep the `admin-` prefix). |
| `relay devices [--probe]` | List saved aliases and cached metadata. Add `--probe` to check reachability (up to 10 s per probe). |
| `relay rename DEVICE NAME` | Change a saved alias locally. The pairing stays intact; admin pairings keep `admin-`. Reconfigure MCP profiles and scripts that used the previous alias. |
| `relay remove NAME` | Forget a saved device and its key on this computer. Does not revoke trust on the receiver (press `R` then `Enter` in the receiver's Serve window to revoke all pairings). |
| `relay connect DEVICE` | Check the saved connection and return machine information. |
| `relay doctor DEVICE` | Inspect the receiver, desktop folder, and available runtimes. |
| `relay inspect DEVICE [--hardware]` | Show machine information, optionally including CPU, RAM, and disks. |

## Commands and scripts

| Command | What it does |
| --- | --- |
| `relay exec DEVICE [--cwd DIR] [--visible] -- PROGRAM [ARGS...]` | Run a program directly without a shell. |
| `relay exec DEVICE [--cwd DIR] --shell 'COMMAND'` | Run a command through the receiver's shell (PowerShell on Windows, `/bin/sh` on Unix). |
| `relay run DEVICE --script FILE --lang LANG [--upload] [--cwd DIR] [--visible] [-- ARGS...]` | Run a local script with `bash`, `powershell`, `python`, or `node`. Default mode is stdin; `--upload` sends a temporary file. |
| `relay run DEVICE --python|--node|--bash|--powershell FILE [--upload] [--cwd DIR] [--visible] [-- ARGS...]` | Shorthand interpreter flags for running a local script. |
| `relay run DEVICE --background [--cwd DIR] -- PROGRAM [ARGS...]` | Start a background job and return its ID. |
| `relay sandbox DEVICE MODULE [--value N]` | Run a local import-free WebAssembly module (up to 256 KiB) exporting `run(i32) -> i32`. Default `--value` is `0`. |

On Windows, `--visible` requires the receiver to be started with `--allow-visible` (or **Allow visible windows** in **Serve**). Visible execution returns a launch receipt rather than captured output or exit status, cannot be combined with `--upload`, and for `exec` requires `ARGV` after `--`.

## Files and sync

In remote path arguments, `~/` refers to the receiver's home folder and `@desktop/` refers to its desktop folder. Quote remote paths so your local shell does not expand them.

| Command | What it does |
| --- | --- |
| `relay ls DEVICE [PATH]` | List a remote directory (default `.`). |
| `relay find DEVICE PATTERN [--root DIR] [--modified FILTER] [--cursor N]` | Find remote filenames matching a glob pattern (for example `'*.py'`). `--modified` accepts `today`, `yesterday`, or `YYYY-MM-DD`. |
| `relay grep DEVICE PATTERN [--root DIR] [--modified FILTER] [--cursor N]` | Search UTF-8 files (up to 4 MiB) for literal text. |
| `relay stat DEVICE PATH` | Show file metadata and SHA-256 revision. |
| `relay cat DEVICE PATH` | Read a remote UTF-8 file up to 128 KiB. |
| `relay mkdir DEVICE PATH` | Create a directory under an existing parent. |
| `relay touch DEVICE PATH` | Create a new empty file. |
| `relay rm DEVICE PATH [--recursive]` | Remove a remote file or directory. |
| `relay mv DEVICE PATH TO` | Move a file or directory on the same device without overwriting. |
| `relay edit DEVICE PATH` | Pull a file into a temporary directory, open `$EDITOR`, and push it back if the remote revision still matches. |
| `relay patch DEVICE PATH --from DIFF --revision SHA256` | Apply a local unified diff if the remote revision still matches. |
| `relay push SOURCE DEVICE:PATH [--overwrite]` | Copy a local file or folder to the receiver. |
| `relay pull DEVICE:PATH DESTINATION [--overwrite]` | Copy a remote file or folder to this computer. |
| `relay sync SOURCE DEVICE:PATH [--dry-run] [--watch]` | One-way conflict-checked copy. Never mirrors deletions. |

## Jobs, terminals, and dashboard

| Command | What it does |
| --- | --- |
| `relay ps DEVICE` | List background jobs and their IDs. |
| `relay logs DEVICE JOB_ID [--follow] [--cursor N]` | Read job output; add `--follow` to wait for new output. |
| `relay stop DEVICE JOB_ID` | Request that a background job stop. |
| `relay sessions DEVICE` | List managed terminals on a device. |
| `relay session create DEVICE --name NAME [--shell EXEC] [--cwd DIR]` | Start a new managed shell. |
| `relay session send DEVICE ID --line TEXT` | Submit a line to an unpaused shell. |
| `relay session resume DEVICE ID` | Allow automated input again after manual takeover. |
| `relay session stop DEVICE ID` | Request that a managed shell stop. |
| `relay attach DEVICE:NAME [--cursor N]` | Join a shell by name or ID. Press **F10** (or **Fn+F10** on some Macs) or **Ctrl+]** to detach and leave it running; **Ctrl+G** resumes agent input; `exit` closes the shell. |
| `relay share --name NAME [--shell EXEC]` | Start a new managed shell in the current directory on a local receiver and attach to it. |
| `relay dashboard [DEVICE]` | Open the interactive dashboard for devices, jobs, and terminals (default `local`). Use **N** to rename and **X** or **Delete** to remove a saved device after confirmation. |
| `relay tmux list DEVICE` | List panes in the existing tmux server (Linux). |
| `relay tmux capture DEVICE PANE` | Read a snapshot of an existing tmux pane (Linux). |
| `relay tmux create DEVICE --name NAME [--cwd DIR]` | Create a managed session with a private tmux server (Linux). |

## Port forwarding

| Command | What it does |
| --- | --- |
| `relay forward DEVICE PORT [--local-port LOCAL]` | Expose a receiver loopback port on this computer's `127.0.0.1` (defaults to the same port). |

## Coding agents (MCP)

| Command | What it does |
| --- | --- |
| `relay mcp [--profile NAME]` | Run the MCP stdio server. Without `--profile`, exposes only `local`. |
| `relay mcp status [--probe]` | Inspect local client registrations, Relay profiles, and saved devices. Add `--probe` to check reachability. |
| `relay mcp setup --client CLIENT --device DEVICE [--workspace PATH] [--access inspect\|coding\|all] [--apply] [--replace]` | Preview an MCP binding. Add `--apply` to write and verify it, and `--replace` to update an existing Relay entry. |
| `relay mcp undo --client CLIENT` | Restore the previous client config and profile if neither has changed since setup. |
| `relay mcp check --profile PROFILE --device DEVICE` | Verify discovery fallback (for Antigravity profiles), MCP initialization, tool listing, and live inspection over stdio. |

Supported clients for `--client`: `codex`, `claude`, `antigravity`, `antigravity-ide`, `antigravity-legacy`, `antigravity-ide-legacy`, `commandcode`, `cursor`, and `generic`.

See [docs/MCP.md](MCP.md) for the full 29-tool reference, [Coding agents](wiki/Coding-agents.md) for setup guides, and [docs/npm.md](npm.md) for npm installation and troubleshooting.
