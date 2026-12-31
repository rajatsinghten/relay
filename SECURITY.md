# Relay security

Relay uses **Iroh Anywhere** as its sole remote transport (plus local IPC on the same computer via a Unix domain socket or Windows named pipe).

## Trust model

**Anywhere (Iroh, preview).** This mode uses Iroh's N0 discovery and blind relay infrastructure. Public endpoint IDs, routing information, traffic timing, ALPN (`relay-terminal/1`), and network addresses may be observable. Relay servers forward encrypted QUIC/TLS 1.3 packets without decrypting payloads.

The opaque invitation (`R6-` code, or `ADMIN-R6-` for elevated sessions) includes the public endpoint ID and a separate 16-byte random secret. Only the endpoint ID enters discovery. Inside QUIC, Relay runs SPAKE2 for enrollment and `Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s` for every session. Protect the entire invitation — anyone who obtains it first can pair. Using Iroh's public infrastructure introduces an availability dependency.

**Full-account access.** Serving grants full-account access without per-command prompts. A pairing code authorizes one enrollment for five minutes with up to five attempts. A random 32-byte per-device key is stored unencrypted in Relay’s `0700` state directory on both machines (`controller-<uuid>.key` and `trusted-<uuid>.key`). Protect these files like private keys. Never share them in diagnostics or sync them with a project. Anyone with either key file can act as that paired device while serving.

To revoke all pairings on the receiver, press **R** then **Enter** in the Serve window. Stopping the receiver alone preserves trust. Removing a device on the controller only deletes its local copy.

**Administrator sessions.** Elevated pairing grants unrestricted system privileges to every controller paired during that session, including commands launched by its agents. A local confirmation is required (via `sudo` on macOS/Linux or UAC on Windows). The elevated receiver uses separate state, memory-only trust, and a fresh Anywhere identity. It does not expose the ordinary local IPC endpoint. Closing it invalidates session credentials, but cannot reverse changes, revoke access created by privileged commands, or guarantee detached children have stopped. Use standard access by default.

**Local receiver (`relay serve`).** Used for same-machine IPC (`local` device, `relay share`, and local testing). Interactive prompts are workflow controls only — local processes with access to the state directory can reach the socket directly.

**No independent audit.** This pairing and Iroh integration has not undergone an independent security audit. Use only on trusted machines and protect pairing codes and state directories.

## Compute sandbox

Run `relay sandbox DEVICE ./module.wasm --value 42` or MCP `run_sandbox` with `device`, `local_path`, and `value` to execute a pure WebAssembly module exporting `run(i32) -> i32`. There are no WASI imports, filesystem handles, network APIs, or environment access. Wasmi validates the binary and limits execution to one million fuel units, one linear memory up to 16 MiB, one table up to 4096 elements, and a 256 KiB binary. These are interpreter limits, not an OS VM or a wall-time guarantee.
