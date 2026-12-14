import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { bunIgnores, bunProjects, cargoLocks, plan, run } from "./audit.mjs";

const root = fileURLToPath(new URL("../", import.meta.url));

function trackedLockfiles() {
  const result = spawnSync("git", ["ls-files", "*Cargo.lock", "*bun.lock"], {
    cwd: root,
    encoding: "utf8",
  });
  assert.equal(result.status, 0, result.stderr);
  return result.stdout.split("\n").filter(Boolean);
}

test("every lockfile git tracks is audited", () => {
  const audited = new Set([
    ...cargoLocks,
    ...bunProjects.map((project) => (project === "." ? "bun.lock" : `${project}/bun.lock`)),
  ]);
  const tracked = trackedLockfiles();
  assert.ok(tracked.length > 0, "git ls-files found no lockfiles");
  const missed = tracked.filter((lock) => !audited.has(lock));
  assert.deepEqual(missed, [], "add these lockfiles to scripts/audit.mjs");
});

test("every audited lockfile exists", () => {
  for (const lock of cargoLocks) assert.ok(existsSync(join(root, lock)), lock);
  for (const project of bunProjects) {
    assert.ok(existsSync(join(root, project, "bun.lock")), `${project}/bun.lock`);
  }
});

test("ignores apply only to their own project and each says why", () => {
  for (const [project, ignores] of Object.entries(bunIgnores)) {
    assert.ok(bunProjects.includes(project), `${project} is not an audited Bun project`);
    for (const { id, reason } of ignores) {
      assert.match(id, /^GHSA(-[23456789cfghjmpqrvwx]{4}){3}$/, `${id} is not a GHSA id`);
      assert.ok(reason.length > 20, `${id} needs a reason`);
      assert.match(reason, /\b(drop|revisit|until)\b/i, `${id} must say when to look again`);
    }
  }
  const byLabel = Object.fromEntries(plan().map((step) => [step.label, step.args]));
  assert.deepEqual(byLabel["bun audit (root)"], ["audit"]);
  assert.deepEqual(byLabel["bun audit (website)"], ["audit"]);
  assert.deepEqual(
    byLabel["bun audit (mobile)"],
    ["audit", ...bunIgnores.mobile.map(({ id }) => `--ignore=${id}`)],
  );
});

test("cargo audit fails on unsound crates, not only on vulnerabilities", () => {
  const cargo = plan().filter((step) => step.command === "cargo");
  assert.deepEqual(cargo.map((step) => step.args.slice(0, 3)), cargoLocks.map((lock) => ["audit", "--file", lock]));
  for (const step of cargo) assert.deepEqual(step.args.slice(3), ["--deny", "unsound"]);
});

test("a failing step doesn't hide the ones after it", () => {
  const steps = plan();
  const seen = [];
  const failing = new Set([steps[0].label, steps.at(-1).label]);
  const failed = run(steps, (step) => {
    seen.push(step.label);
    return !failing.has(step.label);
  });
  assert.deepEqual(seen, steps.map((step) => step.label));
  assert.deepEqual(failed, [steps[0].label, steps.at(-1).label]);
});

test("a clean run reports no failures", () => {
  assert.deepEqual(run(plan(), () => true), []);
});

// Fake `cargo` and `bun` that exit with the given codes, ahead of the real ones on PATH.
function fakeTools(t, codes) {
  const bin = mkdtempSync(join(tmpdir(), "gespan-audit-"));
  t.after(() => rmSync(bin, { recursive: true, force: true }));
  for (const [tool, code] of Object.entries(codes)) {
    writeFileSync(join(bin, tool), `#!/bin/sh\nexit ${code}\n`);
    chmodSync(join(bin, tool), 0o755);
  }
  return { ...process.env, PATH: `${bin}:${process.env.PATH}` };
}

function runCli(env) {
  return spawnSync(process.execPath, [join(root, "scripts/audit.mjs")], { cwd: root, env, encoding: "utf8" });
}

const posixOnly = { skip: process.platform === "win32" && "fake tools are shell scripts" };

test("the CLI exits 1 and names the failed audits when one fails", posixOnly, (t) => {
  const result = runCli(fakeTools(t, { cargo: 0, bun: 1 }));
  assert.equal(result.status, 1, result.stdout + result.stderr);
  assert.match(result.stderr, /Audit failed for: bun audit \(root\), bun audit \(mobile\)/);
  assert.doesNotMatch(result.stderr, /cargo audit/);
});

test("the CLI exits 0 when every audit passes", posixOnly, (t) => {
  const result = runCli(fakeTools(t, { cargo: 0, bun: 0 }));
  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.match(result.stdout, /No known vulnerabilities in any lockfile/);
});
