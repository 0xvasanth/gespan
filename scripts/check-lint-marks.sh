#!/usr/bin/env bash
# The Clippy limits in clippy.toml and Cargo.toml may only get stricter, and the
# marks on code that was already over them only fall.
# scripts/check-lint-marks.sh <base commit>
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${1:-}
git rev-parse --verify --quiet --end-of-options "$base^{commit}" >/dev/null ||
  { echo "Can't find the base commit $base. Fetch more history." >&2; exit 1; }

failed=0
fail() { echo "$1" >&2; failed=1; }
file() { git show "$1:$2" 2>/dev/null || true; }
# How often a lint is named in our Rust code, outside comments: expect, allow,
# on one line or many.
marks() {
  { git grep -hwF "clippy::$2" "$1" -- 'crates/*.rs' || [ $? -eq 1 ]; } |
    sed -e 's|//.*||' | { grep -owF "clippy::$2" || true; } | wc -l | tr -d ' '
}
limit() { file "$1" clippy.toml | sed -nE "s/^$2 = ([0-9]+)[[:space:]]*\$/\1/p"; }
level() { file "$1" Cargo.toml | awk '/^\[/ { on = ($0 == "[workspace.lints.clippy]") } on' | sed -nE "s/^$2 = \"(warn|deny|forbid)\"[[:space:]]*\$/\1/p"; }

# The change that adds the limits also adds the marks.
first=$([ -n "$(level "$base" too_many_lines)" ] && echo no || echo yes)

for lint in too_many_lines struct_excessive_bools fn_params_excessive_bools; do
  [ -n "$(level HEAD $lint)" ] || fail "Cargo.toml: [workspace.lints.clippy] must warn about $lint"
  [ $first = yes ] && continue
  now=$(marks HEAD $lint) before=$(marks "$base" $lint)
  [ "$now" -le "$before" ] || fail "clippy::$lint: $now marks, at most $before. Split the code instead, see CLAUDE.md."
done

# These would silence the lints above without naming them.
! git grep -nwF "clippy::pedantic" HEAD -- 'crates/*.rs' >&2 || fail "Don't silence all of clippy::pedantic: the lints above are in it."
while IFS= read -r path; do
  ! file HEAD "$path" | tr '\n' ' ' | grep -qE '(allow|expect)\(([^)]*[ ,])?warnings[ ,)]' || fail "$path: don't silence all warnings"
done < <(git grep -lwE "warnings" HEAD -- 'crates/*.rs' | sed 's/^HEAD://' || true)
! file HEAD Cargo.toml | awk '/^\[/ { on = ($0 == "[workspace.lints.clippy]") } on' | grep -n priority >&2 ||
  fail "Cargo.toml: a lint priority would let a group win over the limits"

check_limit() {
  local now before
  now=$(limit HEAD "$1") before=$(limit "$base" "$1")
  [ -n "$now" ] || { fail "clippy.toml: $1 must be a number"; return; }
  [ $first = yes ] || [ "$now" -le "${before:-0}" ] || fail "clippy.toml: $1: $now, at most $before"
}
check_limit too-many-lines-threshold
check_limit max-struct-bools
check_limit max-fn-params-bools

while IFS= read -r manifest; do
  file HEAD "$manifest" | tr -d '\r' | awk '$0 == "[lints]" { getline; if ($0 == "workspace = true") ok = 1 } END { exit !ok }' ||
    fail "$manifest: needs [lints] workspace = true"
done < <(git ls-tree -r --name-only HEAD -- crates | grep -E '^crates/[^/]+/Cargo\.toml$' || true)

# Clippy reads the nearest one, so it would replace the shared limits.
hidden=$(git ls-tree -r --name-only HEAD -- crates .clippy.toml | grep -E '(^|/)\.?clippy\.toml$' || true)
[ -z "$hidden" ] || fail "$hidden: limits belong in the root clippy.toml"

exit $failed
