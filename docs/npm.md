# Relay for npm

Use the same terminal or coding agent to work on another computer. The npm package is called **relay-terminal** and installs the **relay** command.

## Install on both computers

Use Node.js 18 or newer on an Apple silicon Mac, x64 Windows PC, or x64 Linux machine with glibc. For machines without Node.js, use the [native downloads](https://github.com/rajatsinghten/relay/releases).

Run these commands in a terminal.

```sh
npm install -g relay-terminal@preview
relay --version
relay
```

If you have the cross-platform package file, run `npm install -g ./relay-terminal-VERSION.tgz` from the download folder instead. Replace `VERSION` with the exact version in the filename. The package includes all three binaries and runs without install scripts.

## Run your first command

1. On the computer that will run commands, choose **Serve → Standard user**. Leave this window open. Keep the one-time code private. Anyone who pairs can run commands as your user.
2. On your main computer, choose **Connect → Pair new PC**. Paste the code and give the device a name, such as `work-pc`.
3. Open another terminal on your main computer. Run `relay exec work-pc -- whoami`. You should see the account on the other computer.

To keep working in your agent chat, select the saved device and **Connect to AI agent (MCP)**. Choose **Coding** to allow commands, review the workspace and restart your agent. See the [agent guide](https://github.com/rajatsinghten/relay/wiki/Coding-agents).

Press **F10** (on some Macs, **Fn+F10**) or **Ctrl+]** in an attached shell to return to Relay. Type `exit` to end that shell. Select a saved device in **Connect** or **Dashboard** and use **N** to rename it or **X** to remove it after confirmation.

## Troubleshooting

- **Command missing or older version running?** Open a fresh terminal. Check `where.exe relay` on Windows or `type -a relay` on macOS and Linux for an earlier installation. Check `npm prefix -g`. That folder on Windows, or its `bin` subfolder on Unix, must be in PATH.
- **Architecture error?** Check `node -p process.arch`. Use native arm64 Node on Apple silicon.
- **Agent stopped working after a Node upgrade?** Run `relay mcp status` and repeat agent setup if the executable path changed.
- **Removing Relay?** Run `npm uninstall -g relay-terminal`. Removing the package leaves your saved pairings in place. To revoke access, press **R** then Enter in the original Serve window.

[Security and pairing](https://github.com/rajatsinghten/relay/blob/main/SECURITY.md) · [Documentation](https://github.com/rajatsinghten/relay/wiki)

<!-- maintainers -->
## Build and verify a release

Run these commands from the repository root on each target machine using the same commit. Each native package is private and intended for local testing.

```sh
cargo build --release --locked
node packages/npm/pack.mjs
node packages/npm/test.mjs
```

Collect the resulting `target/packages/darwin-arm64`, `target/packages/linux-x64` and `target/packages/win32-x64` folders on the Mac or Linux build machine. Include each binary, SHA256SUMS and the current private tarball. The native CI artifacts contain these folders. Use artifacts you trust from the same run.

```sh
node packages/npm/pack-registry.mjs
node packages/npm/test.mjs --registry
```

The registry packer checks each binary and versioned archive against its build manifest. The test installs in a temporary prefix and checks the version, native bytes, CLI exit status and MCP tool discovery. Run the test on each supported system with the same combined tarball and all three source folders to verify each launcher.

## Publish a preview

Replace `VERSION` below with the version from Cargo.toml. Review the file list and the npm account before using the last command. Only the combined package under `target/npm` goes to the public registry. The [npm publish command](https://docs.npmjs.com/cli/v11/commands/npm-publish/) accepts a specific tarball and distribution tag.

```sh
npm whoami
npm publish ./target/npm/relay-terminal-VERSION.tgz --access public --tag preview --dry-run
npm publish ./target/npm/relay-terminal-VERSION.tgz --access public --tag preview
```

After publication, confirm that `npm view relay-terminal@preview version` returns the intended version and try a fresh global install.
