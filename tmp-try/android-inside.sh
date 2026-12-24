# Temporary.
set -x
out=$PWD/out; repo=$PWD
export XDG_RUNTIME_DIR=/tmp/run WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 XDG_SESSION_TYPE=wayland
mkdir -p $XDG_RUNTIME_DIR; chmod 700 $XDG_RUNTIME_DIR
echo "env | grep DISPLAY > /tmp/env" > /tmp/inside.sh
labwc -s 'sh /tmp/inside.sh' > $out/labwc.log 2>&1 &
sleep 3; export $(cat /tmp/env); wlr-randr --output HEADLESS-1 --custom-mode 1280x800
round() {
  waydroid session start > $out/session-$1.log 2>&1 &
  for t in $(seq 60); do sleep 3; [ "$(sudo waydroid shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && break; done; echo "booted after $t"
  sleep 15; waydroid app list | grep packageName | head -20
  waydroid app launch com.android.settings; sleep 25; grim $out/android-$1-one.png
  waydroid app launch com.android.calculator2; sleep 15; grim $out/android-$1.png
  wlrctl pointer move -5000 -5000; wlrctl pointer move ${X:-20} ${Y:-20}; sleep 1; grim $out/android-$1-hover.png
  sudo waydroid shell -- cmd uimode night yes; sleep 6; grim $out/android-$1-dark.png; sudo waydroid shell -- cmd uimode night no
  wlrctl toplevel list; sudo waydroid shell -- wm density; sudo waydroid shell -- getprop ro.sf.lcd_density
  sudo waydroid shell -- cmd overlay list | head -40; sudo waydroid shell -- idmap2 dump --idmap-path /data/resource-cache/product@overlay@UniversalOSFrames.apk@idmap 2>&1 | head -30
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
sudo mkdir -p /var/lib/waydroid/overlay/system/product/overlay && sudo cp $out/UniversalOSFrames.apk /var/lib/waydroid/overlay/system/product/overlay/
round ours
sudo ls -laR /var/lib/waydroid/rootfs/system/product/overlay | head
sudo cp /var/lib/waydroid/waydroid.log $out/; sudo chmod a+r $out/*
exit 0
