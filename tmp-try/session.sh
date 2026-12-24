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

# Shell: what Chromium saved, Brave reads.
kiosk="--ozone-platform=wayland --kiosk --disable-gpu --no-first-run --disable-extensions --disable-component-update --password-store=basic --user-data-dir=$HOME/.config/shell"
page=file://$REPO/tmp-try/page.html?graphics=software
echo "shell in chromium: $(python3 $REPO/tmp-try/cdp.py 20 'localStorage.setItem("kept","yes"),localStorage.length' /usr/lib/chromium/chromium $kiosk --app=$page)"
canvas='(()=>{const c=document.createElement("canvas");c.width=c.height=16;const x=c.getContext("2d");x.fillStyle="#345678";x.fillRect(0,0,16,16);const d=x.getImageData(0,0,16,16).data;let n=0;for(let i=0;i<d.length;i+=4)if(d[i]!==0x34||d[i+1]!==0x56||d[i+2]!==0x78)n++;return n+" changed points"})()'
echo "shell in brave: $(NAME=kiosk-policy MORE=--shot python3 $REPO/tmp-try/cdp.py 20 "localStorage.getItem('kept')+' '+innerWidth+'x'+innerHeight+' '+$canvas" /opt/brave.com/brave/brave $kiosk --app=$page)"

# The user: a cookie that Chromium saved.
u=$HOME/.config/user-test
echo "cookie in chromium: $(python3 $REPO/tmp-try/cdp.py 20 'document.cookie+" "+localStorage.setItem("a","b")' /usr/lib/chromium/chromium --no-first-run --user-data-dir=$u http://127.0.0.1:8155/set)"
sleep 2
echo "cookie in brave: $(python3 $REPO/tmp-try/cdp.py 20 'document.cookie+" "+localStorage.getItem("a")+" "+navigator.brave' /opt/brave.com/brave/brave --no-first-run --user-data-dir=$u http://127.0.0.1:8155/get)"

# Ad blocking in the profile of a web app.
w=$HOME/.config/web-test; mkdir -p $w/app-web-x; cp /usr/share/universal-os/brave-first-settings.json $w/app-web-x/Preferences
try='(async()=>{const ok=async(u)=>{try{await fetch(u,{mode:"no-cors",cache:"no-store"});return 1}catch{return 0}};const ads=[await ok("https://securepubads.g.doubleclick.net/tag/js/gpt.js"),await ok("https://www.google-analytics.com/analytics.js"),await ok("https://connect.facebook.net/en_US/fbevents.js")];const other=await ok("https://www.debian.org/");return ads.includes(1)?null:"ads blocked "+ads+", other page "+other})()'
echo "ad blocking: $(python3 $REPO/tmp-try/cdp.py 120 "$try" /opt/brave.com/brave/brave --no-first-run --user-data-dir=$w --profile-directory=app-web-x --app=https://example.com)"
echo "ad blocking the second time: $(NAME=webapp-shields MORE=--shot python3 $REPO/tmp-try/cdp.py 60 "$try" /opt/brave.com/brave/brave --no-first-run --user-data-dir=$w --profile-directory=app-web-x --app=https://example.com)"

settings() { rm -rf $B; mkdir -p $B/Default; python3 - "$@" <<'P'
import json,os,sys
d=json.load(open('/usr/share/universal-os/brave-first-settings.json'))
if sys.argv[1:]==['gtk']:
    d['browser']['custom_chrome_frame']=True; d['extensions']={'theme':{'system_theme':1}}
json.dump(d,open(os.path.expanduser('~/.config/BraveSoftware/Brave-Browser/Default/Preferences'),'w'))
P
}
frames() { # name: pictures of a Brave
  begin 10 $brave https://example.com; shot $1
  [ $1 = brave-system ] && point 212 60 || point 100 60; shot $1-hover
  foot > /dev/null 2>&1 & local f=$!; sleep 2; shot $1-inactive; kill $f; sleep 1
  $brave http://127.0.0.1:8155/ & sleep 3; $brave --new-window; sleep 3; shot $1-newtab
  wlrctl toplevel focus app_id:brave-browser; stop; }
settings; frames brave-system
python3 -c "
import json,os
d=json.load(open(os.path.expanduser('~/.config/BraveSoftware/Brave-Browser/Default/Preferences')))
json.dump(d,open(os.environ['OUT']+'/preferences.json','w'),indent=1)"
begin 7 $brave --profile-directory=app-web-x --app=http://127.0.0.1:8155/; shot brave-app; stop
settings gtk; frames brave-gtk
dark dark
settings; look brave-system-dark 9 $brave https://example.com
settings gtk; look brave-gtk-dark 9 $brave https://example.com
begin 7 $brave --app=http://127.0.0.1:8155/; shot brave-gtk-app-dark; stop
dark light

kinds() { # name point-x point-y seconds command
  local name=$1 x=$2 y=$3 wait=$4; shift 4; point 640 790
  begin $wait "$@"; shot $name; point $x $y; shot $name-hover; point 640 790
  foot > /dev/null 2>&1 & local f=$!; sleep 1.5; shot $name-inactive; kill $f; sleep 0.5; stop; }
kinds gtk3 23 51 3 gtk3-demo
kinds gtk4 23 51 4 gtk4-demo
kinds adwaita 412 91 4 gnome-calculator
kinds qt 308 126 3 featherpad
dark dark
kinds gtk3-dark 23 51 3 gtk3-demo; kinds adwaita-dark 412 91 4 gnome-calculator; kinds qt-dark 308 126 3 featherpad
dark light
look sdl 3 /usr/libexec/installed-tests/SDL2/testdraw2
cat > /tmp/W.java <<'J'
public class W { public static void main(String[] a) { javax.swing.SwingUtilities.invokeLater(() -> { var f = new javax.swing.JFrame("A Java window"); f.add(new javax.swing.JLabel("Hello from Swing")); f.setSize(500, 300); f.setLocationRelativeTo(null); f.setVisible(true); }); } }
J
look java 8 java /tmp/W.java
echo 'const {app,BrowserWindow}=require("electron");app.whenReady().then(()=>{const o={width:600,height:400,title:"Electron window"};new BrowserWindow({...o,...(process.env.BAR?{titleBarStyle:"hidden",titleBarOverlay:true}:{})}).loadURL("data:text/html,<title>Electron window</title><h1>Hello from Electron")})' > /tmp/electron/main.js
cd /tmp/electron; sed -i 's/"main": .*/"main": "main.js",/' package.json
E=node_modules/.bin/electron; $E --version --no-sandbox
look electron-auto 6 env ELECTRON_OZONE_PLATFORM_HINT=auto $E . --no-sandbox
look electron-x11 6 $E . --no-sandbox --ozone-platform=x11
look electron-bar 6 env BAR=1 ELECTRON_OZONE_PLATFORM_HINT=auto $E . --no-sandbox
cd ~
look wine 40 wine notepad
look wine-again 8 wine notepad
flatpak --user remote-add flathub /usr/share/universal-os/flathub.flatpakrepo
flatpak --user install -y --noninteractive flathub org.gnome.clocks 2>&1 | tail -3
flatpak override --user --filesystem=xdg-config/gtk-3.0:ro --filesystem=xdg-config/gtk-4.0:ro; cat ~/.local/share/flatpak/overrides/global
look flatpak 10 flatpak run --user org.gnome.clocks
flatpak run --user --command=sh org.gnome.clocks -c 'ls -la $XDG_CONFIG_HOME ~/.config; head -c 60 $XDG_CONFIG_HOME/gtk-4.0/gtk.css'
kill $server
