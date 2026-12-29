# Terminals and jobs

Use a **shell** when you want to type commands. Use a **background job** when you want to start a build and check its output later. Both can survive a disconnect. Keep the receiving computer awake and **Serve** running.

## Leave a shell and come back

1. On your Mac, open `relay` and choose **Connect → your saved Windows PC → Open shell**.
2. At the Windows prompt run `hostname.exe`. You should see the PC’s name.
3. Press **Ctrl+]** in that same terminal to detach. Leave the Serve window on Windows alone.
4. Under the same device, choose **Resume shell** and select the running shell. You’re back in the same session. Type `exit` when you’re ready to end it.

## Start a background job

Run `relay devices` in a new terminal on the controller. Replace `DEVICE` with the saved alias. This example runs from a Mac and uses PowerShell on Windows. It prints a message, waits ten seconds and prints another.

```sh
relay run DEVICE --background -- powershell.exe -NoProfile -Command 'Write-Output started; Start-Sleep 10; Write-Output finished'
```

Save the returned job ID. You can close this terminal, open another on the controller and check the output. Replace `JOB_ID` with that ID.

```sh
relay ps DEVICE
relay logs DEVICE JOB_ID --follow
```

Look for `started` and `finished`. For a real build, substitute the build program and arguments after `--` and set the remote working directory with `--cwd` before `--`. To stop a running job, use `relay stop DEVICE JOB_ID`.

## Preview a remote server locally

If a development server is already listening on port 5173 on the receiver, run this on the controller and keep the command open.

```sh
relay forward DEVICE 5173 --local-port 5173
```

Open http://127.0.0.1:5173 on the controller. Relay listens on the controller’s loopback interface. Paired devices carry traffic through the encrypted connection. SSH destinations use OpenSSH and require TCP forwarding permission. Choose local port 0 for an available port. Ctrl+C closes the CLI listener. For `local`, choose a different local port. A successful bind does not prove the remote app is ready. Other local users may also access the listener.

## Manage named terminals from the CLI

Create a new shell named `app` on the receiver and connect to it from the controller.

```sh
relay session create DEVICE --name app
relay sessions DEVICE
relay attach DEVICE:app
```

Detach with **Ctrl+]** and use the same attach command to return. To end it from the controller, run `relay session stop DEVICE app`.

On the receiver, open a second terminal and watch with `relay attach local:app` or create a visible shell from your project with `relay share --name demo`. Share starts a new managed shell in that directory using the receiver environment. It cannot adopt a shell already running in another program. Only attach to trusted devices because viewers render raw terminal output.

- **Ctrl+]** detaches without stopping the shell. Reattach by ID or name, optionally with `--cursor`.
- **Typing** revokes the agent writer lease and pauses automated input. Commands already running continue. Ctrl+C sends an interrupt through the terminal.
- **Ctrl+G** resumes access. Agents must acquire a new lease. A lease expires after 30 seconds without input. Acknowledged input means delivery to the shell, not successful command execution.

## Dashboard and tmux

Run `relay dashboard DEVICE` for the registered device inventory, remote jobs, remote terminals, local owner grants and local approvals. Use Tab or arrow keys to navigate, d for details, r to refresh and q to quit. Administrative decisions use the separate owner CLI.

On a Linux receiver with tmux installed, `relay tmux list DEVICE` and `relay tmux capture DEVICE '%0'` inspect the default tmux server. Existing third-party panes support read-only snapshots because Relay cannot mediate input from their other clients. For interactive control, `relay tmux create DEVICE --name review` starts a new isolated tmux server inside a managed PTY. Use `relay attach DEVICE:review` and the normal session commands. Detach using Ctrl+] to keep the managed session active. Stopping the managed client also shuts down its private tmux server.

## Output history

With `relay logs DEVICE JOB_ID --json`, output pages include `next_cursor` (a byte offset), `gap`, `more`, and the job state. Use the last cursor to reconnect. History retains up to 4 MiB or 32,768 chunks per job, with 64 KiB pages. Segments mark stdout and stderr in observation order. PTYs have one combined stream. Completed sessions retain output and reserve their names for approximately 15 minutes. At most 256 live and retained jobs share a receiver. Running jobs at receiver restart appear as lost in SQLite metadata. Stop them before stopping the receiver. Stop requests are asynchronous and process-tree cleanup is best effort.

[Back to the Relay wiki](Home.md)
