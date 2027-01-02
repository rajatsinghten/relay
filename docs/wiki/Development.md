# Development

This page explains how Relay is put together in plain language, and how to build and test it.

## How Relay works (in plain English)

There are only two parts:

1. **The receiver** (runs when you pick **Serve** / `relay receive`). It listens for encrypted connections over Iroh, verifies paired devices, runs requested commands/file operations, and keeps track of running shells and jobs.
2. **The controller** (your CLI, the interactive `relay.` menu, or `relay mcp`). It opens an encrypted connection to a paired device, sends one JSON request, and prints or returns the response.

Your coding agent never connects to the remote machine directly. It talks to `relay mcp` on your own computer over standard input/output (stdio). `relay mcp` forwards each allowed tool call to the remote machine over the encrypted Iroh tunnel, and hands the output back to your agent.

### Connection and framing

- **Pairing:** The receiver generates a one-time `R6-` code containing its public Iroh endpoint ID and a random 16-byte secret. Both sides run **SPAKE2** using the code, exchange a fresh 32-byte device key, and save it in Relay's `0700` state folder.
- **Every request after pairing:** Iroh opens a QUIC / TLS 1.3 stream (direct peer-to-peer when possible, or through blind encrypted relays). Inside that stream, Relay runs **Noise (`NNpsk0_25519_ChaChaPoly_BLAKE2s`)** with the saved device key, checks the protocol version (`VERSION = 2`), and sends length-prefixed UTF-8 JSON frames (1 MiB frame limit, 64 KiB chunks for file transfers).
- **Same machine:** Commands targeting `local` (such as `relay share` or offline tests) talk directly to a Unix domain socket on macOS/Linux or a named pipe on Windows.

### Code map

| File | What it does |
| --- | --- |
| `src/main.rs` | CLI commands and startup |
| `src/menu.rs` | Interactive `relay.` TUI, spinner, prompts, error/end pages |
| `src/pair.rs` | Pairing codes, custom aliases, SPAKE2, Noise, key storage |
| `src/anywhere.rs` | Iroh endpoint setup and stream bridge |
| `src/admin.rs` | Local elevation (`sudo` / UAC) and memory-only admin trust |
| `src/transport.rs` | JSON protocol framing, local IPC, and request routing |
| `src/worker.rs`, `src/runtime.rs` | Running commands, scripts, and finding interpreters |
| `src/files.rs`, `src/sync.rs` | File reads, patches, transfers, and one-way sync |
| `src/jobs.rs`, `src/terminal.rs` | Background jobs, PTY sharing, writer leases, replay buffers |
| `src/forward.rs` | Loopback port forwarding |
| `src/extensions.rs` | Interactive Dashboard and Linux `tmux` support |
| `src/mcp.rs`, `src/onboarding.rs` | MCP server tools and agent config setup/undo |
| `src/inventory.rs` | Saved device metadata cache and `--probe` checks |
| `src/sandbox.rs` | Import-free WebAssembly runner (Wasmi) |
| `src/setup.rs` | Windows-only PowerShell helper and per-user installer |

## Build and test locally

Requires stable Rust and Python 3.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
python3 tests/preview.py target/debug/relay
python3 tests/extensions.py target/debug/relay
python3 tests/menu.py target/debug/relay
python3 tests/cli.py target/debug/relay       # macOS/Linux
python3 tests/dashboard.py target/debug/relay  # macOS/Linux
python3 tests/takeover.py target/debug/relay   # macOS/Linux
```

To test a local-only receiver without internet:

```sh
./target/debug/relay serve --auto              # terminal 1
./target/debug/relay doctor local              # terminal 2
./target/debug/relay exec local -- whoami      # terminal 2
```

Optional internet tests using public Iroh services:

```sh
python3 tests/anywhere.py target/debug/relay
python3 tests/polish.py target/debug/relay
RELAY_RELAY_ONLY=1 python3 tests/anywhere.py target/debug/relay
```

## Build release packages

Requires Node 18 or later (the native `relay` binary itself does not need Node):

```sh
cargo build --locked --release
node packages/npm/pack.mjs
node packages/npm/test.mjs
```

See [npm packaging](https://github.com/rajatsinghten/relay/blob/main/docs/npm.md) for the combined three-platform archive.

## Operating limits

- Foreground output is capped at 64 KiB per stream (use `pull` for binary files or large logs).
- Default command timeout is 120 seconds (exit code `124`).
- Search returns up to 100 paths per page; `grep` checks UTF-8 files up to 4 MiB; `cat` reads up to 128 KiB.
- State lives in Relay's private `0700` config folder (or `RELAY_HOME`). `audit.jsonl` records metadata only and does not auto-rotate.
- Both machines must run the same protocol version (`VERSION = 2`).

[Back to the Relay wiki](Home.md)
