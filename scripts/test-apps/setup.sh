#!/bin/sh
# Turns a container of Debian 13 into a small desktop for tests: the same window manager and the
# same Browser as Universal OS, software drawing, and a user without rights. Needs --privileged.
set -eu
export DEBIAN_FRONTEND=noninteractive
apt-get update -q
apt-get install -qy --no-install-recommends labwc grim wlrctl wlr-randr flatpak chromium \
  chromium-sandbox dbus dbus-user-session dbus-x11 xdg-desktop-portal xdg-desktop-portal-gtk xwayland \
  libgl1-mesa-dri adwaita-icon-theme fontconfig fonts-dejavu-core fonts-noto-core \
  fonts-noto-color-emoji pipewire pipewire-pulse wireplumber imagemagick curl ca-certificates \
  python3 procps > /dev/null
useradd --create-home --uid 1000 tester
install -d -o tester -g tester -m 700 /run/user/1000
# Flatpak asks the bus of the system before it installs an app.
mkdir -p /run/dbus
dbus-daemon --system --fork

# A group for the app that is tested, so that its memory can be measured and limited.
mkdir -p /sys/fs/cgroup/rest
for id in $(cat /sys/fs/cgroup/cgroup.procs); do
  echo "$id" > /sys/fs/cgroup/rest/cgroup.procs 2> /dev/null || true
done
echo '+memory +pids' > /sys/fs/cgroup/cgroup.subtree_control
