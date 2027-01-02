

<p align="center">
  <a href="https://github.com/rajatsinghten/relay/releases/download/v1.0.0-preview.10/Relay-Launch.mp4">
    <img src="assets/poster.png" width="840" alt="Watch the Relay launch video">
  </a>
</p>

<p align="center">
  <a href="https://github.com/rajatsinghten/relay/releases/download/v1.0.0-preview.10/Relay-Launch.mp4">Watch launch video (MP4, 40s)</a> ·
  <a href="https://github.com/rajatsinghten/relay/releases/tag/v1.0.0-preview.11">Download v1.0.0-preview.11</a> ·
  <a href="https://github.com/rajatsinghten/relay/wiki">Wiki</a> ·
  <a href="SECURITY.md">Security</a>
</p>

## What Relay does

Relay is a single native Rust binary for macOS (Apple silicon), Windows (x64), and Linux (x64) that acts as a lightweight remote execution layer for both your terminal and your coding agent.

Instead of copying your project, setting up SSH keys, configuring port forwarding, or signing into your coding agent on every machine, install Relay on both computers and pair them with a one-time code. Your agent stays on your main computer with all of its context; Relay forwards requests over an encrypted connection, runs them on the remote machine, and returns the output.

It is also useful when helping someone diagnose an issue on their computer — they run Relay, share a single-use code, and stop it when you are done.

## What you can do with it

- **Remote commands and scripts** — run programs, shell commands, or Python, Node, Bash, and PowerShell scripts on another machine (`relay exec`, `relay run`).
- **Files and sync** — list, search, read, edit, patch, transfer, and perform one-way conflict-checked directory sync (`relay ls`, `find`, `grep`, `cat`, `patch`, `push`, `pull`, `sync`).
- **Persistent jobs and shared shells** — start background jobs, stream logs, detach and reattach to interactive terminals, and inspect everything from the interactive dashboard (`relay ps`, `logs`, `attach`, `dashboard`).
- **Loopback port forwarding** — preview a server running on the remote machine from your local `127.0.0.1` (`relay forward`).
- **Coding agent integration (MCP)** — configure Codex, Claude Code, Antigravity, Antigravity IDE, Cursor, Command Code, or any generic stdio MCP client from the menu or CLI (`relay mcp setup`).
- **Sandboxed WebAssembly** — run import-free `.wasm` modules exporting `run(i32) -> i32` (`relay sandbox`).
- **Custom device aliases** — name paired machines during setup (for example `windows-pc`) or pass `--name` on `relay pair`.
- **Standard or Administrator mode** — choose standard user access by default, or an explicit elevated session that requires fresh pairing and stores trust only in memory.

## How connections work

Relay connects over Iroh (QUIC / TLS 1.3). Direct peer-to-peer paths are used when available, with encrypted blind relay fallback when networks block direct connections. No SSH server, router configuration, or inbound firewall rule is required.

Pairing uses a single-use code (valid for 5 minutes, up to 5 attempts) authenticated with SPAKE2. Every session afterward uses Noise (`NNpsk0_25519_ChaChaPoly_BLAKE2s`) with a per-device key stored locally in Relay's `0700` state directory. Stopping the receiver blocks new connections; pressing `R` then Enter in the Serve window revokes all pairings.

Same-machine operations use a local Unix socket (macOS/Linux) or Windows named pipe.

## Example workflow

You are building a desktop app on your Mac. Tests pass locally, but one fails on Windows. Keep working in the same agent chat:

> Run the export tests on my Windows PC and tell me why they fail.

Your agent calls Relay over local stdio MCP, Relay runs `python -m pytest tests/test_export.py` on the Windows PC, and the output comes back to the same chat:

> One test failed. The exporter tried to save `report-14:30.csv`. Windows does not allow a colon in a filename. Change the time format to `14-30` and I can rerun the test.

## Get started

With Node.js 18+ on a supported platform, install the preview on both computers.

```sh
npm install -g relay-terminal@preview
relay
```

For a standalone installation, use the downloads in step 1. If you used npm, continue at step 2.

1. [Download the latest release](https://github.com/rajatsinghten/relay/releases/tag/v1.0.0-preview.11) on both computers.
   - Windows x64: run `relay.exe`.
   - macOS arm64 / Linux x64: extract the archive and run `sh install.sh`.
2. On the receiving computer, run `relay`, choose **Serve**, select **Standard user** (or **Administrator**), and copy the one-time `R6-` code. On Windows, leave visible desktop launches off unless you need console windows on that PC.
3. On your computer, run `relay`, choose **Connect**, select **Pair new PC**, paste the code, and optionally enter an alias such as `windows-pc`.
4. Choose **Open shell** to work directly, **Check connection** to verify status and runtimes, **Dashboard** to inspect devices/jobs/terminals, or **Connect to AI agent (MCP)** to wire up your coding agent.

In a shell, press **F10** or **Ctrl+]** to go back to Relay and keep the shell running. Type `exit` to close it. In **Connect** or **Dashboard**, select a saved device and press **N** to rename it or **X** to review deletion.

[Agent setup](docs/wiki/Coding-agents.md) · [All MCP tools](docs/MCP.md) · [CLI reference](docs/CLI.md) · [npm troubleshooting](docs/npm.md)

## Security notes

**Keep pairing codes private.** Anyone who pairs can run commands with the permissions of the receiving account. This preview is unsigned and has not undergone an independent security audit. Use it on trusted machines and review [SECURITY.md](SECURITY.md) for details on trust boundaries, key storage, revocation, and metadata exposure.

## Documentation

[First-time guide](https://github.com/rajatsinghten/relay/wiki/Getting-started) · [Relay wiki](https://github.com/rajatsinghten/relay/wiki) · [Connection options](https://github.com/rajatsinghten/relay/wiki/Connection-options) · [Coding agents](https://github.com/rajatsinghten/relay/wiki/Coding-agents) · [Security](SECURITY.md)
