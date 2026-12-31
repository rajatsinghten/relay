# Technical implementation

Your coding agent stays on your computer. The other computer runs the requested program. Relay carries the tool request and returns the result over Iroh.

## Trace a test run from Mac to Windows

```text
Mac                                            Windows PC
Coding agent                                   Relay receiver
    │ MCP over local stdio                         │
    ▼                                              ▼
relay mcp --profile … ── Iroh + Noise ────────► Python + pytest
                      ◄── output and exit code ──┘
```

### 1. Pairing establishes trust

The Windows user starts **Serve**. On the Mac, **Pair new PC** uses the single-use `R6-` invitation over Iroh (SPAKE2 + Noise) to establish a shared 32-byte key. Relay saves a device alias and checks the connection with an inspection request. Subsequent connections authenticate with the saved key.

```sh
relay exec DEVICE --cwd 'C:\work\app' -- python -m pytest tests/test_export.py
```

### 2. Agent setup selects the device and tools

**Connect to AI agent (MCP)** creates a local profile and configures a supported client to launch Relay over stdio. The generated profile pins the selected pairing and allowed tool list.

### 3. Request execution

After authenticating over Iroh + Noise, both sides verify the protocol version (`VERSION = 2`) and exchange length-prefixed JSON frames.

| Request | What the caller receives |
| --- | --- |
| `execute_command` | Output and exit status from a program on the receiver. |
| `run_script` | Transfers the supplied script and runs it with a receiver-side interpreter. |
| `start_process` | A job ID. Use `read_output` to collect logs after reconnecting while the receiver stays running. |
| `create_session` | A managed terminal. Attach and acquire a writer lease before sending input. |
| Windows `visible: true` | A console launch receipt with a PID, session ID, and window handle. |

## How the computers connect

| Mode | Connection path |
| --- | --- |
| Anywhere (Iroh) | The invitation contains an Iroh endpoint ID and a separate 16-byte secret. Iroh uses public N0 discovery, attempts a direct path, and falls back to blind encrypted relays. |
| Same machine | Local processes communicate with the receiver through a Unix socket or Windows named pipe. |

Relay runs SPAKE2 during enrollment and `Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s` inside QUIC/TLS 1.3 for every session. Administrator sessions keep receiver credentials in memory and require new pairing after restart.

## Where to read the code

| Responsibility | Rust modules |
| --- | --- |
| Menu, agent configuration, and tool dispatch | [menu.rs](https://github.com/rajatsinghten/relay/blob/main/src/menu.rs) · [onboarding.rs](https://github.com/rajatsinghten/relay/blob/main/src/onboarding.rs) · [mcp.rs](https://github.com/rajatsinghten/relay/blob/main/src/mcp.rs) |
| Enrollment, Iroh connections, and elevation | [pair.rs](https://github.com/rajatsinghten/relay/blob/main/src/pair.rs) · [anywhere.rs](https://github.com/rajatsinghten/relay/blob/main/src/anywhere.rs) · [admin.rs](https://github.com/rajatsinghten/relay/blob/main/src/admin.rs) |
| Requests, process execution, and interpreter selection | [transport.rs](https://github.com/rajatsinghten/relay/blob/main/src/transport.rs) · [worker.rs](https://github.com/rajatsinghten/relay/blob/main/src/worker.rs) · [runtime.rs](https://github.com/rajatsinghten/relay/blob/main/src/runtime.rs) |
| Transfers, forwarding, and terminal state | [files.rs](https://github.com/rajatsinghten/relay/blob/main/src/files.rs) · [forward.rs](https://github.com/rajatsinghten/relay/blob/main/src/forward.rs) · [jobs.rs](https://github.com/rajatsinghten/relay/blob/main/src/jobs.rs) · [terminal.rs](https://github.com/rajatsinghten/relay/blob/main/src/terminal.rs) |

[Operating limits and tests](Development.md) · [Wiki home](Home.md)
