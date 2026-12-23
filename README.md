# Relay

Run a command, move a project, or execute a local script on a trusted computer over SSH. Relay is a Rust CLI with a per-user receiver. It works locally over IPC and across reachable networks through your existing SSH configuration.

**Phase 0–2 developer preview.** Use only on accounts you control. Every accepted request has the receiver user's full privileges. SSH users with normal shell access can bypass Relay prompts. No sandbox, folder-only grants, agent identity isolation, or elevation controls are provided.

## Try it locally

Install current stable Rust. Build on each machine from the same commit.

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

The receiver uses its startup directory for relative paths. Use absolute target paths or `--cwd` for execution. The default receiver serializes requests and waits for an explicit `yes`. Use `relay serve --auto` only in a trusted environment to approve all incoming requests concurrently. Stop it with Ctrl+C. The receiver must keep running for operations to continue after disconnect.

## Connect another machine

1. Enable OpenSSH on the target. Make sure the native `relay` binary is available in the SSH user's **noninteractive** PATH. Run `relay serve` as that user in a separate target terminal.
2. Set up key authentication and verify the host fingerprint independently. Confirm `ssh office-ssh relay --version` works using your SSH alias. Relay requires a known host key and noninteractive authentication. An existing VPN, routed IP or SSH jump host can provide reachability across Wi-Fi networks.
3. On the controller, register the SSH alias and try a request.

```sh
relay add office --ssh office-ssh
relay devices
relay connect office
relay exec office -- whoami
relay exec office --json --timeout 30 -- python --version
relay exec office --shell 'echo hello'
relay remove office
```

Keep the alias registered for the examples below. Each invocation opens its own connection. In this preview `connect` and `doctor` both probe the receiver. Removing an alias forgets the profile on this computer. Revoke SSH credentials on the target to remove access.

## Files and scripts

Examples use POSIX shell quoting. Substitute Windows paths such as `'office:C:\Projects\report.csv'` when appropriate.

```sh
relay ls office '~/Documents'
relay find office '*.pdf' --root '~/Documents' --modified yesterday
relay grep office TODO --root '~/project'
relay stat office '~/project/main.py'
relay cat office '~/project/main.py'
relay push ./project 'office:~/project-copy'
relay run office --python ./report.py --cwd '~/project-copy'
relay run office --python ./report.py --upload -- arg1
relay pull 'office:~/project-copy/report.csv' ./report.csv
relay patch office '~/project/main.py' --from fix.diff --revision SHA256_FROM_STAT
```

Use `relay --help` and `relay <command> --help` for the complete interface, including mkdir, touch, mv, rm, and edit. Set EDITOR to a single executable for edit. Check revisions before writing. Concurrent filesystem changes can still race the revision check. Transfers stage and verify SHA-256 before committing. File replacement requires `--overwrite`. Directory destinations must be new. Metadata and executable bits are not transferred. Links and special files are unsupported.

Scripts require the interpreter on the target. Python uses python3 on Unix and python on Windows. Node, Bash and PowerShell have dedicated flags. Both modes verify bytes in temporary storage. Default execution feeds the script to interpreter stdin. With `--upload`, Relay runs a temporary file with the appropriate extension. For sibling imports, push the entire project and execute its entry point with `exec`. Shell mode uses /bin/sh or Windows PowerShell. Prefer argument vectors.

## Operating limits

- Use `--json` for automation. Output from commands is collected in temporary files and returned at completion with 64 KiB per stream. Large outputs can exhaust temporary disk space. Use pull for binary data. Terminal output is untrusted.
- Command timeout defaults to 120 seconds and returns 124. Descendants may survive termination. Approval and transport waits have no deadline. Disconnected commands may finish without a retrievable result. Check effects before retrying.
- Search pages contain up to 100 paths. Pass the returned cursor with `--cursor`. Grep is a literal UTF-8 search up to 4 MiB per file. Cat reads up to 128 KiB. Transfers use 64 KiB chunks and a 1 MiB manifest frame limit with at most 3,000 entries.
- State lives under the platform config directory in `relay`, or a dedicated private directory set by RELAY_HOME. Use a short path for Unix sockets. The receiver and bridge need the same location. Audit metadata is appended to audit.jsonl without automatic rotation.
- The PTY is a test prototype. Persistent interactive sessions, MCP, managed services, port forwarding, npm distribution, and enforced restricted access are future phases. See [DESIGN.md](DESIGN.md) for the roadmap.

## Development

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Tests use Python and temporary local receivers. Native CI covers Linux, macOS and Windows. For remote validation, use separate machines and verify hostname, stderr, nonzero exit codes, Unicode, a round-trip binary transfer, and a rejected unknown host key. Use a disposable target for disconnect tests.
