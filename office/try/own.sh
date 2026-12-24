#!/bin/bash
# Our package with our window frame: own.sh NAME light|dark LANGUAGE PROGRAM [FILE]. KEYS is typed after the first picture.
name=$1 scheme=$2 lang=$3; shift 3
export XDG_RUNTIME_DIR=/tmp/run HOME=/tmp/home WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1
export XDG_CURRENT_DESKTOP=labwc XDG_SESSION_TYPE=wayland LANG=$lang LC_ALL=$lang
export VK_DRIVER_FILES=/nowhere # The image has no Vulkan for the processor, only OpenGL.
mkdir -p $XDG_RUNTIME_DIR $HOME/Documents /out; chmod 700 $XDG_RUNTIME_DIR
[ -z "$2" ] || cp "$2" $HOME/Documents/
cat > /tmp/inside.sh <<'I'
labwc > /tmp/labwc.log 2>&1 &
for i in $(seq 50); do [ -S $XDG_RUNTIME_DIR/wayland-0 ] && break; sleep 0.1; done
export WAYLAND_DISPLAY=wayland-0
dbus-update-activation-environment --all 2>/dev/null
gsettings set org.gnome.desktop.interface color-scheme prefer-$scheme
wlr-randr --output HEADLESS-1 --custom-mode 1366x768; sleep 1
f=${2:+$HOME/Documents/$(basename "$2")}
t0=$(date +%s%N)
strace -f -qq -e trace=connect -o /tmp/net "$1" ${f:+"$f"} > /out/$name.log 2>&1 &
for i in $(seq 600); do wlrctl toplevel list 2>/dev/null | grep -q . && break; sleep 0.05; done
echo "$name window after $(( ($(date +%s%N) - t0) / 1000000 )) ms: $(wlrctl toplevel list | tr '\n' ' ')" >> /out/numbers.txt
sleep 6; wlrctl toplevel maximize; sleep 6; grim /out/$name-1.png
if [ -n "$KEYS" ]; then bash -c "$KEYS"; sleep 4; grim /out/$name-2.png; fi
if [ -n "$KEYS2" ]; then bash -c "$KEYS2"; sleep 4; grim /out/$name-3.png; fi
p=$(pgrep -x "$(basename "$1" | cut -c1-15)" | head -1)
cpu() { awk '{print $14+$15}' /proc/$p/stat; }; a=$(cpu); sleep 10; b=$(cpu)
echo "   $(awk '/^(Rss|Pss):/{printf "%s %d MB ", $1, $2/1024}' /proc/$p/smaps_rollup), idle $((b-a)) ticks in 10 s, cgroup $(($(cat /sys/fs/cgroup/memory.current)/1048576)) MB" >> /out/numbers.txt
echo "   network: $(grep -cE 'AF_INET' /tmp/net) connections; local: $(grep -oE 'sun_path=[^}]*' /tmp/net | sort -u | tr '\n' ' ')" >> /out/numbers.txt
ls -la --time-style=+%T $HOME/Documents >> /out/$name.log
I
export name scheme
timeout 90 dbus-run-session -- bash /tmp/inside.sh "$@"
tail -3 /out/numbers.txt
