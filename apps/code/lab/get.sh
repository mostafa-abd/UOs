#!/bin/bash
# In the container, as the user: installs editors the way the Store does. Usage: get.sh <rscode | Flathub id>...
set -u
cd ~
flatpak remote-add --user --if-not-exists flathub https://flathub.org/repo/flathub.flatpakrepo
flatpak config --user --set languages 'en;ar'
for one in "$@"; do
  if [ "$one" = rscode ]; then
    curl -fsSLO https://github.com/rokartur/rscode/releases/download/v1.151.0.5/RSCode-1.151.0.5-linux-x64.flatpak
    echo '5df671c08a9c57d0b0a258c6e8b0dc47fd0e72a49d1f2ec164b4a89501fbfa77  RSCode-1.151.0.5-linux-x64.flatpak' | sha256sum --check || exit 1
    one=./RSCode-1.151.0.5-linux-x64.flatpak
  fi
  flatpak install --user --assumeyes --noninteractive $([ -f "$one" ] || echo flathub) "$one" 2>&1 | tail -n 2
done
rm -f RSCode-*.flatpak
flatpak list --user --columns=application,version,branch,size
du -sm ~/.local/share/flatpak
