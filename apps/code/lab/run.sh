#!/bin/bash
# In the container, after start.sh: every editor in turn, several times. Usage: run.sh <folder> <runs> <editor>...
set -u
out="$1" runs="$2"
shift 2
for run in $(seq "$runs"); do
  for app in "$@"; do
    timeout 420 python3 -I /lab/measure.py "$app" "$run" "$out" || echo "$app: the measuring ended with $?"
    tail -n 5 "$out/$app-$run.log"
    [ -e /sys/fs/cgroup/app/cgroup.kill ] && echo 1 > /sys/fs/cgroup/app/cgroup.kill
    sleep 3
  done
done
