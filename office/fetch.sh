#!/usr/bin/env bash
# Gets the sources that sources.txt names and applies our patches: fetch.sh FOLDER
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[ $# = 1 ] || { sed -n '2s/^# //p' "${BASH_SOURCE[0]}"; exit 2; }
mkdir -p "$1" && cd "$1"

# One commit and nothing of its history. Git refuses content that does not fit the commit.
get() { # address, commit, folder
  mkdir -p "$3"
  git -C "$3" init -q
  git -C "$3" config core.autocrlf false
  git -C "$3" fetch -q --depth 1 "$1" "$2"
  git -C "$3" checkout -q --force FETCH_HEAD
  [ "$(git -C "$3" rev-parse HEAD)" = "$2" ] || { echo "$3 is not at $2" >&2; exit 1; }
}

while read -r name address commit; do
  case $name in ''|'#'*) continue ;; esac
  if [ "$name" = officecraft ]; then folder=.; else folder="vendor/$name"; rm -rf "$folder"; fi
  echo "$name $commit"
  get "$address" "$commit" "$folder"
  for patch in "$here/patches/$name"/*.patch; do
    [ -e "$patch" ] || continue
    echo "  ${patch##*/}"
    # Folders in folders: git apply works only from the top of a repository.
    git -C "$folder" apply --whitespace=nowarn "$patch"
  done
done < "$here/sources.txt"
