#!/bin/sh
# Installs Ringsurge for this user: program, menu entry and icon. "install.sh remove" takes it away again.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"; data="${XDG_DATA_HOME:-$HOME/.local/share}"
if [ "${1:-}" = remove ]; then
    rm -f "$bin/ringsurge" "$data/applications/ringsurge.desktop" "$data/icons/hicolor/256x256/apps/ringsurge.png"
    echo "Removed. Your looks are still in ${XDG_CONFIG_HOME:-$HOME/.config}/ringsurge."; exit 0
fi
mkdir -p "$bin" "$data/applications" "$data/icons/hicolor/256x256/apps"
install -m755 "$here/ringsurge" "$bin/ringsurge"
install -m644 "$here/ringsurge.png" "$data/icons/hicolor/256x256/apps/ringsurge.png"
sed "s|^Exec=.*|Exec=\"$bin/ringsurge\"|; s|^Icon=.*|Icon=$data/icons/hicolor/256x256/apps/ringsurge.png|" "$here/ringsurge.desktop" > "$data/applications/ringsurge.desktop"
command -v parec >/dev/null && command -v pactl >/dev/null || echo "Note: parec and pactl are missing. Install pulseaudio-utils (Debian, Ubuntu, Fedora) or libpulse (Arch), or there will be no sound."
echo "Done. Start Ringsurge from your app menu, or run $bin/ringsurge"
