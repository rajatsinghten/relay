# Getting started

Let’s run one command on a Windows PC from a Mac. You’ll see the PC’s name appear in your Mac terminal. You can do this even if the computers are on different Wi-Fi networks.

You need internet access on both computers. You can skip SSH setup and agent configuration for this first test.

## 1. Start on the Windows PC

1. Open [Relay downloads](https://github.com/rajatsinghten/relay/releases) and download **relay.exe** from the latest preview’s **Assets**.
2. Double-click it and choose **Install for me**. Use the arrow keys to move and Enter to select.
3. Choose **Serve → Standard user → Anywhere**.
4. At **Visible desktop launches**, choose **Off**. You’ll see the command output on your Mac.

A one-time code beginning with `R6-` appears. Leave this window open. Copy the whole code to your Mac privately. **Anyone who pairs can run commands as your Windows user.**

## 2. Connect from your Mac

1. Download **Relay-macOS-arm64.tar.gz** from [the same release](https://github.com/rajatsinghten/relay/releases). This build is for Apple silicon.
2. Double-click the archive in Finder. Open Terminal, type `cd ` including the space, drag the extracted folder into Terminal and press Return.
3. Run `sh install.sh`. When Relay opens, choose **Connect → Pair new PC**.
4. Paste the whole code at the first prompt and press Return. With **Anywhere**, you don’t need an IP address.

If the code expires while you’re installing, type **P** and press Enter in the Windows Relay window to get a new one.

## 3. Check that it works

Choose **Open shell** on the Mac. At the remote prompt, type this command and press Return.

```powershell
hostname.exe
```

You should see the Windows PC’s name. You can compare it with **Settings → System → About → Device name** on Windows. Type `exit` to close the remote shell.

## Try it with your coding agent

Run `relay` on the Mac. If Terminal can’t find it, use `~/.local/bin/relay`. Choose **Connect → your saved PC → Connect to AI agent (MCP)**. Select your agent, choose **Coding**, enter your local project folder and review **Save and verify**. Restart the agent and try this prompt.

> Use Relay to run hostname.exe on my Windows PC and show me the result.

[Agent setup and troubleshooting](Coding-agents.md) · [Other platforms, local networks and reconnecting](Connection-options.md) · [Wiki home](https://github.com/rajatsinghten/relay/wiki)
