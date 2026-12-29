# Technical implementation

Relay runs the coding agent on one computer and the requested program on another. The agent keeps the conversation. Relay carries the tool request and returns the result.

## Trace a test run from Mac to Windows

Suppose your agent is running on a Mac and you ask it to run the export tests on a Windows PC. The example assumes the Windows PC already has Python, pytest and the project in `C:\work\app`. **Pairing does not copy your project or install dependencies.** If you edited files on the Mac, [transfer the changes](Files-and-scripts.md) before testing them.

```text
Mac                                            Windows PC
Coding agent                                   Relay receiver
    │ MCP over local stdio                         │
    ▼                                              ▼
relay mcp --profile … ── encrypted request ──► Python + pytest
                      ◄── output and exit code ──┘
```

### 1. Pairing establishes trust

The Windows user starts **Serve**. On the Mac, **Pair new PC** uses the invitation to establish a shared credential. Relay saves a device alias and checks the connection with an inspection request. The invitation is single-use. Subsequent connections authenticate with the saved credential.

Pairing alone does not register an MCP server with an agent. At this point the Mac can already run a command from the CLI. Replace `DEVICE` with the alias from `relay devices`.

```sh
relay exec DEVICE --cwd 'C:\work\app' -- python -m pytest tests/test_export.py
```

### 2. Agent setup selects the device and tools

**Connect to AI agent (MCP)** creates a local profile and, for a supported client, configures it to launch Relay over standard input and output. The **Coding** preset includes `execute_command`. The default **Inspect** preset only lists and inspects machines.

The generated profile records the selected pairing. Relay checks the binding and tool permissions before dispatch. If the pairing changes, the user must review the new binding and restart the client. The workspace setting limits local file transfers. It does not set the remote working directory or confine a shell to that folder.

### 3. The agent sends the command

The agent can use `list_machines` to find an allowed alias and `inspect_machine` to check the target and available runtimes. Here are example arguments for `execute_command` using that alias.

```json
{
  "device": "DEVICE",
  "cwd": "C:\\work\\app",
  "argv": ["python", "-m", "pytest", "tests/test_export.py"]
}
```

The CLI and MCP adapter both turn this into an execution request. The controller selects the transport from the saved route. After authentication, both ends check the protocol version. The receiver accepts the request and starts Python with the supplied arguments and working directory. The test file is read from Windows.

### 4. The receiver reports the result

For a foreground command, Relay waits for the process and returns `stdout`, `stderr`, `exit_code`, runtime and timeout information. The agent interprets that output and explains the failure in the original chat. A successful connection can still return a failing test.

| Request | What the caller receives |
| --- | --- |
| `execute_command` | Output and exit status from a program on the receiver. |
| `run_script` | Relay transfers the supplied script and runs it with a receiver-side interpreter. Other project files stay where they are. |
| `start_process` | A job ID. Use `read_output` to collect logs after reconnecting while the receiver stays running. |
| `create_session` | A managed terminal. Attach and acquire a writer lease before sending input. |
| Windows `visible: true` | A console launch receipt with a PID, session ID and window handle. Check completion separately. |

## How the computers connect

| Mode | Connection path |
| --- | --- |
| Anywhere | The invitation contains an Iroh endpoint ID and a separate secret. Iroh uses public discovery, attempts a direct path and can forward encrypted traffic through public relays. This mode depends on external services. |
| Local network | The controller connects directly to the receiver’s private IPv4 address on TCP 47821. Pairing uses the address and a short code. |
| SSH | OpenSSH authenticates the remote account and starts a bridge that connects to the receiver on that machine. This is an alternative to code pairing. |
| Same machine | Local processes communicate with the receiver through a Unix socket or Windows named pipe. |

For both code-pairing modes, Relay uses SPAKE2 during enrollment and Noise to protect the exchange. The receiver generates a per-device credential for later authenticated sessions. LAN and Anywhere keep separate trust records. Administrator sessions keep receiver credentials in memory and require new pairing after restart.

**Access follows the receiving account.** A paired controller can run commands without per-command approval. An MCP tool list cannot sandbox those commands. See [access controls and restricted Linux hosting](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md).

## Where to read the code

| Responsibility | Rust modules |
| --- | --- |
| Agent configuration and tool dispatch | [onboarding.rs](https://github.com/rajatsinghten/relay/blob/main/src/onboarding.rs) · [mcp.rs](https://github.com/rajatsinghten/relay/blob/main/src/mcp.rs) |
| Enrollment, internet connections and elevation | [pair.rs](https://github.com/rajatsinghten/relay/blob/main/src/pair.rs) · [anywhere.rs](https://github.com/rajatsinghten/relay/blob/main/src/anywhere.rs) · [admin.rs](https://github.com/rajatsinghten/relay/blob/main/src/admin.rs) |
| Requests, process execution and interpreter selection | [transport.rs](https://github.com/rajatsinghten/relay/blob/main/src/transport.rs) · [worker.rs](https://github.com/rajatsinghten/relay/blob/main/src/worker.rs) · [runtime.rs](https://github.com/rajatsinghten/relay/blob/main/src/runtime.rs) |
| Transfers and terminal state | [files.rs](https://github.com/rajatsinghten/relay/blob/main/src/files.rs) · [jobs.rs](https://github.com/rajatsinghten/relay/blob/main/src/jobs.rs) · [terminal.rs](https://github.com/rajatsinghten/relay/blob/main/src/terminal.rs) |

[Operating limits and tests](Development.md) · [Wiki home](https://github.com/rajatsinghten/relay/wiki)
