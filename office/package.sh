#!/usr/bin/env bash
# Packs the four programs as the Debian package "universal-os-office": package.sh PROGRAMS OUT
# PROGRAMS holds a folder with the output of build.sh for each program, as in sources.txt.
# Needs dpkg-dev. The version is in package/version, and only goes up.
set -euo pipefail
umask 022
export LC_ALL=C.UTF-8
[ $# = 2 ] || { sed -n '2,4s/^# //p' "${BASH_SOURCE[0]}"; exit 2; }
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
programs="$(realpath "$1")" out="$(realpath -m "$2")"
version="$(cat "$here/package/version")"

# The date of the last change in this folder, so the same sources give the same package.
SOURCE_DATE_EPOCH="${SOURCE_DATE_EPOCH:-$(git -c safe.directory='*' -C "$here" log -1 --format=%ct -- .)}"
export SOURCE_DATE_EPOCH

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
root="$work/root"
share="$root/usr/share"
mkdir -p "$root/usr/bin" "$root/DEBIAN" "$share/applications" "$share/icons/hicolor/scalable/apps" "$share/universal-os-office" "$out"

while read -r name _ commit ours; do
  install "$programs/$name/$name" "$root/usr/bin/universal-os-$ours"
  mkdir -p "$share/doc/universal-os-office/$ours"
  cp -r "$programs/$name/licences/." "$share/doc/universal-os-office/$ours/"
  echo "$ours: made from $name at $commit"
done < <(grep '^[^#]' "$here/sources.txt") > "$work/made-of"

install -m 644 "$here"/package/applications/*.desktop "$share/applications/"
install -m 644 "$here"/package/icons/*.svg "$share/icons/hicolor/scalable/apps/"
echo "$version" > "$share/universal-os-office/version"
cat "$here/package/copyright" "$work/made-of" > "$share/doc/universal-os-office/copyright"
# These texts are long, and hardly anybody reads them on this computer.
find "$share/doc" -type f -size +8k ! -name copyright -exec gzip -9n {} +

# The libraries that the programs are linked to. What they open while they run is in "control".
mkdir "$work/debian" && touch "$work/debian/control"
depends="$(cd "$work" && dpkg-shlibdeps -O "$root"/usr/bin/* | sed -n 's/^shlibs:Depends=//p')"
size="$(du -sk --apparent-size "$root" | cut -f 1)"
sed -e "s/@VERSION@/$version/" -e "s/@SIZE@/$size/" -e "s/@DEPENDS@/$depends/" "$here/package/control" > "$root/DEBIAN/control"

find "$root" -type d -exec chmod 755 {} +
package="universal-os-office_${version}_amd64.deb"
dpkg-deb --root-owner-group -Zxz -z9 --build "$root" "$out/$package"
(cd "$out" && sha256sum "$package" | tee "$package.sha256")
