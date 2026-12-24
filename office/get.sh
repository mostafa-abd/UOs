#!/usr/bin/env bash
# Gets the package of uos Office that belongs to this state of the repository: get.sh FOLDER
# It is kept with a release on GitHub, and package/released has its checksum and its name.
set -euo pipefail
[ $# = 1 ] || { sed -n '2,3s/^# //p' "${BASH_SOURCE[0]}"; exit 2; }
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
read -r _ name < "$here/package/released"
version="${name#universal-os-office_}"
mkdir -p "$1" && cd "$1"
curl --fail --silent --show-error --location --remote-name \
  "https://github.com/mostafa-abd/universal-os/releases/download/office-${version%_amd64.deb}/$name"
sha256sum --check --quiet "$here/package/released" || { rm -f "$name"; exit 1; }
echo "$name"
