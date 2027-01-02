#!/usr/bin/env node
const { spawn } = require("node:child_process");
const { join } = require("node:path");

const { platform, arch } = process;
const target = platform + "-" + arch;
const { relayTargets } = require("./package.json");
const binary = Object.hasOwn(relayTargets, target) && relayTargets[target];
if (!binary) {
  console.error("Relay does not support " + target + ". This package includes " +
    Object.keys(relayTargets).join(", ") + ". Check your Node architecture with node -p process.arch.");
  process.exit(1);
}

// Pass stdio straight through for interactive terminals and JSON-RPC clients.
const child = spawn(join(__dirname, binary), process.argv.slice(2), {
  stdio: "inherit",
  env: { ...process.env, RELAY_NPM_LAUNCH: "1" },
});
child.on("error", (error) => {
  console.error("Failed to start Relay for " + target + ":", error.message);
  console.error("Reinstall the matching package or see https://github.com/rajatsinghten/relay/releases");
  process.exitCode = 1;
});
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => child.kill(signal));
}
child.on("exit", (code, signal) => {
  process.exitCode = code ?? (signal === "SIGINT" ? 130 : 1);
});
