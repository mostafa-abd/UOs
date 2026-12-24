#!/bin/bash
# In the container, after start.sh with SCREEN=1, as the user: the window with different menus.
set -a; . /tmp/session.env; set +a
unset DISPLAY
out="$1"
/lab/project.sh /home/user/sample
try() {
  name="$1"
  mkdir -p /home/user/.rscode/User
  python3 - "$2" <<'P'
import json, sys
settings = {**json.load(open("/lab/settings.json")), **json.loads(sys.argv[1])}
json.dump(settings, open("/home/user/.rscode/User/settings.json", "w"))
P
  flatpak run io.github.rokartur.rscode --disable-workspace-trust /home/user/sample /home/user/sample/py/main.py > "$out/$name.log" 2>&1 &
  sleep 16; grim "$out/$name.png"
  DISPLAY=:9 xdotool key alt; sleep 1; grim "$out/$name-alt.png"
  wlrctl toplevel maximize app_id:io.github.rokartur.rscode; sleep 3; grim "$out/$name-big.png"
  flatpak kill io.github.rokartur.rscode; sleep 3
}
try classic '{}'
try compact '{"window.menuBarVisibility": "compact"}'
try toggle '{"window.menuBarVisibility": "toggle"}'
try plain '{"window.commandCenter": false, "workbench.layoutControl.enabled": false}'
try plain-compact '{"window.commandCenter": false, "workbench.layoutControl.enabled": false, "window.menuBarVisibility": "compact"}'
