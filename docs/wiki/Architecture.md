# Architecture and design decisions

Relay is a Rust CLI. The same executable can run as a controller, a receiver or a local MCP server. The controller is where your agent runs. The receiver is where the work happens.

## What happens when you ask for a Windows test

1. Your agent calls a tool on the local MCP server. Relay checks the tool, workspace and device binding. The CLI can start at the same request layer without MCP.
2. The controller looks up the device alias and opens an authenticated connection. It sends the requested operation, arguments, working directory and any requested files. The conversation stays with the agent.
3. The receiver runs the program with its own account, environment and installed tools. A relative path starts from the receiver’s working directory.
4. A foreground command returns output and an exit status. A background job returns an ID so another connection can collect logs later. A visible Windows launch returns a receipt for the window. Use foreground mode when you need proof that the tests passed.

## Why there are several connection modes

| Mode | Design choice | Trade-off |
| --- | --- | --- |
| Local network | Direct TCP on port 47821 keeps pairing independent of public services. | The receiver must be reachable at its private address. |
| Anywhere | Iroh uses a public endpoint identity for discovery and tries a direct connection. Encrypted forwarding is available when a direct path fails. | Discovery and forwarding rely on external infrastructure. Network addresses and timing can be observable. |
| SSH | OpenSSH handles authentication and host verification. A remote bridge reaches the receiver. | Both machines need working SSH configuration. |
| Same machine | A local socket or named pipe connects processes. | Both processes must use the same Relay state directory. |

## Why device names are separate from trust

A hostname helps a person recognize a machine. Two PCs can have the same name. Pairing uses SPAKE2 and Noise to authenticate the exchange and establish a saved credential. The Anywhere invitation combines the endpoint ID with a separate secret. Only the ID is used for discovery.

LAN and Anywhere keep separate trust records. Administrator sessions use fresh, in-memory trust and require a new pairing. Generated MCP profiles pin the selected pairing so an agent cannot silently follow a changed alias. A user must approve the replacement and restart the client.

MCP tool selection limits what Relay exposes to the client. A command can still use the whole receiving account. See the [security guide](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md) for restricted access and revocation.

## Why the receiver owns the terminal

Keeping the shell and its output on the receiver lets the controller disconnect and reattach. A single writer lease prevents two agents from typing at once. Local input pauses automated typing. Restarting the receiver loses live process handles, even when job metadata survives.

## Implementation map

| Responsibility | Source |
| --- | --- |
| CLI, menu and saved devices | [main.rs](https://github.com/rajatsinghten/relay/blob/main/src/main.rs), [menu.rs](https://github.com/rajatsinghten/relay/blob/main/src/menu.rs), [inventory.rs](https://github.com/rajatsinghten/relay/blob/main/src/inventory.rs) |
| Pairing, routing and elevation | [pair.rs](https://github.com/rajatsinghten/relay/blob/main/src/pair.rs), [anywhere.rs](https://github.com/rajatsinghten/relay/blob/main/src/anywhere.rs), [admin.rs](https://github.com/rajatsinghten/relay/blob/main/src/admin.rs) |
| Protocol, runtime selection and execution | [transport.rs](https://github.com/rajatsinghten/relay/blob/main/src/transport.rs), [runtime.rs](https://github.com/rajatsinghten/relay/blob/main/src/runtime.rs), [worker.rs](https://github.com/rajatsinghten/relay/blob/main/src/worker.rs) |
| Client setup and MCP calls | [onboarding.rs](https://github.com/rajatsinghten/relay/blob/main/src/onboarding.rs), [mcp.rs](https://github.com/rajatsinghten/relay/blob/main/src/mcp.rs) |
| Files and persistent processes | [files.rs](https://github.com/rajatsinghten/relay/blob/main/src/files.rs), [sync.rs](https://github.com/rajatsinghten/relay/blob/main/src/sync.rs), [jobs.rs](https://github.com/rajatsinghten/relay/blob/main/src/jobs.rs), [terminal.rs](https://github.com/rajatsinghten/relay/blob/main/src/terminal.rs) |

The [original design document](https://github.com/rajatsinghten/relay/blob/main/DESIGN.md) records early proposals. This page describes the shipped implementation.

## Restricted files and sandboxed computation

On Linux, `relay gate` accepts requests from a dedicated SSH account. Follow the [deployment guide](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md) to configure the forced command and file root. The owner uses `relay grant` to select the directory, access level, approval policy and duration. Use `relay grants` to inspect active grants and `relay approvals` to review pending requests.

For a device named `limited` with a grant that includes `--wasm`, run a local WebAssembly module on the target with the following command.

```sh
relay sandbox limited ./module.wasm --value 42
```

The module must export `run(i32) -> i32` and have no imports. Relay limits execution to one million fuel units and 16 MiB of linear memory. Native shells and scripts require a trusted receiver.

## Operating limits

- Use `--json` for automation. Foreground output is collected in temporary files and returned at completion with 64 KiB per stream. Large outputs can exhaust temporary disk space. Use pull for binary data. Terminal output is untrusted.
- Foreground timeout defaults to 120 seconds and returns 124. Descendants may survive termination. Trusted receiver prompts have no deadline. Restricted approval requests expire after 60 seconds. Disconnected commands may finish without a retrievable result. Check effects before retrying.
- Search pages contain up to 100 paths. Pass the returned cursor with `--cursor`. Grep is a literal UTF-8 search up to 4 MiB per file. Cat reads up to 128 KiB. Transfers use 64 KiB chunks and a 1 MiB manifest frame limit with at most 3,000 entries.
- State lives under the platform config directory in `relay`, or a dedicated private directory set by RELAY_HOME. Use a short path for Unix sockets. The receiver and bridge need the same location. Audit metadata is appended to audit.jsonl without automatic rotation.
- Protocol 2 requires matching builds on controller and target. See [SECURITY.md](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md) for access controls and deployment requirements.

[Back to the Relay wiki](Home.md)
