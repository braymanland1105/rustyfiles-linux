<p align="center">
  <img alt="RustyFiles" src="crates/rf-app/assets/rustyfiles.png" width="96">
</p>

<h1 align="center">RustyFiles for Linux</h1>

<p align="center">
  The file manager that never freezes, built for Linux.<br>
  A native port of <a href="https://github.com/gelenmedya/rustyfiles">rustyfiles</a>: the same GPUI interface and shared core,
  with a Linux platform layer instead of the Windows one.
</p>

Built and tested on **CachyOS** (Arch Linux), on Wayland and X11, x86_64.

## What works

- **Browsing**: list, details, tiles and Miller columns; tabs, dual pane, breadcrumbs, back/forward, bookmarks, sessions.
- **File operations**: copy, move, rename, new folder/file, undo; delete to the XDG trash (or for good), with conflict dialogs and progress.
- **Archives**: zip, 7z, tar, rar, iso and more open like folders and can be browsed, extracted and repacked (`rf-archive`).
- **Finding things**: search, quick filter, folder sizes, disk usage, duplicate finder, hashing.
- **Previews** on <kbd>Space</kbd>: pictures, text and code, Markdown, HTML, DOCX/ODT/EPUB, PDFs, and thumbnails from the freedesktop cache and the system's thumbnailers (PDF pages are rendered with poppler).
- **Drives and servers**: disks and mounts read from sysfs/udev/mountinfo; mounting and ejecting through udisks2; FTP and SFTP servers browsed and changed over the system's OpenSSH (keys, password question, upload, download, rename and delete).
- **Desktop integration**: opens files with `xdg-open`, clipboard copy/cut/paste, open in terminal, set wallpaper, notifications, drag and drop (Wayland) between rustyfiles and other apps.
- **Conversion**: pictures, audio (WAV/FLAC/MP3) and pictures to PDF (`rf-convert`).

## Not there yet

- **Global hotkeys and a tray icon**: on Wayland both are desktop-specific (a shortcut portal, StatusNotifierItem). The app works without them; starting it again brings the running window forward.
- **Full RAW decoding**: RAW camera files show the preview the camera embedded in them; developing the picture needs a RAW decoder.
- **Video conversion needs `ffmpeg`** (and PDF preview `poppler`): they are the desktop's tools, not bundled.
- The Windows shell replacement (dock, desktop cover, switcher, taskbar hiding) is not part of the Linux build.

## Build

```sh
cargo build --release -p rf-app --bin rustyfiles
```

Needs a recent stable Rust toolchain (edition 2024). The window uses Wayland or X11, Vulkan and fontconfig, which a CachyOS desktop already has; the `-dev` headers are only needed on a bare install:

```sh
sudo pacman -S --needed base-devel vulkan-icd-loader mesa \
    wayland libxkbcommon libxcb freetype2 fontconfig
```

## Install

```sh
./packaging/linux/install.sh
```

It installs `rustyfiles` and its preview helper `directlook`, the icon and the menu entry into `~/.local` (or `$PREFIX`). Details and the optional runtime helpers (`xdg-utils`, `wl-clipboard`/`xclip`, `zenity`/`kdialog`, `udisks2`, `libnotify`, `poppler-utils`) are in [packaging/linux/README.md](packaging/linux/README.md).

To build a package locally without GitHub Actions:

```sh
./packaging/linux/build-package.sh          # .deb in dist/
./packaging/linux/build-package.sh appimage # when appimagetool + squashfs-tools are installed
```

## Layout

| Crate | What it is |
|---|---|
| `crates/rf-app` | the interface (GPUI) and the two programs (`rustyfiles`, `directlook`) |
| `crates/rf-linux` | the Linux platform layer: freedesktop, inotify, drives, trash, clipboard, search, previews… |
| `crates/rf-win` | the Windows platform layer (kept, for the Windows build) |
| `crates/rf-core`, `rf-archive`, `rf-convert`, … | shared code: entries and sorting, archive engines, converters |

## License

MIT, as the original project. RustyFiles was made by [gelenmedya](https://github.com/gelenmedya); this Linux port keeps the same license and credits the original work.
