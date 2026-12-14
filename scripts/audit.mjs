#!/usr/bin/env node
// Audits every lockfile in the repository for known vulnerabilities:
// RustSec through `cargo audit`, GitHub advisories through `bun audit`.
// Run with `bun run audit`; CI runs it on every change and once a week.
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../", import.meta.url));

// Each Cargo.lock: the root workspace (which also locks the vendored GPUI
// crates) and the standalone spike.
export const cargoLocks = ["Cargo.lock", "spikes/sqlite-vec-bench/Cargo.lock"];

// Each folder with its own bun.lock.
export const bunProjects = [".", "mobile", "website", "scripts/editor-bundle"];

// Advisories accepted on purpose, by Bun project. Every entry says why it
// can't be fixed yet and when to look again; remove it once a fix lands.
export const bunIgnores = {
  mobile: [
    {
      id: "GHSA-g3hv-75wg-m249",
      reason:
        "minimatch 10 in @expo/fingerprint (Expo SDK 58 pins ^10.2.6; fixed only in 11). " +
        "Build-time only, matching our own fingerprint ignore globs. Drop on the next Expo SDK.",
    },
    {
      id: "GHSA-c859-jr93-m5j4",
      reason:
        "Same minimatch 10 in @expo/fingerprint; it never calls minimatch.escape(). " +
        "Drop on the next Expo SDK.",
    },
  ],
};

// Unsound code is a memory-safety bug even without a CVE, so it fails too.
// Unmaintained and yanked crates stay warnings.
const cargoAuditFlags = ["--deny", "unsound"];

/** The commands to run, in order, as `{ label, command, args, cwd }`. */
export function plan() {
  const steps = cargoLocks.map((lock) => ({
    label: `cargo audit (${lock})`,
    command: "cargo",
    args: ["audit", "--file", lock, ...cargoAuditFlags],
    cwd: root,
  }));
  for (const project of bunProjects) {
    const ignores = (bunIgnores[project] ?? []).map(({ id }) => `--ignore=${id}`);
    steps.push({
      label: `bun audit (${project === "." ? "root" : project})`,
      command: "bun",
      args: ["audit", ...ignores],
      cwd: fileURLToPath(new URL(`../${project}/`, import.meta.url)),
    });
  }
  return steps;
}

/**
 * Runs every step, even after one fails, so a single run reports all
 * vulnerable lockfiles. Returns the labels of the steps that failed.
 */
export function run(steps, exec = execStep) {
  const failed = [];
  for (const step of steps) {
    console.log(`\n=== ${step.label}`);
    if (!exec(step)) failed.push(step.label);
  }
  return failed;
}

function execStep({ command, args, cwd }) {
  const result = spawnSync(command, args, {
    cwd,
    stdio: "inherit",
    shell: process.platform === "win32",
  });
  if (result.error) {
    console.error(`Could not run ${command}: ${result.error.message}`);
    return false;
  }
  return result.status === 0;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const failed = run(plan());
  if (failed.length > 0) {
    console.error(`\nVulnerabilities found by: ${failed.join(", ")}`);
    process.exit(1);
  }
  console.log("\nNo known vulnerabilities in any lockfile.");
}
