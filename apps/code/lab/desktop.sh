#!/bin/bash
# Starts the compositor without a display, as the user, with a session bus. What follows runs in it.
set -eu
export HOME=/home/user XDG_RUNTIME_DIR=/run/user/1000 XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=labwc:wlroots
export XCURSOR_THEME=Adwaita WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 WLR_BACKENDS="${WLR_BACKENDS:-headless}"
export XKB_DEFAULT_LAYOUT=us,ara XKB_DEFAULT_OPTIONS=grp:alt_shift_toggle LANG=C.UTF-8
cat > /tmp/inside.sh <<'IN'
#!/bin/bash
env | grep -E '^(WAYLAND_DISPLAY|DISPLAY|DBUS_SESSION_BUS_ADDRESS|LABWC_PID|XDG_|HOME|LANG|XCURSOR)' > /tmp/session.env
dbus-update-activation-environment --all
wlr-randr --output HEADLESS-1 --custom-mode 1366x768 || true
gsettings set org.gnome.desktop.interface color-scheme "${SCHEME:-prefer-light}"
touch /tmp/desktop-ready
sleep infinity
IN
chmod +x /tmp/inside.sh
exec dbus-run-session -- labwc -C /etc/xdg/labwc -S /tmp/inside.sh
