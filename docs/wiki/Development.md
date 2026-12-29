# Development and testing

## Platform coverage

| Feature | Verified target scope |
| --- | --- |
| Trusted receiver, CLI, MCP, sync, compute sandbox | macOS, Windows and Linux native builds |
| Restricted SSH hosting | Linux with openat2 and procfs, dedicated identity required |
| Managed tmux and existing pane inspection | Linux with tmux installed |
| Terminal takeover and dashboard UI tests | macOS and Linux |
| Direct SSH, catalog and optional jump fallback | Tested from macOS to Linux |

## Try it locally

From the repository root, use stable Rust to install Relay on each machine. Run the same build on both ends.

```sh
cargo install --locked --path .
relay serve
```

Leave the receiver running. In another terminal run the following, approving each operation in the first terminal.

```sh
relay doctor local
relay exec local -- whoami
relay find local '*.rs' --root .
relay inspect local --hardware
```

The receiver uses its startup directory for relative paths. Use absolute target paths or `--cwd` for execution. The default receiver serializes approval prompts and waits for an explicit `yes`. Use `relay serve --auto` only in a trusted environment to approve all incoming requests concurrently. Stop it with Ctrl+C. The receiver must keep running for operations to continue after disconnect.

## Release packages and tests

GitHub Actions produces a standalone binary, a platform-specific npm tarball, and SHA256SUMS for each passing native runner. Download the artifact for your OS and CPU. Verify the checksum before installing. On Unix, restore executable permissions with `chmod +x relay` if needed. Install the tarball with `npm install -g --foreground-scripts ./FILE.tgz`. Native previews are unsigned. The npm tarballs are not published to the registry. The npm launcher requires Node 18 or newer. The native CLI has no Node dependency.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
python3 tests/pair.py target/debug/relay
python3 tests/polish.py target/debug/relay
python3 tests/anywhere.py target/debug/relay  # opt-in, uses public Iroh services
RELAY_RELAY_ONLY=1 python3 tests/anywhere.py target/debug/relay  # disable direct paths
python3 tests/preview.py target/debug/relay
python3 tests/extensions.py target/debug/relay
python3 tests/dashboard.py target/debug/relay  # Unix
tests/isolation.sh  # Linux with Docker, disposable restricted SSH and tmux tests
python3 tests/takeover.py target/debug/relay  # Unix
python3 tests/login.py target/debug/relay     # macOS/Linux, stub service manager
cargo build --locked --release
node packages/npm/pack.mjs
node packages/npm/test.mjs
```

The opt-in SSH test requires a disposable POSIX receiver with Python 3 and a configured MCP profile. It creates a temporary project, edits and serves an HTML file, reconnects, verifies a forwarded HTTP request, and removes the project.

```sh
python3 tests/remote.py target/debug/relay coding office
```

## Operating limits

- Use `--json` for automation. Foreground output is collected in temporary files and returned at completion with 64 KiB per stream. Large outputs can exhaust temporary disk space. Use pull for binary data. Terminal output is untrusted.
- Foreground timeout defaults to 120 seconds and returns 124. Descendants may survive termination. Trusted receiver prompts have no deadline. Restricted approval requests expire after 60 seconds. Disconnected commands may finish without a retrievable result. Check effects before retrying.
- Search pages contain up to 100 paths. Pass the returned cursor with `--cursor`. Grep is a literal UTF-8 search up to 4 MiB per file. Cat reads up to 128 KiB. Transfers use 64 KiB chunks and a 1 MiB manifest frame limit with at most 3,000 entries.
- State lives under the platform config directory in `relay`, or a dedicated private directory set by RELAY_HOME. Use a short path for Unix sockets. The receiver and bridge need the same location. Audit metadata is appended to audit.jsonl without automatic rotation.
- Protocol 2 requires matching builds on controller and target. See [SECURITY.md](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md) for access controls and deployment requirements.

[Back to the Relay wiki](Home.md)
