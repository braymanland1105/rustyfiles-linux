#!/bin/sh
# Installs rustyfiles for this user (or under $PREFIX): the binary, its icon and its menu entry.
#   ./packaging/linux/install.sh            → ~/.local
#   sudo PREFIX=/usr/local ./packaging/linux/install.sh
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo=$(CDPATH= cd -- "$here/../.." && pwd)
prefix=${PREFIX:-$HOME/.local}

cargo_bin=${CARGO:-cargo}
if ! command -v "$cargo_bin" >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
    cargo_bin="$HOME/.cargo/bin/cargo"
fi

echo "building the release binaries…"
(cd "$repo" && "$cargo_bin" build --release -p rf-app --bin rustyfiles --bin directlook)

echo "installing into $prefix…"
install -Dm755 "$repo/target/release/rustyfiles" "$prefix/bin/rustyfiles"
# DirectLook is the sibling process Space (Quick Look) starts for previews.
install -Dm755 "$repo/target/release/directlook" "$prefix/bin/directlook"
install -Dm644 "$repo/crates/rf-app/assets/rustyfiles.png" "$prefix/share/icons/hicolor/256x256/apps/rustyfiles.png"
install -Dm644 "$here/com.rustyfiles.linux.desktop" "$prefix/share/applications/com.rustyfiles.linux.desktop"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$prefix/share/applications" || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q "$prefix/share/icons/hicolor" 2>/dev/null || true
fi

echo "done: start it from the application menu, or run $prefix/bin/rustyfiles"
echo "to make it the default file manager, turn on Settings › Files › “Default file manager” in the app"
