// The file size limit, as pure functions. run.mjs reads the files and git.
export const LIMIT = 1000;

const CODE = /\.(rs|tsx?|jsx?|mjs|cjs|swift|kt|sh|py|css)$/;
const EXEMPT = /^vendor\/|(^|\/)fixtures?\//;

export const counted = (path) => CODE.test(path) && !EXEMPT.test(path);

export function lineCount(text) {
  if (text === "") return 0;
  return text.split("\n").length - (text.endsWith("\n") ? 1 : 0);
}

/**
 * What is wrong with the working tree, one sentence a problem.
 * `base` is the baseline of the commit this change builds on, or null if that
 * commit has none. Sizes are upper bounds, never exact: branches merge without
 * being current, so two that shrink the same file must not turn main red.
 */
export function check({ files, baseline, base, exceptions, renames }) {
  return [
    ...exceptionProblems(exceptions),
    ...baselineProblems({ files, baseline, base, renames }),
    ...sizeProblems({ files, baseline, exceptions }),
  ];
}

function exceptionProblems(exceptions) {
  const problems = [];
  for (const [path, exception] of exceptions) {
    if (!isLimit(exception?.limit)) problems.push(`${path}: its exception needs a whole-number limit`);
    if (typeof exception?.reason !== "string" || exception.reason.trim() === "")
      problems.push(`${path}: its exception needs a reason the owner approved`);
  }
  return problems;
}

// An exception has its own limit, so it never needs a baseline entry raised.
function baselineProblems({ files, baseline, base, renames }) {
  const problems = [];
  const spent = new Set();
  for (const [path, allowed] of baseline) {
    if (!isLimit(allowed)) {
      problems.push(`${path}: its baseline entry must be a whole number`);
      continue;
    }
    // Left behind, it would be an allowance for any later file of that name.
    if (!files.has(path)) {
      problems.push(`${path}: in the baseline but not in the tree; run node scripts/architecture/run.mjs --lower`);
      continue;
    }
    if (base === null) continue;
    const source = allowanceSource({ path, files, base, renames, spent });
    if (source === undefined) {
      problems.push(`${path}: added to the baseline at ${allowed} lines, which only a rename may do; split it by ownership, see CLAUDE.md`);
      continue;
    }
    spent.add(source);
    if (allowed > base.get(source))
      problems.push(`${path}: baseline raised to ${allowed} lines, it may only fall from ${base.get(source)}; split it by ownership, see CLAUDE.md`);
  }
  return problems;
}

/** The base entry this path may use: its own, or the one it was renamed from. */
function allowanceSource({ path, files, base, renames, spent }) {
  if (base.has(path)) return path;
  const old = renames.get(path);
  // A file that is still there kept its allowance, so this one is a copy.
  return old !== undefined && base.has(old) && !files.has(old) && !spent.has(old) ? old : undefined;
}

function sizeProblems({ files, baseline, exceptions }) {
  const problems = [];
  for (const [path, lines] of files) {
    const allowed = exceptions.get(path)?.limit ?? baseline.get(path) ?? LIMIT;
    if (isLimit(allowed) && lines > allowed)
      problems.push(`${path}: ${lines} lines, the limit is ${allowed}; split it by ownership, see CLAUDE.md`);
  }
  return problems;
}

const isLimit = (value) => Number.isInteger(value) && value > 0;

/** The baseline brought down to today's sizes. Never adds or raises an entry. */
export function lowered(files, baseline) {
  const result = new Map();
  for (const [path, allowed] of baseline) {
    const lines = files.get(path);
    if (lines !== undefined && lines > LIMIT) result.set(path, Math.min(lines, allowed));
  }
  return result;
}

/**
 * The baseline with each renamed file's entry under its new name. The base is
 * asked too: --lower may have dropped the old entry before git saw the rename.
 */
export function moved(files, baseline, base, renames) {
  const result = new Map(baseline);
  for (const [path, old] of renames) {
    const allowed = baseline.get(old) ?? base?.get(old);
    if (allowed === undefined || result.has(path) || files.has(old)) continue;
    result.set(path, allowed);
    result.delete(old);
  }
  return result;
}
