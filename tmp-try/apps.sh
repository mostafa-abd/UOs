#!/usr/bin/env bash
# Temporary.
set -uo pipefail
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
repo="$PWD"; out="$repo/out"; inc="$repo/image/config/includes.chroot"
mkdir -p "$out"
sysctl -w kernel.apparmor_restrict_unprivileged_userns=0 || true
apt-get update 2>&1 | tail -5
i() { apt-get install -qy --no-install-recommends "$@" > /tmp/apt.log 2>&1 || { tail -5 /tmp/apt.log; return 1; }; }
i labwc xwayland adwaita-icon-theme fontconfig fonts-dejavu-core fonts-noto-core fonts-noto-color-emoji libgl1-mesa-dri grim wtype foot \
  dbus dconf-gsettings-backend gsettings-desktop-schemas libglib2.0-bin xdg-utils xdg-desktop-portal-gtk xdg-desktop-portal-wlr wlrctl wlr-randr procps python3 flatpak apparmor mako-notifier plymouth pipewire-alsa
mkdir -p /run/dbus; dbus-daemon --system --fork
useradd --uid 1000 --create-home --shell /bin/bash live
mkdir -p /run/user/1000 && chown live /run/user/1000 && chmod 700 /run/user/1000
cp -r $inc/usr/share/themes/Universal-OS* /usr/share/themes/
cp -r $inc/etc/brave /etc/
cp -r $inc/usr/share/universal-os /usr/share/
mkdir -p /usr/libexec/universal-os /usr/local/share/applications
install -m 755 $inc/usr/libexec/universal-os/browser /usr/libexec/universal-os/
cp $inc/usr/local/share/applications/* /usr/local/share/applications/
cp $inc/etc/xdg/mimeapps.list /etc/xdg/
cp $inc/usr/share/glib-2.0/schemas/* /usr/share/glib-2.0/schemas/ && glib-compile-schemas --strict /usr/share/glib-2.0/schemas
chown -R live "$out"
chmod -R a+rX "$repo"
runuser -u live -- env -i HOME=/home/live USER=live PATH="$PATH" LC_ALL=C.UTF-8 XDG_RUNTIME_DIR=/run/user/1000 REPO="$repo" OUT="$out" \
  dbus-run-session bash "$repo/tmp-try/apps-session.sh" 2>&1 | tee "$out/log.txt"
exit 0
