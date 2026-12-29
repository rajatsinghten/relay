# Terminals and jobs

Use a background job to collect output after disconnecting. Choose a managed terminal for interactive input. Replace `office` with your device alias and leave the receiver running.

## Persistent processes and terminals

Start the receiver independently of SSH. Background commands accept a program and its arguments after `--`. They keep running after the controller disconnects.

```sh
relay run office --background --cwd '~/app' -- npm run dev
relay ps office
relay logs office JOB_ID --follow --cursor 0
relay stop office JOB_ID
```

Save the returned ID. With `--json`, output pages include `next_cursor` (a byte offset), `gap`, `more`, and the job state. Use the last cursor to reconnect. History retains up to 4 MiB or 32,768 chunks per job, with 64 KiB pages. Segments mark stdout and stderr in observation order. PTYs have one combined stream. Completed sessions retain output and reserve their names for approximately 15 minutes. At most 256 live and retained jobs share a receiver. Running jobs at receiver restart appear as lost in SQLite metadata. Stop them before stopping the receiver. Stop requests are asynchronous and process-tree cleanup is best effort.

```sh
relay session create office --name app --cwd '~/app'
relay session send office app --line 'npm run dev'
relay sessions office
relay attach office:app
relay session resume office app
relay session stop office app
```

On the target, watch with `relay attach local:app` or create a visible shell from your project with `relay share --name demo`. Share starts a new managed shell in that directory using the receiver environment. It cannot adopt a shell already running in another program. Only attach to trusted devices because viewers render raw terminal output.

- **Ctrl+]** detaches without stopping the shell. Reattach by ID or name, optionally with `--cursor`.
- **Typing** revokes the agent writer lease and pauses automated input. Commands already running continue. Ctrl+C sends an interrupt through the terminal.
- **Ctrl+G** resumes access. Agents must acquire a new lease. A lease expires after 30 seconds without input. Acknowledged input means delivery to the shell, not successful command execution.

## Dashboard and tmux

Run `relay dashboard office` for the registered device inventory, remote jobs, remote terminals, local owner grants and local approvals. Use Tab or arrow keys to navigate, d for details, r to refresh and q to quit. Administrative decisions use the separate owner CLI.

On a Linux receiver with tmux installed, `relay tmux list office` and `relay tmux capture office '%0'` inspect the default tmux server. Existing third-party panes support read-only snapshots because Relay cannot mediate input from their other clients. For interactive control, `relay tmux create office --name review` starts a new isolated tmux server inside a managed PTY. Use `relay attach office:review` and the normal session commands. Detach using Ctrl+] to keep the managed session active. Stopping the managed client also shuts down its private tmux server.

## Preview a remote server locally

```sh
relay forward office 5173 --local-port 5173
```

Open http://127.0.0.1:5173 on the controller. Relay listens on the controller’s loopback interface. Paired devices carry traffic through the encrypted connection. SSH destinations use OpenSSH and require TCP forwarding permission. Choose local port 0 for an available port. Ctrl+C closes the CLI listener. For `local`, choose a different local port. A successful bind does not prove the remote app is ready. Other local users may also access the listener.

[Back to the Relay wiki](Home.md)
