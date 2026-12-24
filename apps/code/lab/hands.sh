#!/bin/bash
# In the container: a real keyboard and mouse (from an X server without a screen), two layouts, pictures.
# Usage: hands.sh <folder for the results> <name> <command>...
set -u
out="$1" name="$2"
shift 2
mkdir -p /run/user/1000 "$out" /tmp/.X11-unix
chmod 1777 /tmp/.X11-unix
chown user: /run/user/1000
chmod 700 /run/user/1000
chmod 777 "$out"
Xvfb :9 -screen 0 1366x768x24 > /dev/null 2>&1 &
sleep 2
DISPLAY=:9 WLR_BACKENDS=x11 runuser -u user --preserve-environment -- /lab/desktop.sh > "$out/$name-desktop.log" 2>&1 &
for _ in $(seq 100); do [ -e /tmp/desktop-ready ] && break; sleep 0.2; done
sleep 2
DISPLAY=:9 xdotool search --name '' getwindowname getwindowgeometry | head -20
runuser -u user -- /lab/project.sh /home/user/sample
cat > /tmp/hands-inside.sh <<'IN'
#!/bin/bash
set -a; . /tmp/session.env; set +a
unset DISPLAY
out="$1" name="$2"; shift 2
home=/home/user/hands/$name
mkdir -p "$home/data/User"
cp /lab/hands.json "$home/data/User/settings.json"
own=(--user-data-dir "$home/data" --extensions-dir "$home/extensions")
hand() { DISPLAY=:9 xdotool "$@"; }
look() { sleep "${2:-1.5}"; grim "$out/$name-$1.png"; }
"$@" "${own[@]}" /home/user/sample /home/user/sample/arabic.js > "$out/$name-hands.log" 2>&1 &
sleep 14; look 01-arabic-js
hand mousemove 700 300 click 1; sleep 1
hand key ctrl+End; hand key Return
hand type --delay 60 'const word = "'
hand key alt+shift; sleep 0.5
hand type --delay 60 'lvpfh'
look 02-typed-in-arabic
hand key ctrl+s; look 03-saved-with-arabic-keys
hand key alt+shift; sleep 0.5
hand type --delay 60 '";'
hand key ctrl+s; look 04-back-in-english
cp /home/user/sample/arabic.js "$out/$name-arabic.js.txt"
hand key ctrl+Home; hand key Down
hand key --repeat 4 --delay 80 shift+Right; for _ in $(seq 18); do hand key shift+Right; done
look 05-selected
"$@" "${own[@]}" /home/user/sample/arabic.md > /dev/null 2>&1 &
sleep 4; look 06-arabic-md
hand key ctrl+shift+v; look 07-preview 6
hand key ctrl+w; sleep 1
hand key ctrl+grave; sleep 4
hand type --delay 40 'cat arabic.md; git log --oneline'; hand key Return
look 08-terminal 3
hand key ctrl+grave; sleep 1
hand key ctrl+shift+f; sleep 1; hand type --delay 60 'add_numbers'; look 09-search 4
hand key ctrl+shift+x; look 10-extensions 8
hand key ctrl+shift+g; look 11-git 3
hand key ctrl+shift+p; sleep 1; hand type --delay 40 'settings import'; look 12-palette 2
hand key Escape; hand key ctrl+o; look 13-open-dialog 5
hand key Escape; sleep 1
gsettings set org.gnome.desktop.interface color-scheme prefer-dark; look 14-dark 4
gsettings set org.gnome.desktop.interface color-scheme prefer-light; look 15-light 4
hand mousemove 38 42; look 16-buttons 1
hand click 1; look 17-closed 4
tail -n 20 "$out/$name-hands.log"
IN
chmod +x /tmp/hands-inside.sh
runuser -u user --preserve-environment -- /tmp/hands-inside.sh "$out" "$name" "$@"
