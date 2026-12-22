#!/usr/bin/env bash
# Starts the image in a virtual computer: 2 GB of memory, 2 processors, no 3D graphics.
#   ./test-qemu.sh [--uefi] [--measure] [image.iso]
# --uefi     starts with UEFI instead of a BIOS
# --measure  shows no window, prints what measure.sh finds and shuts down
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
iso="$here/out/universal-os-amd64.hybrid.iso"
uefi=no
measure=no
for argument in "$@"; do
  case "$argument" in
    --uefi) uefi=yes ;;
    --measure) measure=yes ;;
    -*)
      sed -n '2,5s/^# //p' "${BASH_SOURCE[0]}"
      exit 2
      ;;
    *) iso="$argument" ;;
  esac
done

stop() {
  echo "$1" >&2
  exit 1
}

command -v qemu-system-x86_64 > /dev/null ||
  stop 'QEMU is missing. Install it with: sudo apt install qemu-system-x86 ovmf'
[ -f "$iso" ] || stop "There is no image at $iso. Build it with: sudo ./build.sh"

temporary="$(mktemp -d)"
trap 'rm -rf "$temporary"' EXIT

options=(
  -name 'Universal OS'
  -machine q35
  -m 2048
  -smp 2
  -vga std
  -nic user,model=virtio-net-pci
  -drive "file=$iso,media=cdrom,readonly=on"
  -boot d
)

if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
  options+=(-accel kvm -cpu host)
else
  echo 'Note: /dev/kvm cannot be used, so the processor is emulated. Everything is many times' >&2
  echo 'slower than on a real computer. Do not compare these times with the goal.' >&2
  options+=(-accel tcg,thread=multi -cpu max)
fi

if [ "$uefi" = yes ]; then
  firmware=/usr/share/OVMF
  [ -f "$firmware/OVMF_CODE_4M.fd" ] ||
    stop 'The UEFI firmware is missing. Install it with: sudo apt install ovmf'
  cp "$firmware/OVMF_VARS_4M.fd" "$temporary/vars.fd"
  options+=(
    -drive "if=pflash,format=raw,readonly=on,file=$firmware/OVMF_CODE_4M.fd"
    -drive "if=pflash,format=raw,file=$temporary/vars.fd"
  )
fi

if [ "$measure" = yes ]; then
  echo 'Starting without a window. The result appears here at the end.' >&2
  timeout 30m qemu-system-x86_64 "${options[@]}" -display none \
    -serial "file:$temporary/result.txt" \
    -smbios type=11,value=io.systemd.credential:universal-os.measure=1 ||
    stop 'QEMU stopped with an error or took longer than 30 minutes.'
  [ -s "$temporary/result.txt" ] || stop 'The system shut down without a result.'
  tr -d '\r' < "$temporary/result.txt"
  exit 0
fi

if [ -z "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ]; then
  echo 'There is no screen here. Connect a VNC viewer to 127.0.0.1:5900.' >&2
  options+=(-display vnc=127.0.0.1:0)
fi
qemu-system-x86_64 "${options[@]}"
