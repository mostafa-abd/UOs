#!/bin/bash
# In the container: starts the desktop once, then every editor in turn, three times.
# Usage: run.sh <folder for the results> <runs> <editor>...
set -u
out="$1" runs="$2"
shift 2
mkdir -p /run/user/1000 "$out"
chown user: /run/user/1000
chmod 700 /run/user/1000
rm -f /tmp/desktop-ready
runuser -u user -- /lab/desktop.sh > "$out/desktop.log" 2>&1 &
for _ in $(seq 100); do [ -e /tmp/desktop-ready ] && break; sleep 0.2; done
[ -e /tmp/desktop-ready ] || { cat "$out/desktop.log"; exit 1; }
for run in $(seq "$runs"); do
  for app in "$@"; do
    timeout 420 python3 -I /lab/measure.py "$app" "$run" "$out" || echo "$app: the measuring ended with $?"
    tail -n 15 "$out/$app-$run.log"
    [ -e /sys/fs/cgroup/app/cgroup.kill ] && echo 1 > /sys/fs/cgroup/app/cgroup.kill
    sleep 2
  done
done
