# Files and scripts

In these examples, replace `office` with the alias from `relay devices`. A script starts on your computer as a file. Relay sends it to the receiver, which runs it with its own interpreter. Other project files stay on your computer unless you transfer them.

## Run your first command

```sh
relay doctor office --json
relay exec office -- hostname
```

Check the returned hostname before modifying files. If a program is missing, check `runtimes` in the doctor output. Windows receivers also look for Git Bash outside PATH.

## Files and scripts

Use `@desktop` to resolve the signed-in receiver account's desktop, including redirected folders. Use `--script FILE --lang NAME` with `powershell`, `bash`, `python` or `node`. Existing interpreter flags remain available.

```sh
relay run office --script ./check.ps1 --lang powershell
relay run office --upload --lang bash --script ./count.sh
relay push ./count.sh office:@desktop/count.sh
```

PowerShell reads the entire UTF-8 input before invoking a script block. Upload mode executes the file under the receiver's execution policy. If Windows blocks a file, review the reported policy and use a script permitted on that computer. Relay does not automatically retry. Foreground JSON results include `runtime_used`, `exit_code`, `stdout`, `stderr`, `truncated`, `error_code`, `timeout` and `timed_out`.

### Show a Windows console

On the Windows receiver choose **Allow visible windows** when starting Serve or add `--allow-visible` to `relay receive`. This is an explicit request for a local console, separate from terminal streaming.

```sh
relay run office --visible --bash ./count.sh
relay exec office --visible -- hostname.exe
```

For MCP set `visible` to `true` on `run_script` or `execute_command` with argv. A successful launch returns the console PID, session ID and window handle. The console stays open. The receipt confirms launch only. Use regular execution for captured output and exit status. Session 0, noninteractive desktops and console hosts without a verifiable visible window are unsupported. This option does not restrict what full account commands can launch.

### Other examples

Examples use POSIX shell quoting. Substitute Windows paths such as `'office:C:\Projects\report.csv'` when appropriate.

```sh
relay ls office '~/Documents'
relay find office '*.pdf' --root '~/Documents' --modified yesterday
relay grep office TODO --root '~/project'
relay stat office '~/project/main.py'
relay cat office '~/project/main.py'
relay push ./project 'office:~/project-copy'
relay run office --python ./report.py --cwd '~/project-copy'
relay run office --python ./report.py --upload -- arg1
relay pull 'office:~/project-copy/report.csv' ./report.csv
relay patch office '~/project/main.py' --from fix.diff --revision SHA256_FROM_STAT
```

Use `relay --help` and `relay <command> --help` for the complete interface, including mkdir, touch, mv, rm, and edit. Set EDITOR to a single executable for edit. Check revisions before writing. Concurrent filesystem changes can still race the revision check. Transfers stage and verify SHA-256 before committing. File replacement requires `--overwrite`. Directory destinations must be new. Metadata and executable bits are not transferred. Links and special files are unsupported.

Scripts require the interpreter on the target. Python uses python3 on Unix and python on Windows. Node, Bash and PowerShell have dedicated flags. Both modes verify bytes in temporary storage. Default execution feeds the script to interpreter stdin. With `--upload`, Relay runs a temporary file with the appropriate extension. For sibling imports, push the entire project and execute its entry point with `exec`. Shell mode uses /bin/sh or Windows PowerShell. Prefer argument vectors.

## One-way sync

```sh
relay sync ./app 'office:~/app' --dry-run
relay sync ./app 'office:~/app'
relay sync ./app 'office:~/app' --watch
```

The destination parent must exist. Use absolute destinations for local sync and grant-relative paths for restricted devices. Sync checks revisions before replacing previously synchronized files, refuses unrelated destination changes and never mirrors deletions. The first pass accepts identical files. Conflicts stop the run. Inspect both copies and reconcile manually before retrying. Each file commits independently. A failed pass can leave earlier files updated. Watch polls every two seconds after the previous pass finishes. For remote devices each metadata check opens a connection, so start with small projects.

Review the dry run for secrets. Common VCS, dependency and cache directories, .env variants, several credentials files and private key extensions are skipped. This heuristic cannot identify arbitrary credentials. Symlinks and special files stop the operation. Use trusted source and destination trees without concurrent path manipulation. File metadata is not mirrored. Restricted devices require durable grants for multi-request workflows.

## Restricted files and sandboxed computation

On Linux, `relay gate` accepts requests from a dedicated SSH account. Follow the [deployment guide](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md) to configure the forced command and file root. The owner uses `relay grant` to select the directory, access level, approval policy and duration. Use `relay grants` to inspect active grants and `relay approvals` to review pending requests.

For a device named `limited` with a grant that includes `--wasm`, run a local WebAssembly module on the target with the following command.

```sh
relay sandbox limited ./module.wasm --value 42
```

The module must export `run(i32) -> i32` and have no imports. Relay limits execution to one million fuel units and 16 MiB of linear memory. Native shells and scripts require a trusted receiver.

[Back to the Relay wiki](Home.md)
