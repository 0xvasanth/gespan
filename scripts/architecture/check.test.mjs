import assert from "node:assert/strict";
import { test } from "node:test";
import { check, counted, lineCount, lowered, moved } from "./check.mjs";

test("counts code, skips vendored code and fixtures", () => {
  assert.equal(counted("crates/a/src/lib.rs"), true);
  assert.equal(counted("vendor/gpui-pre/src/window.rs"), false);
  assert.equal(counted("crates/gespan-gpui/tests/fixtures/large-app.tsx"), false);
  assert.equal(counted("docs/board.md"), false);
});

test("line endings do not change the count", () => {
  assert.equal(lineCount(""), 0);
  assert.equal(lineCount("a\nb"), 2);
  assert.equal(lineCount("a\nb\n"), 2);
  assert.equal(lineCount("a\r\nb\r\n"), 2);
});

const run = (over) => check({ files: new Map(), baseline: new Map(), base: null,
  exceptions: new Map(), renames: new Map(), ...over });

test("a new file may have 1,000 lines but not 1,001", () => {
  assert.deepEqual(run({ files: new Map([["a.rs", 1000]]) }), []);
  assert.match(run({ files: new Map([["a.rs", 1001]]) })[0], /a\.rs.*1001/);
});

test("a listed file may shrink without lowering, but not grow", () => {
  const baseline = new Map([["a.rs", 1500]]);
  assert.deepEqual(run({ files: new Map([["a.rs", 1490]]), baseline, base: baseline }), []);
  assert.equal(run({ files: new Map([["a.rs", 1501]]), baseline, base: baseline }).length, 1);
});

test("the baseline cannot be raised or extended", () => {
  const files = new Map([["a.rs", 1600], ["b.rs", 1200]]);
  const problems = run({ files, baseline: files, base: new Map([["a.rs", 1500]]) });
  assert.equal(problems.length, 2);
});

test("an allowance follows a rename and cannot be used twice", () => {
  const base = new Map([["old.rs", 1500]]);
  const moved = { baseline: new Map([["x/new.rs", 1500]]), base, renames: new Map([["x/new.rs", "old.rs"]]) };
  assert.deepEqual(run({ ...moved, files: new Map([["x/new.rs", 1500]]) }), []);
  const both = new Map([["old.rs", 1500], ["x/new.rs", 1500]]);
  assert.equal(run({ ...moved, files: both, baseline: both }).length, 1);
});

test("an exception needs a reason and still has a limit", () => {
  const ex = (reason) => ({ files: new Map([["a.rs", 1100]]), exceptions: new Map([["a.rs", { limit: 1100, reason }]]) });
  assert.deepEqual(run(ex("Generated table, owner approved in review")), []);
  assert.equal(run(ex("")).length, 1);
  assert.equal(run({ ...ex("Generated table"), files: new Map([["a.rs", 1101]]) }).length, 1);
});

test("--lower only lowers", () => {
  const baseline = new Map([["a.rs", 1500], ["b.rs", 1200], ["gone.rs", 1300], ["up.rs", 1100]]);
  const files = new Map([["a.rs", 1400], ["b.rs", 900], ["up.rs", 1150]]);
  assert.deepEqual([...lowered(files, baseline)], [["a.rs", 1400], ["up.rs", 1100]]);
});

test("two files cannot both take one file's allowance", () => {
  const both = new Map([["x/a.rs", 1500], ["x/b.rs", 1500]]);
  const renames = new Map([["x/a.rs", "old.rs"], ["x/b.rs", "old.rs"]]);
  assert.equal(run({ files: both, baseline: both, base: new Map([["old.rs", 1500]]), renames }).length, 1);
});

test("an allowance or exception that isn't a whole number is refused, not ignored", () => {
  const files = new Map([["a.rs", 5000]]);
  for (const limit of ["1500", NaN, null, undefined, 1500.5]) {
    const listed = new Map([["a.rs", limit]]);
    assert.ok(run({ files, baseline: listed, base: listed }).length > 0, `baseline ${limit}`);
    const exceptions = new Map([["a.rs", { limit, reason: "Generated table" }]]);
    assert.ok(run({ files, exceptions }).length > 0, `exception ${limit}`);
  }
});

test("an exception does not let the baseline rise", () => {
  const base = new Map([["a.rs", 1500]]);
  const exceptions = new Map([["a.rs", { limit: 1600, reason: "Generated table" }]]);
  const files = new Map([["a.rs", 1600]]);
  assert.deepEqual(run({ files, baseline: base, base, exceptions }), []);
  assert.equal(run({ files, baseline: new Map([["a.rs", 9000]]), base, exceptions }).length, 1);
  assert.equal(run({ files, baseline: new Map([["a.rs", 1600]]), base: new Map(), exceptions }).length, 1);
});

test("an entry goes when its file goes", () => {
  const baseline = new Map([["gone.rs", 1500]]);
  assert.match(run({ baseline, base: baseline })[0], /gone\.rs.*--lower/);
});

test("a rename finds its allowance in the base once its entry is gone", () => {
  const files = new Map([["new.rs", 1500]]);
  const renames = new Map([["new.rs", "old.rs"]]);
  const base = new Map([["old.rs", 1500]]);
  assert.deepEqual([...moved(files, new Map(), base, renames)], [["new.rs", 1500]]);
  assert.deepEqual([...moved(files, new Map([["old.rs", 1400]]), base, renames)], [["new.rs", 1400]]);
  // The old file is still there, so this is a copy.
  assert.deepEqual([...moved(new Map([...files, ["old.rs", 1500]]), base, base, renames)], [["old.rs", 1500]]);
});
