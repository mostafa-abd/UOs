#!/bin/bash
# In the container, after start.sh with SCREEN=1, as the user: the size of the window, and the terminals.
set -a; . /tmp/session.env; set +a
unset DISPLAY
out="$1"
mkdir -p /home/user/.rscode/User && cp /lab/settings.json /home/user/.rscode/User/settings.json
/lab/project.sh /home/user/sample
hand() { DISPLAY=:9 xdotool "$@"; }
look() { sleep "${2:-2}"; grim "$out/window-$1.png"; }
flatpak run io.github.rokartur.rscode --disable-workspace-trust /home/user/sample /home/user/sample/py/main.py > "$out/window.log" 2>&1 &
sleep 20; look 1-opened
wlrctl toplevel list
wlrctl toplevel maximize app_id:io.github.rokartur.rscode; look 2-maximized 3
wlrctl toplevel maximize app_id:io.github.rokartur.rscode; look 3-again 3
hand key super+d; sleep 1
hand mousemove 700 300 click 1
hand key ctrl+grave; sleep 5; hand type --delay 40 'type node; g++ --version | head -1'; hand key Return; look 4-terminal 3
hand key ctrl+shift+p; sleep 1; hand type --delay 40 'Terminal: Create New Terminal (With Profile)'; sleep 1; hand key Return; look 5-profiles 2
hand type --delay 40 'This computer'; sleep 1; hand key Return; sleep 4
hand type --delay 40 'command -v git; cat /etc/debian_version'; hand key Return; look 6-this-computer 3
wlrctl toplevel fullscreen app_id:io.github.rokartur.rscode; look 7-fullscreen 3
