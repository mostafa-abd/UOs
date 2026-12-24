#!/bin/bash
# labwc with a real (uinput) keyboard and mouse, as root in a container.
set -x
export XDG_RUNTIME_DIR=/tmp/run; mkdir -p $XDG_RUNTIME_DIR; chmod 700 $XDG_RUNTIME_DIR
folder=$XDG_RUNTIME_DIR/universal-os; mkdir -p $folder
sed 's#/usr/libexec/universal-os/bridge --key \([a-z-]*\)#sh -c "echo key \1 >> /tmp/keys"#' /w/image/config/includes.chroot/etc/xdg/labwc/rc.xml > $folder/rc.xml
printf 'XKB_DEFAULT_LAYOUT=us,ara\nXKB_DEFAULT_OPTIONS=grp:alt_shift_toggle\n' > $folder/environment
export WLR_BACKENDS=headless,libinput WLR_RENDERER=pixman LIBSEAT_BACKEND=builtin WLR_HEADLESS_OUTPUTS=1 WLR_LIBINPUT_NO_DEVICES=1
python3 /w/tests/input-probe/device.py &
sleep 2
ls -l /dev/input
labwc -d -C $folder > /w/out/labwc-debug.log 2>&1 &
sleep 4
tail -40 /w/out/labwc-debug.log
export WAYLAND_DISPLAY=wayland-0
python3 /w/tests/input-probe/wire.py > /w/out/wire.log 2>&1 &
sleep 1
foot -o main.app-id=probe wev > /tmp/x 2>&1 &
wev > /w/out/wev.log 2>&1 &
sleep 2
touch /tmp/go
sleep 6
cat /tmp/keys
sleep 1
cat /w/out/wire.log
