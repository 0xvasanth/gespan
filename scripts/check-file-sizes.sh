#!/usr/bin/env bash
# Checks file sizes with loq: scripts/check-file-sizes.sh [base commit]
# Given a base, HEAD must also pass the limits that commit had, so a change
# can't pass by raising its own.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=${1:-}

[ -f loq.toml ] || { echo "loq.toml is missing" >&2; exit 1; }
loq check --no-cache

[ -n "$base" ] || exit 0
git rev-parse --verify --quiet --end-of-options "$base^{commit}" >/dev/null ||
  { echo "Can't find the base commit $base. Fetch more history." >&2; exit 1; }
# The change that adds the limits is the only one with nothing to compare.
[ -n "$(git ls-tree --name-only "$base" -- loq.toml)" ] || exit 0

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
# A clean copy of HEAD, so this works on any checkout and leaves it alone. Not
# git archive: export-ignore would let a change hide a file.
GIT_INDEX_FILE="$tmp/index" git read-tree HEAD
GIT_INDEX_FILE="$tmp/index" git checkout-index --all --prefix="$tmp/tree/"
find "$tmp/tree" \( -name .gitignore -o -name .ignore -o -name loq.toml \) -exec rm {} +
git show "$base:loq.toml" >"$tmp/loq.toml"

# A renamed file keeps its limit. -M overrides a user's diff.renames=copies.
while IFS= read -r -d '' _ && IFS= read -r -d '' old && IFS= read -r -d '' new; do
  OLD="path = \"$old\"" NEW="path = \"$new\"" \
    awk '$0 == ENVIRON["OLD"] { $0 = ENVIRON["NEW"] } { print }' "$tmp/loq.toml" >"$tmp/next"
  mv "$tmp/next" "$tmp/loq.toml"
done < <(git diff -M -l0 --diff-filter=R --name-status -z "$base" HEAD --)

mv "$tmp/loq.toml" "$tmp/tree/loq.toml"
echo "Against the limits of $base:"
cd "$tmp/tree"
loq check --no-cache
