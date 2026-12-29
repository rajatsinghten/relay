# SSH and services

**You can skip this page if you paired with a code.** [Anywhere and Local network](Connection-options.md) work without OpenSSH. Use SSH if you already manage logins that way or need a jump host.

## 1. Check SSH on each computer

Open **Set up SSH** and choose **Connect** on the controlling machine to check or install the SSH client. Choose **Serve and connect** on the receiving machine and confirm **Enable SSH** to allow remote sign-in. **Skip** leaves SSH unchanged. Return to this screen anytime with **relay → Set up SSH**.

| System | What happens when SSH is missing or stopped |
| --- | --- |
| Windows | The EXE embeds the [Microsoft OpenSSH 10.4 preview ZIP](https://github.com/PowerShell/Win32-OpenSSH/releases/tag/10.4.0.0p1-Preview). Setup verifies the ZIP before extracting it under Program Files. New servers use a manual-start sshd service and allow incoming TCP 22 from the local subnet on private networks. Existing services and firewall rules are preserved. Portable mode still requires administrator approval for machine-wide SSH setup. |
| macOS | Relay uses built-in OpenSSH and requests admin access to enable Remote Login. If macOS blocks this, use System Settings → General → Sharing → Remote Login and choose allowed users. |
| Linux | Relay uses apt, dnf, pacman or zypper. Automatic server startup requires systemd. On other distributions install OpenSSH with your system package manager. |

Enabling SSH can leave remote sign-in available after Relay exits. Review allowed users and firewall rules. Relay does not replace your SSH keys or configure router ports. Stopping the Relay receiver ends Relay access without disabling SSH.

## 2. Start the receiver

On the remote computer, sign in as the same user you’ll connect to over SSH. Open `relay`, choose **Advanced receiver → Ask each time** and leave that window open. Type `yes` there only for requests you recognize.

## 3. Test from your computer

In these examples `SSH_HOST` stands for an existing SSH alias or `user@host`. Choose your own short Relay name in place of `DEVICE`. Register it once.

1. Run `ssh SSH_HOST`. Verify the server fingerprint independently before trusting a new host. Check the account with `whoami` and type `exit` to return to your own computer.
2. Run `ssh SSH_HOST relay --version`. This checks whether SSH can find Relay without an interactive shell. If it fails on a Windows receiver with the per-user installation, see the Windows option below.
3. Run `relay add DEVICE --ssh SSH_HOST`. Use this Relay name for subsequent commands.
4. On macOS or Linux, run `relay login DEVICE` if you need a password. For a Windows receiver using the per-user installation and cmd.exe as its SSH shell, use `relay login DEVICE --windows` instead. It calls the installed executable directly. With a Windows controller, configure noninteractive SSH authentication and ensure `relay` is on the remote PATH.
5. Run `relay exec DEVICE -- whoami`. Approve the request in the receiver window. The account name should match step 1.

## Passwords and approvals

- **SSH asks for a password.** On Mac and Linux, `relay login` shares the SSH connection until it disconnects or has been idle for an hour. Relay doesn’t save the password. Repeat the same login command when it expires, or use SSH keys with an agent.
- **Relay asks you to approve each request.** This is a separate receiver setting. For trusted clients only, **Advanced receiver → Auto until stopped → Start auto mode** gives all clients reaching that receiver full account access until you stop it.
- **You’re finished.** Run `relay logout DEVICE` to close a shared login and its active channels. Use `relay remove DEVICE` to forget the local alias. Neither action revokes the remote SSH account. Stop the receiver separately.

## Windows setup diagnostics

If setup fails, the window stays open. Press **R** to retry, **L** to read the latest log entries, **Enter** to return to the menu or **Q** to quit. Returning after a failed user install continues in portable mode. Open `%LOCALAPPDATA%\Relay\logs\install.log` for timestamps, version, installation steps, failures and exit codes. The administrator helper also records setup steps in `%ProgramFiles%\Relay OpenSSH Setup.log`. Both logs rotate at approximately 1 MiB. Review paths and Windows error messages before sharing a log.

## Optional SSH discovery and jump hosts

SSH destinations use a direct route by default. Optionally put a `catalog.json` map such as `{"builder":"dev@builder.example"}` in the Relay state directory of a trusted reachable receiver. Run `relay discover DEVICE` to retrieve it over authenticated SSH. Verify the advertised identity independently, enroll its host key, and register the chosen alias with `relay add`. Discovery never enrolls keys or modifies profiles.

Replace `my-jump` with your verified jump host alias. The first command saves the fallback route. The second checks the receiver.

```sh
relay route DEVICE --fallback my-jump
relay doctor DEVICE
```

To remove the fallback later, run `relay route DEVICE --clear`.

Use an existing SSH config alias for the jump host, with its own verified key, StrictHostKeyChecking yes and BatchMode yes. It must reach the target and allow TCP forwarding to its SSH port. The primary alias must have a direct route configuration without ProxyCommand or ProxyJump. With fallback enabled, Relay checks TCP reachability first and uses OpenSSH ProxyJump only when the direct TCP path fails. It reports fallback on stderr. Authentication, host key failures and ambiguous command results never trigger an automatic retry. The target host key is still checked end to end. The jump host must be reachable from the controller.

## Optional login service

This starts the local and SSH receiver (`relay serve --auto`) at sign-in. It does not start Anywhere or Local network pairing. Use a stable native executable path. Stop the manual receiver first. Login services require the default state directory and **automatically approve full-account requests**. Install only on trusted systems.

```sh
relay service install --on-login --auto
relay service status
```

To remove automatic startup, run `relay service uninstall`.

Relay registers a LaunchAgent on macOS, a systemd user service on Linux, or a scheduled task on Windows. Service privileges, PATH and working directory can differ from a terminal. Use absolute paths. Windows may require administrative rights to register a logon trigger.

[Back to the Relay wiki](Home.md)
