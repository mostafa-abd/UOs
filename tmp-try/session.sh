# Temporary. Runs as the user, with a D-Bus of its own.
export WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 XDG_CURRENT_DESKTOP=labwc:wlroots XDG_SESSION_TYPE=wayland XCURSOR_THEME=Adwaita
rc=$XDG_RUNTIME_DIR/universal-os/rc.xml
mkdir -p $XDG_RUNTIME_DIR/universal-os ~/.config
sed -e 's|/usr/libexec/universal-os/mark window|true|' $REPO/image/config/includes.chroot/etc/xdg/labwc/rc.xml > $rc
echo "env | grep -E 'DISPLAY|LABWC' > /tmp/env" > /tmp/inside.sh
labwc -C $XDG_RUNTIME_DIR/universal-os -s 'bash /tmp/inside.sh' > $OUT/labwc.log 2>&1 &
sleep 2
export $(cat /tmp/env)
wlr-randr --output HEADLESS-1 --custom-mode 1280x800
dbus-update-activation-environment WAYLAND_DISPLAY DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_TYPE
for v in 3 4; do mkdir -p ~/.config/gtk-$v.0; cp /usr/share/universal-os/gtk/gtk-$v.0.css ~/.config/gtk-$v.0/gtk.css; done
gsettings get org.gnome.desktop.wm.preferences button-layout
python3 $REPO/tmp-try/server.py & server=$!
B=~/.config/BraveSoftware/Brave-Browser
brave=/usr/libexec/universal-os/browser
echo "default: $(xdg-mime query default x-scheme-handler/https) $(xdg-settings get default-web-browser) $(gio mime x-scheme-handler/https | head -3 | xargs)"
point() { wlrctl pointer move -5000 -5000; wlrctl pointer move $1 $2; sleep 0.5; }
shot() { grim $OUT/$1.png; wlrctl toplevel list | sed "s/^/[$1] /"; }
begin() { local wait=$1; shift; setsid "$@" > $OUT/last.log 2>&1 & id=$!; sleep $wait; }
stop() { kill -- -$id 2>/dev/null; sleep 1; kill -9 -- -$id 2>/dev/null; sleep 0.5; }
look() { local name=$1 wait=$2; shift 2; begin $wait "$@"; shot $name; cp $OUT/last.log $OUT/$name.log; stop; }
dark() { gsettings set org.gnome.desktop.interface color-scheme prefer-$1; if [ $1 = dark ]; then sed -i 's|<name>Universal-OS</name>|<name>Universal-OS-dark</name>|' $rc; else sed -i 's|<name>Universal-OS-dark</name>|<name>Universal-OS</name>|' $rc; fi; LABWC_PID=$(pidof labwc) labwc --reconfigure; sleep 1; }
point 640 790

# Ad blocking in the profile of a web app.
w=$HOME/.config/web-test; mkdir -p $w/app-web-x; cp /usr/share/universal-os/brave-first-settings.json $w/app-web-x/Preferences
try='(async()=>{const ask=async(u)=>{try{const r=await fetch(u,{mode:"no-cors",cache:"no-store"});return r.type}catch(e){return "blocked"}};const out={};for(const u of ["https://static.criteo.net/js/ld/ld.js","https://cdn.taboola.com/libtrc/loader.js","https://widgets.outbrain.com/outbrain.js","https://mc.yandex.ru/metrika/tag.js","https://securepubads.g.doubleclick.net/tag/js/gpt.js","https://www.debian.org/"])out[new URL(u).host]=await ask(u);const text=JSON.stringify(out);return text.includes("blocked")||window.tries>18?text:(window.tries=(window.tries||0)+1,null)})()'
echo "without blocking (chromium): $(python3 $REPO/tmp-try/cdp.py 8 "${try/window.tries>18/true}" /usr/lib/chromium/chromium --no-first-run --user-data-dir=$HOME/.config/plain --app=https://example.com)"
echo "ad blocking: $(python3 $REPO/tmp-try/cdp.py 150 "$try" /opt/brave.com/brave/brave --no-first-run --password-store=basic --user-data-dir=$w --profile-directory=app-web-x --app=https://example.com)"
echo "ad blocking the second time: $(python3 $REPO/tmp-try/cdp.py 60 "$try" /opt/brave.com/brave/brave --no-first-run --password-store=basic --user-data-dir=$w --profile-directory=app-web-x --app=https://example.com)"
ls $w | xargs; du -sh $w

kinds() { # name point-x point-y seconds command
  local name=$1 x=$2 y=$3 wait=$4; shift 4; point 640 790
  begin $wait "$@"; shot $name; point $x $y; shot $name-hover; point 640 790
  foot > /dev/null 2>&1 & local f=$!; sleep 1.5; shot $name-inactive; kill $f; sleep 0.5; stop; }
kinds gtk3 261 77 3 gtk3-demo
kinds gtk4 261 100 4 gtk4-demo
kinds adwaita 442 92 4 gnome-calculator
kinds adwaita-green 488 92 4 gnome-calculator
dark dark
kinds adwaita-dark 442 92 4 gnome-calculator
dark light
begin 10 $brave https://example.com; point 133 47; shot brave-hover; stop
flatpak --user remote-add flathub /usr/share/universal-os/flathub.flatpakrepo
flatpak --user install -y --noninteractive flathub org.gnome.clocks 2>&1 | tail -3
flatpak override --user --filesystem=xdg-config/gtk-3.0:ro --filesystem=xdg-config/gtk-4.0:ro; cat ~/.local/share/flatpak/overrides/global
begin 12 flatpak run --user org.gnome.clocks; shot flatpak; point 640 790; foot > /dev/null 2>&1 & sleep 2; shot flatpak-inactive; stop
dark dark; begin 12 flatpak run --user org.gnome.clocks; shot flatpak-dark; stop
flatpak run --user --command=sh org.gnome.clocks -c 'ls -la $XDG_CONFIG_HOME ~/.config; head -c 60 $XDG_CONFIG_HOME/gtk-4.0/gtk.css'

kill $server
