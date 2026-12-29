// Build an offline, single-platform package. Nothing is published.
import { execSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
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
  const zip = readFileSync("vendor/OpenSSH-Win64.zip");
  if (createHash("sha256").update(zip).digest("hex") !== "b67ff8becd203502190ec42ac7787c24c2cd3325ed7700485fe7a1c83d2a7957" ||
      !readFileSync(source).includes(zip)) throw Error("Unverified or missing embedded OpenSSH");
} else {
  const digest = createHash("sha256").update(readFileSync(source)).digest("hex");
  const template = readFileSync("packages/install.sh", "utf8");
  writeFileSync(join(output, "install.sh"), template.replaceAll("BINARYHASH", digest), {mode: 0o755});
  extras.push("install.sh");
}
for (const folder of [stage,output]) {
  mkdirSync(join(folder,"assets"),{recursive:true});
  copyFileSync("assets/relay.png",join(folder,"assets/relay.png"));
}
const docs = ["assets/relay.png", "README.md", "SECURITY.md", "deploy/sshd_config.restricted", "deploy/check-sshd.sh"];
mkdirSync(join(output,"deploy"),{recursive:true});
for (const doc of docs) copyFileSync(doc,join(output,doc));
writeFileSync(join(stage, "package.json"), JSON.stringify({
  name: "@relaydev/cli", version,
  private: true, bin: {relay: "relay.cjs"}, os: [platform], cpu: [arch],
  scripts: {postinstall: "node setup.cjs"},
  files: ["assets/relay.png", "relay.cjs", "setup.cjs", binary, "SECURITY.md"], engines: {node: ">=18"}
}, null, 2));
const pack = Object.values(JSON.parse(execSync("npm pack --json --ignore-scripts", { cwd: stage, encoding: "utf8" })))[0];
copyFileSync(join(stage, pack.filename), join(output, pack.filename));
writeFileSync(join(output, "SHA256SUMS"), [binary, pack.filename, ...extras, ...docs].map(file =>
  createHash("sha256").update(readFileSync(join(output, file))).digest("hex") + "  " + file + "\n"
).join(""));
console.log(join(output, pack.filename));
