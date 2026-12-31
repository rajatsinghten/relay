# Terminals and jobs

Use a **shell** when you want to type interactively. Use a **background job** for builds or servers whose output you want to check later. Both stay alive if you detach while the receiver remains open.

## Open, detach, and resume a shell

1. Open `relay` and choose **Connect → your device → Open shell**.
2. Press `Ctrl+]` to detach without closing the shell.
3. Choose **Resume shell** later to jump right back in. Type `exit` when you are finished.

From the CLI:

```sh
relay session create DEVICE --name app
relay sessions DEVICE
relay attach DEVICE:app
relay session stop DEVICE app
```

- **Ctrl+]** detaches.
- **Typing** takes control from an agent writer lease and pauses automated input.
- **Ctrl+G** resumes agent access.

## Background jobs

```sh
relay run DEVICE --background -- python -m http.server 8000
relay ps DEVICE
relay logs DEVICE JOB_ID --follow
relay stop DEVICE JOB_ID
```

## Loopback port forwarding

If a web server is running on port `5173` on the remote computer, forward it to your local loopback interface:

```sh
relay forward DEVICE 5173 --local-port 5173
```

Open `http://127.0.0.1:5173` locally. Pass `--local-port 0` to pick any free local port. Press `Ctrl+C` to close the forward.

## Dashboard

Run `relay dashboard` (or open **Dashboard** from the menu) to browse **Devices**, **Jobs**, and **Terminals**.

- `↑` / `↓` (or `j` / `k`) selects a row.
- `Enter` opens the selected device menu, job output, or terminal session.
- `Tab` (or `←` / `→`) switches tabs.
- `d` toggles raw JSON details.
- `r` refreshes.
- `Esc` / `q` goes back.

On Linux with `tmux` installed, `relay tmux list DEVICE`, `relay tmux capture DEVICE '%0'`, and `relay tmux create DEVICE --name review` inspect existing panes or start an isolated managed tmux session.

## Output retention

Output history keeps up to 4 MiB or 32,768 chunks per job, served in 64 KiB pages. Finished sessions stay readable for about 15 minutes. Up to 256 live and retained jobs share a receiver.

[Back to the Relay wiki](Home.md)
