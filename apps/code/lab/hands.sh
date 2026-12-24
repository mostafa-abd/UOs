#!/bin/bash
# In the container, after start.sh with SCREEN=1, as the user: a real keyboard and mouse, two layouts, pictures.
# Usage: hands.sh <folder for the results> <name> <folder for the settings> <command>...
set -u
set -a; . /tmp/session.env; set +a
unset DISPLAY
out="$1" name="$2" settings="$3"
shift 3
mkdir -p "$settings"
cp /lab/settings.json "$settings/settings.json"
/lab/project.sh /home/user/sample
hand() { DISPLAY=:9 xdotool "$@"; }
look() { sleep "${2:-1.5}"; grim "$out/$name-$1.png"; }
layout() { echo "XKB_DEFAULT_LAYOUT=$1" > /etc/xdg/labwc/environment; kill -HUP "$LABWC_PID"; sleep 1; }
"$@" --disable-workspace-trust /home/user/sample /home/user/sample/arabic.js > "$out/$name-hands.log" 2>&1 &
sleep 20; look 01-arabic-js
hand mousemove 700 300 click 1; sleep 1
hand key ctrl+End; hand key Return
hand type --delay 60 'const word = "'
layout ara
hand type --delay 60 'lvpfh'
look 02-typed-in-arabic
hand key ctrl+s; look 03-saved-with-arabic-keys
hand key ctrl+a; sleep 0.5; hand key ctrl+c; sleep 0.5; hand key ctrl+End
wl-paste --no-newline > "$out/$name-clipboard.txt" 2>&1
layout us
hand key End; hand type --delay 60 ';'
hand key ctrl+s; look 04-back-in-english
cp /home/user/sample/arabic.js "$out/$name-arabic.js.txt"
"$@" /home/user/sample/arabic.md > /dev/null 2>&1 &
sleep 5; look 06-arabic-md
hand key ctrl+shift+v; look 07-preview 6
hand key ctrl+w; sleep 1
hand key ctrl+grave; sleep 5
hand type --delay 40 'git log --oneline; echo $PATH; id -un; flatpak-spawn --host id -un'; hand key Return
look 08-terminal 3
hand key ctrl+grave; sleep 1
"$@" --goto /home/user/sample/web/shape.ts:1:19 > /dev/null 2>&1 &
sleep 6; hand key F2; sleep 2; look 09-rename
hand key ctrl+a; hand type --delay 60 'sumUp'; hand key Return; look 10-renamed 4
hand key ctrl+k; hand key s; sleep 2
cat /home/user/sample/web/shape.ts /home/user/sample/web/use.ts > "$out/$name-renamed.txt"
hand key ctrl+o; look 11-open-dialog 5
wlrctl toplevel list; hand key Escape; sleep 2; look 11b-dialog-closed 1; hand key Escape; sleep 1
hand key ctrl+comma; look 12-settings 4
gsettings set org.gnome.desktop.interface color-scheme prefer-dark; look 13-dark 4
gsettings set org.gnome.desktop.interface color-scheme prefer-light; sleep 2
hand mousemove 38 42; look 14-buttons 1
hand click 1; look 15-closed 4
tail -n 20 "$out/$name-hands.log"
