# Temporary. Runs as the user, with a D-Bus of its own.
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 XDG_CURRENT_DESKTOP=labwc:wlroots XDG_SESSION_TYPE=wayland XCURSOR_THEME=Adwaita
mkdir -p $XDG_RUNTIME_DIR/universal-os ~/.config
sed -e 's|/usr/libexec/universal-os/mark window|true|' $REPO/image/config/includes.chroot/etc/xdg/labwc/rc.xml > $XDG_RUNTIME_DIR/universal-os/rc.xml
cat > /tmp/inside.sh <<'I'
env | grep -E 'DISPLAY|LABWC' > /tmp/env
I
labwc -C $XDG_RUNTIME_DIR/universal-os -s 'bash /tmp/inside.sh' > $OUT/labwc.log 2>&1 &
sleep 2
export $(cat /tmp/env)
wlr-randr --output HEADLESS-1 --custom-mode 1280x800
gsettings set org.gnome.desktop.wm.preferences button-layout 'close,minimize,maximize:'
shot() { grim $OUT/$1.png; wlrctl toplevel list | sed "s/^/[$1] /"; }
look() { # name seconds command
  local name=$1 wait=$2; shift 2
  setsid "$@" > $OUT/$name.log 2>&1 & local id=$!
  sleep $wait; shot $name
  kill -- -$id 2>/dev/null; sleep 1; kill -9 -- -$id 2>/dev/null; sleep 0.5
}
measure() { # name program user-data-dir
  python3 $REPO/tmp-try/kiosk.py $1 $2 2>&1 | sed "s/^/[$1] /"
}
look foot 2 foot
for one in chromium:/usr/lib/chromium/chromium brave:/opt/brave.com/brave/brave origin:/opt/brave.com/brave-origin/brave; do
  [ -x ${one#*:} ] || { echo "no ${one#*:}"; ls /opt/brave.com/*; continue; }
  for round in 1 2 3; do measure ${one%%:*} ${one#*:}; done
done
look brave-plain 10 /usr/bin/brave-browser --no-first-run https://example.com
look brave-app 8 /usr/bin/brave-browser --app=https://example.com
shot_two() { :; }
python3 - <<'P'
import json,os
p=os.path.expanduser('~/.config/BraveSoftware/Brave-Browser/Default/Preferences')
d=json.load(open(p)); json.dump(d,open(os.environ['OUT']+'/preferences.json','w'),indent=1)
d.setdefault('browser',{})['custom_chrome_frame']=False
json.dump(d,open(p,'w'))
P
look brave-system 10 /usr/bin/brave-browser https://example.com
look brave-system-app 8 /usr/bin/brave-browser --app=https://example.com
python3 - <<'P'
import json,os
p=os.path.expanduser('~/.config/BraveSoftware/Brave-Browser/Default/Preferences')
d=json.load(open(p))
d.setdefault('browser',{})['custom_chrome_frame']=True
d.setdefault('extensions',{}).setdefault('theme',{})['system_theme']=1
json.dump(d,open(p,'w'))
P
look brave-gtk 10 /usr/bin/brave-browser https://example.com
look brave-gtk-app 8 /usr/bin/brave-browser --app=https://example.com
ls -R ~/.config/BraveSoftware/Brave-Browser | head -200 > $OUT/brave-profile.txt
look chromium-plain 8 chromium https://example.com
look gtk3 3 gtk3-widget-factory
look gtk4 4 gtk4-widget-factory
look adwaita 4 gnome-calculator
look qt 3 featherpad
look sdl 3 /usr/libexec/installed-tests/SDL2/testdraw2
look wine 40 wine notepad
