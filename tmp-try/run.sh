#!/usr/bin/env bash
# Temporary.
set -uo pipefail
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
repo="$PWD"; out="$repo/out"; inc="$repo/image/config/includes.chroot"
mkdir -p "$out"
sysctl -w kernel.apparmor_restrict_unprivileged_userns=0 || true
a=$repo/image/config/archives/universal-os-brave
cp $a.key.chroot /etc/apt/trusted.gpg.d/universal-os-brave.key.chroot.asc
grep '^deb' $a.list.chroot > /etc/apt/sources.list.d/universal-os-brave.list
cp $a.pref.chroot /etc/apt/preferences.d/universal-os-brave.pref
apt-get update 2>&1 | tail -5
i() { apt-get install -qy --no-install-recommends "$@" > /tmp/apt.log 2>&1 || { tail -5 /tmp/apt.log; return 1; }; }
i labwc xwayland adwaita-icon-theme fontconfig fonts-dejavu-core fonts-noto-core fonts-noto-color-emoji libgl1-mesa-dri grim wtype foot \
  dbus dconf-gsettings-backend gsettings-desktop-schemas libglib2.0-bin xdg-utils xdg-desktop-portal-gtk xdg-desktop-portal-wlr wlrctl wlr-randr procps python3 flatpak apparmor mako-notifier plymouth pipewire-alsa
{ apt-cache policy brave-browser brave-origin brave-keyring
for p in chromium brave-browser; do
  echo "== size of $p"; apt-get install -y --no-install-recommends --assume-no "$p" 2>/dev/null | grep -E 'Download size|Space needed' ; apt-get -s install --no-install-recommends "$p" | grep '^Inst' | cut -d' ' -f2 | xargs
done; } | tee "$out/sizes.txt"
i chromium; i brave-browser
{ cat /opt/brave.com/brave/brave-browser | tail -40; cat /usr/share/applications/com.brave.Browser.desktop | grep -v '\['| grep -v '^\(Name\|Generic\|Comment\)' ; ls -la /etc/apt/sources.list.d /etc/default /usr/share/keyrings; ls /etc/apparmor.d; cat /etc/apparmor.d/brave; cat /var/lib/dpkg/info/brave-browser.postinst | grep -v '^[A-Za-z0-9+/=]\{60,\}$'; cat /etc/sysctl.d/30-brave*; } > "$out/brave-package.txt" 2>&1
i gtk-3-examples gtk-4-examples gnome-calculator featherpad qt6-wayland wine wine64 libsdl2-tests openjdk-21-jdk openjdk-21-jre libnss3 || true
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
mkdir -p /tmp/electron && cd /tmp/electron && npm init -y > /dev/null && npm install electron@latest > "$out/npm.log" 2>&1; node node_modules/electron/install.js; cd "$repo"
chown -R live /tmp/electron
chown -R live "$out"
chmod -R a+rX "$repo"
runuser -u live -- env -i HOME=/home/live USER=live PATH="$PATH" LC_ALL=C.UTF-8 XDG_RUNTIME_DIR=/run/user/1000 REPO="$repo" OUT="$out" \
  dbus-run-session bash "$repo/tmp-try/session.sh" 2>&1 | tee "$out/log.txt"
exit 0
