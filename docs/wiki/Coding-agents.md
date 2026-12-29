# Coding agents

Keep your coding agent on your usual computer. Relay uses the Model Context Protocol (MCP) to give it tools for working on another machine in the same chat.

## Connect your first agent

1. [Pair the computers](Getting-started.md) and keep **Serve** running on the other computer.
2. On the computer running your agent, open `relay` and choose **Connect → your saved device → Connect to AI agent (MCP)**.
3. Choose Codex, Claude Code, Antigravity, Antigravity IDE, Command Code or Cursor. For another client that supports MCP over standard input and output, choose **generic**.
4. Choose **Coding** for the example below. Enter the path to your **local** project folder. Press Enter to accept the displayed folder if it’s correct.
5. Review the device, tools and configuration changes. Choose **Save and verify**, copy the printed configuration into your client if you chose **generic**, then restart your agent so it loads the tools.

For a Windows receiver, try this in your agent chat.

> Use Relay to list my machines. Inspect the Windows PC, then run hostname.exe on it and show me the exact output. Don’t run it locally.

You should see the Windows computer name in the same chat. On macOS or Linux use `hostname` instead.

## Choose what the agent can do

| Access | Tools available |
| --- | --- |
| Inspect (default) | List and inspect the selected machine. |
| Coding | Also run commands and scripts, read and edit files, and transfer files. |
| All | All Relay tools, including background jobs, interactive terminals and port forwarding. |

**Coding and All can run commands with the receiving account’s permissions.** The workspace limits local transfers. It neither copies your project nor confines remote commands to a folder. [Send project files](Files-and-scripts.md) before testing local changes.

## If the agent can’t find the PC

Run these checks in a new terminal on the computer running the agent.

1. Run `relay devices --probe`. If the PC is missing, check [the connection](Connection-options.md) first. Use the exact saved alias wherever you see `DEVICE`.
2. Run `relay mcp status`. Check the client, profile, workspace and selected device. The menu configures one pairing per client. SSH destinations require a manual profile.
3. Ask the agent to call `list_machines` and `inspect_machine`. If the tools are missing, restart the client and check that its Relay server is enabled. If inspection works but `execute_command` is missing, repeat setup with **Coding**.
4. After pairing again, especially for a new administrator session, review and save the new device in setup and restart the agent. The old profile stays tied to the previous pairing.

## Optional Codex setup by command line

From your local project directory, preview the change first.

```sh
relay mcp setup --client codex --device DEVICE --access coding
```

If it looks right, save it and test Relay independently of the Codex app.

```sh
relay mcp setup --client codex --device DEVICE --access coding --apply
relay mcp check --profile agent-codex --device DEVICE
```

Use `--workspace PATH` to select another local folder. Replacing an existing setup requires `--replace --apply` after review. To undo the last setup, run `relay mcp undo --client codex` before editing either file. Keep backups private because they can contain other client secrets.

<details>
<summary>Advanced setup for SSH, multiple devices or custom client paths</summary>

Run `relay mcp` over stdio for local-only operation from the current workspace. To expose remote machines, register them first and create a profile in the controller's Relay state directory. Run `relay devices` once to create the private state directory, then create its `profiles` subdirectory. Use the appropriate path for the `coding` profile. Replace `DEVICE` with a registered alias and use an existing absolute local workspace. This example allows inspection only. Omitting `tools` allows all tools.

- macOS — `~/Library/Application Support/relay/profiles/coding.toml`
- Linux — `~/.config/relay/profiles/coding.toml` unless XDG_CONFIG_HOME is set
- Windows — `%APPDATA%\relay\profiles\coding.toml`

```toml
devices = ["DEVICE"]
workspace = "/absolute/path/to/project"
tools = ["list_machines", "inspect_machine"]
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

For multiple machines, list each alias in `devices`. This manual example follows the alias if it’s reassigned. Generated profiles also check that the pairing hasn’t changed. Use a separate profile for each agent. See the [tool definitions](https://github.com/rajatsinghten/relay/blob/main/src/mcp.rs) for the exact names and arguments.

</details>

[Terminals and jobs](Terminals-and-jobs.md) · [Wiki home](Home.md)
