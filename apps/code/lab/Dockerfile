# Debian 13 with the compositor, the fonts and the portal of Universal OS, and editors to compare.
FROM debian:13
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update && apt-get install --yes --no-install-recommends \
  labwc xwayland grim wtype wlrctl wlr-randr xvfb xdotool dbus dbus-user-session dconf-gsettings-backend \
  gsettings-desktop-schemas libglib2.0-bin xdg-desktop-portal xdg-desktop-portal-gtk xdg-utils \
  fontconfig fonts-dejavu-core fonts-noto-core fonts-noto-color-emoji adwaita-icon-theme \
  libgl1-mesa-dri libegl1 libvulkan1 mesa-vulkan-drivers foot curl ca-certificates procps util-linux python3 python3-numpy python3-pil \
  git gcc g++ gdb make nodejs npm clangd cargo rustc rust-src python3-venv flatpak file
COPY zed.tar.gz /tmp/
RUN tar -xf /tmp/zed.tar.gz -C /opt && ls /opt
COPY debs/ /debs/
RUN ls -l /debs && apt-get install --yes --no-install-recommends /debs/*.deb
RUN useradd --create-home --shell /bin/bash user
COPY theme/ /usr/share/themes/
COPY rc.xml /etc/xdg/labwc/rc.xml
COPY portals.conf /etc/xdg/xdg-desktop-portal/labwc-portals.conf
COPY lab/ /lab/
RUN git clone --quiet --depth 1 --branch v3.5.13 https://github.com/vuejs/core /home/user/vue && chown -R user: /home/user
