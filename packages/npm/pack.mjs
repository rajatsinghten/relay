// Build an offline, single-platform preview. Nothing is published.
import { execSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const { platform, arch } = process;
const binary = platform === "win32" ? "relay.exe" : "relay";
const source = join("target", "release", binary);
const version = readFileSync("Cargo.toml", "utf8").match(/^version = "([^"]+)"/m)[1];
const output = join("target", "preview", platform + "-" + arch);
const stage = join("target", "npm-stage");
mkdirSync(output, { recursive: true });
mkdirSync(stage, { recursive: true });
for (const [from, to] of [[source, binary], ["packages/npm/relay.cjs", "relay.cjs"], ["README.md", "README.md"]]) {
  copyFileSync(from, join(stage, to));
  if (to !== "README.md") chmodSync(join(stage, to), 0o755);
}
copyFileSync(source, join(output, binary));
writeFileSync(join(stage, "package.json"), JSON.stringify({
  name: "@relaydev/cli", version: version + "-preview." + platform + "." + arch,
  private: true, bin: {relay: "relay.cjs"}, os: [platform], cpu: [arch],
  files: ["relay.cjs", binary], engines: {node: ">=18"}
}, null, 2));
const pack = Object.values(JSON.parse(execSync("npm pack --json --ignore-scripts", { cwd: stage, encoding: "utf8" })))[0];
copyFileSync(join(stage, pack.filename), join(output, pack.filename));
writeFileSync(join(output, "SHA256SUMS"), [binary, pack.filename].map(file =>
  createHash("sha256").update(readFileSync(join(output, file))).digest("hex") + "  " + file + "\n"
).join(""));
console.log(join(output, pack.filename));
