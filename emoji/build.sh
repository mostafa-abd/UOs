#!/usr/bin/env bash
# Makes the emoji of the system as the Debian package "universal-os-emoji": build.sh OUT
# Needs git, dpkg-deb, python3-fonttools, python3-pil and pngquant, and gets about 190 MB of pictures.
# They stay in the folder CACHE, so the next time is faster.
set -euo pipefail
umask 022
export LC_ALL=C.UTF-8
[ $# = 1 ] || { sed -n '2,4s/^# //p' "${BASH_SOURCE[0]}"; exit 2; }

# Which emoji the system has:
#   fluent   Fluent Emoji of Microsoft in 3D, and Noto in 3D for what it does not have
#   noto-3d  Noto Emoji of Google in 3D
#   noto     Noto Emoji as in Debian, but the newest ones
SET="${SET:-fluent}"
# Goes up with every change here, also of the set.
version=2026.12.1

fluent=1ffb34c752ecf5d402f04cfb4b392c77f57c54bc
noto=3f09871afd5de7289104b2feb6192f5c196af32a

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
out="$(realpath -m "$1")"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cache="${CACHE:-$work/cache}"
root="$work/root"
doc="$root/usr/share/doc/universal-os-emoji"
fonts="$root/usr/share/fonts/truetype/universal-os-emoji"

# Gets some folders of one state of a repository. The name of the state is its checksum.
get() {
  local name="$1" commit="$2" url="$3"
  shift 3
  local place="$cache/$name-$commit"
  [ -f "$place/.ready" ] && return
  rm -rf "$place"
  git init --quiet "$place"
  git -C "$place" remote add origin "$url"
  git -C "$place" config core.autocrlf false
  git -C "$place" sparse-checkout set --no-cone "$@"
  git -C "$place" fetch --quiet --depth 1 --filter=blob:none origin "$commit"
  git -C "$place" -c advice.detachedHead=false checkout --quiet "$commit"
  touch "$place/.ready"
}

get noto "$noto" https://github.com/googlefonts/noto-emoji.git '/3D/png/128/' '/2D/fonts/NotoColorEmoji.ttf' '/2D/fonts/LICENSE'
get fluent "$fluent" https://github.com/microsoft/fluentui-emoji.git '/assets/*/metadata.json' '/assets/**/3D/*.png' '/LICENSE'

mkdir -p "$root/DEBIAN" "$doc" "$fonts" "$out"
source="$cache/noto-$noto/2D/fonts/NotoColorEmoji.ttf"
round="$cache/noto-$noto/3D/png/128"
case "$SET" in
  fluent) python3 "$here/font.py" "$source" "$fonts/NotoColorEmoji.ttf" --noto "$round" --fluent "$cache/fluent-$fluent/assets" ;;
  noto-3d) python3 "$here/font.py" "$source" "$fonts/NotoColorEmoji.ttf" --noto "$round" ;;
  noto) cp "$source" "$fonts/NotoColorEmoji.ttf" ;;
  *) echo "There is no set \"$SET\"." >&2; exit 2 ;;
esac

cat "$here/package/copyright" > "$doc/copyright"
printf '\nNoto Emoji, %s:\n\n' "$noto" >> "$doc/copyright"
cat "$cache/noto-$noto/2D/fonts/LICENSE" >> "$doc/copyright"
if [ "$SET" = fluent ]; then
  printf '\nFluent Emoji, %s:\n\n' "$fluent" >> "$doc/copyright"
  cat "$cache/fluent-$fluent/LICENSE" >> "$doc/copyright"
fi

size="$(du -sk --apparent-size "$root" | cut -f 1)"
sed -e "s/@VERSION@/$version/" -e "s/@SIZE@/$size/" "$here/package/control" > "$root/DEBIAN/control"
# The same sources give the same package.
SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-1798243200}"
export SOURCE_DATE_EPOCH
# The pictures are packed already.
dpkg-deb --root-owner-group -Zxz -z6 --build "$root" "$out/universal-os-emoji_${version}_all.deb"
