#!/bin/sh
# Builds a local Linux package for rustyfiles (with directlook beside it) into dist/:
#   ./packaging/linux/build-package.sh            # .deb (works with just ar, tar and gzip)
#   ./packaging/linux/build-package.sh deb
#   ./packaging/linux/build-package.sh appimage   # needs appimagetool in PATH
#   ./packaging/linux/build-package.sh all
# The official appimagetool AppImage bundles mksquashfs; no squashfs-tools package is needed.
# Nothing is uploaded and no GitHub Actions are used.
set -eu

here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
repo=$(CDPATH= cd -- "$here/../.." && pwd)
kind=${1:-deb}

case "$kind" in
    deb|appimage|all) ;;
    *) echo "usage: $0 [deb|appimage|all]" >&2; exit 2 ;;
esac

cargo_bin=${CARGO:-cargo}
if ! command -v "$cargo_bin" >/dev/null 2>&1 && [ -x "$HOME/.cargo/bin/cargo" ]; then
    cargo_bin="$HOME/.cargo/bin/cargo"
fi

version=$(awk '
    /^\[workspace\.package\]/ { inside = 1; next }
    /^\[/ { inside = 0 }
    inside && /^version[[:space:]]*=/ {
        sub(/^version[[:space:]]*=[[:space:]]*"/, "")
        sub(/".*$/, "")
        print
        exit
    }
' "$repo/Cargo.toml")
[ -n "$version" ] || { echo "could not read the version from Cargo.toml" >&2; exit 1; }

machine=$(uname -m)
case "$machine" in
    x86_64|amd64) deb_arch=amd64; app_arch=x86_64 ;;
    aarch64|arm64) deb_arch=arm64; app_arch=aarch64 ;;
    *) echo "unsupported architecture: $machine" >&2; exit 1 ;;
esac
deb_version=$(printf '%s' "$version" | tr '-' '~')
dist="$repo/dist"
mkdir -p "$dist"

echo "building release binaries…"
(cd "$repo" && "$cargo_bin" build --release -p rf-app --bin rustyfiles --bin directlook)

build_deb() {
    work=$(mktemp -d "${TMPDIR:-/tmp}/rustyfiles-deb.XXXXXX")
    trap 'rm -rf "$work"' EXIT HUP INT TERM
    root="$work/root"
    control="$work/control"
    mkdir -p "$root/usr/bin" "$root/usr/share/applications" \
        "$root/usr/share/icons/hicolor/256x256/apps" "$root/usr/share/doc/rustyfiles" \
        "$control"

    install -m755 "$repo/target/release/rustyfiles" "$root/usr/bin/rustyfiles"
    install -m755 "$repo/target/release/directlook" "$root/usr/bin/directlook"
    install -m644 "$here/com.rustyfiles.linux.desktop" "$root/usr/share/applications/com.rustyfiles.linux.desktop"
    install -m644 "$repo/crates/rf-app/assets/rustyfiles.png" "$root/usr/share/icons/hicolor/256x256/apps/rustyfiles.png"
    install -m644 "$repo/LICENSE" "$root/usr/share/doc/rustyfiles/copyright"

    installed_kb=$(du -sk "$root" | cut -f1)
    cat > "$control/control" <<EOF
Package: rustyfiles
Version: $deb_version
Section: utils
Priority: optional
Architecture: $deb_arch
Installed-Size: $installed_kb
Depends: libc6, libgcc-s1, libxcb1, libxkbcommon0, libxkbcommon-x11-0
Recommends: poppler-utils, xdg-utils, libnotify-bin, zenity | kdialog, udisks2, wl-clipboard | xclip
Suggests: ffmpeg, ffmpegthumbnailer
Maintainer: RustyFiles Linux Port <noreply@github.com>
Homepage: https://github.com/braymanland1105/rustyfiles-linux
Description: Fast native Linux file manager with SFTP, archive and preview support
 RustyFiles for Linux is a native port of the RustyFiles file manager. It has
 tabs, dual pane, Miller columns, archive browsing, SFTP/FTP, thumbnail and
 PDF previews, file conversion, and opens files/links with the desktop's own
 programs. DirectLook, used by Space for previews, is included beside it.
EOF

    # dpkg-deb is not installed on Arch/CachyOS; a .deb is just an ar archive of
    # debian-binary, control.tar.gz and data.tar.gz.
    (cd "$control" && tar --owner=0 --group=0 --numeric-owner -czf "$work/control.tar.gz" .)
    (cd "$root" && tar --owner=0 --group=0 --numeric-owner -czf "$work/data.tar.gz" .)
    printf '2.0\n' > "$work/debian-binary"
    out="$dist/rustyfiles_${version}_${deb_arch}.deb"
    rm -f "$out"
    (cd "$work" && ar rc "$out" debian-binary control.tar.gz data.tar.gz)
    rm -rf "$work"
    trap - EXIT HUP INT TERM
    echo "wrote $out"
}

build_appimage() {
    if ! command -v appimagetool >/dev/null 2>&1; then
        echo "AppImage needs 'appimagetool' in PATH. Download the official AppImage from" >&2
        echo "https://github.com/AppImage/appimagetool/releases (it bundles mksquashfs)," >&2
        echo "chmod +x it and put it in ~/.local/bin, or set APPIMAGE_EXTRACT_AND_RUN=1 if FUSE is unavailable." >&2
        return 1
    fi
    work=$(mktemp -d "${TMPDIR:-/tmp}/rustyfiles-appimage.XXXXXX")
    trap 'rm -rf "$work"' EXIT HUP INT TERM
    appdir="$work/RustyFiles.AppDir"
    mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" \
        "$appdir/usr/share/icons/hicolor/256x256/apps"
    install -m755 "$repo/target/release/rustyfiles" "$appdir/usr/bin/rustyfiles"
    install -m755 "$repo/target/release/directlook" "$appdir/usr/bin/directlook"
    install -m644 "$here/com.rustyfiles.linux.desktop" "$appdir/com.rustyfiles.linux.desktop"
    install -m644 "$here/com.rustyfiles.linux.desktop" "$appdir/usr/share/applications/com.rustyfiles.linux.desktop"
    install -m644 "$repo/crates/rf-app/assets/rustyfiles.png" "$appdir/rustyfiles.png"
    install -m644 "$repo/crates/rf-app/assets/rustyfiles.png" "$appdir/usr/share/icons/hicolor/256x256/apps/rustyfiles.png"
    cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
HERE=$(dirname "$(readlink -f "$0")")
exec "$HERE/usr/bin/rustyfiles" "$@"
EOF
    chmod 755 "$appdir/AppRun"
    out="$dist/rustyfiles_${version}_${app_arch}.AppImage"
    rm -f "$out"
    if [ -n "${APPIMAGETOOL_RUNTIME_FILE:-}" ]; then
        (cd "$work" && ARCH="$app_arch" appimagetool --no-appstream --runtime-file "$APPIMAGETOOL_RUNTIME_FILE" "$appdir" "$out")
    else
        (cd "$work" && ARCH="$app_arch" appimagetool --no-appstream "$appdir" "$out")
    fi
    rm -rf "$work"
    trap - EXIT HUP INT TERM
    echo "wrote $out"
}

case "$kind" in
    deb) build_deb ;;
    appimage) build_appimage ;;
    all) build_deb; build_appimage ;;
esac
