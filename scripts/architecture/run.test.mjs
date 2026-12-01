import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const cli = fileURLToPath(new URL("./run.mjs", import.meta.url));
// A hook's GIT_DIR or CI's own base must not reach the temporary repository.
const env = {
  ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith("GIT_") && name !== "CI")),
  GIT_CONFIG_GLOBAL: "/dev/null", GIT_CONFIG_NOSYSTEM: "1",
  GIT_AUTHOR_NAME: "t", GIT_AUTHOR_EMAIL: "t@example.com", GIT_COMMITTER_NAME: "t", GIT_COMMITTER_EMAIL: "t@example.com",
};
const lines = (count) => Array.from({ length: count }, (_, i) => `line ${i}\n`).join("");

/** A temporary repository whose first commit holds `files` and, if given, the baseline. */
function repository(t, files, baseline) {
  const root = mkdtempSync(join(tmpdir(), "architecture-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const git = (...args) => execFileSync("git", args, { cwd: root, env, encoding: "utf8" });
  const write = (path, text) => {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  };
  const list = (entries) => write("scripts/architecture/baseline.json", JSON.stringify(entries));
  const commit = () => { git("add", "-A"); git("commit", "-qm", "c"); };
  git("init", "-q", "-b", "main");
  write("scripts/architecture/exceptions.json", "{}");
  for (const [path, count] of Object.entries(files)) write(path, lines(count));
  if (baseline) list(baseline);
  commit();
  const run = (...args) => {
    const result = spawnSync(process.execPath, [cli, ...args], { cwd: root, env, encoding: "utf8" });
    return { code: result.status, text: result.stdout + result.stderr };
  };
  return { root, git, write, list, commit, run };
}

test("an oversize new file fails and is named", (t) => {
  const repo = repository(t, { "a.rs": 10 }, {});
  assert.equal(repo.run("--base", "HEAD").code, 0);
  repo.write("src/new.rs", lines(1001));
  repo.commit();
  const { code, text } = repo.run("--base", "HEAD^1");
  assert.equal(code, 1);
  assert.match(text, /src\/new\.rs.*1001/);
});

test("a name with spaces and non-ASCII letters is counted", (t) => {
  const repo = repository(t, { "a file é.rs": 1001 }, {});
  const { code, text } = repo.run("--base", "HEAD");
  assert.equal(code, 1);
  assert.match(text.normalize("NFC"), /a file é\.rs/);
});

test("an unknown base commit fails instead of passing", (t) => {
  const repo = repository(t, { "a.rs": 10 }, {});
  for (const args of [["--base", "a".repeat(40)], ["--base", "HEAD^1"], ["--base"], []]) {
    const { code, text } = repo.run(...args);
    assert.equal(code, 1, args.join(" "));
    assert.match(text, /base commit/);
  }
});

test("the first baseline is accepted because the base has none", (t) => {
  const repo = repository(t, { "a.rs": 1500 });
  repo.list({ "a.rs": 1500 });
  repo.commit();
  assert.equal(repo.run("--base", "HEAD^1").code, 0);
});

test("a missing or broken baseline fails", (t) => {
  const repo = repository(t, { "a.rs": 10 });
  assert.equal(repo.run("--base", "HEAD").code, 1);
  repo.write("scripts/architecture/baseline.json", "{ nope");
  const { code, text } = repo.run("--base", "HEAD");
  assert.equal(code, 1);
  assert.match(text, /baseline\.json/);
});

test("a renamed file keeps its allowance once --lower moves the entry", (t) => {
  const repo = repository(t, { "old.rs": 1500 }, { "old.rs": 1500 });
  mkdirSync(join(repo.root, "x"));
  repo.git("mv", "old.rs", "x/new.rs");
  const before = repo.run("--base", "HEAD");
  assert.equal(before.code, 1);
  assert.match(before.text, /--lower/);
  assert.equal(repo.run("--lower", "--base", "HEAD").code, 0);
  assert.deepEqual(JSON.parse(readFileSync(join(repo.root, "scripts/architecture/baseline.json"), "utf8")), { "x/new.rs": 1500 });
  repo.commit();
  assert.equal(repo.run("--base", "HEAD^1").code, 0);
});

test("a copy of an oversize file gets no allowance", (t) => {
  const repo = repository(t, { "old.rs": 1500 }, { "old.rs": 1500 });
  repo.git("config", "diff.renames", "copies");
  repo.write("copy.rs", lines(1500));
  repo.git("add", "-A");
  repo.run("--lower", "--base", "HEAD");
  const { code, text } = repo.run("--base", "HEAD");
  assert.equal(code, 1);
  assert.match(text, /copy\.rs/);
});

test("raising a baseline entry fails", (t) => {
  const repo = repository(t, { "a.rs": 1500 }, { "a.rs": 1500 });
  repo.write("a.rs", lines(1501));
  repo.list({ "a.rs": 1501 });
  repo.commit();
  const { code, text } = repo.run("--base", "HEAD^1");
  assert.equal(code, 1);
  assert.match(text, /a\.rs.*1501.*1500/);
});

test("--lower writes a sorted baseline, one entry a line", (t) => {
  const repo = repository(t, { "b.rs": 1200, "a.rs": 1400, "c.rs": 900 }, { "b.rs": 1300, "c.rs": 1100, "a.rs": 1500 });
  assert.equal(repo.run("--lower", "--base", "HEAD").code, 0);
  const text = readFileSync(join(repo.root, "scripts/architecture/baseline.json"), "utf8");
  assert.equal(text, '{\n  "a.rs": 1400,\n  "b.rs": 1200\n}\n');
});

test("symbolic links and files deleted but not committed are skipped", (t) => {
  const repo = repository(t, { "gone.rs": 10 }, {});
  symlinkSync("scripts", join(repo.root, "link.rs"));
  repo.git("add", "-A");
  rmSync(join(repo.root, "gone.rs"));
  assert.equal(repo.run("--base", "HEAD").code, 0);
});
