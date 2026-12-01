// Checks that no file grows past its limit.
// node scripts/architecture/run.mjs [--lower] [--base <commit>]
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { diffBase } from "../ci-impact.mjs";
import { check, counted, LIMIT, lineCount, lowered, moved } from "./check.mjs";

const BASELINE = "scripts/architecture/baseline.json";
const EXCEPTIONS = "scripts/architecture/exceptions.json";

class Refusal extends Error {}

const root = git(process.cwd(), "rev-parse", "--show-toplevel").trim();

try {
  process.exitCode = main(process.argv.slice(2));
} catch (error) {
  if (!(error instanceof Refusal)) throw error;
  console.error(error.message);
  process.exitCode = 1;
}

function main(args) {
  const base = baseCommit(args);
  const files = sizes();
  const renames = renamesSince(base);
  const baseline = readMap(BASELINE);
  const baseBaseline = mapAt(base, BASELINE);
  if (args.includes("--lower")) {
    const next = lowered(files, moved(files, baseline, baseBaseline, renames));
    writeFileSync(join(root, BASELINE), serialize(next));
    console.log(`${BASELINE}: ${next.size} files over ${LIMIT} lines`);
    return 0;
  }
  const exceptions = readMap(EXCEPTIONS);
  announceExceptions(exceptions, mapAt(base, EXCEPTIONS) ?? new Map());
  const problems = check({ files, baseline, base: baseBaseline, exceptions, renames });
  for (const problem of problems) console.error(problem);
  if (problems.length > 0) console.error(`After a rename or a split, run: node scripts/architecture/run.mjs --lower`);
  reportSlack(files, baseline);
  const over = [...files.values()].filter((lines) => lines > LIMIT).length;
  console.log(`${over} files over ${LIMIT} lines, ${problems.length} problems`);
  return problems.length > 0 ? 1 : 0;
}

/** A hint, not a failure: branches merge without being current. */
function reportSlack(files, baseline) {
  const next = lowered(files, baseline);
  const slack = [...baseline].filter(([path, allowed]) => next.get(path) !== allowed).length;
  if (slack > 0) console.log(`${slack} ${slack === 1 ? "entry is" : "entries are"} larger than needed; run node scripts/architecture/run.mjs --lower`);
}

/** The owner approves exceptions, so a new or raised one shows on the pull request. */
function announceExceptions(exceptions, before) {
  const title = "Size exception needs the owner's approval";
  for (const [path, exception] of exceptions) {
    if (!(exception?.limit > (before.get(path)?.limit ?? 0))) continue;
    const text = `${path}: ${exception.limit} lines. ${exception.reason ?? ""}`.replace(/\s+/g, " ");
    console.log(process.env.GITHUB_ACTIONS ? `::warning title=${title}::${text.replaceAll("%", "%25")}` : `${title}: ${text}`);
  }
}

/** The commit this change is measured against. Missing history must fail, never pass. */
function baseCommit(args) {
  const at = args.indexOf("--base");
  const named = at >= 0 ? (args[at + 1] ?? "") : (diffBase(process.env) ?? mergeBase());
  try {
    return git(root, "rev-parse", "--verify", "--quiet", "--end-of-options", `${named}^{commit}`).trim();
  } catch {
    throw new Refusal(`Can't find the base commit "${named}". Fetch more history, or name one with --base.`);
  }
}

function mergeBase() {
  try {
    return git(root, "merge-base", "HEAD", "origin/main").trim();
  } catch {
    throw new Refusal("Can't find the base commit: HEAD and origin/main share no history here. Fetch origin, or name one with --base.");
  }
}

function sizes() {
  const result = new Map();
  for (const entry of records(git(root, "ls-files", "-z", "--stage"))) {
    const [, mode, path] = /^(\d+) \S+ \d\t(.+)$/s.exec(entry);
    const isFile = mode.startsWith("100");
    if (isFile && counted(path) && existsSync(join(root, path))) result.set(path, lineCount(readFileSync(join(root, path), "utf8")));
  }
  return result;
}

/** New path to old path. -M overrides a user's diff.renames=copies; -l0 lifts the rename limit. */
function renamesSince(base) {
  const fields = records(git(root, "diff", "-M", "-l0", "--diff-filter=R", "--name-status", "-z", base, "--"));
  const result = new Map();
  for (let i = 0; i + 2 < fields.length; i += 3) result.set(fields[i + 2], fields[i + 1]);
  return result;
}

/** The file as `commit` has it, or null if that commit lacks it. */
function mapAt(commit, path) {
  if (git(root, "ls-tree", "--name-only", commit, "--", path).trim() === "") return null;
  return parse(git(root, "show", `${commit}:${path}`), `${path} at ${commit}`);
}

function readMap(path) {
  if (!existsSync(join(root, path))) throw new Refusal(`${path} is missing`);
  return parse(readFileSync(join(root, path), "utf8"), path);
}

function parse(text, name) {
  try {
    return new Map(Object.entries(JSON.parse(text)));
  } catch (error) {
    throw new Refusal(`${name} isn't valid JSON: ${error.message}`);
  }
}

function serialize(map) {
  const sorted = [...map].sort(([a], [b]) => (a < b ? -1 : 1));
  return `${JSON.stringify(Object.fromEntries(sorted), null, 2)}\n`;
}

function records(output) {
  return output.split("\0").filter((field) => field !== "");
}

function git(cwd, ...args) {
  return execFileSync("git", args, { cwd, encoding: "utf8", maxBuffer: 1 << 28, stdio: ["ignore", "pipe", "pipe"] });
}
