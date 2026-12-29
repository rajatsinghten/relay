# Files and scripts

Pairing gives you access to the other computer. Your project stays where it is until you copy it.

Keep **Serve** open on the receiver. In a **new terminal on your Mac**, run `relay devices` and replace `DEVICE` below with the saved alias. These examples use a Windows receiver and a Mac shell.

## Send a file and get it back

Start in a scratch folder with unused filenames. Create a file on the Mac, then send it to the Windows desktop.

```sh
printf 'Hello from my Mac\n' > relay-hello.txt
relay push ./relay-hello.txt 'DEVICE:@desktop/relay-hello.txt'
```

Look for `relay-hello.txt` on the receiving account’s desktop. Read the remote copy, then download it under a different name on your Mac.

```sh
relay cat DEVICE '@desktop/relay-hello.txt'
relay pull 'DEVICE:@desktop/relay-hello.txt' ./returned.txt
cat ./returned.txt
```

Both reads should print `Hello from my Mac`. The colon in `DEVICE:path` tells `push` and `pull` which side is remote. For `cat`, the device and path are separate arguments. Keep the quotes so your local shell leaves remote paths alone.

If the file already exists, choose a new name. Use `--overwrite` only when you intend to replace a file. To find the actual Windows desktop path or check installed interpreters, run `relay doctor DEVICE --json`.

## Run a script without copying a project

Create a PowerShell script on the Mac and run it on Windows.

```sh
printf '%s\n' 'Write-Output $env:COMPUTERNAME' > hello.ps1
relay run DEVICE --script ./hello.ps1 --lang powershell
```

The result should be the Windows computer name. Relay sends the script and returns its output. The receiver needs the selected interpreter (`powershell`, `python`, `bash` or `node`). Use `--upload` if the interpreter needs a temporary script file. Windows execution policy still applies.

## Test a project on the other computer

If the script imports nearby files, send the project together. For example, start in the directory containing a small `app` folder with `main.py`. Check its contents for credentials before copying it. The Windows PC needs Python and the project’s dependencies.

```sh
relay push ./app 'DEVICE:~/relay-app'
relay exec DEVICE --cwd '~/relay-app' -- python main.py
```

`~/` means the receiving user’s home here. Use a new destination folder for `push`. The path after `--cwd` is the working directory on the receiver. On Linux or macOS, use `python3` if that’s the installed command.

## Find and edit remote files

```sh
relay ls DEVICE '~/relay-app'
relay find DEVICE '*.py' --root '~/relay-app'
relay grep DEVICE TODO --root '~/relay-app'
relay stat DEVICE '~/relay-app/main.py'
relay cat DEVICE '~/relay-app/main.py'
```

To apply your own unified diff, use `relay patch DEVICE '~/relay-app/main.py' --from fix.diff --revision REVISION`. Replace `REVISION` with the current file hash from `stat`. If the file changed, review it again first. Transfers verify file contents but don’t preserve permissions or support symbolic links.

## One-way sync

For repeated changes, start with a dry run to a separate destination. Review the proposed files before running the second command. The optional third command keeps watching until Ctrl+C.

```sh
relay sync ./app 'DEVICE:~/relay-sync' --dry-run
relay sync ./app 'DEVICE:~/relay-sync'
relay sync ./app 'DEVICE:~/relay-sync' --watch
```

- **What changes?** Relay copies new or updated files one way. Deleting a file locally leaves the remote copy in place. Watch mode checks again two seconds after each pass.
- **What if both copies changed?** Relay stops on a conflict. Compare the two versions before trying again. Files copied earlier in the pass stay updated.
- **What gets skipped?** Sync skips common dependency and cache folders and some secrets, including `.env` variants. Check the dry run yourself. Symbolic links and special files stop the sync.
- **Where can I sync?** The parent directory must exist. For a local destination use an absolute path. For restricted Linux access use a path relative to a durable grant.

## Show a Windows console

On the Windows receiver choose **Allow visible windows** when starting Serve or add `--allow-visible` to `relay receive`. This is an explicit request for a local console, separate from terminal streaming.

```sh
relay exec DEVICE --visible -- hostname.exe
```

For MCP set `visible` to `true` on `run_script` or `execute_command` with argv. A successful launch returns the console PID, session ID and window handle. The console stays open. The receipt confirms launch only. Use regular execution for captured output and exit status. Session 0, noninteractive desktops and console hosts without a verifiable visible window are unsupported. This option does not restrict what full account commands can launch.

## Restricted files and sandboxed computation

On Linux, `relay gate` accepts requests from a dedicated SSH account. Follow the [deployment guide](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md) to configure the forced command and file root. The owner uses `relay grant` to select the directory, access level, approval policy and duration. Use `relay grants` to inspect active grants and `relay approvals` to review pending requests.

For a device named `limited` with a grant that includes `--wasm`, run a local WebAssembly module on the target with the following command.

```sh
relay sandbox limited ./module.wasm --value 42
```

The module must export `run(i32) -> i32` and have no imports. Relay limits execution to one million fuel units and 16 MiB of linear memory. Native shells and scripts require a trusted receiver.

[Back to the Relay wiki](Home.md)
