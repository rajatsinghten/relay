# Getting started

Let's connect a Mac to a Windows PC and run one command across networks. No SSH setup is required.

## 1. Install the same release on both computers

If both computers have Node.js 18 or later, run `npm install -g relay-terminal@preview` in each terminal. Check `relay --version` on both computers, then go to step 2.

For standalone apps, open [Relay releases](https://github.com/rajatsinghten/relay/releases) and download the matching build from the same version:

- **Windows x64** — `relay.exe` (double-click it and choose **Install for me** or **Run portable**)
- **macOS Apple silicon** — `Relay-macOS-arm64.tar.gz` (extract and run `sh install.sh`)
- **Linux x64** — `Relay-Linux-x64.tar.gz` (extract and run `sh install.sh`)

## 2. Start Serve on the remote computer

1. Run `relay` and choose **Serve**.
2. Choose **Standard user** (or **Administrator** if you explicitly need elevated access).
3. On Windows, choose **Off** for visible desktop launches unless you want console windows opening on that PC.
4. Copy the one-time `R6-` code privately and keep the window open.

Anyone with this code can run commands as that account. The code expires after 5 minutes, one use, or 5 failed attempts.

## 3. Connect from your computer

1. Run `relay` and choose **Connect**, then **Pair new PC**.
2. Paste the `R6-` code (extra spaces or newlines are stripped automatically).
3. Optionally enter a friendly **Device alias** such as `windows-pc`, or leave it blank for the default name.
4. Wait for the connecting spinner to verify the machine. You will see **Paired successfully** with its hostname and OS.

If the code expired, press `P` then `Enter` in the Serve window to print a fresh one.

## 4. Try it out

- Choose **Open shell** and run `hostname.exe` (or `hostname` on macOS/Linux). Type `exit` to close it, or press **F10** (sometimes **Fn+F10**) or **Ctrl+]** to detach and resume later.
- Choose **Check connection** to see online status, OS, and detected runtimes.
- Choose **Dashboard** to browse devices, background jobs, and terminals.
- Choose **Connect to AI agent (MCP)** to wire up your coding agent.

If the remote computer is offline, Relay shows a clear error screen with next steps and returns you to the menu instead of exiting.

[Connection options](Connection-options.md) · [Coding agents](Coding-agents.md) · [Wiki home](Home.md)
