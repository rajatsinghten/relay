# Connection options

For most people, **Anywhere** is the simplest way to connect. Choose **Local network** if both computers can reach each other directly on the same network and you want to avoid public services. Both modes work without SSH.

## Install the same [release](https://github.com/rajatsinghten/relay/releases) on both computers

- **Windows x64** — download just `relay.exe` and double-click it as your regular user. Choose **Install for me** to copy it to `%LOCALAPPDATA%\Programs\Relay` and update your user PATH, or **Run portable** to skip that copy. Use **Serve** to pair directly. OpenSSH is optional. Open a new terminal after installation.
- **Apple silicon Mac or Linux x64** — extract `Relay-macOS-arm64.tar.gz` or `Relay-Linux-x64.tar.gz`, respectively. In a terminal, run `sh install.sh` from the extracted folder. The installer uses `~/.local/bin`. If this directory is outside your PATH, the installer prints the line to add to your shell profile.

## Choose a connection

On the computer you want to control, select **Serve → Standard user** and choose a network mode. If Windows asks about visible desktop launches, leave them off unless you want Relay to open console windows on that PC. On the other computer, choose **Connect → Pair new PC**.

| Mode | What to share privately | Connection |
| --- | --- | --- |
| **Anywhere** | One 68-character code beginning with `R6-` | Uses Iroh public discovery and encrypted forwarding, attempts a direct path when available. Both computers need internet access. |
| **Local network** | Private IPv4 address and 10 digits | Direct TCP 47821 on your subnet. No public service. Pair again if the address changes. |

On the controller, paste an Anywhere code at the first prompt. For Local network, enter the displayed IP address first, then the code. Choose **Open shell** and run `whoami` to check which account you’re using. Type `exit` to finish.

**Anyone with the code can take control of the receiving account.** Codes expire after five minutes, one use or five attempts.

## Reconnect or stop access

For a standard pairing, leave **Serve** open or start it again with the same user and network mode. Choose **Connect → your saved device** on the controller. Pair again if the LAN address changes.

| What you need | What to do in the original Serve window |
| --- | --- |
| Replace an expired code or add a second computer | Press **P** then Enter. Existing pairings still work. |
| Stop receiving requests for now | Press **Ctrl+C**. Standard pairings are saved. |
| Revoke all pairings for this mode and stop | Press **R** then Enter. Each controller will need a new code. |

If Relay says it’s already running, return to the original window. **Forget device** on the controller only removes its saved entry. To revoke access, use **R** on the receiver.

## Find a saved device

Open a new terminal on the controller and run `relay devices`. Use the exact alias in place of `DEVICE` throughout these guides. Two computers can have the same hostname.

- `relay devices --probe` checks paired receivers for up to three seconds. **Unknown** means the check was inconclusive. SSH routes are skipped.
- `relay doctor DEVICE --json` requests details such as the remote desktop folder and available programs. If it fails, check that Serve is still open on the other computer with the same network mode.

## Administrator sessions

On the receiver choose **Serve → Administrator**, select the network, approve Windows UAC or the macOS/Linux sudo prompt and choose **Start administrator session** in the elevated terminal. Always include the `ADMIN-` prefix when pairing. Only controllers paired in this session get elevated access. Stop the receiver to discard its trust and pair again next time. Remove stale `admin-` entries with `relay remove DEVICE`. Stopping Relay cannot undo commands or guarantee child processes have stopped.

## Network details

Anywhere publishes an endpoint identity and routing information through Iroh's public infrastructure. Connections may be blocked by network policy or service outages. No router configuration or inbound LAN firewall rule is required for Anywhere. Relay authenticates the controller separately with SPAKE2 and Noise. See [security and trust boundaries](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md).

Local network on Windows requests permission to allow Relay on TCP 47821 from the local subnet for all network profiles, including Public Wi-Fi. The rule persists after exit. Check guest isolation and firewall policy if the controller cannot connect.

CLI equivalents are `relay receive --anywhere` and `relay pair` for Anywhere, or `relay receive` and `relay pair RECEIVER_IP` for LAN. Add `--admin` to the receiver for an elevated session. Paste codes at the prompt to keep secrets out of shell history.

## When does Relay ask for approval?

**Serve** automatically accepts requests from paired controllers and, in standard mode, local Relay clients. Use it only with computers you trust. To review each operation for local or SSH access, choose **Advanced receiver → Ask each time**. That receiver does not issue pairing codes. See [SSH and services](SSH-and-services.md).

## Upgrade an existing installation

Finish any active work and close running Relay sessions before upgrading. Install the same release on both machines. OpenSSH is a separate system component and stays installed if you remove Relay.

[Back to the Relay wiki](Home.md)
