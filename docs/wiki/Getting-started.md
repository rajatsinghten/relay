# Getting started

[Download matching builds](https://github.com/rajatsinghten/relay/releases) for the two computers. Use **Anywhere** for a single code or **Local network** for a direct connection on the same subnet. OpenSSH is optional.

## Install Relay

Close running Relay sessions before upgrading. OpenSSH remains a separate system component after you remove Relay.

- **Windows x64** — download just `relay.exe` and double-click it as your regular user. Choose **Install for me** to copy it to `%LOCALAPPDATA%\Programs\Relay` and update your user PATH, or **Run portable** to skip that copy. Use **Serve** to pair directly. OpenSSH is optional. Open a new terminal after installation.
- **macOS and Linux** — run `sh install.sh` from the extracted folder. The installer uses `~/.local/bin`. If this directory is outside your PATH, the installer prints the line to add to your shell profile.

## Pair two computers

Use the same version on both computers. Neither pairing mode requires OpenSSH or a Windows login password.

1. On the receiving PC open **Relay → Serve → Standard user**. Select a network mode below. Keep the receiver window open.
2. On the controller open **Relay → Connect → Pair new PC**. Paste the complete code for Anywhere, or enter the LAN address followed by the short code for Local network. Relay verifies the connection, saves the device and offers **Open shell**.
3. To reconnect, start the same receiver mode and select the saved device under **Connect**. Use its name in CLI commands and MCP profiles. Existing LAN and SSH entries stay separate.

| Mode | What to share privately | Connection |
| --- | --- | --- |
| **Anywhere** | One 68-character code beginning with `R6-` | Uses Iroh public discovery and encrypted forwarding, attempts a direct path when available. Both computers need internet access. |
| **Local network** | Private IPv4 address and 10 digits | Direct TCP 47821 on your subnet. No public service. Pair again if the address changes. |

**Anyone with the code can take control of the receiving account.** Codes expire after five minutes, one use or five attempts. In the receiver window press **P** then Enter to replace a code, **R** then Enter to revoke all controllers for the active mode and stop, or **Ctrl+C** to stop. Standard pairings survive restarts. The standard local IPC endpoint also auto-approves while serving. Removing the controller alias alone does not revoke receiver trust.

### Administrator sessions

On the receiver choose **Serve → Administrator**, select the network, approve Windows UAC or the macOS/Linux sudo prompt and choose **Start administrator session** in the elevated terminal. Always include the `ADMIN-` prefix when pairing. Only controllers paired in this session get elevated access. Stop the receiver to discard its trust and pair again next time. Remove stale `admin-` entries with `relay remove NAME`. Stopping Relay cannot undo commands or guarantee child processes have stopped.

### Network details

Anywhere publishes an endpoint identity and routing information through Iroh's public infrastructure. Connections may be blocked by network policy or service outages. No router configuration or inbound LAN firewall rule is required for Anywhere. Relay authenticates the controller separately with SPAKE2 and Noise. See [security and trust boundaries](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md).

Local network on Windows requests permission to allow Relay on TCP 47821 from the local subnet for all network profiles, including Public Wi-Fi. The rule persists after exit. Check guest isolation and firewall policy if the controller cannot connect.

CLI equivalents are `relay receive --anywhere` and `relay pair` for Anywhere, or `relay receive` and `relay pair RECEIVER_IP` for LAN. Add `--admin` to the receiver for an elevated session. Paste codes at the prompt to keep secrets out of shell history.

## Interactive menu

Run `relay` in a terminal. Use ↑ and ↓ to move, Enter to select and Esc to go back.

- **Advanced receiver → Auto until stopped → Start auto mode** skips individual approvals until Ctrl+C. Manual review is the default. Auto mode requires confirmation and grants **every client reaching this receiver full access as your user**.
- **Connect** lets you pair by IP and code, add a verified SSH destination, sign in on a Mac or Linux controller, open a shell or resume one. Press Ctrl+] in the attached terminal to detach without ending it.
- **Dashboard** shows local status. For remote status choose Connect, a device and Dashboard.

### Find a device

Run `relay devices` to see each hostname, stable CLI alias, network, privilege level and last successful contact. Use `relay devices --json` for the original route map and additional `details`. Existing entries gain hostname and OS information on their next successful inspection. The original pairing date of older entries may be unknown.

`relay devices --probe` checks paired receivers concurrently for up to three seconds. Unknown means the check was inconclusive. SSH entries are never probed automatically. Use `relay doctor DEVICE --json` for the full inspection, including executable paths, desktop folder and visible launch settings. Use the exact alias in commands. Two machines can share a hostname.

[Back to the Relay wiki](Home.md)
