export DEBIAN_FRONTEND=noninteractive
apt-get update -q; apt-get install -qy --no-install-recommends flatpak ca-certificates curl dbus python3 util-linux bsdutils > /dev/null
useradd -m tester; mkdir -p /run/dbus; dbus-daemon --system --fork
cat > /home/tester/a.sh <<'X'
export LC_ALL=C.UTF-8 XDG_DATA_DIRS=$HOME/.local/share/flatpak/exports/share:/usr/share
say() { echo; echo "=================== $*"; }
f() { say "flatpak $*"; time flatpak "$@" < /dev/null; echo "exit $?"; }
f remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
f remote-info --user --show-metadata flathub org.kde.Platform//5.15-25.08
f remote-info --user --show-metadata flathub org.videolan.VLC
flatpak remote-ls --user flathub --all --columns=ref,download-size,installed-size > /tmp/ls
grep -E "org.kde.Platform.Locale/x86_64/5.15-25.08|org.videolan.VLC.Locale|openh264|org.gnome.Platform.Locale/x86_64/51|org.freedesktop.Platform.Locale/x86_64/26.08|org.freedesktop.Platform/x86_64/26.08|winehq.Wine/|Compat.i386|GL32" /tmp/ls | tail -40
f config --user --set languages "en;ar"
f install --user --assumeyes --noninteractive flathub org.gnome.Sudoku
du -sm ~/.local/share/flatpak/runtime/*/x86_64/* 
du -sm ~/.local/share/flatpak
f install --user --assumeyes --noninteractive flathub org.gnome.Mines
f list --user --app --columns=application,version,size,runtime,latest,active
f remote-ls --user --updates --columns=application,version,download-size,installed-size
f info --user org.gnome.Mines
ls -la ~/.local/share/flatpak/app/org.gnome.Mines/current/active/
say bundle
f build-bundle ~/.local/share/flatpak/repo /tmp/mines.flatpak org.gnome.Mines stable
f uninstall --user --assumeyes org.gnome.Mines
ls -la /tmp/mines.flatpak
f install --user --bundle --assumeyes --noninteractive /tmp/mines.flatpak
f list --user --app --columns=application,version,size,origin
f uninstall --user --assumeyes org.gnome.Mines
script --quiet --return --flush --command "flatpak install --user --assumeyes --bundle /tmp/mines.flatpak" /dev/null < /dev/null | tail -c 900 | cat -A
f remotes --user --show-disabled
f update --user org.gnome.Mines
f install --user --assumeyes --noninteractive flathub org.x.Not
f update --user --assumeyes --noninteractive org.x.Not
timeout 20 unshare -rn flatpak install --user --assumeyes --noninteractive flathub org.gnome.Chess
timeout 20 unshare -rn flatpak remote-info --user flathub org.gnome.Chess
timeout 20 unshare -rn flatpak remote-info --user --cached flathub org.gnome.Chess
X
chown tester /home/tester/a.sh
su - tester -c "dbus-run-session bash /home/tester/a.sh"
