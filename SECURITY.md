# Security

Relay connects two computers directly over **Iroh** (or locally on the same machine with a Unix socket or Windows named pipe).

## How security works

- **Encrypted transport:** Connections use Iroh over QUIC / TLS 1.3. When two computers can reach each other directly, traffic goes peer to peer. When networks block direct paths, Iroh's public relay servers forward the encrypted packets without being able to read them.
- **What relays can see:** Iroh's discovery and relay servers can see endpoint IDs, IP addresses, packet sizes, timing, and the protocol name (`relay-terminal/1`). They cannot see your commands, output, or files.
- **One-time pairing code:** When you choose **Serve**, Relay shows a single-use `R6-` code (valid for 5 minutes, up to 5 attempts). It contains the public endpoint ID plus a separate 16-byte random secret. Only the endpoint ID goes into discovery — the secret stays private and is checked with **SPAKE2**. Protect the code like a password; anyone who uses it first can pair.
- **Per-device keys:** After pairing, both computers save a random 32-byte key in Relay's private `0700` state folder (`controller-<uuid>.key` and `trusted-<uuid>.key`). Every connection after that uses **Noise (`NNpsk0_25519_ChaChaPoly_BLAKE2s`)** with fresh ephemeral keys. Treat these key files like SSH private keys. Do not copy or share them.

## Access levels and control

- **Standard mode:** Paired controllers can run commands with your normal user account permissions, with no prompt per command.
- **Administrator mode:** Requires local elevation (`sudo` on macOS/Linux, UAC on Windows) and a separate confirmation screen. Admin pairings use an `ADMIN-R6-` code, keep trust only in memory, and stop working as soon as you close the Serve window.
- **Stopping and revoking:** Press `Ctrl+C` in the Serve window to stop accepting connections right away (standard pairings stay saved on disk). Press `R` then `Enter` to revoke all saved pairings and stop. Removing a device on the controller only deletes the controller's copy.
- **Local receiver (`relay serve`):** Only for same-machine tools (`local`, `relay share`, and tests). Anyone running as your user account with access to the state folder can reach the local socket.

## Sandboxed WebAssembly

`relay sandbox DEVICE ./module.wasm --value 42` (or MCP `run_sandbox`) runs an import-free WebAssembly module exporting `run(i32) -> i32` inside Wasmi with no filesystem, network, or environment access. Limits are 1 million fuel units, 16 MiB memory, 4096 table elements, and 256 KiB binary size. These are interpreter limits, not a full OS VM.

## Security status

This integration has **not** had an independent security audit. Use Relay only on trusted machines and keep pairing codes and state directories private.
