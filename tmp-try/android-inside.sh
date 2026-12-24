# Temporary.
set -x
out=$PWD/out; repo=$PWD
export XDG_RUNTIME_DIR=/tmp/run WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 XDG_SESSION_TYPE=wayland
mkdir -p $XDG_RUNTIME_DIR; chmod 700 $XDG_RUNTIME_DIR; mkdir -p $XDG_RUNTIME_DIR/pulse
python3 -c "import socket; s=socket.socket(socket.AF_UNIX); s.bind('$XDG_RUNTIME_DIR/pulse/native')"
echo "env | grep DISPLAY > /tmp/env" > /tmp/inside.sh
labwc -s 'sh /tmp/inside.sh' > $out/labwc.log 2>&1 &
sleep 3; export $(cat /tmp/env); wlr-randr --output HEADLESS-1 --custom-mode 1280x800
round() {
  waydroid session start > $out/session-$1.log 2>&1 &
  for t in $(seq 80); do sleep 3; grep -q "is ready" $out/session-$1.log && break; done; echo "ready after $t"; sleep 15
  waydroid app launch com.android.calculator2; sleep 25; grim $out/android-$1-one.png
  waydroid app launch com.android.settings; sleep 20; grim $out/android-$1.png
  wlrctl pointer move -5000 -5000; wlrctl pointer move ${X:-426} ${Y:-24}; sleep 1; grim $out/android-$1-hover.png
  sudo waydroid shell -- cmd uimode night yes; sleep 6; grim $out/android-$1-dark.png; sudo waydroid shell -- cmd uimode night no
  wlrctl toplevel focus app_id:waydroid.com.android.calculator2; sleep 3; grim $out/android-$1-focus.png; for x in 416 426 440 463 486; do wlrctl pointer move -5000 -5000; wlrctl pointer move $x 24; sleep 1; grim $out/android-$1-at-$x.png; done
  wlrctl toplevel list; sudo waydroid shell -- wm density; sudo waydroid shell -- getprop ro.sf.lcd_density
  sudo waydroid shell -- idmap2 dump --idmap-path /data/resource-cache/system@product@overlay@UniversalOSFrames.apk@idmap 2>&1 | head -60
  sudo waydroid shell -- logcat -d > $out/logcat-$1.txt; sudo waydroid shell getprop > $out/props-$1.txt
  waydroid session stop; sleep 5
}
sudo mkdir -p /mnt/sys; sudo mount -o ro,loop /var/lib/waydroid/images/system.img /mnt/sys; find /mnt/sys -name framework-res.apk; fw=$(find /mnt/sys -name framework-res.apk | head -1); cp $fw /tmp/framework-res.apk
bash $repo/image/android-frames/build.sh $out/frames.apk; ls -la $out/*.apk; unzip -l $out/frames.apk | tail -40
sudo umount /mnt/sys
sudo mkdir -p /var/lib/waydroid/overlay/system/product/overlay && sudo cp $out/frames.apk /var/lib/waydroid/overlay/system/product/overlay/UniversalOSFrames.apk
round ours
sudo cp /var/lib/waydroid/waydroid.log $out/; sudo chmod a+r $out/*
exit 0
