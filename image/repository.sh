#!/usr/bin/env bash
# Makes the signed place from which installed systems take new versions of Universal OS: a folder
# for a web server, see ../docs/releasing.md. The key that signs is the one in the keyring of gpg,
# with its password in the variable KEY_PASSWORD.
#   ./repository.sh make <package.deb>... <folder>    with a new version
#   ./repository.sh renew <folder>                    with what is online now, and a new date
# Needs apt-utils, gpg, gpgv and, for "renew", curl.
set -euo pipefail
umask 022
export LC_ALL=C.UTF-8

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
keys="${KEYS:-$here/package/update-keys.asc}"
suite=stable
# After these seconds (90 days) apt refuses the folder, so nobody can keep old versions in place for ever.
valid="${VALID:-7776000}"

# Prints the signed text, only if one of the keys that the systems know has signed it.
check_signature() {
  gpg --batch --quiet --yes --dearmor --output "$temp/keys.gpg" "$keys"
  gpgv --keyring "$temp/keys.gpg" --output - "$1" 2> "$temp/gpgv.log" || { cat "$temp/gpgv.log" >&2; return 1; }
}

make_repository() {
  local package packages=("${@:1:$#-1}") site="${!#}"
  local lists="$site/dists/$suite/main/binary-amd64"
  for package in "${packages[@]}"; do
    # The computers take nothing with another name from here.
    [[ "$(dpkg-deb --field "$package" Package)" =~ ^universal-os(-[a-z]+)?$ ]] || { echo "$package is not ours." >&2; exit 1; }
  done
  rm -rf "$site/pool" "$site/dists"
  mkdir -p "$site/pool" "$lists/by-hash/SHA256"
  cp "${packages[@]}" "$site/pool/"

  (cd "$site" && apt-ftparchive -o APT::FTPArchive::MD5=false -o APT::FTPArchive::SHA1=false packages pool) > "$lists/Packages"
  # A web server may still send an older file of the same name. Under its hash there is only one.
  cp "$lists/Packages" "$lists/by-hash/SHA256/$(sha256sum "$lists/Packages" | cut -d ' ' -f 1)"

  # Origin, Label and Suite must stay the same for ever: apt refuses a server that changes them.
  local about=(Origin='Universal OS' Label='Universal OS' Suite="$suite" Codename="$suite" Components=main
    Architectures=amd64 Acquire-By-Hash=yes ValidTime="$valid")
  (cd "$site/dists/$suite" && apt-ftparchive "${about[@]/#/-oAPT::FTPArchive::Release::}" \
    -o APT::FTPArchive::MD5=false -o APT::FTPArchive::SHA1=false -o APT::FTPArchive::SHA512=false release .) > "$temp/Release"
  gpg --batch --yes --pinentry-mode loopback --passphrase-file <(echo "${KEY_PASSWORD:-}") --digest-algo SHA512 --clearsign --output "$site/dists/$suite/InRelease" "$temp/Release"

  check_signature "$site/dists/$suite/InRelease" > "$temp/Release" ||
    { echo "The systems would refuse this: the key that signed is not in $keys." >&2; exit 1; }
  echo "Ready: $site with $(cd "$site/pool" && echo *.deb)"
  grep '^Valid-Until: ' "$temp/Release"
}

# Gets a file that must have this hash.
fetch() {
  curl --fail --silent --show-error --location --output "$3" "$1"
  echo "$2  $3" | sha256sum --check --quiet
}

renew() {
  local base url hash file files=()
  base="${BASE:-$(sed -n 's/^URIs: //p' "$here/package/update.sources")}"
  curl --fail --silent --show-error --location --output "$temp/InRelease" "$base/dists/$suite/InRelease"
  # Only what we have signed before is signed again.
  check_signature "$temp/InRelease" > "$temp/Release"
  hash="$(awk '$1 == "SHA256:" { on = 1; next } /^[^ ]/ { on = 0 } on && $3 == "main/binary-amd64/Packages" { print $1 }' "$temp/Release")"
  fetch "$base/dists/$suite/main/binary-amd64/by-hash/SHA256/$hash" "$hash" "$temp/Packages"
  while read -r url hash; do
    file="$temp/$(basename "$url")"
    fetch "$base/${url//+/%2B}" "$hash" "$file"
    files+=("$file")
  done < <(awk '$1 == "Filename:" { file = $2 } $1 == "SHA256:" { print file, $2 }' "$temp/Packages")
  make_repository "${files[@]}" "$1"
}

main() {
  temp="$(mktemp -d)"
  trap 'rm -rf "$temp"' EXIT
  [ -f "$keys" ] || { echo "The public keys are missing: $keys" >&2; exit 1; }
  case "${1:-} $#" in
    'renew 2') renew "$2" ;;
    'make '[3-9]) make_repository "${@:2}" ;;
    *) sed -n '2,7s/^# //p' "${BASH_SOURCE[0]}"; exit 2 ;;
  esac
}

main "$@"; exit
