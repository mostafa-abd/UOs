# Debian 13 with the compositor, the fonts and the portal of Universal OS.
FROM debian:13
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install --yes --no-install-recommends \
  labwc xwayland grim wtype wlrctl wlr-randr xvfb xdotool dbus dbus-user-session dconf-gsettings-backend \
  gsettings-desktop-schemas libglib2.0-bin xdg-desktop-portal xdg-desktop-portal-gtk xdg-utils \
  fontconfig fonts-dejavu-core fonts-noto-core fonts-noto-color-emoji adwaita-icon-theme wl-clipboard \
  libgl1-mesa-dri libegl1 foot curl ca-certificates procps util-linux python3 python3-numpy python3-pil \
  git gcc g++ gdb make nodejs npm clangd cargo rustc rust-src python3-venv flatpak file
RUN useradd --create-home --shell /bin/bash user
COPY theme/ /usr/share/themes/
COPY rc.xml /etc/xdg/labwc/rc.xml
COPY portals.conf /etc/xdg/xdg-desktop-portal/labwc-portals.conf
COPY lab/ /lab/
# So that the layout can be changed while the desktop runs.
RUN touch /etc/xdg/labwc/environment && chmod 666 /etc/xdg/labwc/environment && chmod +x /lab/*.sh
RUN git clone --quiet --depth 1 --branch v3.5.13 https://github.com/vuejs/core /home/user/vue \
  && git clone --quiet --depth 1 --branch v5.90.3 https://github.com/TanStack/query /home/user/query \
  && chown -R user: /home/user
