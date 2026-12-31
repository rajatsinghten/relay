<p align="center">
  <img src="assets/relay.png" width="96" height="96" alt="Relay icon" style="display: block; margin: 0 auto;">
</p>

# Relay

Run commands on another computer from your terminal or coding agent — over Iroh, with no SSH setup.

## Debug a Windows failure from your Mac

You’re building a desktop app on your Mac. The export tests pass locally, but one fails on Windows. Your coding agent already helped you build the exporter. You can keep going in the same chat.

> Run the export tests on my Windows PC and tell me why they fail.

Your agent uses Relay to run `python -m pytest tests/test_export.py` in the project folder on the Windows PC. It gets the error output back and can explain what happened.

> **Example reply** — One test failed. The exporter tried to save `report-14:30.csv`. Windows doesn’t allow a colon in a filename. Change the time format to `14-30` and I can rerun the test.

You can ask for a fix and rerun the test without signing in to your agent on Windows or explaining the project again.

## Get started

1. [Download Relay](https://github.com/rajatsinghten/relay/releases) on both computers. Run `relay.exe` on Windows or extract the archive and run `sh install.sh` on macOS or Linux.
2. On the remote computer, open Relay and choose **Serve → Standard user**. On Windows, choose **Off** for visible launches. Leave Relay open.
3. On your computer, run `relay`, choose **Connect → Pair new PC**, and paste the one-time `R6-` code.

Choose **Open shell** to work directly or **Connect to AI agent (MCP)** to use your coding agent.

**Keep the code private.** Anyone who pairs can run commands as the receiving user.

[First-time guide](https://github.com/rajatsinghten/relay/wiki/Getting-started) · [Relay wiki](https://github.com/rajatsinghten/relay/wiki) · [Security](SECURITY.md)
