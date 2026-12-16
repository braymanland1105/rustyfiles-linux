# Task: Complete the Linux (CachyOS / Arch Linux) Port of RustyFiles

## Context
You are working inside a local clone of `gelenmedya/rustyfiles`. The repository is a Rust Cargo workspace with:
- Portable shared crates: `crates/rf-core`, `crates/rf-archive`, `crates/rf-convert`
- Reference platform crates: `crates/rf-app` and `crates/rf-win` (Windows), `crates/rf-mac` (macOS)
- Work-in-progress Linux crate: `crates/rf-linux`

My target machine is **CachyOS** (Arch Linux-based, `pacman`, modern Linux kernel, Rust 1.95+). The goal is to finish and polish `crates/rf-linux` into a working, fast, native Linux file manager with feature parity to the Windows version wherever practical.

## Rules & Constraints
1. **Inspect first, code second.** Before making edits, read the root `Cargo.toml`, `crates/rf-linux/Cargo.toml`, and the existing files in `crates/rf-linux` and `crates/rf-mac` to understand the current architecture and conventions.
2. **Do not break Windows or macOS crates.** Keep all Linux-specific code isolated inside `crates/rf-linux` (or behind `#[cfg(target_os = "linux")]` where shared code must be touched).
3. **Reuse shared crates.** Use `crates/rf-core`, `crates/rf-archive`, and `crates/rf-convert` instead of duplicating logic.
4. **Work incrementally and verify every step.** After each milestone, run `cargo check`, `cargo build`, and `cargo test` for the Linux crate and fix all errors before moving on.
5. **Document CachyOS dependencies.** If any system libraries (e.g., Vulkan, Wayland, X11, GTK, OpenSSL, pkg-config, etc.) are required to compile or run, list the exact `sudo pacman -S ...` command needed on CachyOS.

## Step-by-Step Plan

### Phase 1: Audit & Baseline Build
- Inspect `crates/rf-linux` and list what is already implemented, what is stubbed out, and what is missing compared to `crates/rf-app` / `crates/rf-mac`.
- Identify any dependency or Cargo workspace issues preventing `crates/rf-linux` from compiling on Linux.
- Get a clean baseline `cargo build` running on CachyOS and report the exact status before starting Phase 2.

### Phase 2: Core Linux Platform Layer
Implement or complete Linux-native equivalents for OS-specific functionality:
- **Filesystem & watching:** Fast directory listing and live updates using `inotify` (e.g., via `notify`).
- **Drives & mounts:** Detect mounted filesystems, removable drives, and network mounts (e.g., `/proc/mounts`, `/run/media/$USER`, `/mnt`, `/media`).
- **Trash / Delete:** Move files to the XDG Trash (`~/.local/share/Trash`) instead of permanent deletion by default, with an option for permanent delete.
- **Open & shell actions:** Open files/folders with default apps (`xdg-open`), open terminal in current directory, copy file paths, and handle clipboard copy/cut/paste.
- **Config & cache paths:** Follow the XDG Base Directory Specification (`~/.config/rustyfiles`, `~/.cache/rustyfiles`).

### Phase 3: UI & Feature Parity
Bring the Linux UI up to parity with core RustyFiles features:
- Tabs and dual-pane view
- Breadcrumb path bar, back/forward navigation, and sidebar bookmarks/mounts
- Fast keyboard navigation, search/filter, and file operations (copy, move, rename, new folder/file)
- Archive browsing via `crates/rf-archive`
- Quick preview panel (text, images, and basic metadata; avoid Windows D3D11 dependencies)

### Phase 4: Polish & CachyOS Packaging
- Ensure smooth rendering on both Wayland and X11.
- Verify release build performance (`cargo build --release`).
- Provide a `.desktop` file and installation instructions so the app launches cleanly from the CachyOS application menu.

## Start Now
Begin with **Phase 1**: inspect the repository structure and `crates/rf-linux`, summarize what currently exists, and attempt a baseline `cargo check` so we can see the exact starting point.
