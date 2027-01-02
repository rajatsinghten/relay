# Connection options

Relay connects computers over **Iroh**. Both computers need internet access — no SSH setup, router rules, or inbound firewall configuration are required.

## Pairing and aliases

- **Receiver:** open `relay`, choose **Serve**, select **Standard user** or **Administrator**, and copy the one-time code (`R6-...` or `ADMIN-R6-...`).
- **Controller:** open `relay`, choose **Connect → Pair new PC**, paste the code, and optionally enter an alias (letters, numbers, `.`, `_`, and `-`; cannot be `local`). Elevated pairings automatically keep the `admin-` prefix.
- **CLI equivalents:**

```sh
relay receive                 # receiver (add --admin for elevated mode)
relay pair --name windows-pc  # controller (prompts for the code)
relay devices --probe         # check which saved machines are online
relay doctor windows-pc       # inspect OS, desktop folder, and runtimes
```

While connecting, Relay displays a spinner with elapsed time. If a device is offline, unpaired, or revoked, you get a plain explanation and return straight to the menu.

## Controls in the Serve window

| Key | What it does |
| --- | --- |
| `P` + `Enter` | Generate a new one-time pairing code (existing pairings stay active) |
| `Ctrl+C` | Stop receiving immediately (standard pairings stay saved) |
| `R` + `Enter` | Revoke all pairings and stop |

## Manage saved devices

Open **Connect** or the **Devices** tab in **Dashboard**. Use the arrow keys to select a saved computer.

- **N** changes the alias on your computer. From the CLI, use `relay rename OLD NEW`. The pairing stays intact and administrator aliases keep their prefix. Update scripts and rerun agent setup for profiles using the old name.
- **X** or **Delete** opens a confirmation. Press **Esc** to cancel. Confirming removes the saved connection and key from this computer only. The CLI equivalent `relay remove DEVICE` removes it immediately.
- **Esc** goes back. The built-in local receiver cannot be renamed or removed.

If a probe says **unknown**, the quick check was inconclusive. Try `relay doctor DEVICE` before pairing again.
To revoke access on the receiver, press `R` then `Enter` in its Serve window.

## Administrator sessions

Choose **Serve → Administrator** on the receiver, approve the local `sudo` or UAC prompt, and confirm **Start administrator session** in the elevated terminal. Always paste the full `ADMIN-R6-` code when pairing. Admin trust lives only in memory — closing the receiver invalidates it, so you pair again next time.

[Back to the Relay wiki](Home.md)
