#!/usr/bin/env bash
# Temporary. Runs on the runner itself: Waydroid with our window buttons.
set -x
out=$PWD/out; mkdir -p $out; repo=$PWD
sudo apt-get update -q | tail -1
sudo apt-get install -qy linux-modules-extra-$(uname -r) | tail -1
sudo modprobe binder_linux devices=binder,hwbinder,vndbinder; lsmod | grep binder; ls /dev/binder* /dev/binderfs; grep binder /proc/filesystems
sudo curl -fsSLo /usr/share/keyrings/waydroid.gpg https://repo.waydro.id/waydroid.gpg
echo "deb [signed-by=/usr/share/keyrings/waydroid.gpg] https://repo.waydro.id/ noble main" | sudo tee /etc/apt/sources.list.d/waydroid.list
sudo apt-get update -q | tail -1
sudo apt-get install -qy --no-install-recommends waydroid labwc grim wlr-randr foot aapt apksigner openjdk-17-jre-headless dbus-user-session xwayland fonts-noto-core wlrctl | tail -2
sudo waydroid init -s VANILLA -f 2>&1 | tail -3
sudo sed -i '/^\[properties\]/a persist.waydroid.multi_windows = true\nro.hardware.gralloc = default\nro.hardware.egl = swiftshader' /var/lib/waydroid/waydroid.cfg
sudo waydroid upgrade -o; cat /var/lib/waydroid/waydroid.cfg
sudo systemctl start waydroid-container; systemctl status waydroid-container --no-pager | head -5
export XDG_RUNTIME_DIR=/tmp/run WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 XDG_SESSION_TYPE=wayland
mkdir -p $XDG_RUNTIME_DIR; chmod 700 $XDG_RUNTIME_DIR
eval $(dbus-launch --sh-syntax)
echo "env | grep DISPLAY > /tmp/env" > /tmp/inside.sh
labwc -s 'sh /tmp/inside.sh' > $out/labwc.log 2>&1 &
sleep 3; export $(cat /tmp/env); wlr-randr --output HEADLESS-1 --custom-mode 1280x800
round() {
  waydroid session start > $out/session-$1.log 2>&1 &
  for t in $(seq 60); do sleep 3; [ "$(sudo waydroid shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break; done; echo "booted after $t"
  sleep 15; waydroid app list | grep packageName | head -20
  waydroid app launch com.android.settings; sleep 25; grim $out/android-$1-one.png
  waydroid app launch com.android.calculator2; sleep 15; grim $out/android-$1.png
  wlrctl pointer move -5000 -5000; wlrctl toplevel list
  sudo waydroid shell -- cmd overlay list | head -40; sudo waydroid shell -- idmap2 dump --idmap-path /data/resource-cache/vendor@overlay@UniversalOSFrames.apk@idmap 2>&1 | head -30
  sudo waydroid shell -- logcat -d > $out/logcat-$1.txt; sudo waydroid shell getprop > $out/props-$1.txt
  waydroid session stop; sleep 5
}
round plain
sudo mkdir -p /mnt/sys; sudo mount -o ro,loop /var/lib/waydroid/images/system.img /mnt/sys; find /mnt/sys -name framework-res.apk; fw=$(find /mnt/sys -name framework-res.apk | head -1); cp $fw /tmp/framework-res.apk
aapt dump resources /tmp/framework-res.apk 2>/dev/null | grep -E "layout/decor_caption|drawable/decor_" | sort -u | head -40
cd $repo/image/android-frames && mkdir -p /tmp/apk && aapt2 compile --dir res -o /tmp/apk/res.zip && aapt2 link -I /tmp/framework-res.apk --manifest AndroidManifest.xml -o /tmp/apk/plain.apk /tmp/apk/res.zip --auto-add-overlay && \
  keytool -genkeypair -keystore /tmp/apk/key.jks -storepass android -keypass android -alias one -dname CN=UniversalOS -keyalg RSA -keysize 2048 -validity 20000 && \
  zipalign -f 4 /tmp/apk/plain.apk /tmp/apk/aligned.apk && apksigner sign --ks /tmp/apk/key.jks --ks-pass pass:android --out $out/UniversalOSFrames.apk /tmp/apk/aligned.apk
ls -la $out/*.apk; cd $repo
sudo umount /mnt/sys
sudo mkdir -p /var/lib/waydroid/overlay/vendor/overlay && sudo cp $out/UniversalOSFrames.apk /var/lib/waydroid/overlay/vendor/overlay/
round ours
sudo cp /var/lib/waydroid/waydroid.log $out/; sudo chmod a+r $out/*
exit 0
