#!/bin/sh
# Ярлык игры с иконкой для Linux (меню приложений, панели Wayland): tools/desktop_entry.sh
# Убрать: rm ~/.local/share/applications/skybound-corsairs.desktop ~/.local/share/icons/hicolor/256x256/apps/skybound-corsairs.png
set -e
root=$(cd "$(dirname "$0")/.." && pwd)
cargo=$(command -v cargo || echo "$HOME/.cargo/bin/cargo")
data=${XDG_DATA_HOME:-$HOME/.local/share}
mkdir -p "$data/applications" "$data/icons/hicolor/256x256/apps"
cp "$root/crates/game/icon/icon_256.png" "$data/icons/hicolor/256x256/apps/skybound-corsairs.png"
cat > "$data/applications/skybound-corsairs.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Skybound Corsairs
Comment=Небесные пираты
Exec=$cargo run --release -p game
Path=$root
Icon=skybound-corsairs
Categories=Game;
StartupWMClass=skybound-corsairs
EOF
echo "Ярлык готов: $data/applications/skybound-corsairs.desktop"
