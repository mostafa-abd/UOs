#!/usr/bin/env bash
# Gets one program at the commit in sources.txt, with our patches: fetch.sh PROGRAM FOLDER
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[ $# = 2 ] || { sed -n '2s/^# //p' "${BASH_SOURCE[0]}"; exit 2; }

# One commit and nothing of its history. Git refuses content that does not fit the commit.
get() { # address, commit, folder
  mkdir -p "$3"
  git -C "$3" init -q
  git -C "$3" config core.autocrlf false
  git -C "$3" fetch -q --depth 1 "$1" "$2"
  git -C "$3" checkout -q --force FETCH_HEAD
  [ "$(git -C "$3" rev-parse HEAD)" = "$2" ] || { echo "$3 is not at $2" >&2; exit 1; }
}

read -r address commit < <(awk -v name="$1" '$1 == name { print $2, $3 }' "$here/sources.txt")
[ -n "${commit:-}" ] || { echo "$1 is not in sources.txt" >&2; exit 1; }
echo "$1 $commit"
get "$address" "$commit" "$2"
if [ -f "$2/craft-i18n.rev" ]; then
  get https://github.com/storytold/craft-i18n "$(tr -d '[:space:]' < "$2/craft-i18n.rev")" "$2/craft-i18n"
fi
for patch in "$here/patches/$1"/*.patch; do
  [ -e "$patch" ] || continue
  echo "  ${patch##*/}"
  # In a folder below another repository, git apply would change nothing and say nothing.
  git -C "$2" apply --whitespace=nowarn "$patch"
done
