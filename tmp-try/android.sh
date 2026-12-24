#!/usr/bin/env bash
# Temporary. Runs on the runner itself: Waydroid with our window buttons.
set -x
out=$PWD/out; mkdir -p $out; repo=$PWD
sudo apt-get update -q | tail -1
sudo modprobe binder_linux devices=binder,hwbinder,vndbinder; lsmod | grep binder; 
sudo curl -fsSLo /usr/share/keyrings/waydroid.gpg https://repo.waydro.id/waydroid.gpg
echo "deb [signed-by=/usr/share/keyrings/waydroid.gpg] https://repo.waydro.id/ noble main" | sudo tee /etc/apt/sources.list.d/waydroid.list
sudo apt-get update -q | tail -1
sudo apt-get install -qy --no-install-recommends waydroid labwc grim wlr-randr foot aapt zipalign apksigner openjdk-17-jre-headless dbus-user-session xwayland fonts-noto-core wlrctl | tail -2
sudo waydroid init -s VANILLA -f 2>&1 | tail -3
sudo sed -i '/^\[properties\]/d' /var/lib/waydroid/waydroid.cfg; printf '[properties]\npersist.waydroid.multi_windows = true\nro.hardware.gralloc = default\nro.hardware.egl = swiftshader\n' | sudo tee -a /var/lib/waydroid/waydroid.cfg
sudo waydroid upgrade -o; cat /var/lib/waydroid/waydroid.cfg
sudo systemctl start waydroid-container; systemctl status waydroid-container --no-pager | head -5
if [ -z "${INSIDE:-}" ]; then INSIDE=1 dbus-run-session -- bash tmp-try/android-inside.sh; exit 0; fi
