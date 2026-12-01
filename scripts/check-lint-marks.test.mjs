import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("./check-lint-marks.sh", import.meta.url));
// A hook's GIT_DIR must not reach the temporary repository.
const env = {
  ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_"))),
  GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1",
  GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@example.com", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@example.com",
};
const mark = (lint, kind = "expect") => `#[${kind}(clippy::${lint}, reason = "older than the limit")]\nfn f() {}\n`;
const workspace = `[workspace]
members = ["crates/*"]

[workspace.lints.clippy]
too_many_lines = "warn"
struct_excessive_bools = "warn"
fn_params_excessive_bools = "warn"

[workspace.dependencies]
`;
const start = {
  "Cargo.toml": workspace,
  "clippy.toml": "too-many-lines-threshold = 150\nmax-struct-bools = 7\n",
  "crates/a/Cargo.toml": '[package]\nname = "a"\n\n[lints]\nworkspace = true\n',
  "crates/a/src/lib.rs": mark("too_many_lines") + mark("struct_excessive_bools"),
};

/** Commits `start`, then `changes` (null deletes), and checks the second commit against the first. */
function check(t, changes, { base = "HEAD^1", from = start } = {}) {
  const root = mkdtempSync(join(tmpdir(), "lint-marks-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", args, { cwd: root, env, encoding: "utf8" });
  const commit = (files) => {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      if (text === null) rmSync(join(root, path));
      else writeFileSync(join(root, path), text);
    }
    git("add", "-A");
    git("commit", "-qm", "c", "--allow-empty");
  };
  git("init", "-q", "-b", "main");
  commit(from);
  commit(changes);
  const { status, stdout, stderr } = spawnSync("bash", [script, base], { cwd: root, env, encoding: "utf8" });
  return { code: status, text: stdout + stderr };
}
const passes = (t, changes, options) => {
  const { code, text } = check(t, changes, options);
  assert.equal(code, 0, text);
};
const fails = (t, changes, message, options) => {
  const { code, text } = check(t, changes, options);
  assert.notEqual(code, 0, text);
  assert.match(text, message);
};

test("the same marks or fewer pass, wherever they move", (t) => {
  passes(t, {});
  passes(t, { "crates/a/src/lib.rs": mark("struct_excessive_bools") });
  passes(t, { "crates/a/src/lib.rs": mark("struct_excessive_bools"), "crates/a/src/b.rs": mark("too_many_lines") });
});

test("one more mark fails with both counts, even when another lint lost one", (t) => {
  fails(t, { "crates/a/src/b.rs": mark("too_many_lines") }, /too_many_lines: 2 marks, at most 1/);
  fails(t, { "crates/a/src/lib.rs": mark("too_many_lines") + mark("too_many_lines") }, /too_many_lines: 2 marks, at most 1/);
  fails(t, { "crates/a/src/b.rs": mark("fn_params_excessive_bools") }, /fn_params_excessive_bools: 1 marks?, at most 0/);
});

test("other ways to silence a lint count as marks", (t) => {
  fails(t, { "crates/a/src/b.rs": mark("too_many_lines", "allow") }, /too_many_lines: 2 marks/);
  fails(t, { "crates/a/src/b.rs": "#![allow(\n    clippy::too_many_lines,\n)]\n" }, /too_many_lines: 2 marks/);
  fails(t, { "crates/a/src/b.rs": "#[allow(clippy::unwrap_used, clippy::too_many_lines, clippy::too_many_lines)]\n" }, /too_many_lines: 3 marks/);
  for (const group of ["all", "pedantic", "complexity"]) fails(t, { "crates/a/src/b.rs": `#![allow(clippy::${group})]\n` }, new RegExp(`clippy::${group}`));
});

test("a limit can fall but not rise or go", (t) => {
  passes(t, { "clippy.toml": "too-many-lines-threshold = 120\nmax-struct-bools = 5\n" });
  fails(t, { "clippy.toml": "too-many-lines-threshold = 151\nmax-struct-bools = 7\n" }, /too-many-lines-threshold: 151, at most 150/);
  fails(t, { "clippy.toml": "too-many-lines-threshold = 150\nmax-struct-bools = 7\nmax-fn-params-bools = 9\n" }, /max-fn-params-bools: 9, at most 3/);
  fails(t, { "clippy.toml": "too-many-lines-threshold = 150\n# max-struct-bools = 7\n" }, /max-struct-bools/);
  fails(t, { "clippy.toml": "too-many-lines-threshold = many\nmax-struct-bools = 7\n" }, /too-many-lines-threshold/);
});

test("a lint can't be dropped or allowed, or its limits hidden", (t) => {
  fails(t, { "Cargo.toml": workspace.replace('too_many_lines = "warn"\n', "") }, /too_many_lines/);
  fails(t, { "Cargo.toml": workspace.replace('too_many_lines = "warn"', 'too_many_lines = "allow"') }, /too_many_lines/);
  fails(t, { "crates/a/Cargo.toml": '[package]\nname = "a"\n' }, /crates\/a\/Cargo\.toml/);
  fails(t, { "crates/b/Cargo.toml": '[package]\nname = "b"\n' }, /crates\/b\/Cargo\.toml/);
  fails(t, { "crates/a/clippy.toml": "too-many-lines-threshold = 9000\n" }, /crates\/a\/clippy\.toml/);
  fails(t, { "crates/a/.clippy.toml": "too-many-lines-threshold = 9000\n" }, /crates\/a\/\.clippy\.toml/);
});

test("a stricter level and a deleted crate pass", (t) => {
  passes(t, { "Cargo.toml": workspace.replace('too_many_lines = "warn"', 'too_many_lines = "deny"') });
  const two = { ...start, "crates/b/Cargo.toml": '[package]\nname = "b"\n\n[lints]\nworkspace = true\n' };
  passes(t, { "crates/b/Cargo.toml": null }, { from: two });
});

test("the change that adds the limits has no marks to compare with", (t) => {
  passes(t, start, { from: { "README.md": "x\n" } });
});

test("an unknown base fails instead of passing", (t) => {
  fails(t, {}, /base commit/, { base: "a".repeat(40) });
  fails(t, {}, /base commit/, { base: "" });
});
