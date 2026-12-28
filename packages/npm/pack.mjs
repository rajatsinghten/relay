// Build an offline, single-platform package. Nothing is published.
import { execSync, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, chmodSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const cross = {
  "x86_64-pc-windows-gnu": ["win32", "x64"],
  "x86_64-unknown-linux-gnu": ["linux", "x64"],
};
const target = process.argv[2];
if (target && !Object.hasOwn(cross, target)) throw Error("Unsupported package target");
const [platform, arch] = target ? cross[target] : [process.platform, process.arch];
const binary = platform === "win32" ? "relay.exe" : "relay";
const source = join("target", target || "", "release", binary);
const version = readFileSync("Cargo.toml", "utf8").match(/^version = "([^"]+)"/m)[1];
const output = join("target", "packages", platform + "-" + arch);
const stage = join("target", "npm-stage", platform + "-" + arch);
mkdirSync(output, { recursive: true });
mkdirSync(stage, { recursive: true });
for (const [from, to] of [[source, binary], ["packages/npm/relay.cjs", "relay.cjs"], ["packages/npm/setup.cjs", "setup.cjs"], ["README.md", "README.md"], ["SECURITY.md", "SECURITY.md"]]) {
  copyFileSync(from, join(stage, to));
  if (!to.endsWith(".md")) chmodSync(join(stage, to), 0o755);
}
copyFileSync(source, join(output, binary));
const extras = [];
if (platform === "win32") {
  if (arch !== "x64") throw Error("Bundled OpenSSH requires Windows x64");
  const name = "OpenSSH-Win64-v10.4.0.0.msi";
  const path = join("target", name);
  const hash = "788d8643464a01eb63640a2fd746f9ed23d106b5a901a35f88dc8cd40e446ac9";
  if (!existsSync(path)) {
    execFileSync("curl", ["-fsSL", "--retry", "3", "--remove-on-error", "-o", path,
      "https://github.com/PowerShell/Win32-OpenSSH/releases/download/10.4.0.0p1-Preview/" + name]);
  }
  if (createHash("sha256").update(readFileSync(path)).digest("hex") !== hash)
    throw Error("Unexpected OpenSSH checksum. Remove " + path + " and retry.");
  extras.push(name);
  for (const dir of [stage, output]) copyFileSync(path, join(dir, name));
}
const installer = platform === "win32" ? "install.cmd" : "install.sh";
const digest = createHash("sha256").update(readFileSync(source)).digest("hex");
const template = readFileSync(join("packages", installer), "utf8");
writeFileSync(join(output, installer), template.replaceAll("BINARYHASH", digest), {mode: 0o755});
const docs = ["README.md", "SECURITY.md", "deploy/sshd_config.restricted", "deploy/check-sshd.sh"];
mkdirSync(join(output,"deploy"),{recursive:true});
for (const doc of docs) copyFileSync(doc,join(output,doc));
writeFileSync(join(stage, "package.json"), JSON.stringify({
  name: "@relaydev/cli", version,
  private: true, bin: {relay: "relay.cjs"}, os: [platform], cpu: [arch],
  scripts: {postinstall: "node setup.cjs"},
  files: ["relay.cjs", "setup.cjs", binary, "SECURITY.md", ...extras], engines: {node: ">=18"}
}, null, 2));
const pack = Object.values(JSON.parse(execSync("npm pack --json --ignore-scripts", { cwd: stage, encoding: "utf8" })))[0];
copyFileSync(join(stage, pack.filename), join(output, pack.filename));
writeFileSync(join(output, "SHA256SUMS"), [binary, installer, pack.filename, ...extras, ...docs].map(file =>
  createHash("sha256").update(readFileSync(join(output, file))).digest("hex") + "  " + file + "\n"
).join(""));
console.log(join(output, pack.filename));
