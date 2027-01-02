# Coding agents

Keep your agent and conversation on your computer. Relay gives the agent tools to run programs and work with files on a paired computer through the Model Context Protocol (MCP).

## Set up your first agent

1. [Pair the two computers](Getting-started.md). Leave **Serve** open on the computer that will run the commands.
2. On the computer running your agent, open `relay` and choose **Connect → your saved device → Connect to AI agent (MCP)**.
3. Choose your client. For the current Antigravity app, CLI or IDE, choose **antigravity**. For another client that supports MCP over standard input and output, choose **generic** and copy the generated server settings into your client.
4. Choose **Coding** for the example below. Confirm the **local** workspace folder. It limits uploads and downloads on your computer. Your project files stay local until you [transfer them](Files-and-scripts.md).
5. Review the device, workspace, tools and configuration path. Choose **Save and verify**, then restart the agent and open a new chat.

For a Windows receiver, try this prompt.

> Use Relay to call list_machines. Inspect my Windows PC and run hostname.exe there. Show the exact output without running any local command.

The answer should match the Windows PC’s device name. For a Linux or macOS receiver, use `hostname`.

| Access | What the agent can do |
| --- | --- |
| Inspect (default) | List and inspect the machine. |
| Coding | Also run commands and scripts, read and change files, and transfer files. |
| All | Also use background jobs, interactive terminals, port forwarding and the remaining [MCP tools](https://github.com/rajatsinghten/relay/blob/main/docs/MCP.md). |

**Coding and All can run commands with the receiver’s account privileges.** The workspace setting cannot confine a remote shell to a folder.

## Check Antigravity

Current versions share a global `~/.gemini/config/mcp_config.json`. Choose **antigravity** once. The **antigravity-ide** option also targets this file. Use a legacy preset only if your client explicitly shows the matching older path. See [Google’s MCP guide](https://antigravity.google/docs/mcp/).

1. In Antigravity open **MCP Servers**, or type `/mcp` in the interactive CLI. Check that **relay** is connected and lists tools. `agy mcp list` alone only shows registration.
2. If Relay reports an initialization error mentioning `server/discover`, update the Relay executable on the agent computer to preview.11 or newer. Check the binary path with `relay mcp status`, then fully restart the client. Earlier builds could close the connection before Antigravity initialized it.
3. If **relay** is disabled, enable it in the client. If tools are missing, check the selected preset and Antigravity’s `enabledTools` and `disabledTools`. Relay setup preserves these filters. Antigravity can still require your approval. [Headless runs](https://antigravity.google/docs/cli/headless/) may decline a tool that needs approval.
4. In a separate terminal, run `relay devices` and use the exact alias for `DEVICE`. If setup used **antigravity**, run `relay mcp check --profile agent-antigravity --device DEVICE`. This tests discovery, initialization, tool listing and inspection directly. A successful check verifies Relay independently of your client’s permission settings.

## Set up from the command line

From your local project folder, run `relay devices`. Replace `DEVICE` below with the exact alias. The first command previews the settings. Review the proposed changes before running the second command.

```sh
relay mcp setup --client antigravity --device DEVICE --access coding
relay mcp setup --client antigravity --device DEVICE --access coding --apply
relay mcp check --profile agent-antigravity --device DEVICE
```

For Codex, Claude Code, Command Code or Cursor, replace `antigravity` in both the client and profile names with `codex`, `claude`, `commandcode` or `cursor`. Add `--workspace PATH` to choose another local folder.

- **Device missing or renamed?** Run `relay mcp status --probe` and check the profile and device. Retry setup using the current alias after renaming or pairing again. For an administrator session, pair again each time the receiver restarts.
- **Device offline?** Start Serve and repeat the check. If the settings were saved, you can reconnect without reinstalling.
- **Existing binding?** Review the preview, then use `--replace --apply` to change it. Restart the client. To undo the last setup, use `relay mcp undo --client antigravity` before editing either file. Keep the setup backups private.

## Multiple devices in one profile

Generated profiles select one device per client. To list several devices, create `coding.toml` in the controller’s Relay profiles folder.

- macOS — `~/Library/Application Support/relay/profiles/`
- Windows — `%APPDATA%\relay\profiles\`
- Linux — `~/.config/relay/profiles/` unless you changed `XDG_CONFIG_HOME`

Use registered aliases and an existing absolute local workspace path.

```toml
devices = ["windows-pc", "linux-box"]
workspace = "/absolute/path/to/project"
tools = ["list_machines", "inspect_machine"]
```

Set your client’s MCP command to the installed Relay executable and its arguments to `["mcp", "--profile", "coding"]`. This example allows inspection only. Omitting `tools` allows every tool. Manual profiles without pairing bindings follow their aliases if reassigned, so review them before reusing an alias.

[Terminals and jobs](Terminals-and-jobs.md) · [Wiki home](Home.md)
