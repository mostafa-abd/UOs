#!/bin/bash
# Packs the compiled program as a Flatpak, with the packaging of RSCode itself.
#
#   apps/code/build/flatpak.sh <folder made by prepare.mjs> <folder for the result>
set -euo pipefail
mkdir -p "$2"
out=$(cd "$2" && pwd)
cd "$1"
LINUX_FORMAT=folder OUT="$PWD/native/target/packed/app" port/tools/linux/package-linux
STORE_FORMAT=flatpak FLATPAK_UNSANDBOXED_ICON_CHECK=1 port/tools/linux/store-packages native/target/packed/app
mv native/target/packed/*.flatpak "$out/"
cd "$out"
sha256sum ./*.flatpak | tee SHA256SUMS
stat -c '%s %n' ./*.flatpak
