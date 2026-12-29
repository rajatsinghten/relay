# Development and testing

This page is for people changing Relay itself. To use a prebuilt app, follow [Getting started](Getting-started.md).

## Build and run a local check

Install stable Rust with Cargo. For the commands below, open a macOS or Linux terminal in the repository root. On Windows use `.\target\debug\relay.exe` for the debug executable.

In the first terminal, build Relay and start a receiver that asks before it runs anything.

```sh
cargo build --locked
./target/debug/relay serve
```

In a second terminal in the same directory, use the same binary. The special name `local` selects the receiver on this computer.

```sh
./target/debug/relay doctor local
./target/debug/relay exec local -- whoami
```

Approve each request with `yes` in the first terminal. Check the machine details and account name in the second. Press Ctrl+C in the first terminal to stop the receiver before running the tests.

## Run the checks

Start with formatting, linting and Rust tests. The Python integration tests use the debug build above. Use Python 3 and follow the platform notes in [the CI workflow](https://github.com/rajatsinghten/relay/blob/main/.github/workflows/ci.yml).

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
python3 tests/pair.py target/debug/relay
python3 tests/polish.py target/debug/relay
python3 tests/preview.py target/debug/relay
python3 tests/extensions.py target/debug/relay
python3 tests/menu.py target/debug/relay       # Unix
python3 tests/dashboard.py target/debug/relay  # Unix
tests/isolation.sh  # Linux with Docker, disposable restricted SSH and tmux tests
python3 tests/takeover.py target/debug/relay  # Unix
python3 tests/login.py target/debug/relay     # macOS/Linux, stub service manager
```

## Optional network tests

Run these separately if you want to exercise Anywhere using public Iroh services. The second run forces the relay path.

```sh
python3 tests/anywhere.py target/debug/relay  # opt-in, uses public Iroh services
RELAY_RELAY_ONLY=1 python3 tests/anywhere.py target/debug/relay  # disable direct paths
```

The opt-in SSH test requires a disposable POSIX receiver with Python 3 and a configured MCP profile named `coding` and a registered alias in place of `DEVICE`. It creates a temporary project, edits and serves an HTML file, reconnects, verifies a forwarded HTTP request, and removes the project.

```sh
python3 tests/remote.py target/debug/relay coding DEVICE
```

## Build release packages

Use Node 18 or later for the npm launcher. The native app runs without Node. For packaging requirements and platform-specific setup tests, follow the CI workflow linked above.

```sh
cargo build --locked --release
node packages/npm/pack.mjs
node packages/npm/test.mjs
```

Preview downloads are unsigned. Check the release checksums before installing. The platform-specific npm tarball can be installed with `npm install -g --foreground-scripts ./FILE.tgz`, replacing `FILE.tgz` with its path.

## Platform coverage

| Feature | Target scope |
| --- | --- |
| Trusted receiver, CLI, MCP, sync, compute sandbox | macOS, Windows and Linux native builds |
| Restricted SSH hosting | Linux with openat2 and procfs, dedicated identity required |
| Managed tmux and existing pane inspection | Linux with tmux installed |
| Terminal takeover and dashboard UI tests | macOS and Linux |
| Direct SSH, catalog and optional jump fallback | Tested from macOS to Linux |

## Operating limits

- Use `--json` for automation. Foreground output is collected in temporary files and returned at completion with 64 KiB per stream. Large outputs can exhaust temporary disk space. Use pull for binary data. Terminal output is untrusted.
- Foreground timeout defaults to 120 seconds and returns 124. Descendants may survive termination. Trusted receiver prompts have no deadline. Restricted approval requests expire after 60 seconds. Disconnected commands may finish without a retrievable result. Check effects before retrying.
- Search pages contain up to 100 paths. Pass the returned cursor with `--cursor`. Grep is a literal UTF-8 search up to 4 MiB per file. Cat reads up to 128 KiB. Transfers use 64 KiB chunks and a 1 MiB manifest frame limit with at most 3,000 entries.
- State lives under the platform config directory in `relay`, or a dedicated private directory set by RELAY_HOME. Use a short path for Unix sockets. The receiver and bridge need the same location. Audit metadata is appended to audit.jsonl without automatic rotation.
- Protocol 2 requires matching builds on controller and target. See [SECURITY.md](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md) for access controls and deployment requirements.

[Back to the Relay wiki](Home.md)
