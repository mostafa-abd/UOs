#!/bin/bash
# Runs one program in a labwc without a screen or a graphics card: gui.sh NAME WAYS PROGRAM [ARGUMENTS]
# Pictures, time to the first window and memory go to /out.
name=$1 way=$2; shift 2
export XDG_RUNTIME_DIR=/tmp/run HOME=/tmp/home WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 LANG=C.UTF-8
export XDG_CURRENT_DESKTOP=labwc XDG_SESSION_TYPE=wayland
mkdir -p $XDG_RUNTIME_DIR $HOME /out; chmod 700 $XDG_RUNTIME_DIR
[ -z "$way" ] || export ${way//,/ }
labwc > /out/$name-labwc.log 2>&1 &
for i in $(seq 50); do [ -S $XDG_RUNTIME_DIR/wayland-0 ] && break; sleep 0.1; done
export WAYLAND_DISPLAY=wayland-0
wlr-randr --output HEADLESS-1 --custom-mode 1366x768 2>/dev/null
t0=$(date +%s%N)
dbus-run-session -- "$@" > /out/$name.log 2>&1 &
for i in $(seq 600); do wlrctl toplevel list 2>/dev/null | grep -q . && break; sleep 0.1; done
echo "$name window after $(( ($(date +%s%N) - t0) / 1000000 )) ms: $(wlrctl toplevel list 2>/dev/null | tr '\n' ' ')" | tee -a /out/numbers.txt
mem() {
  for p in $(pgrep -f "^$(printf %s "$PROG")" 2>/dev/null) $(pgrep -x "$(basename "$PROG" | cut -c1-15)"); do echo $p; done | sort -u | while read p; do
    awk -v p=$p '/^(Rss|Pss|Private_Dirty|Swap):/{printf "%s %d MB  ", $1, $2/1024} END{print ""}' /proc/$p/smaps_rollup; done
}
PROG=$1
look() { grim /out/$name-$1.png 2>/dev/null; echo "$name $1: $(mem | tr '\n' ' ') cpu $(ps -C "$(basename "$PROG" | cut -c1-15)" -o time= | tr '\n' ' ') cgroup $(($(cat /sys/fs/cgroup/memory.current)/1048576)) MB peak $(($(cat /sys/fs/cgroup/memory.peak)/1048576)) MB" | tee -a /out/numbers.txt; }
sleep 3; look 3s
wlrctl toplevel maximize 2>/dev/null
sleep 12; look 15s
if [ -n "$KEYS" ]; then bash -c "$KEYS"; sleep 3; look keys; fi
a=$(ps -C "$(basename "$PROG" | cut -c1-15)" -o cputimes= | awk '{s+=$1} END{print s}'); sleep 10
b=$(ps -C "$(basename "$PROG" | cut -c1-15)" -o cputimes= | awk '{s+=$1} END{print s}'); echo "$name idle: $((b-a)) s of processor in 10 s" | tee -a /out/numbers.txt
true
