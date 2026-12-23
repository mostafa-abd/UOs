#!/usr/bin/env bash
# Builds the image of Universal OS. Run it inside Ubuntu or Debian: sudo ./build.sh
# With --check it only tells what is missing. Another work folder: sudo env WORK=/folder ./build.sh
set -euo pipefail
umask 022
export LC_ALL=C.UTF-8
# Under WSL the path also holds the folders of Windows. The build must not find programs there.
export PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
repo="$(dirname "$here")"
page="$repo/dist/universal-os.html"
work="${WORK:-/var/tmp/universal-os-build}"
target=x86_64-unknown-linux-gnu
out="$here/out"
iso=universal-os-amd64.hybrid.iso
includes=config/includes.chroot
space_needed=8 # GB, an estimate

live_build_oldest=1:20250505
live_build_file=live-build_20250505+deb13u1_all.deb
live_build_url=https://deb.debian.org/debian/pool/main/l/live-build
live_build_sum=58e09779881cbcc631c49ceb703413e0247a87db01823e597b2a1c40a2afd8f4

missing=()
need() { missing+=("$1"); }
has() { command -v "$1" > /dev/null; }

check_system() {
  if [ "$(uname -s)" != Linux ] || ! has dpkg || [ "$(dpkg --print-architecture)" != amd64 ]; then
    echo 'This needs Ubuntu or Debian on a 64-bit PC. On Windows, run it inside WSL.' >&2
    exit 1
  fi
}

check_tools() {
  has debootstrap || need 'debootstrap. Install it with: sudo apt install debootstrap'
  has cargo && has cc || need 'cargo and gcc. Install them with: sudo apt install cargo gcc libc6-dev'
  has rsync || need 'rsync. Install it with: sudo apt install rsync'
  has gpgv || has sqv || has sopv || need 'gpgv. Install it with: sudo apt install gpgv'
  if ! compgen -G '/usr/share/keyrings/debian-archive-keyring.*' > /dev/null; then
    need 'the keys of Debian, which Ubuntu does not trust by itself. Install them with:
    sudo apt install debian-archive-keyring'
  fi

  local version
  version="$(dpkg-query -W -f='${Version}' live-build 2> /dev/null || true)"
  if [ -z "$version" ] || dpkg --compare-versions "$version" lt "$live_build_oldest"; then
    need "live-build from Debian 13 (found: ${version:-none}). The one in Ubuntu is an old fork
  that cannot make an image for computers with UEFI. Install Debian's package with:
    cd /tmp
    wget $live_build_url/$live_build_file
    echo '$live_build_sum  $live_build_file' | sha256sum --check
    sudo apt install ./$live_build_file
  If the file is gone, Debian has a newer one in the same folder."
  fi
}

check_files() {
  if [ ! -f "$page" ]; then
    need 'the shell, dist/universal-os.html. Build it in the main folder with:
    npm ci && npm run build'
  elif [ -n "$(find "$repo/shell" -type f -newer "$page" -print -quit)" ]; then
    echo 'Note: the shell changed after dist/universal-os.html was built. Run "npm run build".' >&2
  fi

  local theme="$here/$includes/usr/share/plymouth/themes/universal-os"
  if [ ! -f "$theme/universal-os.plymouth" ] || [ ! -f "$theme/universal-os.script" ]; then
    need 'the start-up screen. The folder of the Plymouth theme "universal-os" is not complete.'
  fi
}

check_work_folder() {
  case "$work" in
    /mnt/* | / | *[[:space:]]* | [!/]*)
      need "a work folder on the disk of Linux, as a full path without spaces. Not this: $work"
      return
      ;;
  esac

  local parent="$work"
  while [ ! -d "$parent" ]; do parent="$(dirname "$parent")"; done
  if findmnt -no OPTIONS -T "$parent" | grep -Eqw 'nodev|noexec'; then
    need "a work folder that may hold programs and devices. This one is mounted without: $work"
  fi

  local free
  free="$(df --output=avail -BG "$parent" | tail -n 1 | tr -dc 0-9)"
  if [ "$free" -lt "$space_needed" ]; then
    need "free space: about $space_needed GB in $work. There are $free GB."
  fi
}

# Bash reads a script while it runs. As a function it is read as a whole first, so changing this
# file during a build does no harm.
main() {
  check_only=no
  case "${1:-}" in
    '') ;;
    --check) check_only=yes ;;
    *)
      sed -n '2,3s/^# //p' "${BASH_SOURCE[0]}"
      exit 2
      ;;
  esac

  check_system
  check_tools
  check_files
  check_work_folder

  if [ "${#missing[@]}" -gt 0 ]; then
    echo 'The image cannot be built yet. Missing:' >&2
    printf '\n- %s\n' "${missing[@]}" >&2
    exit 1
  fi
  if [ "$check_only" = yes ]; then
    echo 'Everything is here. Build the image with: sudo ./build.sh'
    exit 0
  fi
  if [ "$(id -u)" != 0 ]; then
    echo 'Building a system needs root. Run: sudo ./build.sh' >&2
    exit 1
  fi

  # Only a folder this script made is ever cleaned, and never while the build is still mounted in it.
  if [ -d "$work" ] && [ ! -f "$work/.universal-os" ] && [ -n "$(ls -A "$work")" ]; then
    echo "$work holds other files. Choose another folder with WORK=/folder." >&2
    exit 1
  fi
  if grep -qF " $work/" /proc/mounts; then
    echo "An earlier build is still mounted in $work. Restart Linux (in Windows: wsl --shutdown)." >&2
    exit 1
  fi

  mkdir -p "$work"
  touch "$work/.universal-os"
  cd "$work"
  # Downloaded packages stay in cache/, so the next build is faster.
  if [ -d config ]; then lb clean; fi
  rm -rf auto config .build "$iso"

  # Files from a Windows disk can all look executable, so the rights are set again here.
  cp -r "$here/auto" "$here/config" .
  install -D -m 644 "$page" "$includes/usr/share/universal-os/index.html"
  # Linked without shared libraries, so it does not need those of the system it was built on.
  CARGO_TARGET_DIR="$work/cargo" RUSTFLAGS='-C target-feature=+crt-static' \
    cargo build --release --locked --target "$target" --manifest-path "$repo/system/Cargo.toml"
  install -D -m 755 "$here/measure.sh" "$includes/usr/bin/universal-os-measure"
  find auto config -type d -exec chmod 755 {} +
  find auto config -type f -exec chmod 644 {} +
  grep -rlIZ '^#!' auto config | xargs -0 chmod 755
  for program in bridge installer keeper android; do
    install -D -m 755 "$work/cargo/$target/release/universal-os-$program" "$includes/usr/libexec/universal-os/$program"
  done

  lb config
  lb build 2>&1 | tee build.log

  if [ ! -f "$iso" ]; then
    echo "The build ended without an image. Read $work/build.log." >&2
    exit 1
  fi

  mkdir -p "$out"
  cp "$iso" "$out/"
  (cd "$out" && sha256sum "$iso" > "$iso.sha256")
  if [ -n "${SUDO_UID:-}" ]; then
    chown -R "$SUDO_UID:${SUDO_GID:-$SUDO_UID}" "$out" 2> /dev/null || true
  fi
  echo "Done: $out/$iso ($(du -h "$out/$iso" | cut -f 1))"
}

main "$@"; exit
