// npm normally hides lifecycle scripts. Only prompt in an interactive foreground install.
if (process.stdin.isTTY && process.stdout.isTTY && !process.env.CI) {
  const { spawnSync } = require("node:child_process");
  const { join } = require("node:path");
  const binary = join(__dirname, process.platform === "win32" ? "relay.exe" : "relay");
  const result = spawnSync(binary, ["setup"], {stdio: "inherit"});
  if (result.status !== 0) console.warn("Relay installed. Retry Set up SSH from the Relay menu.");
}
