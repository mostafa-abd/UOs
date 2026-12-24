#!/usr/bin/env bash
# Makes ../config/includes.chroot/usr/share/universal-os/android/frames.apk out of this folder.
# Run it after a change here and commit both. Needs the SDK of Android (ANDROID_HOME) and Java.
set -euo pipefail
export LC_ALL=C.UTF-8

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
out="${1:-$here/../config/includes.chroot/usr/share/universal-os/android/frames.apk}"
sdk="${ANDROID_HOME:?Set ANDROID_HOME to the folder of the SDK}"
platform="$(find "$sdk/platforms" -name android.jar | sort -V | tail -n 1)"
PATH="$(find "$sdk/build-tools" -mindepth 1 -maxdepth 1 | sort -V | tail -n 1):$PATH"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
aapt2 compile --dir "$here/res" -o "$work/res.zip"
aapt2 link -I "$platform" --manifest "$here/AndroidManifest.xml" --auto-add-overlay -o "$work/plain.apk" "$work/res.zip"
zipalign -f 4 "$work/plain.apk" "$work/aligned.apk"
# Android wants a signature, but trusts the overlay because of its place. So the key is thrown away.
keytool -genkeypair -keystore "$work/key" -storepass throwaway -alias one -dname 'CN=Universal OS' \
  -keyalg EC -groupname secp256r1 -validity 20000 2> /dev/null
mkdir -p "$(dirname "$out")"
apksigner sign --ks "$work/key" --ks-pass pass:throwaway --v4-signing-enabled false --out "$out" "$work/aligned.apk"
