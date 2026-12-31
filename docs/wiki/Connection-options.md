# Connection options

Relay connects computers over **Anywhere** (powered by Iroh). Both computers need internet access — no SSH setup, router configuration, or inbound firewall rules are required.

## Install the same [release](https://github.com/rajatsinghten/relay/releases) on both computers

- **Windows x64** — download `relay.exe` and double-click it as your regular user. Choose **Install for me** to copy it to `%LOCALAPPDATA%\Programs\Relay` and update your user PATH, or **Run portable** to skip that copy. Open a new terminal after installation.
- **Apple silicon Mac or Linux x64** — extract `Relay-macOS-arm64.tar.gz` or `Relay-Linux-x64.tar.gz`, respectively. In a terminal, run `sh install.sh` from the extracted folder. The installer uses `~/.local/bin`.

## Pair two computers

On the computer you want to control, select **Serve → Standard user**. If Windows asks about visible desktop launches, leave them off unless you want Relay to open console windows on that PC.

On the other computer, choose **Connect → Pair new PC** and paste the 68-character `R6-` code shown on the receiver. Choose **Open shell** and run `whoami` to verify the account. Type `exit` to finish.

**Anyone with the code can take control of the receiving account.** Codes expire after five minutes, one use, or five attempts.

## Reconnect or stop access

Leave **Serve** open or start it again with the same user. Choose **Connect → your saved device** on the controller.

| What you need | What to do in the original Serve window |
| --- | --- |
| Replace an expired code or add a second computer | Press **P** then Enter. Existing pairings still work. |
| Stop receiving requests for now | Press **Ctrl+C**. Standard pairings are saved. |
| Revoke all pairings and stop | Press **R** then Enter. Each controller will need a new code. |

If Relay says it’s already running, return to the original window. **Forget device** on the controller only removes its saved entry. To revoke access, use **R** on the receiver.

## Find a saved device

Run `relay devices` in a terminal on the controller and use the exact alias in place of `DEVICE`.

- `relay devices --probe` checks paired receivers for up to three seconds.
- `relay doctor DEVICE --json` requests details such as the remote desktop folder and available programs.

## Administrator sessions

On the receiver choose **Serve → Administrator**, approve Windows UAC or the macOS/Linux sudo prompt, and choose **Start administrator session** in the elevated terminal. Always include the `ADMIN-` prefix when pairing. Only controllers paired in this session get elevated access. Stop the receiver to discard its trust and pair again next time. Remove stale `admin-` entries with `relay remove DEVICE`.

## Network details and CLI equivalents

Anywhere publishes an endpoint identity and routing information through Iroh's public infrastructure, attempts a direct path when available, and falls back to blind encrypted relays. Relay authenticates the controller separately with SPAKE2 and Noise. See [SECURITY.md](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md).

CLI equivalents are `relay receive` (add `--admin` for an elevated session) and `relay pair`. Paste codes at the prompt to keep secrets out of shell history.

[Back to the Relay wiki](Home.md)
