#!/usr/bin/env node
const { spawn } = require("node:child_process");
const { join } = require("node:path");
const binary = join(__dirname, process.platform === "win32" ? "relay.exe" : "relay");
const child = spawn(binary, process.argv.slice(2), { stdio: "inherit" });
child.on("error", (error) => {
  console.error("Failed to start the Relay binary:", error.message);
  process.exitCode = 1;
});
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => child.kill(signal));
}
child.on("exit", (code, signal) => {
  process.exitCode = code ?? (signal === "SIGINT" ? 130 : 1);
});
