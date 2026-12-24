#!/bin/bash
# In the container: prepares the user's session, installs what is asked for, starts the desktop and then the rest.
# Usage: start.sh <folder for the results> "<what get.sh installs>" <command>...
set -u
out="$1"
mkdir -p /run/user/1000 "$out"
chown user: /run/user/1000
chmod 700 /run/user/1000
chmod 777 "$out"
# Flatpak asks there whether this account may install apps.
mkdir -p /run/dbus && dbus-daemon --system --fork
runuser -u user -- env HOME=/home/user XDG_RUNTIME_DIR=/run/user/1000 dbus-run-session -- /lab/get.sh $2 2>&1 | tee "$out/installed.txt"
shift 2
if [ -n "${SCREEN:-}" ]; then
  # A screen that takes keys and clicks as a real one does.
  mkdir -p /tmp/.X11-unix && chmod 1777 /tmp/.X11-unix
  Xvfb :9 -screen 0 1366x768x24 > /dev/null 2>&1 &
  sleep 2
  export DISPLAY=:9 WLR_BACKENDS=x11
fi
runuser -u user --preserve-environment -- /lab/desktop.sh > "$out/desktop.log" 2>&1 &
for _ in $(seq 100); do [ -e /tmp/desktop-ready ] && break; sleep 0.2; done
[ -e /tmp/desktop-ready ] || { cat "$out/desktop.log"; exit 1; }
exec "$@"
