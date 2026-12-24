export DEBIAN_FRONTEND=noninteractive
apt-get update -q; apt-get install -qy --no-install-recommends flatpak ca-certificates curl dbus python3 util-linux bsdutils > /dev/null
useradd -m tester
cat > /home/tester/a.sh <<'X'
export LC_ALL=C.UTF-8 XDG_DATA_DIRS=$HOME/.local/share/flatpak/exports/share:/usr/share
say() { echo; echo "=================== $*"; }
f() { say "flatpak $*"; time flatpak "$@" < /dev/null; echo "exit $?"; }
f remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
f install --user flathub org.videolan.VLC
f install --user --no-related flathub org.videolan.VLC
f remote-info --user flathub org.videolan.VLC
f remote-info --user flathub org.kde.Platform//5.15-25.08
f remote-info --user flathub org.x.NotThere
say remote-ls; time flatpak remote-ls --user flathub --all --columns=ref,download-size,installed-size,version | tee /tmp/ls | wc; grep -E "org.videolan.VLC|org.kde.Platform/|GL.default/|codecs" /tmp/ls | cat -A | head -30
say "in a small place"
cat /proc/mounts | grep small
export FLATPAK_USER_DIR=/small/flatpak
f remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
f install --user --assumeyes --noninteractive flathub org.videolan.VLC
script --quiet --return --flush --command "flatpak install --user --assumeyes flathub org.videolan.VLC" /dev/null < /dev/null | tail -c 1500 | cat -A | tail -20
cat /small/flatpak/repo/config
df -h /small
flatpak config --user --list
ostree config --repo=/small/flatpak/repo set core.min-free-space-size 50MB || sed -i '/^\[core\]/a min-free-space-size=50MB' /small/flatpak/repo/config
cat /small/flatpak/repo/config
rm -rf /small/flatpak/repo/tmp/*
df -h /small
f install --user --assumeyes --noninteractive flathub org.gnome.Mines
df -h /small
unset FLATPAK_USER_DIR
say "small app"
f install --user --assumeyes --noninteractive flathub org.gnome.Sudoku
f install --user flathub org.gnome.Mines
f install --user flathub org.gnome.Mines//stable
f install --user --assumeyes --noninteractive flathub org.gnome.Mines
f list --user --app --columns=application,version,size,runtime,latest,active
f list --user --columns=application,version,size | cat -A
f remote-ls --user --updates --columns=application,version,download-size,installed-size
f update --user
f install --user --assumeyes --noninteractive flathub org.gnome.Mines
f uninstall --user --assumeyes org.gnome.Mines
ls ~/.local/share/flatpak ~/.local/share/flatpak/repo
python3 -c 'import sqlite3, zipfile, json, sys; print(sqlite3.sqlite_version, sys.version)'
say "wine sizes"; grep -E "org.winehq.Wine/|freedesktop.Platform/x86_64/26.08|Platform.GL.default/x86_64/26.08" /tmp/ls
X
mkdir /small; mount -t tmpfs -o size=1100M,mode=777 tmpfs /small
chown tester /home/tester/a.sh
su - tester -c "dbus-run-session bash /home/tester/a.sh"
apt-cache show python3-gi waydroid 2>/dev/null | grep -E "^(Package|Depends)"
