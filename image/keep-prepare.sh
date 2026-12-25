#!/usr/bin/env bash
# Makes what test-keep.py needs. The trial has its own update server and keys that are thrown away.
#   ./keep-prepare.sh keys <folder>                      new keys
#   ./keep-prepare.sh old <commit> <keys> <folder>       the sources of an earlier version, for this server
#   ./keep-prepare.sh packages <package> <keys> <folder> this version, one after it that takes long, and
#                                                        one that says it is ready for the next Debian
# See ../.github/workflows/keep.yml.
set -euo pipefail
umask 022
export LC_ALL=C.UTF-8

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# How a computer in QEMU sees the one that it runs on.
server=10.0.2.2

# $1 a folder with the files of the package: they ask the server of the trial
use_server() {
  sed -i "s|^URIs: .*|URIs: http://$server:8141|" "$1"/*update.sources
  sed -i "s/origin \"mostafa-abd[^\"]*\"/origin \"$server\"/" "$2"
}

make_keys() {
  mkdir -p "$1"
  chmod 700 "$1"
  export GNUPGHOME="$1"
  gpg --batch --quiet --pinentry-mode loopback --passphrase 'only a test' --quick-gen-key trial@test ed25519 sign never
  gpg --armor --export trial@test > "$1/keys.asc"
  gpgconf --kill all
}

old_sources() {
  local commit="$1" keys="$2" folder="$3"
  git clone --quiet "$here/.." "$folder"
  cd "$folder"
  git checkout --quiet "$commit"
  use_server image/package image/config/includes.chroot/etc/apt/preferences.d/universal-os.pref
  cp "$keys/keys.asc" image/package/update-keys.asc
  # With the date of that version, so the one of now counts as newer.
  GIT_COMMITTER_DATE="$(git log -1 --format=%cI)" git -c user.name=Trial -c user.email=trial@test commit --quiet --all --message 'The server of the trial' --allow-empty
  git add --force image/package/update-keys.asc
  GIT_COMMITTER_DATE="$(git log -1 --format=%cI)" git -c user.name=Trial -c user.email=trial@test commit --quiet --message 'The keys of the trial' || true
}

packages() {
  local package keys="$2" out="$3" tree version at slow=()
  package="$(realpath "$1")"
  mkdir -p "$out/this" "$out/next" "$out/site"
  tree="$(mktemp -d)"
  dpkg-deb -R "$package" "$tree"
  install -D -m 644 "$keys/keys.asc" "$tree/usr/share/keyrings/universal-os.asc"
  cp "$here/package/update.sources" "$tree/usr/share/universal-os/update.sources"
  use_server "$tree/usr/share/universal-os" "$tree/etc/apt/preferences.d/universal-os.pref"
  dpkg-deb --root-owner-group -Zgzip --build "$tree" "$out/this/$(basename "$package")" > /dev/null

  # As a release of ours after the next Debian is out. See test-base.py.
  version="$(dpkg-deb --field "$package" Version).base"
  cp -a "$tree" "$tree.base"
  sed -i -e "s/^Version: .*/Version: $version/" -e 's/^Universal-OS-Bases: .*/& forky/' "$tree.base/DEBIAN/control"
  echo "$version" > "$tree.base/usr/share/universal-os/version"
  mkdir -p "$out/base"
  dpkg-deb --root-owner-group -Zgzip --build "$tree.base" "$out/base/universal-os_${version}_amd64.deb" > /dev/null
  rm -rf "$tree.base"

  # The next one brings packages whose setup takes a while, so there is a middle to cut.
  version="$(dpkg-deb --field "$package" Version).next"
  for at in a b c d; do
    slow+=("universal-os-slow$at")
    local part="$tree.$at"
    mkdir -p "$part/DEBIAN" "$part/usr/share/universal-os-slow"
    head -c 6000000 /dev/urandom > "$part/usr/share/universal-os-slow/$at"
    printf 'Package: universal-os-slow%s\nVersion: 1\nArchitecture: amd64\nMaintainer: Test <test@test>\nDescription: Test\n' "$at" > "$part/DEBIAN/control"
    printf '#!/bin/sh\nsleep 5\n' > "$part/DEBIAN/postinst"
    cp "$part/DEBIAN/postinst" "$part/DEBIAN/preinst"
    chmod 755 "$part"/DEBIAN/p*inst
    dpkg-deb --root-owner-group -Zgzip --build "$part" "$out/next/universal-os-slow${at}_1_amd64.deb" > /dev/null
    rm -rf "$part"
  done
  sed -i -e "s/^Version: .*/Version: $version/" -e "s/^Depends: /&$(printf '%s, ' "${slow[@]}")/" "$tree/DEBIAN/control"
  echo "$version" > "$tree/usr/share/universal-os/version"
  echo "<!-- $version -->" | tee -a "$tree/etc/xdg/labwc/rc.xml" >> "$tree/usr/share/universal-os/index.html"
  dpkg-deb --root-owner-group -Zgzip --build "$tree" "$out/next/universal-os_${version}_amd64.deb" > /dev/null
  rm -rf "$tree"

  cat > "$out/publish" << END
#!/bin/sh
# Shows a package, and those that lie beside it, on the server.
export GNUPGHOME='$keys' KEYS='$keys/keys.asc' KEY_PASSWORD='only a test'
exec '$here/repository.sh' make "\$(dirname "\$1")"/*.deb "\$2"
END
  chmod +x "$out/publish"
}

case "${1:-} $#" in
  'keys 2') make_keys "$(realpath -m "$2")" ;;
  'old 4') old_sources "$2" "$(realpath "$3")" "$(realpath -m "$4")" ;;
  'packages 4') packages "$2" "$(realpath "$3")" "$(realpath -m "$4")" ;;
  *)
    sed -n '2,7s/^# //p' "${BASH_SOURCE[0]}"
    exit 2
    ;;
esac
