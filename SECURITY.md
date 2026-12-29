# Relay security and restricted deployment

## Choose the receiver first

**Anywhere (preview).** This mode uses Iroh's N0 discovery and relay infrastructure. Public endpoint IDs, routing information, traffic timing and network addresses may be observable. The opaque invitation includes the endpoint ID and a separate secret. Only the endpoint ID is used for discovery. The same SPAKE2 and Noise exchange as LAN pairing authenticates the connection inside QUIC. Protect the entire invitation. Anyone who obtains it can pair first. Using a public service introduces an availability dependency. The receiver uses a separate set of trusted keys for each network mode. Revoke in each mode separately. This integration has no independent security audit.

**Administrator sessions.** Elevated pairing grants unrestricted system privileges to every controller paired during that session, including commands launched by its agents. A local confirmation is required. The elevated receiver uses separate state, memory-only trust and a fresh Anywhere identity. It does not expose the ordinary local IPC endpoint. Closing it invalidates session credentials. It cannot reverse changes, revoke other access created by privileged commands or stop every detached child. Use standard access by default.

**IP and code pairing (preview).** Serve grants full-account access without individual approval. A ten-digit code authorizes one enrollment for five minutes with up to five attempts. SPAKE2 authenticates the pairing exchange and Noise NNpsk0 protects a fresh session for enrollment and each subsequent connection. A random per-device credential is stored in Relay’s state directory on both machines. Protect these files like SSH private keys. Never share them in diagnostics or sync them with a project. Anyone with the credential can act as that trusted device while serving. This new protocol integration has no independent security review. Use trusted networks and machines. Windows allows TCP 47821 for Relay from the local subnet across network profiles including Public. The firewall rule persists. To revoke all pairings, type R and Enter in the receiver. Stopping the receiver alone preserves trust. Removing an alias on the controller does not revoke a copied credential.

**Trusted account.** The ordinary `relay serve` plus `relay bridge --stdio` path permits arbitrary programs as the logged-in account. Interactive prompts are workflow controls. An unrestricted SSH key, local owner credentials, or arbitrary shell access can bypass those prompts. Never give an isolated agent access to these credentials. The login service and `--auto` approve full-account requests.

**Restricted account.** A Linux owner runs `relay gate` separately. A dedicated OpenSSH server forces the remote account to run only `relay restricted --owner UID`. The bridge connects to a different Unix socket. Both ends check the kernel's peer credentials. The owner authorizes a numeric OS UID, never a client-provided name. Every process with that UID shares its authority. Allocate one key and one dedicated account per independent identity. Never reuse a UID until its grant is revoked. Do not run an owner service as root.

The restricted protocol cannot launch shells, scripts, native programs, persistent jobs, terminal viewers, port forwards, hardware inspection, catalogs, or admin operations. Even with a folder grant, uploaded files are data. The optional pure WebAssembly tool is the only executable capability. The ordinary receiver remains separate and should not be exposed to restricted agents.

## Provision a dedicated Linux endpoint

Use a separate Linux host or VM when you cannot control every login path. Requires Linux with openat2, procfs, a local filesystem supporting descriptor-relative operations and atomic renames, OpenSSH, and distinct non-root accounts. macOS and Windows must use a Linux target for restricted hosting. The CLI refuses to start the gate there.

1. As administrator, create a dedicated unprivileged account named `relayguest` with /bin/sh, no password login, no writable home, no supplementary privileges, and no access through other SSH daemons, sudo, cron, or other login mechanisms. Confirm that the account can authenticate with public keys under the chosen distribution's account policy. Use a different non-root owner account with a private home.
2. Install the reviewed binary at /usr/local/bin/relay, owned by root with mode 0755. Make sure the guest cannot modify any ancestor, the system shell, system startup files, environment or SSH configuration. Put exactly one verified public key line in /etc/ssh/relayguest.keys, prefixed with `restrict `. Use root ownership and mode 0644. Keep the private key on the controller.
3. Copy [the dedicated configuration](deploy/sshd_config.restricted) to /etc/ssh/sshd_config.relay and replace OWNER_UID with the numeric **owner** UID. This is a standalone configuration for port 2222. Keep the existing SSH daemon separate. Deny the guest there. Limit network exposure with the host firewall. The example expects an existing Ed25519 host key.
4. Before starting the separate daemon, validate its effective configuration as administrator. Substitute the real owner UID for 19001. Refuse deployment if any check fails. Keep the template free of conditional exceptions and includes. Verify other system login paths separately. The checker only inspects this dedicated configuration.

```sh
sh deploy/check-sshd.sh /etc/ssh/sshd_config.relay 19001 &&
  /usr/sbin/sshd -f /etc/ssh/sshd_config.relay
```

5. As the owner, create an isolated project tree, then start the gate in a persistent terminal. Use another owner terminal for approvals.

```sh
mkdir -m 700 "$HOME/shared-project"
relay gate
```

6. In the owner terminal, substitute the numeric **guest** UID from `id -u relayguest` for 19002.

```sh
relay grant --uid 19002 --root "$HOME/shared-project" --access read --duration day
relay grants
relay approvals
relay approve REQUEST_UUID
relay deny REQUEST_UUID
relay revoke GRANT_UUID
```

7. On the controller, configure an SSH alias with the dedicated account, port, key, IdentitiesOnly yes, BatchMode yes and StrictHostKeyChecking yes. Verify the host fingerprint through a separate trusted channel and enroll it before connecting. The restricted server deliberately rejects arbitrary SSH commands including `relay --version`. Register it with `relay add limited --ssh YOUR_ALIAS`. Test `relay doctor limited` and `relay ls limited .`, approving each on the owner terminal. Verify shell, SFTP, PTY and forwarding denials with a disposable deployment before use.

## Grants and operating limits

- Defaults are read-only, ask each time and one request. `--duration once` is consumed on connection, including a failed request. `day` expires after 24 hours. `until-revoked` persists. Revoke a consumed or expired grant before issuing another for the UID.
- `--access read` permits capability inspection, listing, search, metadata, range reads, cat and single-file downloads. `folder` additionally permits single-file uploads, patches, moves, creation, deletion of files and empty directories, and incremental sync. No recursive delete or directory transfer. The restricted transfer limit is 16 MiB per file. Search is limited to 10,000 entries and 64 MiB of examined content. Use find to page through directory trees. Listing returns up to 100 names.
- `--approval ask` requires an explicit decision for every operation. `risky` prompts for all mutations and sandbox execution. `auto` allows the selected scope only. Use `relay approvals` to inspect paths, request digest and upload SHA-256 before approving. Confirm content separately if needed. Pending decisions expire after 60 seconds. Approvals are single-use and apply only to that exact request. A changed upload fails digest verification.
- `relay revoke` removes the authorization, invalidates pending approvals and prevents subsequent transfer chunks and commits after revocation. An in-flight syscall or buffered data cannot be recalled. Mutations serialize against revocation. The gate creates no persistent jobs. Remove the SSH key separately to block authentication. Owner state lives in the private Relay access directory. Protect this directory and its metadata audit log, gate.jsonl. No automatic log rotation.
- Use root-relative UTF-8 names and a dedicated owner-controlled tree. Keep the tree, all subdirectories and files owned by the receiver user and unwritable by group or others. The gate pins the root device/inode and uses openat2 with BENEATH, NO_SYMLINKS and NO_XDEV. It rejects links, non-regular files, cross-mount lookups, parent components and unsafe names. Do not allow other processes to move directories out of the root while it is shared.
- Never grant write access to a home directory, credentials, executable search paths, shell startup files, auto-run hooks, or code automatically executed by a trusted process. Treat changes as untrusted until reviewed. Use filesystem quotas and rate limits outside Relay. The gate limits simultaneous connections but does not defend against all local denial of service. No independent security audit has been performed.

## Compute sandbox

Explicitly add `--wasm` when creating a grant to allow bounded computation. Run `relay sandbox limited ./module.wasm --value 42` or MCP `run_sandbox` with device, local_path and value. The binary must export `run(i32) -> i32`. There are no WASI imports, filesystem handles, network APIs or environment access. Wasmi validates the binary and limits execution to one million fuel units, one linear memory up to 16 MiB, one table up to 4096 elements and a 256 KiB binary. These are interpreter limits, not an OS VM or a wall-time guarantee. Native shell execution in a folder grant remains disabled.

## Validation

On Linux, run `cargo build --locked` and `tests/isolation.sh`. The test runs a separate network-disabled disposable container with its own SSH daemon, accounts and keys. Never run gate-lab.sh directly on a host. Tests cover denied raw commands, forwarding, SFTP, read-only writes, approval outcomes, expiry, path swaps, hard links, payload changes, in-flight revocation, scoped sync and sandbox execution. The tmux test uses isolated sockets. For OpenSSH policy semantics see [sshd_config](https://man.openbsd.org/sshd_config). For Linux path resolution see [openat2](https://man7.org/linux/man-pages/man2/openat2.2.html).
