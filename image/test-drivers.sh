#!/usr/bin/env bash
# Tries how drivers are installed: a small Debian on a disk in a file, with the real keeper and the
# real packages of Debian, in computers that are only written down. It downloads about 1 GB.
# Usage: sudo ./test-drivers.sh <universal-os-keeper> [folder for the work]
# Needs debootstrap, debian-archive-keyring and btrfs-progs.
set -euo pipefail
umask 022
export LC_ALL=C.UTF-8

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
[ $# -ge 1 ] && [ "$(id -u)" = 0 ] || { sed -n '2,5s/^# //p' "${BASH_SOURCE[0]}"; exit 2; }
keeper="$(realpath "$1")"
work="${2:-/var/tmp/universal-os-drivers}"
root="$work/root"
state="$root/var/lib/universal-os/drivers.json"
bad=0

mkdir -p "$root"
cd "$work"

finish() { umount --recursive "$root" 2> /dev/null || true; }
trap finish EXIT

check() {
  local what="$1"
  shift
  if "$@"; then echo "  ok      $what"; else echo "  NOT OK  $what"; bad=$((bad + 1)); fi
}
isnt() { ! "$@"; }

inside() { chroot "$root" env -i PATH=/usr/local/sbin:/usr/sbin:/usr/bin HOME=/root DEBIAN_FRONTEND=noninteractive "$@"; }
version_of() { inside dpkg-query -W -f '${Version}' "$1" 2> /dev/null || true; }
has() { [ -n "$(version_of "$1")" ]; }
all_is_well() { [ -z "$(inside dpkg --audit)" ]; }
says() { grep -qF "$1" "$state"; }

# ---------- The installed system ----------

if [ ! -f disk ]; then
  truncate -s 16G disk
  mkfs.btrfs -q disk
  mount -o compress=zstd:1 disk "$root"
  for name in @ @snapshots fresh; do btrfs -q subvolume create "$root/$name"; done
  debootstrap --variant=minbase --include=btrfs-progs,mount,grub-common,initramfs-tools,kmod,ca-certificates \
    --components=main,non-free-firmware --keyring=/usr/share/keyrings/debian-archive-keyring.gpg \
    trixie "$root/fresh" http://deb.debian.org/debian > debootstrap.log
  umount "$root"
fi

# $1 subvolume that starts
start_with() {
  umount --recursive "$root" 2> /dev/null || true
  mount -o "compress=zstd:1,subvol=$1" disk "$root"
  mount --rbind --make-rslave /dev "$root/dev"
  mount -t proc proc "$root/proc"
  mount --bind boot "$root/boot"
}

# A new system that runs in a computer without any device. $1 says which one it plays.
computer() {
  echo "$1"
  umount --recursive "$root" 2> /dev/null || true
  mount disk "$root"
  btrfs -q subvolume delete "$root/@" "$root"/@snapshots/*/ > /dev/null 2>&1 || true
  btrfs -q subvolume snapshot "$root/fresh" "$root/@" > /dev/null
  umount "$root"
  rm -rf boot
  mkdir -p boot/grub
  start_with @
  mkdir -p "$root/etc/universal-os" "$root/usr/lib/modules/6.0-test" "$root/usr/libexec/universal-os" "$root/usr/local/sbin"
  touch "$root/boot/vmlinuz-6.0-test" "$root/boot/initrd.img-6.0-test" "$root/kernel.log"
  echo '{"user":"mona","name":"Mona","encrypted":false,"luks":"","efi":null}' > "$root/etc/universal-os/installed.json"
  # Whoever goes back takes the people along, so there has to be one.
  chroot "$root" useradd --uid 1000 --create-home mona
  echo 'mona:one' | chroot "$root" chpasswd
  install "$keeper" "$root/usr/libexec/universal-os/keeper"
  # The kernel log of the played computer, and no real start menu.
  printf '#!/bin/sh\ncat /kernel.log\n' > "$root/usr/bin/journalctl"
  printf '#!/bin/sh\necho "$0 $*" >> /called\n' > "$root/usr/local/sbin/update-grub"
  chmod +x "$root/usr/bin/journalctl" "$root/usr/local/sbin/update-grub"
  cp /etc/resolv.conf "$root/etc/resolv.conf"
  echo 'deb http://deb.debian.org/debian trixie main non-free-firmware' > "$root/etc/apt/sources.list"
  cp "$here/config/archives/universal-os-backports.list" "$root/etc/apt/sources.list.d/"
  cp "$here/config/archives/universal-os-backports.pref" "$root/etc/apt/preferences.d/"
}

# $1 place, $2 the name that drivers are found by
device() {
  mkdir -p "$root/sys/bus/pci/devices/$1"
  echo "$2" > "$root/sys/bus/pci/devices/$1/modalias"
}

# What systemd does for the services. $1 what the keeper is asked for.
keeper() {
  mkdir -p "$root/run/universal-os-drivers"
  inside RUNTIME_DIRECTORY=/run/universal-os-drivers unshare --mount /usr/libexec/universal-os/keeper "$1" > log 2>&1 || true
  sed 's/^/          | /' log
}

# As if the user had pressed "Fix" for these.
fix() {
  mkdir -p "$root/var/lib/universal-os"
  printf '{"job":{"fix":["%s"]}}' "$1" > "$state"
  local before
  before="$(du -sm "$root/usr" "$root/var/lib" "$root/boot" | cut -f1 | paste -sd+ | bc)"
  keeper --drivers
  echo "          $(($(du -sm "$root/usr" "$root/var/lib" "$root/boot" | cut -f1 | paste -sd+ | bc) - before)) MB more on the disk"
}

# ---------- The computers ----------

computer 'A laptop whose Marvell Wi-Fi has no firmware'
device 0000:01:00.0 pci:v000011ABd00002B38sv000011ABsd00002B38bc02sc80i00
echo 'mwifiex_pcie 0000:01:00.0: Direct firmware load for mrvl/pcie8897_uapsta.bin failed with error -2' > "$root/kernel.log"
keeper --update
check 'the firmware came by itself' test -e "$root/usr/lib/firmware/mrvl/pcie8897_uapsta.bin"
check 'it is written down' says '"done":["firmware:firmware-libertas"]'
check 'the version from before is kept' test -s "$root/boot/universal-os/versions"
check 'the next start is not a trial' isnt test -e "$root/boot/universal-os/trial"
check 'no other places were added' isnt test -e "$root/etc/apt/sources.list.d/universal-os-drivers.sources"
rm "$state"
keeper --update
check 'it is not done twice' isnt grep -q Drivers log

computer 'A MacBook with Broadcom Wi-Fi'
device 0000:03:00.0 pci:v000014E4d000043A0sv0000106Bsd00000112bc02sc80i00
keeper --update
check 'a driver that is not free does not come by itself' isnt has broadcom-sta-dkms
fix broadcom
check 'the driver was built' test -n "$(find "$root/usr/lib/modules" -name 'wl.ko*')"
check 'nothing is half installed' all_is_well
check 'the next start is a trial' grep -q '^uos_trial=1' "$root/boot/grub/grubenv"
check 'and knows the version from before' grep -q "^uos_before=$(cut -d' ' -f1 "$root/boot/universal-os/versions")" "$root/boot/grub/grubenv"

echo 'The desktop never came, and the version from before was started'
name="$(cut -d' ' -f1 "$root/boot/universal-os/versions")"
sed -i 's/"boot":"[^"]*"/"boot":"another"/' "$root/boot/universal-os/trial"
start_with "@snapshots/$name"
keeper --drivers
check 'the trial is over' isnt test -e "$root/boot/universal-os/trial"
check 'the menu forgets it' isnt grep -q '^uos_' "$root/boot/grub/grubenv"
check 'it is known what did not work' grep -qx broadcom "$root/boot/universal-os/failed-drivers"
start_with @
check 'the version from before is the normal one' isnt has broadcom-sta-dkms
check 'updates go on' isnt grep -q '"wait":[0-9]' "$root/var/lib/universal-os/update.json"

computer 'An old laptop with a Broadcom part that needs firmware of its maker'
device 0000:10:00.0 pci:v000014E4d00004311sv0000103Csd00001375bc02sc80i00
echo 'b43-phy0 ERROR: Firmware file "b43/ucode5.fw" not found' > "$root/kernel.log"
inside /usr/libexec/universal-os/keeper --hardware
fix b43
check 'the firmware is there' test -e "$root/usr/lib/firmware/b43/ucode5.fw"

computer 'A laptop that is newer than Debian 13'
device 0000:02:00.0 pci:v000014C3d00000738sv000017AAsd0000E0D0bc02sc80i00
inside apt-get -qq update
inside apt-get -qqy --no-install-recommends install firmware-mediatek > log 2>&1 || cat log
keeper --update
check 'a newer kernel came by itself' test -n "$(find "$root/boot" -maxdepth 1 -name 'vmlinuz-7*')"
check 'with a start image' test -n "$(find "$root/boot" -maxdepth 1 -name 'initrd.img-7*')"
check 'and with newer firmware' test -n "$(find "$root/usr/lib/firmware" -name 'WIFI_MT7902*')"
check 'the next start is a trial' grep -q '^uos_trial=1' "$root/boot/grub/grubenv"
check 'nothing else comes from there' test "$(inside apt-cache policy systemd | sed -n 's/^  Candidate: //p' | grep -c bpo)" = 0

computer 'A gaming computer with an NVIDIA card'
device 0000:01:00.0 pci:v000010DEd00001C03sv00001458sd0000371Abc03sc00i00
fix nvidia
kernel=$(basename "$(find "$root/usr/lib/modules" -path '*/updates/dkms/nvidia*-drm.ko*' | head -n 1 | sed 's|/updates/.*||')")
loads=$(inside modprobe --set-version "$kernel" --show-depends nvidia-drm)
echo "$loads" | sed 's/^/          | /'
check 'the driver was built' test -n "$kernel"
check 'nothing is half installed' all_is_well
check 'nothing of X11 came with it' isnt has xserver-xorg-core
check 'the free driver steps aside' test -n "$(inside modprobe --showconfig | grep -x 'blacklist nouveau')"
check 'the kernel sets the picture' test -n "$(echo "$loads" | grep 'drm.*modeset=1')"
check 'the parts for the compositor are there' test -n "$(find "$root/usr/lib" -name 'nvidia-drm_gbm.so')"

computer 'A computer without a network'
device 0000:03:00.0 pci:v000014E4d000043A0sv0000106Bsd00000112bc02sc80i00
rm "$root/etc/resolv.conf"
fix broadcom
check 'it says why' says 'could not be reached'
check 'everything is as before' isnt test -e "$root/etc/apt/sources.list.d/universal-os-drivers.sources"

computer 'A computer that is asked for something it does not need'
fix 'firmware:bash'
check 'nothing was installed' isnt test -e "$root/boot/universal-os/versions"

[ "$bad" = 0 ] || { echo "$bad checks failed." >&2; exit 1; }
echo 'All checks passed.'
