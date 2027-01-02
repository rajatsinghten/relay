// Simulate a global install with no network, lifecycle scripts, or user state.
import assert from "node:assert/strict";
import { execSync, spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { join, resolve } from "node:path";

const registry = process.argv[2] === "--registry";
const version = readFileSync("Cargo.toml", "utf8").match(/^version = "([^"]+)"/m)[1];
const target = process.platform + "-" + process.arch;
const file = registry
  ? resolve("target/npm", "relay-terminal-" + version + ".tgz")
  : resolve("target/packages", target, "relaydev-cli-" + version + ".tgz");
const prefix = mkdtempSync(resolve("target", "npm-test-"));
const windows = process.platform === "win32";
const env = { ...process.env, RELAY_HOME: join(prefix, "state"), npm_config_prefix: prefix };
const options = { cwd: prefix, encoding: "utf8", env, timeout: 60000 };
try {
  execSync('npm install -g --offline --no-audit --no-fund --ignore-scripts "' + file + '"', options);
  const command = windows ? ".\\relay.cmd" : "./bin/relay";
  assert.equal(execSync(command + " --version", options).trim(), "relay " + version);
  const installed = join(prefix, windows ? "" : "lib", "node_modules", registry ? "relay-terminal" : "@relaydev/cli");
  const pkg = JSON.parse(readFileSync(join(installed, "package.json"), "utf8"));
  assert.equal(pkg.scripts, undefined);
  assert.equal(Object.keys(pkg.relayTargets).length, registry ? 3 : 1);
  for (const [platform, binary] of Object.entries(pkg.relayTargets)) {
    const source = join("target/packages", platform, platform === "win32-x64" ? "relay.exe" : "relay");
    assert(readFileSync(join(installed, binary)).equals(readFileSync(source)), "Binary differs for " + platform);
  }
  const launcher = join(installed, "relay.cjs");
  const bad = spawnSync(process.execPath, [launcher, "invalid-relay-command"], options);
  assert.equal(bad.status, 2, "Launcher must propagate the CLI exit status");
  const requests = [
    { id: 1, method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "npm-test", version: "1" } } },
    { method: "notifications/initialized" },
    { id: 2, method: "tools/list" },
  ].map(message => JSON.stringify({ jsonrpc: "2.0", ...message })).join("\n") + "\n";
  const mcp = spawnSync(process.execPath, [launcher, "mcp"], { ...options, input: requests });
  assert.equal(mcp.status, 0, mcp.stderr);
  const replies = mcp.stdout.trim().split("\n").map(line => JSON.parse(line));
  assert(replies.find(reply => reply.id === 2)?.result.tools.some(tool => tool.name === "list_machines"),
    "MCP must return tool definitions without launcher text on stdout");
  console.log("Global install, native bytes, CLI exit status and MCP passed for", pkg.name, version, target);
} finally {
  rmSync(prefix, { recursive: true, force: true });
}
