#!/bin/bash
# In the container, after start.sh, as the user: what the Flatpak brings and what it may do. Usage: look.sh <id>
set -a; . /tmp/session.env; set +a
id="$1"
flatpak info "$id"
flatpak info --show-metadata "$id"
for file in ~/.local/share/flatpak/exports/share/applications/*.desktop; do echo "== $file"; cat "$file"; done
echo "folders open with: $(xdg-mime query default inode/directory), text with: $(xdg-mime query default text/plain)"
flatpak run --command=bash "$id" -c '
  for one in git gcc g++ clang clangd python3 pip3 node npm bun cargo go java gdb lldb cmake make curl ssh rscode; do printf "%s: " "$one"; command -v "$one" || echo -; done
  echo "PATH $PATH"; echo "config $XDG_CONFIG_HOME"; echo "sdk: $(ls /usr/lib/sdk)"
  find / -path /proc -prune -o -name "*_icd*.json" -print 2> /dev/null; fc-match monospace; fc-match sans; fc-match sans:lang=ar
  du -sm /app; ls /app /app/lib /app/share/licenses 2> /dev/null; find /app -maxdepth 5 -iname "*license*" -o -maxdepth 5 -iname "*notice*"
  cat "$(find /app -name product.json -path "*resources/app/product.json" | head -1)" | head -c 2500'
echo
flatpak run --command=bash "$id" -c 'flatpak-spawn --host sh -c "id -un; command -v git"' 2>&1 | tail -n 3
