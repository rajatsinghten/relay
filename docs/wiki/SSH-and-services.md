# SSH and services

Use this route if you already have SSH access or need a jump host. Code pairing works independently of SSH.

Open **Set up SSH** and choose **Connect** on the controlling machine to check or install the SSH client. Choose **Serve and connect** on the receiving machine and confirm **Enable SSH** to allow remote sign-in. **Skip** leaves SSH unchanged. Return to this screen anytime with **relay → Set up SSH**. Noninteractive installs defer setup. For npm, use a foreground install to see the setup screen during installation.

| System | What happens when SSH is missing or stopped |
| --- | --- |
| Windows | The EXE embeds the [Microsoft OpenSSH 10.4 preview ZIP](https://github.com/PowerShell/Win32-OpenSSH/releases/tag/10.4.0.0p1-Preview). Setup verifies the ZIP before extracting it under Program Files. New servers use a manual-start sshd service and allow incoming TCP 22 from the local subnet on private networks. Existing services and firewall rules are preserved. Portable mode still requires administrator approval for machine-wide SSH setup. |
| macOS | Relay uses built-in OpenSSH and requests admin access to enable Remote Login. If macOS blocks this, use System Settings → General → Sharing → Remote Login and choose allowed users. |
| Linux | Relay uses apt, dnf, pacman or zypper. Automatic server startup requires systemd. On other distributions install OpenSSH with your system package manager. |

Enabling SSH can leave remote sign-in available after Relay exits. Review allowed users and firewall rules. Relay does not replace your SSH keys or configure router ports. Stopping the Relay receiver ends Relay access without disabling SSH.

### Windows setup diagnostics

If setup fails, the window stays open. Press **R** to retry, **L** to read the latest log entries, **Enter** to return to the menu or **Q** to quit. Returning after a failed user install continues in portable mode. Open `%LOCALAPPDATA%\Relay\logs\install.log` for timestamps, version, installation steps, failures and exit codes. The administrator helper also records setup steps in `%ProgramFiles%\Relay OpenSSH Setup.log`. Both logs rotate at approximately 1 MiB. Review paths and Windows error messages before sharing a log.

## Connect over SSH

1. On the target open `relay`, select **Advanced receiver** and choose an approval mode as the SSH user. Make Relay available in that user's noninteractive PATH or use the Windows installer option below.
2. Verify the host fingerprint independently before accepting it in OpenSSH. Test `ssh office-ssh` using your SSH alias and exit. Across networks, use an existing VPN, routed address or SSH jump host.
3. Register the alias on the controller. For key-based access with an SSH agent, skip the login command.

```sh
relay add office --ssh office-ssh
relay login office
relay connect office
relay exec office -- whoami
relay logout office
```

### Sign in once from macOS or Linux

`relay login` lets OpenSSH prompt for credentials and share the authenticated connection across Relay CLI and MCP processes using the same state directory. Relay does not save your password. Sign in again after a disconnect or one hour without an active SSH channel. For unattended access after restart, use an SSH key and agent. Windows controllers require noninteractive SSH authentication.

For a Windows target with the per-user installer and cmd.exe as the SSH shell, use the following commands after registering `windows-pc`. This mode uses the executable under `%LOCALAPPDATA%\Programs\Relay` even if SSH cannot find `relay` on PATH.

```sh
relay login windows-pc --windows
relay exec windows-pc -- hostname.exe
relay exec windows-pc -- whoami.exe
```

The Windows option lasts for this connection. Repeat the same login command after it expires. Sign out before changing SSH destinations or bridge modes. `relay logout windows-pc` closes the shared connection including active channels. It leaves the receiver and its managed shells running. `relay remove windows-pc` also forgets the local profile. Revoke SSH credentials on the target to remove access.

Receiver approval is separate from sign-in. On a trusted machine, start `relay serve --auto` to skip individual approvals for all clients until Ctrl+C. Stop active work before restarting the receiver.

The examples below use `office` as the device name. Both `connect` and `doctor` probe the receiver.

## Discovery and fallback

SSH destinations use a direct route by default. Optionally put a `catalog.json` map such as `{"builder":"dev@builder.example"}` in the Relay state directory of a trusted reachable receiver. Run `relay discover office` to retrieve it over authenticated SSH. Verify the advertised identity independently, enroll its host key, and register the chosen alias with `relay add`. Discovery never enrolls keys or modifies profiles.

```sh
relay route office --fallback my-jump
relay doctor office
relay route office --clear
```

Use an existing SSH config alias for the jump host, with its own verified key, StrictHostKeyChecking yes and BatchMode yes. It must reach the target and allow TCP forwarding to its SSH port. The primary alias must have a direct route configuration without ProxyCommand or ProxyJump. With fallback enabled, Relay checks TCP reachability first and uses OpenSSH ProxyJump only when the direct TCP path fails. It reports fallback on stderr. Authentication, host key failures and ambiguous command results never trigger an automatic retry. The target host key is still checked end to end. The jump host must be reachable from the controller.

## Optional login service

Use a stable native executable path. Stop the manual receiver first. Login services require the default state directory and **automatically approve full-account requests**. Install only on trusted systems.

```sh
relay service install --on-login --auto
relay service status
relay service uninstall
```

Relay registers a LaunchAgent on macOS, a systemd user service on Linux, or a scheduled task on Windows. Service privileges, PATH and working directory can differ from a terminal. Use absolute paths. Windows may require administrative rights to register a logon trigger.

[Back to the Relay wiki](Home.md)
