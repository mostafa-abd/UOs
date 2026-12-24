#!/usr/bin/env bash
set -uo pipefail
mkdir -p out; out="$PWD/out"
export DEBIAN_FRONTEND=noninteractive
echo 'APT::Install-Recommends "false";' > /etc/apt/apt.conf.d/99
cp image/config/archives/universal-os-backports.list /etc/apt/sources.list.d/b.list
cp image/config/archives/universal-os-backports.pref /etc/apt/preferences.d/b.pref
sed -i 's/^Components: main$/Components: main contrib non-free non-free-firmware/' /etc/apt/sources.list.d/debian.sources
apt-get update -qq
base="$(cat image/config/package-lists/*.chroot | sed 's/#.*//' | xargs)"
apt-get -s install $base | grep ^Inst | awk '{print $2}' | sort > "$out/base.txt"
measure() { # name, packages
  apt-get -s install $base ${*:2} | grep ^Inst | awk '{print $2}' | sort > /tmp/more.txt
  new="$(comm -13 "$out/base.txt" /tmp/more.txt | xargs)"
  echo "== $1: $new"
  apt-cache show --no-all-versions $new | awk '/^Size:/{s+=$2}/^Installed-Size:/{i+=$2}END{printf "download %.1f MB, installed %.1f MB\n", s/1e6, i/1e3}'
}
{
  grep -E '^(libav|python3$|quickjs|libass|liblua|ffmpeg)' "$out/base.txt" | xargs
  measure mpv mpv
  measure ffmpeg mpv ffmpeg
  measure mpris mpv ffmpeg mpv-mpris
  measure i965 mpv ffmpeg mpv-mpris i965-va-driver
  measure intel mpv ffmpeg mpv-mpris i965-va-driver intel-media-va-driver
  measure mesa mpv ffmpeg mpv-mpris i965-va-driver intel-media-va-driver mesa-va-drivers
  measure ytdlp mpv yt-dlp
  measure quickjs quickjs
  measure swayimg libmpv2
} > "$out/sizes.txt" 2>&1
apt-get install -y -qq mpv ffmpeg mpv-mpris labwc grim wtype wlr-randr dbus procps lua5.2 fonts-noto-core fonts-dejavu-core fontconfig quickjs adwaita-icon-theme busybox jq > /dev/null
mpv --version > "$out/mpv.txt"
mpv --list-properties >> "$out/mpv.txt"
mpv --ao=help >> "$out/mpv.txt"; mpv --vo=help >> "$out/mpv.txt"
ldd /usr/bin/mpv | grep -iE 'lua|mujs|rubber|zimg|uchardet|dvd|blu|cdio|arch' >> "$out/mpv.txt"
dpkg -L mpv mpv-mpris >> "$out/mpv.txt"
ffmpeg -hide_banner -filters 2> /dev/null | grep -E 'zscale|lut3d|showfreqs|showcqt|alimiter|superequal|firequal|dynaud|bs2b|hqdn3d|unsharp| eq ' >> "$out/mpv.txt"
mkdir -p /tmp/m; cd /tmp/m
ffmpeg -v error -f lavfi -i testsrc2=s=1280x720:r=30 -f lavfi -i sine=440 -t 20 -c:v libx264 -preset veryfast -pix_fmt yuv420p -c:a aac film.mp4
python3 - << 'P' 2> /dev/null || true
P
printf '1\n00:00:00,500 --> 00:00:18,000\nمرحباً بك في Universal OS!\nهذه ترجمة تجريبية، هل تعمل؟\n' > utf8.srt
iconv -f utf8 -t cp1256 utf8.srt > film.srt
export XDG_RUNTIME_DIR=/tmp/run; mkdir -m 700 -p $XDG_RUNTIME_DIR
export WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman WAYLAND_DISPLAY=wayland-0 XCURSOR_THEME=Adwaita
mkdir -p /tmp/lab; cp "$OLDPWD/image/config/includes.chroot/etc/xdg/labwc/rc.xml" /tmp/lab/; cp -r "$OLDPWD"/image/config/includes.chroot/usr/share/themes/* /usr/share/themes/ 2>/dev/null || { mkdir -p /usr/share/themes; cp -r "$OLDPWD"/image/config/includes.chroot/usr/share/themes/* /usr/share/themes/; }
labwc -C /tmp/lab > "$out/labwc.txt" 2>&1 &
sleep 2; ls $XDG_RUNTIME_DIR
wlr-randr --output HEADLESS-1 --custom-mode 1366x768; sleep 1
shot() { grim "$out/$1.png"; }
common="--no-config --ao=null --vo=wlshm --script-opts=osc-visibility=always"
mpv $common film.mp4 > "$out/m1.txt" 2>&1 & p=$!; sleep 3; shot ssd; kill $p; wait $p
mpv $common --border=no film.mp4 > "$out/m2.txt" 2>&1 & p=$!; sleep 3; shot noborder; kill $p; wait $p
mpv $common --border=no --sub-codepage=cp1256 film.mp4 > "$out/m2.txt" 2>&1 & p=$!; sleep 3; shot cp1256; kill $p; wait $p
mpv $common --border=no --vo=gpu --background=none film.mp4 > "$out/m3.txt" 2>&1 & p=$!; sleep 4; shot gpu; ps -o rss,time,args -p $p >> "$out/m3.txt"; kill $p; wait $p
mpv --no-config --ao=null --vid=no --loop film.mp4 > /dev/null 2>&1 & p=$!; sleep 3; ps -o rss,time,args -p $p > "$out/novideo.txt"; grep -E 'Pss|Private' /proc/$p/smaps_rollup >> "$out/novideo.txt"; kill $p; wait $p
exit 0
