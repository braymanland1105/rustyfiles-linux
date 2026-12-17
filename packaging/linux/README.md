# RustyFiles on Linux (CachyOS / Arch)

## Build

```sh
cargo build --release -p rf-app --bin rustyfiles
```

The Rust toolchain is the only build dependency (`pacman -S rustup` or `rust`,
or rustup from its own installer). The GPUI window pulls in Wayland, X11 and
Vulkan, which a CachyOS desktop already has; the `-dev` headers are only needed
when building outside a desktop install:

```sh
sudo pacman -S --needed base-devel vulkan-icd-loader mesa \
    wayland libxkbcommon libxcb freetype2 fontconfig
```

## Install for this user

```sh
./packaging/linux/install.sh
```

It puts `rustyfiles` and its Space-preview helper `directlook` in `~/.local/bin`,
the icon in `~/.local/share/icons` and the menu entry in
`~/.local/share/applications`. `PREFIX=/usr/local` (with `sudo`) installs
system-wide instead.

## Build a package locally (no GitHub Actions)

```sh
./packaging/linux/build-package.sh          # .deb in dist/
./packaging/linux/build-package.sh appimage # needs appimagetool + squashfs-tools
```

The `.deb` route needs only `ar`, `tar` and `gzip` (all present on CachyOS), so
it also works without `dpkg-deb`. On Debian/Ubuntu install it with:

```sh
sudo apt install ./dist/rustyfiles_*.deb
```

The AppImage route checks for `appimagetool` and `mksquashfs`; if they are not
installed the script says so instead of fetching anything from the internet.

## Runtime helpers (all optional, each enables a feature)

| Package | What it does |
|---|---|
| `xdg-utils` | opens files, folders and links with the desktop's program |
| `wl-clipboard` (Wayland) or `xclip` (X11) | copy, cut and paste of files and pictures |
| `zenity` or `kdialog` | "Open with" chooser, folder pickers, trash confirmation |
| `udisks2` | mounting, unmounting and ejecting drives |
| `libnotify` | notifications (Ferry's questions, "received") |
| `ffmpegthumbs`, `poppler`, … | system thumbnailers for videos, PDFs and the like |

## Default file manager

Turn on **Settings › Files › Default file manager** inside the app: it writes
the desktop entry (if no package installed one) and makes it the handler of
`inode/directory` with `xdg-mime`. Turning it off gives the folder back to the
program that had it.
