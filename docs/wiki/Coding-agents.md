# Coding agents

Keep your coding agent on your usual computer. Relay uses local stdio MCP so your agent can run commands, read or edit files, and check tests on another machine in the same chat.

## Set up an agent from the menu

1. Pair the two computers and keep **Serve** open on the remote machine.
2. On your computer, run `relay` and choose **Connect → your device → Connect to AI agent (MCP)**.
3. Pick your client: `codex`, `claude`, `antigravity`, `antigravity-legacy`, `antigravity-ide`, `commandcode`, `cursor`, or `generic`.
4. Pick a tool preset:
   - **Inspect** (default): list and inspect the device.
   - **Coding**: run commands and scripts, read/edit/patch files, upload and download files.
   - **All**: every tool, including background jobs, shared terminals, and port forwarding.
5. Confirm your **local** workspace folder (this limits local file transfers; it does not restrict remote commands).
6. Review the aligned **Confirm MCP setup** summary and select **Save and verify**.
7. Restart your agent so it loads the new tool list. If the remote machine is offline during setup, Relay still saves the config and tells you to run `relay mcp check` once it comes back online.

Try this prompt in your agent chat:

> Use Relay to list my machines, inspect the Windows PC, and run `hostname.exe` on it.

## Set up from the CLI

Preview first, then apply and verify:

```sh
relay mcp setup --client codex --device windows-pc --access coding
relay mcp setup --client codex --device windows-pc --access coding --apply
relay mcp check --profile agent-codex --device windows-pc
```

Useful extras:
- `--workspace PATH` selects a different local folder.
- `--replace --apply` replaces an existing Relay binding after review.
- `relay mcp status --probe` checks saved clients, profiles, and online status.
- `relay mcp undo --client codex` restores the previous config if neither file was changed afterward.

## Using multiple devices

Generated profiles bind one device per client. To expose several devices to one agent, create a TOML file inside Relay's `profiles/` folder (e.g. `~/.config/relay/profiles/coding.toml` on Linux, `~/Library/Application Support/relay/profiles/coding.toml` on macOS, or `%APPDATA%\relay\profiles\coding.toml` on Windows):

```toml
devices = ["windows-pc", "linux-box"]
workspace = "/absolute/path/to/project"
tools = ["list_machines", "inspect_machine", "execute_command", "run_script"]
```

Omit `tools` to allow all tools. Point your client's MCP config at `relay mcp --profile coding`.

[Terminals and jobs](Terminals-and-jobs.md) · [Wiki home](Home.md)
