import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const cli = fileURLToPath(new URL("./run.mjs", import.meta.url));
// A hook's GIT_DIR or CI's own base must not reach the temporary repository.
const env = {
  ...Object.fromEntries(Object.entries(process.env).filter(([name]) => !/^(GIT|GITHUB)_|^BEFORE$/.test(name))),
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
  const runWith = (extra, ...args) => {
    const result = spawnSync(process.execPath, [cli, ...args], { cwd: root, env: { ...env, ...extra }, encoding: "utf8" });
    return { code: result.status, text: result.stdout + result.stderr };
  };
  const run = (...args) => runWith({}, ...args);
  return { root, git, write, list, commit, run, runWith };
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

test("a file deleted but not committed is skipped", (t) => {
  const repo = repository(t, { "gone.rs": 10 }, {});
  rmSync(join(repo.root, "gone.rs"));
  assert.equal(repo.run("--base", "HEAD").code, 0);
});

// Making a symbolic link needs Developer Mode on Windows.
test("a symbolic link is skipped", { skip: process.platform === "win32" }, (t) => {
  const repo = repository(t, { "a.rs": 10 }, {});
  symlinkSync("scripts", join(repo.root, "link.rs"));
  repo.git("add", "-A");
  assert.equal(repo.run("--base", "HEAD").code, 0);
});

test("a new or raised exception is announced on the pull request for the owner to approve", (t) => {
  const repo = repository(t, { "a.rs": 10, "b.rs": 10 }, {});
  const except = (entries) => repo.write("scripts/architecture/exceptions.json", JSON.stringify(entries));
  const announced = (text) => text.split("\n").filter((line) => /exception/i.test(line));
  const reason = "Generated\ntable";
  except({ "a.rs": { limit: 1100, reason } });
  repo.commit();
  const added = repo.runWith({ GITHUB_ACTIONS: "true" }, "--base", "HEAD^1");
  assert.equal(added.code, 0);
  assert.deepEqual(announced(added.text), ["::warning title=Size exception needs the owner's approval::a.rs: 1100 lines. Generated table"]);
  // Actions decodes %0A and the like, so a reason can't end the warning early.
  except({ "a.rs": { limit: 1100, reason: "100%0Afine" } });
  assert.deepEqual(announced(repo.runWith({ GITHUB_ACTIONS: "true" }, "--base", "HEAD^1").text), ["::warning title=Size exception needs the owner's approval::a.rs: 1100 lines. 100%250Afine"]);
  // Unchanged and lowered ones stay quiet; a raised one doesn't. Without Actions it is plain text.
  except({ "a.rs": { limit: 1050, reason }, "b.rs": { limit: 1100, reason } });
  repo.commit();
  except({ "a.rs": { limit: 1050, reason }, "b.rs": { limit: 1200, reason } });
  repo.commit();
  assert.deepEqual(announced(repo.run("--base", "HEAD^1").text), ["Size exception needs the owner's approval: b.rs: 1200 lines. Generated table"]);
});

test("--lower still finds a renamed file's allowance when it first ran before git add", (t) => {
  const repo = repository(t, { "old.rs": 1500 }, { "old.rs": 1500 });
  renameSync(join(repo.root, "old.rs"), join(repo.root, "new.rs"));
  repo.run("--lower", "--base", "HEAD");
  repo.git("add", "-A");
  assert.equal(repo.run("--base", "HEAD").code, 1);
  assert.equal(repo.run("--lower", "--base", "HEAD").code, 0);
  assert.equal(repo.run("--base", "HEAD").code, 0);
});

test("a deleted file's allowance can't be used by a later file of that name", (t) => {
  const repo = repository(t, { "a.rs": 3000 }, { "a.rs": 3000 });
  repo.git("rm", "-q", "a.rs");
  assert.equal(repo.run("--base", "HEAD").code, 1);
  repo.run("--lower", "--base", "HEAD");
  repo.commit();
  assert.equal(repo.run("--base", "HEAD^1").code, 0);
  repo.write("a.rs", lines(3000));
  repo.commit();
  assert.equal(repo.run("--base", "HEAD^1").code, 1);
});

test("entries larger than their files are pointed out, without failing", (t) => {
  const repo = repository(t, { "a.rs": 1400 }, { "a.rs": 1500 });
  const { code, text } = repo.run("--base", "HEAD");
  assert.equal(code, 0);
  assert.match(text, /1 entry .*--lower/);
});

test("in CI a push is measured from the commit before it, however many it has", (t) => {
  const repo = repository(t, { "a.rs": 10 }, {});
  const before = repo.git("rev-parse", "HEAD").trim();
  repo.write("a.rs", lines(5000));
  repo.list({ "a.rs": 5000 });
  repo.commit();
  repo.write("b.rs", lines(3));
  repo.commit();
  const push = { GITHUB_EVENT_NAME: "push", BEFORE: before };
  assert.match(repo.runWith(push).text, /a\.rs: added to the baseline/);
  assert.equal(repo.runWith(push).code, 1);
  assert.match(repo.runWith({ ...push, BEFORE: "a".repeat(40) }).text, /base commit/);
});

test("in CI a pull request is measured from the branch it merges into", (t) => {
  const repo = repository(t, { "a.rs": 10 }, {});
  repo.git("checkout", "-qb", "topic");
  repo.write("a.rs", lines(1500));
  repo.list({ "a.rs": 1500 });
  repo.commit();
  repo.write("b.rs", lines(3));
  repo.commit();
  repo.git("checkout", "-q", "main");
  repo.git("merge", "-q", "--no-ff", "-m", "m", "topic");
  assert.match(repo.runWith({ GITHUB_EVENT_NAME: "pull_request" }).text, /a\.rs: added to the baseline/);
});

test("in CI a run started by hand is measured from main", (t) => {
  const repo = repository(t, { "a.rs": 10 }, {});
  repo.git("update-ref", "refs/remotes/origin/main", "HEAD");
  repo.write("a.rs", lines(1500));
  repo.list({ "a.rs": 1500 });
  repo.commit();
  repo.write("b.rs", lines(3));
  repo.commit();
  assert.match(repo.runWith({ GITHUB_EVENT_NAME: "workflow_dispatch" }).text, /a\.rs: added to the baseline/);
});
