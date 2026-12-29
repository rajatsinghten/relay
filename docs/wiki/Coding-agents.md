# Coding agents

## Connect your agent

After pairing, select **Connect to AI agent (MCP)**. Choose Codex, Claude Code, Antigravity, Antigravity IDE, Command Code, Cursor or generic stdio. Select tools, enter the local workspace and review the changes. Saving writes one profile per client. Generic mode prints the client configuration for you to install. Restart the client to refresh its tool list.

Replace `DEVICE` with the alias shown by `relay devices`. The first setup command previews the change.

```sh
relay mcp status --json
relay mcp setup --client codex --device DEVICE --access coding
relay mcp setup --client codex --device DEVICE --access coding --apply
relay mcp check --profile agent-codex --device DEVICE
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

Start with `list_machines`, then `inspect_machine`. Use `start_process` and `read_output` for long-running commands. For an interactive shell, use `create_session`, `attach_session`, then `send_input` with the returned lease and a carriage return to submit a command. `detach_session` releases control. Use the same session ID throughout. Stop via `stop_session`. The complete tool definitions are in [src/mcp.rs](https://github.com/rajatsinghten/relay/blob/main/src/mcp.rs).

Use a separate profile per agent. Each MCP server owns its leases and forwards. Profiles filter devices and tools, and restrict explicit controller-side transfers to the workspace. They do **not** isolate the target filesystem, distinguish trusted OS users, or sandbox commands. Any tool with shell access can exercise the account's other privileges. Manual approval is per request, including MCP polls. A viewer is approved for its whole connection. Avoid granting access to untrusted agents. Shell output can include secrets or untrusted instructions.

[Back to the Relay wiki](Home.md)
