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
point() { wlrctl pointer move -5000 -5000; wlrctl pointer move $1 $2; sleep 0.5; }
shot() { grim $OUT/$1.png; wlrctl toplevel list | sed "s/^/[$1] /"; }
begin() { local wait=$1; shift; setsid "$@" > $OUT/last.log 2>&1 & id=$!; sleep $wait; }
stop() { kill -- -$id 2>/dev/null; sleep 1; kill -9 -- -$id 2>/dev/null; sleep 0.5; }
look() { local name=$1 wait=$2; shift 2; begin $wait "$@"; shot $name; cp $OUT/last.log $OUT/$name.log; stop; }
dark() { gsettings set org.gnome.desktop.interface color-scheme prefer-$1; if [ $1 = dark ]; then sed -i 's|<name>Universal-OS</name>|<name>Universal-OS-dark</name>|' $rc; else sed -i 's|<name>Universal-OS-dark</name>|<name>Universal-OS</name>|' $rc; fi; LABWC_PID=$(pidof labwc) labwc --reconfigure; sleep 1; }
point 640 790

flatpak --user remote-add flathub /usr/share/universal-os/flathub.flatpakrepo
flatpak override --user --filesystem=xdg-config/gtk-3.0:ro --filesystem=xdg-config/gtk-4.0:ro
app() { # id seconds [env]
  timeout 400 flatpak --user install -y --noninteractive flathub $1 > $OUT/install.log 2>&1 || { echo "not installed: $1"; tail -2 $OUT/install.log; }
  begin $2 flatpak run --user $3 $1; shot $1; cp $OUT/last.log $OUT/$1.log; flatpak kill $1; stop; }
more() { rm -rf ~/.local/share/flatpak/app/$1; }
app com.visualstudio.code 25; 
d=~/.var/app/com.visualstudio.code/config/Code/User; cat $d/settings.json; mkdir -p $d; echo '{ "window.titleBarStyle": "native" }' > $d/settings.json
begin 20 flatpak run --user com.visualstudio.code; shot code-native; flatpak kill com.visualstudio.code; stop; more com.visualstudio.code
app md.obsidian.Obsidian 15; find ~/.var/app/md.obsidian.Obsidian/config/obsidian -maxdepth 1 | head; echo '{"frame":"native"}' > ~/.var/app/md.obsidian.Obsidian/config/obsidian/obsidian.json
begin 12 flatpak run --user md.obsidian.Obsidian; shot obsidian-native; flatpak kill md.obsidian.Obsidian; stop; more md.obsidian.Obsidian
app org.telegram.desktop 15; app com.discordapp.Discord 40; more com.discordapp.Discord
app com.spotify.Client 25; more com.spotify.Client; app org.mozilla.firefox 15; more org.mozilla.firefox
app org.videolan.VLC 12; app org.gimp.GIMP 35; more org.gimp.GIMP; app org.libreoffice.LibreOffice 35; more org.libreoffice.LibreOffice
app org.kde.krita 40; app com.valvesoftware.Steam 100
df -h / | tail -1
