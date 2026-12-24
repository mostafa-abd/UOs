#!/usr/bin/env bash
# Temporary: starts the player in a small Debian and takes pictures of it.
set -uo pipefail
mkdir -p out; out="$PWD/out"; repo="$PWD"
export DEBIAN_FRONTEND=noninteractive
echo 'APT::Install-Recommends "false";' > /etc/apt/apt.conf.d/99
apt-get update -qq
apt-get install -y -qq mpv ffmpeg mpv-mpris labwc grim wtype wlr-randr dbus dbus-bin procps lua5.2 fonts-noto-core fonts-dejavu-core fontconfig quickjs adwaita-icon-theme jq curl ca-certificates python3 pipewire pipewire-pulse wireplumber sysvinit-utils > /dev/null
export HOME=/tmp/home XDG_RUNTIME_DIR=/tmp/run USER=me
mkdir -p $HOME/Videos/Series $HOME/Music/Album $HOME/Downloads $HOME/Desktop $HOME/Pictures; mkdir -m 700 -p $XDG_RUNTIME_DIR/universal-os
bash "$repo/.github/try/media.sh" > "$out/media.txt" 2>&1
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman WAYLAND_DISPLAY=wayland-0 XCURSOR_THEME=Adwaita
mkdir -p /tmp/lab /usr/share/themes; cp image/config/includes.chroot/etc/xdg/labwc/rc.xml /tmp/lab/; cp -r image/config/includes.chroot/usr/share/themes/* /usr/share/themes/
export DBUS_SESSION_BUS_ADDRESS="$(dbus-daemon --session --fork --print-address)"
labwc -C /tmp/lab > "$out/labwc.txt" 2>&1 &
sleep 2
wlr-randr --output HEADLESS-1 --custom-mode 1366x768; sleep 1
export UNIVERSAL_OS_GRAPHICS=software
python3 "$repo/.github/try/ui.py" "$repo" "$out" > "$out/ui.txt" 2>&1
cp $HOME/.config/universal-os/player/settings.json $HOME/.local/state/universal-os/player/recent.json "$out/" 2>/dev/null
find $HOME -type f | grep -v '/\.cache' > "$out/home.txt"
exit 0
