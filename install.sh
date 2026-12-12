#!/bin/sh
# Install Tablet Mapper for the current user (no sudo needed).
# Run from the unpacked release folder or the source folder:   ./install.sh
# Uninstall:                              ./install.sh --uninstall
set -eu
BIN="$HOME/.local/bin"
APPS="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICONS="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/scalable/apps"
HERE="$(cd "$(dirname "$0")" && pwd)"

if [ "${1:-}" = "--uninstall" ]; then
    rm -f "$BIN/tablet-mapper" "$APPS/tablet-mapper.desktop" "$ICONS/tablet-mapper.svg"
    rm -f "${XDG_CONFIG_HOME:-$HOME/.config}/autostart/tablet-mapper.desktop"
    echo "Tablet Mapper removed. (Settings kept in ~/.config/tablet-mapper)"
    exit 0
fi

# Find the program: next to this script (release download), or in a source
# checkout's build folder, building it first if needed.
if [ -f "$HERE/tablet-mapper" ]; then
    PROGRAM="$HERE/tablet-mapper"
elif [ -f "$HERE/Cargo.toml" ]; then
    if command -v cargo >/dev/null 2>&1; then
        echo "Building Tablet Mapper (release)..."
        cargo build --release --manifest-path "$HERE/Cargo.toml"
    fi
    PROGRAM="$HERE/target/release/tablet-mapper"
    if [ ! -f "$PROGRAM" ]; then
        echo "Could not build Tablet Mapper: install Rust from https://rustup.rs and run ./install.sh again." >&2
        exit 1
    fi
else
    echo "tablet-mapper program not found next to install.sh." >&2
    exit 1
fi

mkdir -p "$BIN" "$APPS" "$ICONS"
install -m 755 "$PROGRAM" "$BIN/tablet-mapper"
sed "s|^Exec=tablet-mapper|Exec=$BIN/tablet-mapper|" "$HERE/packaging/tablet-mapper.desktop" > "$APPS/tablet-mapper.desktop"
install -m 644 "$HERE/packaging/tablet-mapper.svg" "$ICONS/tablet-mapper.svg"
echo "Installed. Open \"Tablet Mapper\" from your applications menu, or run: $BIN/tablet-mapper"
