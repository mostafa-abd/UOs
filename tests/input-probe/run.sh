#!/bin/bash
# Only for finding out facts. Removed before the end.
set -x
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq --no-install-recommends labwc wtype foot libxkbcommon-tools xkb-data python3 python3-evdev seatd wev xwayland x11-utils x11-xkb-utils procps grim > /dev/null 2>&1
dpkg -l labwc xkb-data libxkbcommon0 libwlroots* foot | grep ^ii
out=/w/out
cp /usr/share/X11/xkb/rules/base.lst $out/
head -c 400000 /usr/share/X11/xkb/rules/base.xml > $out/base.xml
cp /usr/share/X11/xkb/rules/evdev $out/evdev.rules
ls -la /usr/share/X11/xkb/rules/ /dev/uinput /dev/input
xkbcli compile-keymap --layout us,ara --options grp:alt_shift_toggle > $out/us-ara.txt
xkbcli compile-keymap --layout eg > $out/eg.txt
xkbcli compile-keymap --layout ara > $out/ara.txt

# A rules file of our own that uses a whole keymap.
python3 tests/input-probe/whole.py $out
export XKB_CONFIG_EXTRA_PATH=$out/xkb
XKB_DEFAULT_RULES=universal_os XKB_DEFAULT_LAYOUT=us xkbcli compile-keymap --rules universal_os > $out/whole.txt 2> $out/whole.err
diff $out/us-ara.txt $out/whole.txt && echo SAME
unset XKB_CONFIG_EXTRA_PATH
bash tests/input-probe/labwc.sh > $out/labwc.log 2>&1
true
