// Combine the three native artifacts from the same release into one npm tarball.
// Always stage from scratch. Never package a checkout or an entire CI artifact.
import { execSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const version = readFileSync("Cargo.toml", "utf8").match(/^version = "([^"]+)"/m)[1];
const inputs = process.argv[2] || "target/packages";
const output = "target/npm";
const relayTargets = {
  "darwin-arm64": "darwin-arm64/relay",
  "linux-x64": "linux-x64/relay",
  "win32-x64": "win32-x64/relay.exe",
};
const sha = (file) => createHash("sha256").update(readFileSync(file)).digest("hex");
mkdirSync(output, { recursive: true });
const stage = mkdtempSync(join(output, "stage-"));
try {
  for (const [target, file] of Object.entries(relayTargets)) {
    const dir = join(inputs, target);
    const checksums = readFileSync(join(dir, "SHA256SUMS"), "utf8").split(/\r?\n/);
    // Reject stale target folders, including older tarballs from a previous build.
    const archive = "relaydev-cli-" + version + ".tgz";
    const binary = file.split("/")[1];
    if (!readFileSync(join(dir, binary)).includes(version)) throw Error("Wrong Relay version for " + target);
    if (!checksums.includes(sha(join(dir, archive)) + "  " + archive) ||
        !checksums.includes(sha(join(dir, binary)) + "  " + binary)) {
      throw Error("Rebuild " + target + " for Relay " + version + ". Artifact checksum mismatch.");
    }
    mkdirSync(join(stage, target));
    copyFileSync(join(dir, binary), join(stage, file));
    chmodSync(join(stage, file), 0o755);
  }
  copyFileSync("packages/npm/relay.cjs", join(stage, "relay.cjs"));
  chmodSync(join(stage, "relay.cjs"), 0o755);
  copyFileSync("SECURITY.md", join(stage, "SECURITY.md"));
  const readme = readFileSync("docs/npm.md", "utf8").split("<!-- maintainers -->")[0];
  writeFileSync(join(stage, "README.md"), readme);
  writeFileSync(join(stage, "package.json"), JSON.stringify({
    name: "relay-terminal", version,
    description: "Run terminal commands on a paired computer from your shell or MCP coding agent.",
    repository: { type: "git", url: "git+https://github.com/rajatsinghten/relay.git" },
    homepage: "https://github.com/rajatsinghten/relay",
    bugs: { url: "https://github.com/rajatsinghten/relay/issues" },
    engines: { node: ">=18" },
    bin: { relay: "relay.cjs" },
    files: ["relay.cjs", "SECURITY.md", ...Object.values(relayTargets)],
    relayTargets,
  }, null, 2));
  const [pack] = Object.values(JSON.parse(execSync("npm pack --json --ignore-scripts", { cwd: stage, encoding: "utf8" })));
  for (const file of Object.values(relayTargets)) {
    const entry = pack.files.find(({ path }) => path === file);
    if (!entry || !(entry.mode & 0o111)) throw Error("Package missing executable " + file);
  }
  const archive = join(output, pack.filename);
  copyFileSync(join(stage, pack.filename), archive);
  writeFileSync(archive + ".sha256", sha(archive) + "  " + pack.filename + "\n");
  console.log(archive);
} finally {
  rmSync(stage, { recursive: true, force: true });
}
