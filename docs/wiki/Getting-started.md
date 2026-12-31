# Getting started

Let’s run one command on a Windows PC from a Mac. You’ll see the PC’s name appear in your Mac terminal. You can do this even if the computers are on different Wi-Fi networks.

This example uses a Windows x64 PC and an Apple silicon Mac with internet access. For Linux or reconnecting later, see [connection options](Connection-options.md).

## Download both apps first

Open [Relay releases](https://github.com/rajatsinghten/relay/releases) on each computer. Under **Assets** for the same preview, download **relay.exe** on Windows and **Relay-macOS-arm64.tar.gz** on the Mac. The pairing code lasts five minutes, so finish both downloads before you start.

## 1. Start on the Windows PC

1. Double-click `relay.exe` and choose **Install for me**. Use the arrow keys to move and Enter to select.
2. Choose **Serve → Standard user**.
3. At **Visible desktop launches**, choose **Off**. You’ll see the command output on your Mac.

A one-time code beginning with `R6-` appears. Leave this window open. Copy the whole code to your Mac privately. **Anyone who pairs can run commands as your Windows user.**

## 2. Connect from your Mac

1. Double-click the archive in Finder. Open Terminal, type `cd ` including the space, drag the extracted folder into Terminal and press Return.
2. Run `sh install.sh`. When Relay opens, choose **Connect → Pair new PC**.
3. Paste the whole code at the prompt and press Return.

If the code expires while you’re installing, type **P** and press Enter in the Windows Relay window to get a new one.

## 3. Check that it works

Choose **Open shell** on the Mac. At the remote prompt, type this command and press Return.

```powershell
hostname.exe
```

You should see the Windows PC’s name. You can compare it with **Settings → System → About → Device name** on Windows. Type `exit` to close the remote shell. Leave **Serve** running on Windows while you use Relay. Next time, start **Serve** with the same settings and choose the saved PC under **Connect** on the Mac.

## Try it with your coding agent

Run `relay` on the Mac. If Terminal can’t find it, use `~/.local/bin/relay`. Choose **Connect → your saved PC → Connect to AI agent (MCP)**. Select your agent, choose **Coding**, enter your local project folder and review **Save and verify**. Restart the agent and try this prompt.

> Use Relay to run hostname.exe on my Windows PC and show me the result.

[Agent setup and troubleshooting](Coding-agents.md) · [Other platforms, local networks and reconnecting](Connection-options.md) · [Wiki home](Home.md)
