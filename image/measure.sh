#!/usr/bin/env bash
# Prints how long the start took and what the system uses, as plain text.
# Runs inside the started system, where it is called universal-os-measure. Changes nothing.
set -euo pipefail
export LC_ALL=C SYSTEMD_PAGER='' SYSTEMD_COLORS=0

marks="${XDG_RUNTIME_DIR:-/run/user/$(id -u)}/universal-os-start"
wait_for_desktop=300 # seconds
settle=10            # seconds

section() { printf '\n== %s ==\n' "$1"; }

# The desktop notes the seconds since the kernel started at each of its steps.
mark() {
  local seconds=''
  if [ -r "$marks" ]; then
    seconds="$(awk -v step="$1" '$2 == step { print $1; exit }' "$marks")"
  fi
  echo "${seconds:-not recorded}"
}

state="$(systemctl is-system-running --wait || true)"
for ((i = 0; i < wait_for_desktop; i++)); do
  if [ "$(mark window)" != 'not recorded' ]; then break; fi
  sleep 1
done
sleep "$settle"

section 'System'
echo "State: $state"
echo "Kernel: $(uname -r)"
echo "Processors: $(nproc)"
echo "Virtual computer: $(systemd-detect-virt || true)"

section 'Start'
systemd-analyze time || true
echo
echo 'Seconds after the kernel started:'
echo "  compositor ready: $(mark compositor)"
echo "  first window:     $(mark window)"
echo
echo 'The firmware and the boot loader come before this and are not in these numbers.'
echo 'The page may still be drawing when its window appears.'

section 'Slowest units'
systemd-analyze blame --no-pager | head -n 25 || true

section 'Critical chain'
systemd-analyze critical-chain --no-pager || true

section 'Memory'
awk '
  { kb[$1] = $2 }
  END {
    printf "Total:       %d MB\n", kb["MemTotal:"] / 1024
    printf "In use:      %d MB\n", (kb["MemTotal:"] - kb["MemAvailable:"]) / 1024
    printf "Swap in use: %d MB\n", (kb["SwapTotal:"] - kb["SwapFree:"]) / 1024
  }' /proc/meminfo
echo "Measured $settle seconds after the first window."

section 'Disk'
df -h --output=target,fstype,size,used,avail -x devtmpfs
echo
dpkg-query -W -f='${Installed-Size}\n' |
  awk '{ kb += $1 } END { printf "Installed packages: %d, %d MB\n", NR, kb / 1024 }'
for image in /run/live/medium/live/*.squashfs; do
  if [ -f "$image" ]; then echo "Compressed system: $(du -m "$image" | cut -f 1) MB"; fi
done

section 'Running services and their memory'
systemctl list-units --type=service,scope --state=running --plain --no-legend |
  while read -r unit _; do
    bytes="$(systemctl show --property=MemoryCurrent --value "$unit")"
    case "$bytes" in
      '' | *[!0-9]*) size='?' ;;
      *) size=$((bytes / 1048576)) ;;
    esac
    printf '%6s MB  %s\n' "$size" "$unit"
  done | sort -rn
