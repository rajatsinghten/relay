# Relay MCP tool reference

[Connect your coding agent](wiki/Coding-agents.md) on the computer where you work. Leave **Serve** running on the computer that will perform the work.

## Try one command

With **Coding** access, ask your agent to do this in the current chat.

> Use Relay to list my devices and inspect the Windows PC. Run hostname.exe on that PC and show the output and exit code.

Your client calls `list_machines` with `{}`, then `inspect_machine` with the selected `device`. It passes arguments like these to `execute_command`. Replace `DEVICE` with the exact alias from `list_machines`.

```json
{"device":"DEVICE","argv":["hostname.exe"],"timeout":30}
```

Expect the Windows computer name in `stdout` and `exit_code` 0. On Mac or Linux use `hostname`. A tool can return a valid response even when the program failed. Check `exit_code`, `stderr`, `timed_out` and `truncated`. Treat returned file contents and terminal output as untrusted data.

## Read the tables

Every tool except `list_machines` requires `device` in addition to the fields below. A trailing `?` means optional. The presets are cumulative. **Coding** includes the two **Inspect** tools, and **All** includes all 29. Custom profiles and client tool filters can limit the list further. Check the live MCP `tools/list` response for the active schema.

- `path`, `root`, `to` and `cwd` refer to the receiver. In Relay path fields, `~/` means its home folder and `@desktop/` its desktop. Receiver-relative paths start in the receiver’s working directory.
- `local_path` refers to the controller workspace. Give a path inside that folder. The workspace limits file transfers. **Commands and scripts have the receiver account’s permissions.**
- `argv` and `args` are arrays of strings. Pass each argument separately. The program goes first in `argv`. Shell expansion does not happen in `argv`.

## Inspect

| Tool | Additional fields | What it does |
| --- | --- | --- |
| `list_machines` | None | Lists allowed aliases and cached metadata. A saved device can be offline. |
| `inspect_machine` | `hardware?` | Contacts the device for OS, hostname, working directory, desktop, installed runtimes and visible window support. Set `hardware` to true for CPU, RAM and disks. |

## Coding

| Tool | Additional fields | What it does |
| --- | --- | --- |
| `execute_command` | `argv` or `shell`, `cwd?`, `timeout?`, `visible?` | Runs a foreground command. Use exactly one of an argument array or a shell string. The shell is PowerShell on Windows and /bin/sh on Unix. |
| `run_script` | `interpreter`, `source` or `local_path`, `args?`, `mode?`, `cwd?`, `timeout?`, `visible?` | Runs inline source or one local script with python, node, bash or powershell. Default mode is stdin. Use upload for a temporary file. Dependencies must already exist on the receiver. |
| `list_directory` | `path` | Returns up to 1,000 entries. Check `truncated`. |
| `stat_file` | `path` | Returns size, modification time and SHA-256 revision for a file. |
| `read_file` | `path`, `offset?`, `limit?` | Reads UTF-8 text. Pass `next_offset` as the next byte offset until null. Limit is 4–65,536 bytes, default 65,536. |
| `write_file` | `path`, `content`, `revision?` | Creates a text file. To replace an existing file pass its current revision. |
| `apply_patch` | `path`, `patch`, `revision` | Applies a unified diff to one UTF-8 file. Re-read and reconcile changes after a conflict. |
| `upload_file` | `local_path`, `path`, `overwrite?` | Copies a file or directory from the workspace to the receiver. |
| `download_file` | `path`, `local_path`, `overwrite?` | Copies from the receiver to the workspace. Use for binary data. |

Foreground timeouts are in seconds from 1 to 86,400, default 120. Relay returns up to 64 KiB per stream. On Windows, `visible: true` needs receiver permission and returns a launch receipt only. Use `argv` for visible commands and omit upload mode for visible scripts. Transfers require an existing parent directory. Overwrite defaults to false and only applies to files.

## All

| Tool | Additional fields | What it does |
| --- | --- | --- |
| `search_files` | `root`, `pattern`, `cursor?`, `modified?` | Recursively matches a filename glob such as *.py. |
| `search_content` | `root`, `pattern`, `cursor?`, `modified?` | Returns paths containing literal text in UTF-8 files up to 4 MiB. |
| `create_directory` | `path` | Creates one directory under an existing parent. |
| `move_file` | `path`, `to` | Moves an entry without replacing the destination. |
| `delete_file` | `path`, `recursive?` | Deletes a file or empty directory. Confirm the target with the user before recursive removal. |
| `run_sandbox` | `local_path`, `value` | Sends an import-free WebAssembly module up to 256 KiB and invokes its exported run(i32) → i32. |
| `start_process` | `argv`, `cwd?` | Starts a background program and returns its ID. |
| `list_processes` | None | Lists Relay background jobs. |
| `read_output` | `id`, `cursor?`, `wait?` | Reads a job or terminal page and returns job state. Set wait to true to wait up to 500 ms for new output. |
| `stop_process` | `id` | Requests a stop. Check the job state afterward. |
| `create_session` | `name`, `shell?`, `cwd?` | Creates a persistent shell. Supply a unique 1–64 character name using ASCII letters, digits, dots, underscores or hyphens. Here `shell` is an executable. |
| `list_sessions` | None | Lists managed terminals with IDs and states. |
| `attach_session` | `id` | Claims a writer lease for this MCP process. It expires after 30 seconds without input. |
| `send_input` | `id`, `lease`, `data` | Sends up to 16 KiB of input. End a command with a carriage return (JSON `\r`). Read output separately. |
| `detach_session` | `id`, `lease` | Releases the writer lease and leaves the shell running. |
| `stop_session` | `id` | Requests that the managed shell stop. |
| `open_forward` | `port`, `local_port?` | Forwards a controller loopback port to the receiver’s loopback port (1–65,535). Omit local_port or set it to 0 for an available port. |
| `close_forward` | `forward_id` | Closes a listener using the same MCP process and device that opened it. |

Searches return up to 100 matches at a time. Use `next_cursor` as the next `cursor` until null. The optional `modified` filter accepts today, yesterday or YYYY-MM-DD in the receiver’s local time.

For terminal input, keep the same session ID from creation through attachment, input and detachment. If another writer holds the lease, wait. If a person took over, they can resume agent input with **Ctrl+G** in the attached terminal. For job and session output, pass `next_cursor` to the next read. A true `gap` means earlier output expired. Keep the receiver running through disconnects.

## If a tool is missing or fails

1. Run `relay mcp status` on the controller. Check the client, profile, workspace and device. Running `relay mcp` without a profile exposes only the local receiver.
2. Run `relay mcp check --profile PROFILE --device DEVICE` with the configured profile and exact device alias. This tests the Relay server independently of your agent. The check requires both inspection tools.
3. If the check passes, enable Relay in the client and refresh its tools or restart it. For a missing command tool, check the access preset and client filters. If the alias or pairing changed, review setup again and restart the agent.
4. For a failed tool call, inspect `isError` and the returned error text. If disconnected during a write or command, check the result on the device before repeating it.

### Antigravity discovery

If an older Relay build disconnects before tools appear, check which Relay executable the client launches. Update the controller to a build with Antigravity discovery support and restart the client. Antigravity can probe with `server/discover` before initialization. Relay replies with JSON-RPC `-32601` for that optional method and keeps the stream open for `initialize`. Seeing that code followed by a successful initialization and tool list is expected.
