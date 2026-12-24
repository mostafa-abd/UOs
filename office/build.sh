#!/usr/bin/env bash
# Builds one program of uos Office: build.sh PROGRAM SOURCES OUT
# SOURCES is a folder made by fetch.sh. The program and its command line version go to OUT.
set -euo pipefail
[ $# = 3 ] || { sed -n '2,3s/^# //p' "${BASH_SOURCE[0]}"; exit 2; }
name=$1 out=$(realpath -m "$3")
cd "$2"

# Fonts come from the system, so CRAFT_FONTS_DIR stays empty: each program would bring about 100 MB.
unset CRAFT_FONTS_DIR
if [ -d craft-i18n ]; then
  export CRAFT_I18N_DIR="$PWD/craft-i18n" CRAFT_I18N_REQUIRED=1
fi

# The same sources give the same program: no dates and no folders of this computer in it.
SOURCE_DATE_EPOCH="$(git log -1 --format=%ct)"
export SOURCE_DATE_EPOCH
date="$(date -u -d "@$SOURCE_DATE_EPOCH" +%F)"
export "${name^^}_BUILD_DATE=$date" "${name^^}_BUILD_SHA=$(git rev-parse HEAD)"
export RUSTFLAGS="--remap-path-prefix=$PWD=/office --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=/cargo"

cargo build --release --locked -p "$name" -p "$name-cli"
mkdir -p "$out"
strip -o "$out/$name" "target/release/$name"
strip -o "$out/$name-cli" "target/release/$name-cli"
