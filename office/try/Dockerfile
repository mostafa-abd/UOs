FROM debian:13
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl python3 python3-pip procps file \
  labwc grim wtype wlrctl wlr-randr dbus dbus-x11 libgl1-mesa-dri libegl1 libgles2 libvulkan1 mesa-vulkan-drivers vulkan-tools \
  libxkbcommon0 libxkbcommon-x11-0 libasound2t64 adwaita-icon-theme fontconfig fonts-dejavu-core fonts-noto-core fonts-noto-color-emoji \
  poppler-utils imagemagick unzip time wl-clipboard zenity foot
RUN pip install --break-system-packages --no-cache-dir python-pptx==1.0.2
