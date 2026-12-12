// Needs loq: cargo install loq --version 0.2.0 --locked
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("./check-file-sizes.sh", import.meta.url));
// A hook's GIT_DIR must not reach the temporary repository.
const env = {
  ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_"))),
  GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1",
  GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@example.com", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@example.com",
};
const lines = (count) => Array.from({ length: count }, (_, i) => `line ${i}\n`).join("");
const limits = (entries, extra = "") =>
  `${extra}[[rules]]\npath = ["**/*.rs"]\nmax_lines = 1000\n` +
  Object.entries(entries).map(([path, max]) => `\n[[rules]]\npath = "${path}"\nmax_lines = ${max}\n`).join("");

/** A temporary repository whose first commit holds `files` and, if given, the limits. */
function repository(t, files, config) {
  const root = mkdtempSync(join(tmpdir(), "file-sizes-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", args, { cwd: root, env, encoding: "utf8" });
  const write = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  const commit = () => { git("add", "-Af"); git("commit", "-qm", "c", "--allow-empty"); };
  git("init", "-q", "-b", "main");
  for (const [path, count] of Object.entries(files)) write(path, lines(count));
  if (config !== undefined) write("loq.toml", config);
  commit();
  const run = (...args) => {
    const { status, stdout, stderr } = spawnSync("bash", [script, ...args], { cwd: root, env, encoding: "utf8" });
    return { code: status, text: stdout + stderr };
  };
  return { root, git, write, commit, run };
}

test("a new file over the limit fails and is named", (t) => {
  const repo = repository(t, { "a.rs": 10 }, limits({}));
  assert.equal(repo.run("HEAD").code, 0);
  repo.write("src/new one.rs", lines(1001));
  repo.commit();
  const { code, text } = repo.run();
  assert.notEqual(code, 0);
  assert.match(text, /src\/new one\.rs/);
});

test("a listed file may shrink but not grow", (t) => {
  const repo = repository(t, { "a.rs": 1500 }, limits({ "a.rs": 1500 }));
  repo.write("a.rs", lines(1490));
  repo.commit();
  assert.equal(repo.run("HEAD^1").code, 0);
  repo.write("a.rs", lines(1501));
  repo.commit();
  assert.notEqual(repo.run("HEAD^1").code, 0);
});

test("a change can't pass by raising its own limit, under any of loq's rules", (t) => {
  const grown = { "raised": limits({ "a.rs": 1600 }), "excluded": limits({ "a.rs": 1500 }, 'exclude = ["a.rs"]\n'), "rule dropped": 'exclude = ["**"]\n', "glob": limits({ "a*": 9999 }) };
  for (const [name, config] of Object.entries(grown)) {
    const repo = repository(t, { "a.rs": 1500 }, limits({ "a.rs": 1500 }));
    repo.write("a.rs", lines(1600));
    repo.write("loq.toml", config);
    repo.commit();
    assert.equal(repo.run().code, 0, `${name}: passes its own limits`);
    const { code, text } = repo.run("HEAD^1");
    assert.notEqual(code, 0, name);
    assert.match(text, /limits of HEAD\^1[^]*a\.rs/, name);
  }
});

test("ignoring a tracked file doesn't hide it", (t) => {
  const repo = repository(t, { "a.rs": 10 }, limits({}));
  repo.write("big/b.rs", lines(1200));
  repo.write("big/.gitignore", "*.rs\n");
  repo.commit();
  assert.notEqual(repo.run("HEAD^1").code, 0);
});

test("marking a file export-ignore doesn't hide it", (t) => {
  const repo = repository(t, { "a.rs": 10 }, limits({}));
  repo.write("b.rs", lines(1200));
  repo.write("loq.toml", limits({ "b.rs": 1200 }));
  repo.write(".gitattributes", "b.rs export-ignore\n");
  repo.commit();
  assert.notEqual(repo.run("HEAD^1").code, 0);
});

test("a renamed file keeps its limit and a copy gets none", (t) => {
  const repo = repository(t, { "old name.rs": 1500 }, limits({ "old name.rs": 1500 }));
  mkdirSync(join(repo.root, "x"));
  repo.git("mv", "old name.rs", "x/new.rs");
  repo.write("loq.toml", limits({ "x/new.rs": 1500 }));
  repo.commit();
  assert.equal(repo.run("HEAD^1").code, 0);
  repo.write("y/copy.rs", readFileSync(join(repo.root, "x/new.rs"), "utf8"));
  repo.write("loq.toml", limits({ "x/new.rs": 1500, "y/copy.rs": 1500 }));
  repo.commit();
  assert.notEqual(repo.run("HEAD^1").code, 0);
});

test("the first limits are accepted, because the base has none", (t) => {
  const repo = repository(t, { "a.rs": 1500 });
  repo.write("loq.toml", limits({ "a.rs": 1500 }));
  repo.commit();
  assert.equal(repo.run("HEAD^1").code, 0);
});

test("missing limits or an unknown base fail instead of passing", (t) => {
  const repo = repository(t, { "a.rs": 10 }, limits({}));
  const { code, text } = repo.run("a".repeat(40));
  assert.notEqual(code, 0);
  assert.match(text, /base commit/);
  repo.git("rm", "-q", "loq.toml");
  repo.commit();
  assert.notEqual(repo.run("HEAD^1").code, 0);
});

test("the check leaves the checkout as it was", (t) => {
  const repo = repository(t, { "a.rs": 1500 }, limits({ "a.rs": 1500 }));
  repo.git("mv", "a.rs", "b.rs");
  repo.write("loq.toml", limits({ "b.rs": 1500 }));
  repo.commit();
  repo.run("HEAD^1");
  assert.equal(repo.git("status", "--porcelain", "--ignored"), "");
});
