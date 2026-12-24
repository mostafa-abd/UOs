#!/usr/bin/env bash
# Temporary.
set -uo pipefail
export DEBIAN_FRONTEND=noninteractive LC_ALL=C.UTF-8
repo="$PWD"
out="$repo/out"
mkdir -p "$out"
sysctl -w kernel.apparmor_restrict_unprivileged_userns=0 || true
curl -fsSLo /usr/share/keyrings/brave.gpg https://brave-browser-apt-release.s3.brave.com/brave-browser-archive-keyring.gpg
echo 'deb [arch=amd64 signed-by=/usr/share/keyrings/brave.gpg] https://brave-browser-apt-release.s3.brave.com stable main' > /etc/apt/sources.list.d/brave.list
apt-get update -q | tail -2
i() { apt-get install -qy --no-install-recommends "$@" > /tmp/apt.log 2>&1 || { tail -5 /tmp/apt.log; return 1; }; }
i labwc xwayland adwaita-icon-theme fontconfig fonts-dejavu-core fonts-noto-core fonts-noto-color-emoji libgl1-mesa-dri grim wtype foot \
  dbus dconf-gsettings-backend gsettings-desktop-schemas libglib2.0-bin xdg-utils xdg-desktop-portal-gtk xdg-desktop-portal-wlr wlrctl wlr-randr procps python3 flatpak
for p in chromium brave-browser brave-origin; do
  echo "== size of $p"; apt-get -s -qq install --no-install-recommends "$p" | grep -c '^Inst'; apt-get install -y --no-install-recommends --assume-no "$p" 2>/dev/null | grep -E 'Need to get|After this|Download size|Space needed|Installed' ; apt-get -s install --no-install-recommends "$p" | grep '^Inst' | cut -d' ' -f2 | xargs
done | tee "$out/sizes.txt"
i chromium; i brave-browser; i brave-origin
{ dpkg -L brave-browser | grep -v -E 'locales|resources/' ; cat /opt/brave.com/brave/brave-browser; cat /usr/share/applications/brave-browser.desktop; ls -la /usr/bin/brave* /etc/alternatives | grep -i brave; ls /usr/share/applications; cat /etc/default/brave* /etc/cron.daily/brave* ; ls -la /etc/apt/sources.list.d /opt/brave.com/*; dpkg-query -W -f '${Version}\n' chromium brave-browser brave-origin labwc; ls /etc/apparmor.d 2>/dev/null; dpkg --info /var/cache/apt/archives/brave-browser_*.deb; dpkg-deb --ctrl-tarfile /var/cache/apt/archives/brave-browser_*.deb | tar xO ./postinst; } > "$out/brave-package.txt" 2>&1
i gtk-3-examples gtk-4-examples gnome-calculator featherpad qt6-wayland wine wine64 libsdl2-tests || true
useradd --uid 1000 --create-home --shell /bin/bash live
mkdir -p /run/user/1000 && chown live /run/user/1000 && chmod 700 /run/user/1000
cp -r image/config/includes.chroot/usr/share/themes/Universal-OS* /usr/share/themes/
chown -R live "$out"
chmod -R a+rX "$repo"
runuser -u live -- env -i HOME=/home/live USER=live PATH="$PATH" LC_ALL=C.UTF-8 XDG_RUNTIME_DIR=/run/user/1000 REPO="$repo" OUT="$out" \
  dbus-run-session bash "$repo/tmp-try/session.sh" 2>&1 | tee "$out/log.txt"
exit 0
