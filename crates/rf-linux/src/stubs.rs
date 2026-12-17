//! Clean no-op / data-only Linux stubs for Windows-specific shell, registry, COM, and Explorer modules.
#![allow(dead_code, unused_variables)]

pub mod activate {
    use std::time::Duration;
    pub const ACTIVATION_WAIT: Duration = Duration::from_millis(600);
    pub fn packaged(_aumid: &str, _args: &str) -> anyhow::Result<()> { Ok(()) }
}

pub mod app_icon {
    use std::path::PathBuf;
    pub fn candidates() -> Vec<PathBuf> { Vec::new() }
    pub fn apply(_wanted: Option<&str>) -> usize { 0 }
    pub fn apply_to_windows(_wanted: Option<&str>) -> usize { 0 }
}

pub mod apps_direct {}

pub mod appvolume {
    pub fn wheel_lines() -> u32 { 3 }
    pub fn notches_of_lines(lines: f32, lines_per_notch: u32) -> f32 {
        lines / lines_per_notch.max(1) as f32
    }
}

pub mod bench {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;
    use std::time::Duration;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub enum AppKind {
        Rustyfiles,
        Explorer,
        Files,
        FilePilot,
        Arke,
        ExplorerPlusPlus,
        DoubleCommander,
        Sigma,
    }
    impl AppKind {
        pub fn name(self) -> &'static str {
            match self {
                AppKind::Rustyfiles => "rustyfiles",
                AppKind::Explorer => "Explorer",
                AppKind::Files => "Files",
                AppKind::FilePilot => "File Pilot",
                AppKind::Arke => "Arke",
                AppKind::ExplorerPlusPlus => "Explorer++",
                AppKind::DoubleCommander => "Double Commander",
                AppKind::Sigma => "Sigma",
            }
        }
        pub fn titles_its_folder(self) -> bool { true }
        pub fn opens_a_folder(self) -> bool { !matches!(self, AppKind::Sigma) }
    }

    #[derive(Debug, Clone)]
    pub struct App {
        pub kind: AppKind,
        pub exe: PathBuf,
        pub env: Vec<(String, String)>,
    }

    #[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
    pub struct OpenResult {
        pub settled_ms: f64,
        pub window_ms: f64,
        pub cpu_ms: f64,
        pub ram: u64,
        pub peak_ram: u64,
        #[serde(default)]
        pub private: u64,
        #[serde(default)]
        pub private_ws: u64,
        pub shared: bool,
        pub timed_out: bool,
        pub changes: Vec<f64>,
        pub process: String,
        #[serde(default)]
        pub processes: u32,
        #[serde(default, skip_serializing)]
        pub pid: u32,
    }

    #[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
    pub struct Machine {
        pub cpu: String,
        pub cores: u32,
        pub ram_gb: u32,
        pub windows: String,
        pub disk: String,
    }

    #[derive(Debug, Clone)]
    pub struct Picture {
        pub width: u32,
        pub height: u32,
        pub rgba: Vec<u8>,
        pub png: Vec<u8>,
    }

    #[derive(Debug, Clone, Default)]
    pub struct InProcess {
        pub ms: f64,
        pub cpu_ms: f64,
        pub extra_mb: f64,
    }

    pub fn detect() -> Vec<App> { Vec::new() }
    pub fn machine(_test_dir: &Path) -> Machine {
        Machine {
            cpu: String::new(),
            cores: std::thread::available_parallelism().map_or(4, |n| n.get() as u32),
            ram_gb: 0,
            windows: "Linux".into(),
            disk: String::new(),
        }
    }
    pub fn measure_open(_app: &App, _folder: &Path, _timeout: Duration, _cancel: &AtomicBool) -> anyhow::Result<OpenResult> {
        anyhow::bail!("benchmark not supported on Linux")
    }
    pub fn shell_copy_quiet(sources: &[PathBuf], dest_dir: &Path) -> anyhow::Result<()> {
        crate::fileops::shell_copy(sources, dest_dir, 0)
    }
    pub fn render_card(_svg: &str, _scale: f32, _fonts: &'static [&'static [u8]]) -> anyhow::Result<Picture> {
        anyhow::bail!("not supported")
    }
    pub fn close_test_windows() -> usize { 0 }
    pub fn end_process(_pid: u32, _exe: &Path) -> bool { false }
    pub fn exe_version(_exe: &Path) -> Option<String> { None }
    pub fn measure_in_process<T>(f: impl FnOnce() -> T) -> (T, InProcess) {
        let t0 = std::time::Instant::now();
        let v = f();
        (v, InProcess { ms: t0.elapsed().as_secs_f64() * 1000.0, cpu_ms: 0.0, extra_mb: 0.0 })
    }
}

pub mod cert {
    use std::path::Path;
    #[derive(Debug, Clone, Default)]
    pub struct CertInfo {
        pub subject: String,
        pub issuer: String,
        pub not_before: i64,
        pub not_after: i64,
    }
    pub fn info(_path: &Path) -> Option<CertInfo> { None }
}

pub mod compat {
    use std::path::Path;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Mode { Win95, Win98, WinXpSp2, WinXpSp3, Vista, VistaSp1, VistaSp2, Win7, Win8 }
    impl Mode {
        pub const ALL: [Mode; 9] = [Mode::Win95, Mode::Win98, Mode::WinXpSp2, Mode::WinXpSp3, Mode::Vista, Mode::VistaSp1, Mode::VistaSp2, Mode::Win7, Mode::Win8];
        pub fn layer(self) -> &'static str { "" }
        pub fn label(self) -> &'static str { "" }
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Color { C256, C16Bit }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Dpi { Application, System, SystemEnhanced }
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Compat {
        pub mode: Option<Mode>,
        pub color: Option<Color>,
        pub res_640: bool,
        pub disable_fso: bool,
        pub run_as_admin: bool,
        pub register_restart: bool,
        pub legacy_icc: bool,
        pub dpi: Option<Dpi>,
        pub other: Vec<String>,
    }
    pub fn read(_exe: &Path) -> Compat { Compat::default() }
    pub fn read_all_users(_exe: &Path) -> Compat { Compat::default() }
    pub fn write(_exe: &Path, _c: &Compat) -> anyhow::Result<()> { Ok(()) }
}

pub mod ctxmenu {
    use std::path::{Path, PathBuf};
    pub const MAX_DEFERRED: usize = 4;

    #[derive(Clone, Debug)]
    pub struct ShellIcon {
        pub width: u32,
        pub height: u32,
        pub bgra: Vec<u8>,
        pub monochrome: bool,
    }

    #[derive(Clone)]
    pub struct ShellItem {
        pub id: u32,
        pub label: String,
        pub hint: Option<String>,
        pub mnemonic: Option<char>,
        pub verb: String,
        pub icon: Option<ShellIcon>,
        pub enabled: bool,
        pub separator: bool,
        pub children: Vec<ShellItem>,
        pub deferred: Option<u8>,
    }

    #[derive(Clone)]
    pub struct ExtraItem {
        pub id: u32,
        pub label: String,
        pub enabled: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum MenuOutcome {
        Dismissed,
        Rename,
        Invoked(String),
        Custom(u32),
        OpenLocation(PathBuf),
        NewFolder,
    }

    #[derive(Clone)]
    pub enum ShellTarget {
        Items(Vec<PathBuf>),
        One(PathBuf),
        Background(PathBuf),
    }

    pub fn parse_label(s: &str) -> (String, Option<String>, Option<char>) {
        (s.replace('&', ""), None, None)
    }
    pub fn build(_owner: isize, _target: &ShellTarget, _extended: bool) -> anyhow::Result<(u64, Vec<ShellItem>)> {
        Ok((0, Vec::new()))
    }
    pub fn build_deferring(_owner: isize, _target: &ShellTarget) -> anyhow::Result<(u64, Vec<ShellItem>)> {
        Ok((0, Vec::new()))
    }
    pub fn fill_deferred(_session: u64) -> anyhow::Result<Vec<(u8, Vec<ShellItem>)>> {
        Ok(Vec::new())
    }
    pub fn invoke(_owner: isize, _session: u64, _id: u32, _screen: (i32, i32)) -> anyhow::Result<MenuOutcome> {
        Ok(MenuOutcome::Dismissed)
    }
    pub fn release(_session: u64) {}
    pub fn invoke_verb(_owner: isize, _target: &ShellTarget, _verb: &str, _screen: (i32, i32)) -> anyhow::Result<()> {
        Ok(())
    }
    pub fn show_for_items(_owner: isize, _paths: &[PathBuf], _pt: (i32, i32), _extended: bool, _extras: &[ExtraItem]) -> anyhow::Result<MenuOutcome> {
        Ok(MenuOutcome::Dismissed)
    }
    pub fn show_for_one(_owner: isize, _path: &Path, _pt: (i32, i32), _extended: bool, _extras: &[ExtraItem]) -> anyhow::Result<MenuOutcome> {
        Ok(MenuOutcome::Dismissed)
    }
    pub fn show_for_background(_owner: isize, _dir: &Path, _pt: (i32, i32), _extended: bool, _extras: &[ExtraItem]) -> anyhow::Result<MenuOutcome> {
        Ok(MenuOutcome::Dismissed)
    }
    pub fn show_simple(_owner: isize, _pt: (i32, i32), _extras: &[ExtraItem]) -> Option<u32> {
        None
    }
}

pub mod cursor_blur {
    //! The pointer's motion blur and shake to find: a Windows overlay helper. On Linux the settings
    //! exist and the helper does nothing (the compositor draws the pointer).
    pub const ARG: &str = "--cursor-blur";
    pub const MIN_LENGTH: u8 = 10;
    pub const MAX_LENGTH: u8 = 150;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Params {
        pub opacity: u8,
        pub length: u8,
        pub min_speed: u8,
        pub hide: bool,
        pub hide_speed: u8,
        pub blur: bool,
        pub shake: bool,
    }
    impl Default for Params {
        fn default() -> Self {
            Params { opacity: 50, length: 25, min_speed: 29, hide: true, hide_speed: 30, blur: true, shake: false }
        }
    }
    impl Params {
        /// The line the settings are written as (`opacity=50 length=10 ...`).
        pub fn line(&self) -> String {
            format!(
                "opacity={} length={} minspeed={} hide={} hidespeed={} blur={} shake={}",
                self.opacity,
                self.length,
                self.min_speed,
                u8::from(self.hide),
                self.hide_speed,
                u8::from(self.blur),
                u8::from(self.shake)
            )
        }
        /// One line of settings on top of `base`: unknown words are ignored and numbers clamped.
        pub fn parse(line: &str, base: Params) -> Params {
            let mut p = base;
            for word in line.split_whitespace() {
                let Some((key, value)) = word.split_once('=') else { continue };
                let Ok(n) = value.trim().parse::<u32>() else { continue };
                let n = n.min(255) as u8;
                match key {
                    "opacity" => p.opacity = n.min(100),
                    "length" => p.length = n.clamp(MIN_LENGTH, MAX_LENGTH),
                    "minspeed" => p.min_speed = n.min(200),
                    "hide" => p.hide = n != 0,
                    "hidespeed" => p.hide_speed = n.clamp(10, 120),
                    "blur" => p.blur = n != 0,
                    "shake" => p.shake = n != 0,
                    _ => {}
                }
            }
            p
        }
    }

    /// The helper's own process: no window to draw the trail in here, so it ends at once.
    pub fn helper_main() -> i32 { 0 }
    pub fn restore_if_hidden() {}
}

pub mod default_fm {
    use std::path::PathBuf;

    pub const APP_NAME: &str = "rustyfiles";
    pub const CLASSES: &str = "";

    #[derive(Debug, Clone)]
    pub struct OtherHandler {
        pub command: String,
        pub program: Option<PathBuf>,
        pub program_exists: bool,
    }

    // The default file manager on Linux is the program of `inode/directory` in mimeapps.list, set with `xdg-mime` (issue 2).
    pub const DESKTOP_ID: &str = "com.rustyfiles.linux.desktop";

    fn query() -> Option<String> {
        let out = std::process::Command::new("xdg-mime").args(["query", "default", "inode/directory"]).output().ok()?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    }
    pub fn is_enabled(_classes: &str) -> bool { query().is_some_and(|d| d == DESKTOP_ID) }

    fn installed_entry() -> bool {
        let mut roots = vec![dirs::data_dir().unwrap_or_default()];
        let sys = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        roots.extend(sys.split(':').map(PathBuf::from));
        roots.iter().any(|d| d.join("applications").join(DESKTOP_ID).is_file())
    }

    /// The desktop entry, written for this user when no package installed one (a build run from its folder).
    pub fn entry_text(exe: &str) -> String {
        format!(
            "[Desktop Entry]\nType=Application\nName=RustyFiles\nGenericName=File Manager\nExec=\"{exe}\" %U\nIcon=rustyfiles\nTerminal=false\nCategories=System;FileTools;FileManager;Utility;Core;\nMimeType=inode/directory;\nStartupWMClass=com.rustyfiles.linux\n"
        )
    }

    pub fn enable(exe: &str, _classes: &str) -> anyhow::Result<()> {
        if !installed_entry() {
            let dir = dirs::data_dir().ok_or_else(|| anyhow::anyhow!("no data folder"))?.join("applications");
            std::fs::create_dir_all(&dir)?;
            std::fs::write(dir.join(DESKTOP_ID), entry_text(exe))?;
        }
        let ok = std::process::Command::new("xdg-mime")
            .args(["default", DESKTOP_ID, "inode/directory"])
            .status()
            .map_err(|e| anyhow::anyhow!("xdg-mime (xdg-utils) could not be started: {e}"))?
            .success();
        anyhow::ensure!(ok, "xdg-mime could not set the default file manager");
        Ok(())
    }

    /// mimeapps.list without us as the program of `inode/directory`: our name leaves the line, another program's stays, and a
    /// line left empty goes.
    pub fn without_us(text: &str) -> String {
        let mut out = String::new();
        for line in text.lines() {
            if let Some(list) = line.trim().strip_prefix("inode/directory=").filter(|l| l.split(';').any(|d| d == DESKTOP_ID)) {
                let rest: Vec<&str> = list.split(';').filter(|d| !d.is_empty() && *d != DESKTOP_ID).collect();
                if rest.is_empty() {
                    continue;
                }
                out.push_str(&format!("inode/directory={};\n", rest.join(";")));
                continue;
            }
            out.push_str(line);
            out.push('\n');
        }
        out
    }

    pub fn disable(_classes: &str) -> anyhow::Result<()> {
        let Some(path) = dirs::config_dir().map(|d| d.join("mimeapps.list")) else { return Ok(()) };
        let Ok(text) = std::fs::read_to_string(&path) else { return Ok(()) };
        let new = without_us(&text);
        if new != text {
            std::fs::write(&path, new)?;
        }
        Ok(())
    }
    pub fn heal(_exe: &str, _classes: &str) -> bool { false }
    pub fn add_archives(_exe: &str, _classes: &str) -> bool { false }
    pub fn forwarded_recently(_arg: &str) -> bool { false }
    pub fn note_forward(_arg: &str) {}
    pub fn other_folder_handler(_classes: &str) -> Option<OtherHandler> { None }
    pub fn take_over_folders(exe: &str, classes: &str) -> anyhow::Result<()> { enable(exe, classes) }
    /// Whether an argument is a Windows shell namespace ("::{...}", "shell:..."): the app hands those to Explorer.
    pub fn is_shell_place(arg: &str) -> bool {
        arg.starts_with("::{") || arg.to_ascii_lowercase().starts_with("shell:")
    }
    /// Opens a shell namespace in Explorer: no Explorer on Linux, so nothing is opened.
    pub fn open_place_in_explorer(_arg: &str) -> bool { false }
}

pub mod desktop {
    pub mod cover {
        pub fn is_cover(_hwnd: isize) -> bool { false }
        /// Brings our window forward: no desktop cover to step out of here.
        pub fn activate(_hwnd: isize) {}
        pub fn set_hot_regions(_regions: &[crate::dock::layout::Rect]) {}
    }
    pub mod binwatch {
        use std::path::PathBuf;
        /// The folders of the trash, for watching them (the bin's page follows what other programs delete too).
        pub fn existing_bin_dirs() -> Vec<PathBuf> {
            let Some(t) = rf_core::freedesktop_trash::Trash::from_env() else { return Vec::new() };
            [t.files_dir(), t.info_dir()].into_iter().filter(|d| d.is_dir()).collect()
        }
    }
    pub mod explorer_icons {
        /// Where the record of Explorer's hidden desktop icons is kept (`shell::cover` writes it).
        pub const RECORD_FILE: &str = "explorer-icons-hidden.txt";
        /// Explorer's icons are hidden while our desktop covers it; there is no Explorer on Linux to give them back to.
        pub fn show_back_now() -> bool { false }
    }
    pub mod regnotify {
        use std::sync::Arc;
        pub struct RegWatch;
        pub fn watch_keys_with(_keys: &[&'static str], _subtree: bool, _on_change: Arc<dyn Fn(&'static str) + Send + Sync>) -> RegWatch {
            RegWatch
        }
    }
    pub mod shared_delete {
        pub const ARG: &str = "--delete-shared-desktop";
        pub fn helper_main(_args: &[String]) -> i32 { 0 }
    }
}

pub mod desktop_colour {
    use std::path::Path;
    pub fn give_back(_dir: &Path) -> bool { false }
}

pub mod dialog_reg {
    pub const CLASSES: &str = "";
    pub const DLL_NAME: &str = "rustyfiles_dialog.so";
    pub fn is_enabled(_classes: &str) -> bool { false }
    pub fn any_ours(_classes: &str) -> bool { false }
    pub fn enable(_dll: &str, _classes: &str) -> anyhow::Result<()> { Ok(()) }
    pub fn disable(_classes: &str) -> anyhow::Result<()> { Ok(()) }
    pub fn point_to(_dll: &str, _classes: &str) -> bool { false }
    pub fn drop_dangling(_classes: &str) -> bool { false }
    pub fn registered_paths(_classes: &str) -> Vec<String> { Vec::new() }
}

pub mod dnd {
    use std::path::{Path, PathBuf};
    use crate::fileops::Transfer;
    pub fn default_transfer(sources: &[PathBuf], dest_dir: &Path, ctrl: bool, shift: bool) -> Transfer {
        if ctrl && !shift {
            return Transfer::Copy;
        }
        if shift && !ctrl {
            return Transfer::Move;
        }
        use std::os::unix::fs::MetadataExt;
        let same_dev = sources.first().and_then(|s| std::fs::metadata(s).ok()).zip(std::fs::metadata(dest_dir).ok())
            .is_some_and(|(a, b)| a.dev() == b.dev());
        if same_dev { Transfer::Move } else { Transfer::Copy }
    }
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct DropEffect(pub u32);
    pub fn drag_asked() {}
    pub fn our_drag_running() -> bool { false }
    pub fn drag_out(_owner: isize, _ui_thread: u32, _paths: &[PathBuf]) -> anyhow::Result<DropEffect> { Ok(DropEffect(0)) }
    pub fn drag_out_copy_only(_owner: isize, _ui_thread: u32, _paths: &[PathBuf]) -> anyhow::Result<DropEffect> { Ok(DropEffect(0)) }
    pub fn is_invalid_drop(sources: &[PathBuf], dest: &Path) -> bool {
        if sources.is_empty() {
            return true;
        }
        sources.iter().any(|s| dest == s || dest.starts_with(s) || s.parent() == Some(dest))
    }
    pub fn is_invalid_drop_as(sources: &[PathBuf], dest: &Path, kind: Transfer) -> bool {
        if sources.is_empty() {
            return true;
        }
        if sources.iter().any(|s| dest == s || dest.starts_with(s)) {
            return true;
        }
        kind == Transfer::Move && sources.iter().all(|s| s.parent() == Some(dest))
    }
    pub fn set_plain_drag(_mode: u8) {}
    pub fn sweep_drag_images() {}
    /// Starts a drag whose paths are still being prepared. No drag is started here (GPUI's own handles dragging on Linux),
    /// but the preparing thread is joined so nothing is left behind.
    pub fn drag_out_deferred(_owner: isize, _ui_thread: u32, ready: std::thread::JoinHandle<anyhow::Result<Vec<PathBuf>>>) -> anyhow::Result<DropEffect> {
        std::thread::spawn(move || {
            let _ = ready.join();
        });
        Ok(DropEffect(0))
    }
}

pub mod dock {
    pub fn foreground_root() -> isize { 0 }

    pub mod island {
        use super::layout::Rect;
        pub fn make_island(_hwnd: isize) -> anyhow::Result<()> { Ok(()) }
        pub fn make_popup(_hwnd: isize) -> anyhow::Result<()> { Ok(()) }
        pub fn place(_hwnd: isize, _r: Rect) -> bool { false }
        pub fn raise(_hwnd: isize) {}
        pub fn is_above(_above: isize, _below: isize) -> bool { false }
        pub fn set_visible(_hwnd: isize, _visible: bool) {}
        pub fn rect(_hwnd: isize) -> Option<Rect> { None }
    }

    pub mod startlist {
        use std::cmp::Ordering;
        pub fn compare(a: &str, b: &str, _turkish: bool) -> Ordering {
            a.to_lowercase().cmp(&b.to_lowercase())
        }
    }

    pub mod layout {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum DockEdge { #[default] Bottom, Top, Left, Right }
        #[derive(Debug, Clone, Copy, Default)]
        pub struct Rect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
        impl Rect {
            pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Rect { Rect { left, top, right, bottom } }
            pub const fn from_xywh(x: i32, y: i32, w: i32, h: i32) -> Rect { Rect { left: x, top: y, right: x + w, bottom: y + h } }
            pub const fn width(&self) -> i32 { self.right - self.left }
            pub const fn height(&self) -> i32 { self.bottom - self.top }
            pub fn contains(&self, x: i32, y: i32) -> bool {
                x >= self.left && x < self.right && y >= self.top && y < self.bottom
            }
        }
        pub const MARGIN_BOTTOM: f32 = 4.0;
        pub const MIDDLE_HEIGHT: f32 = 72.0;
        pub const SIDE_HEIGHT: f32 = 48.0;
        pub const DEFAULT_RADIUS: f32 = 24.0;
        pub const DOCK_PADDING: f32 = 12.0;
        pub const ICON_GAP: f32 = 10.0;
        pub const SEPARATOR_WIDTH: f32 = 1.0;
        pub const HEADROOM: f32 = 12.0;
        pub const RESERVED_HEIGHT: f32 = MIDDLE_HEIGHT + 2.0 * MARGIN_BOTTOM;
        pub const LEFT_CENTRE_SPACE: f32 = 48.0;
        pub fn px(logical: f32, scale: f32) -> i32 { (logical * scale).round() as i32 }
        pub fn radius() -> f32 { DEFAULT_RADIUS }
        pub fn set_radius(_r: f32) {}
        pub fn reserved_thickness(scale: f32) -> i32 { px(RESERVED_HEIGHT, scale) }
        pub fn shadow_on() -> bool { false }
        pub fn middle_width(icon_sizes: &[f32], separators: usize) -> f32 {
            icon_sizes.iter().sum::<f32>() + ICON_GAP * (icon_sizes.len().saturating_add(separators).saturating_sub(1)) as f32 + 2.0 * DOCK_PADDING
        }
    }
    pub mod magnify {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum Strength { Off, Subtle, #[default] Full }
    }
    pub mod monitors {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum AppsWhere { #[default] Everywhere, WindowMonitor }
        pub fn monitor_of_window(_hwnd: isize) -> Option<isize> { None }
    }
    pub mod panel {
        use super::layout::Rect;
        pub fn any_button_down() -> bool { false }
        pub fn cursor() -> Option<(i32, i32)> { None }
        pub fn menu_orphaned(_outside: bool, _front_is_ours: bool, _ms: u64) -> bool { false }
        pub fn show_at(_hwnd: isize, _r: Rect) -> bool { false }
        pub fn hide(_hwnd: isize) {}
    }
    pub mod preview {
        pub fn set_size(_scale: f32) {}
    }
    pub mod spring {
        pub fn curve_with(t: f32, _bounce: f32) -> f32 {
            let x = t.clamp(0.0, 1.0);
            1.0 - (1.0 - x).powi(3)
        }
    }
    pub mod thin {
        pub const INTENT_SLACK: f32 = 5.0;
        pub const INTENT_MS: u64 = 50;
        /// Where the pointer rested, for the dock's "means it" rule: no global pointer is read here.
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
        pub struct Intent {
            rest: Option<(i32, i32, u64)>,
        }
        impl Intent {
            /// One look at the pointer at `now` (ms) while it is in the area that makes a thin dock grow: true once it
            /// has kept within `slack` px of one place for [`INTENT_MS`].
            pub fn inside(&mut self, now: u64, x: i32, y: i32, slack: i32) -> bool {
                match self.rest {
                    Some((rx, ry, since)) if (x - rx).abs() <= slack && (y - ry).abs() <= slack => now.saturating_sub(since) >= INTENT_MS,
                    _ => {
                        self.rest = Some((x, y, now));
                        false
                    }
                }
            }
            /// The pointer is not in that area (or the dock is grown already): the next coming is measured anew.
            pub fn outside(&mut self) {
                self.rest = None;
            }
        }
        pub const THIN_HEIGHT: f32 = 48.0;
        pub const THIN_ICON: f32 = 26.0;
        /// The room the dock's toolbar reserves, thinner when the dock is thin.
        pub fn reserved_thickness(unit: f32, thin: bool) -> i32 {
            if thin { super::layout::px(THIN_HEIGHT + 2.0 * super::layout::MARGIN_BOTTOM, unit) } else { super::layout::reserved_thickness(unit) }
        }
    }
    pub mod dragkeys {
        /// Whether Escape is down: no system-wide key state is read here.
        pub fn escape_down() -> bool { false }
    }
    pub mod fullscreen {
        /// The apps whose full screen the dock ignores (`:` separated): only the Windows dock looks at this.
        pub fn set_ignored_apps(_list: &str) {}
        /// Whether the window is a screen-capture overlay: nothing to see here.
        pub fn is_capture_overlay(_hwnd: isize) -> bool { false }
    }
    pub mod startapps {
        /// Starts an application from the list: its desktop entry does it.
        pub fn launch(app: &crate::apps::App) -> anyhow::Result<()> { crate::apps::launch(app) }
    }
    /// The dock's size factor (pure, from the size setting): 1.0 is the default, the range is a half to one and a half.
    pub mod size {
        pub fn sane(size: f32) -> f32 {
            if size.is_finite() { size.clamp(0.5, 1.5) } else { 1.0 }
        }
        pub fn unit(scale: f32, size: f32) -> f32 { scale * sane(size) }
    }
    pub mod size_live {
        //! The dock's size as a continuous value, in thousandths of the default (pure: the settings slider).
        pub const MIN: u16 = 500;
        pub const MAX: u16 = 1500;
        pub const STEP: u16 = 50;
        pub const DEFAULT: u16 = 1000;
        /// The last position of the slider (positions are 0..=POSITIONS).
        pub const POSITIONS: u8 = ((MAX - MIN) / STEP) as u8;

        pub fn factor(permille: u16) -> f32 { f32::from(permille) / 1000.0 }
        pub fn from_number(v: f64) -> u16 {
            if v.is_nan() { return DEFAULT; }
            (v * 1000.0).round().clamp(f64::from(MIN), f64::from(MAX)) as u16
        }
        pub fn clamp(permille: u16) -> u16 { permille.clamp(MIN, MAX) }
        pub fn from_legacy_name(name: &str) -> Option<u16> {
            match name.trim().to_ascii_lowercase().as_str() {
                "small" => Some(850),
                "medium" => Some(DEFAULT),
                "large" => Some(1200),
                "xlarge" => Some(1400),
                _ => None,
            }
        }
        pub fn legacy_name(permille: u16) -> Option<&'static str> {
            match permille {
                850 => Some("small"),
                DEFAULT => Some("medium"),
                1200 => Some("large"),
                1400 => Some("xlarge"),
                _ => None,
            }
        }
        pub fn position_of(permille: u16) -> u8 { ((clamp(permille) - MIN + STEP / 2) / STEP) as u8 }
        pub fn at_position(position: u8) -> u16 { MIN + STEP * u16::from(position.min(POSITIONS)) }
        pub fn percent_text(permille: u16, turkish: bool) -> String {
            let percent = (u32::from(permille) + 5) / 10;
            if turkish { format!("%{percent}") } else { format!("{percent}%") }
        }
    }
    pub mod startrecent {
        use std::path::PathBuf;
        pub fn recent_dir() -> Option<PathBuf> { None }
        pub fn recent_tracking_on() -> bool { false }
    }
    pub mod startuser {
        pub fn current_sid() -> Option<String> { None }
    }
    pub mod status_order {
        pub const DEFAULT: &[&str] = &[];
    }
}

pub mod engine_guard {
    //! The file engine: on Linux it is the app's own (rf-linux's ops), always there, so the
    //! "needs the Windows shell" plans never refuse here.

    /// The kinds of operation the shell engine does for the app.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Op {
        Rename,
        PermanentDelete,
        RecycleDelete,
        Copy,
        Move,
        RestoreFromBin,
        DeleteFromBin,
    }
    impl Op {
        pub fn what(self) -> &'static str {
            match self {
                Op::Rename => "Renaming",
                Op::PermanentDelete => "Deleting some of these items",
                Op::RecycleDelete => "Moving to the Recycle Bin",
                Op::Copy => "This copy",
                Op::Move => "This move",
                Op::RestoreFromBin => "Restoring from the Recycle Bin",
                Op::DeleteFromBin => "Deleting in the Recycle Bin",
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Plan {
        Shell,
        Own,
        Refuse,
    }

    pub fn plan(_op: Op, _shell_present: bool) -> Plan { Plan::Own }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct NoShellEngine {
        pub op: Op,
    }
    impl std::fmt::Display for NoShellEngine {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{} needs the Windows shell (Explorer), and no shell is running. Nothing was changed.", self.op.what())
        }
    }
    impl std::error::Error for NoShellEngine {}

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PartlyDone {
        pub op: Op,
        pub left: Option<usize>,
    }
    impl std::fmt::Display for PartlyDone {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let items = match self.left {
                Some(1) => "1 item".to_string(),
                Some(n) => format!("{n} items"),
                None => "Some items".to_string(),
            };
            write!(f, "{items} could not be done ({}); the rest was done.", self.op.what())
        }
    }
    impl std::error::Error for PartlyDone {}

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct EngineStalled {
        pub op: Op,
        pub waited: std::time::Duration,
    }
    impl std::fmt::Display for EngineStalled {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "The file engine did not start within {} s ({}).", self.waited.as_secs(), self.op.what())
        }
    }
    impl std::error::Error for EngineStalled {}

    pub fn shell_present() -> bool { true }
    pub fn not_run_without_shell(_name: &str) -> bool { false }
}

pub mod ethernet {}

pub mod everything {
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    pub fn available() -> bool { false }
    pub fn folder_sizes(_dirs: &[PathBuf]) -> HashMap<PathBuf, u64> { HashMap::new() }
    pub fn forget(_parent: &Path) {}
    /// Everything is a Windows index; the name index of this app is `indexer` instead: nothing here.
    pub fn search(_pattern: &str, _dirs_only: bool, _max: usize) -> Vec<(PathBuf, bool)> { Vec::new() }
}

pub mod explorer_catch {
    use std::path::PathBuf;
    use std::time::Duration;

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Caught {
        pub folder: PathBuf,
        pub selected: Option<PathBuf>,
    }

    pub fn set(_on: bool, _cb: impl Fn(Caught) + Send + 'static) {}
    pub fn quiet_for(_d: Duration) {}
    pub fn args_for(_c: &Caught) -> Vec<String> { Vec::new() }
}

pub mod extpin {}

pub mod folder_custom {
    use std::path::Path;
    #[derive(Debug, Clone, Default)]
    pub struct FolderIcon {
        pub file: String,
        pub index: i32,
    }
    pub fn expand_env(s: &str) -> String { s.to_string() }
    pub fn folder_icon(_dir: &Path) -> Option<(String, i32)> { None }
    pub fn folder_icon_info(_dir: &Path) -> Option<FolderIcon> { None }
    pub fn pick_icon(_owner: isize, _file: &str, _index: i32) -> Option<(String, i32)> { None }
    pub fn set_folder_icon(_dir: &Path, _icon: Option<(&str, i32)>) -> anyhow::Result<()> { Ok(()) }
}


pub mod glass {
    //! The see-through glass is drawn by the Windows compositor (rf-glass). On Linux the window is
    //! transparent where the app draws nothing (GPUI's window) and the compositor blurs it: these
    //! keep the API and do nothing.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum CaptureMode { #[default] Off, Affinity, Legacy }
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub enum GlassState { #[default] Off, Starting, Running, Failed(String) }
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct LookParams {
        pub frost: f32,
        pub tint: f32,
        pub refraction: f32,
        pub saturation: f32,
    }
    impl LookParams {
        /// The shipped look (what the settings start with).
        pub const DEFAULT: Self = Self { frost: 52.0, tint: 50.0, refraction: 67.0, saturation: 62.0 };
    }

    /// A soft shadow outside a shaped glass (`rf-glass`'s).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Shadow {
        pub opacity: f32,
        pub dy: f32,
        pub blur: f32,
    }
    impl Shadow {
        pub const SOFT: Shadow = Shadow { opacity: 0.26, dy: 4.0, blur: 22.0 };
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct GlassOptions {
        pub dark: bool,
        pub radius_px: Option<f32>,
        pub cut_corners: bool,
        pub shape: Option<[f32; 4]>,
        pub shadow: Option<Shadow>,
    }
    impl GlassOptions {
        pub const fn window(dark: bool) -> GlassOptions {
            GlassOptions { dark, radius_px: None, cut_corners: false, shape: None, shadow: None }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Default)]
    pub struct GlassEffects {
        pub rim_edges: [f32; 4],
        pub clip_rect: Option<[f32; 4]>,
        pub opacity: f32,
        pub acrylic: f32,
        pub blur_under: f32,
        pub blur_under_dark: f32,
    }

    /// How many lenses a window can have at once (slots 0 to 7).
    pub const MAX_LENSES: usize = 8;

    /// A piece of clear glass on a window's glass (the selected row's pill).
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct LensSpec {
        pub key: u64,
        pub rect: [f32; 4],
        pub clip: [f32; 4],
        pub radius: f32,
    }

    pub fn capture_mode() -> CaptureMode { CaptureMode::Off }
    pub fn state(_hwnd: isize) -> GlassState { GlassState::Off }
    pub fn attach(_hwnd: isize, _dark: bool) -> bool { false }
    pub fn attach_with(_hwnd: isize, _opts: GlassOptions) -> bool { false }
    pub fn detach(_hwnd: isize) {}
    pub fn set_dark(_hwnd: isize, _dark: bool) {}
    pub fn set_options(_hwnd: isize, _opts: GlassOptions) {}
    pub fn set_effects(_hwnd: isize, _effects: GlassEffects) {}
    pub fn set_look(_look: LookParams) {}
    pub fn set_freezable(_hwnd: isize, _on: bool) {}
    pub fn set_freeze_when_behind(_on: bool) {}
    pub fn set_flat_maximized(_on: bool) {}
    pub fn pointer_over(_hwnd: isize) {}
    pub fn set_lens(_hwnd: isize, _slot: u8, _lens: Option<LensSpec>, _animate: bool) {}
    pub fn set_rim_cap(_hwnd: isize, _cap: Option<f32>) {}
    pub fn lift_leftover_exclusion(_hwnd: isize) {}
    pub fn set_tint_opacity_override(_opacity: Option<f32>) {}
    pub fn exclude_from_capture(_hwnd: isize, _on: bool) {}
}

pub mod hotkey {
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum HotkeyError {
        Invalid,
        Taken,
    }
    impl std::fmt::Display for HotkeyError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{self:?}")
        }
    }
    impl std::error::Error for HotkeyError {}
    pub fn set_handler(_f: impl Fn() + Send + 'static) {}
    pub fn set(_keys: Option<&str>) -> Result<(), HotkeyError> { Ok(()) }
    pub fn set_second_handler(_f: impl Fn() + Send + 'static) {}
    pub fn set_second(_keys: Option<&str>) -> Result<(), HotkeyError> { Ok(()) }
}

pub mod indexer {
    use std::path::{Path, PathBuf};
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum State { Building, Ready, Failed }
    pub fn start(_roots: Vec<PathBuf>, _dir: PathBuf) {}
    pub fn stop() {}
    pub fn status() -> Vec<(PathBuf, State, usize, usize)> { Vec::new() }
    pub fn local_roots(_hard_drives: bool) -> Vec<PathBuf> { Vec::new() }
    pub fn network_roots() -> Vec<PathBuf> { Vec::new() }
    pub fn roots_for_letters(_letters: &[String]) -> Vec<PathBuf> { Vec::new() }
    pub fn running() -> bool { false }
    pub fn entries_so_far() -> Vec<(PathBuf, usize)> { Vec::new() }
    pub fn search(_query: &str, _under: &Path, _include_hidden: bool, _max: usize) -> Option<Vec<PathBuf>> { None }
    pub fn search_ranked_entries(
        _pattern: &str,
        _under: &Path,
        _include_hidden: bool,
        _dirs_only: bool,
        _max: usize,
        _rank: &(dyn Fn(&str) -> Option<i32> + Sync),
    ) -> Option<Vec<(i32, PathBuf, bool)>> {
        None
    }
    pub fn search_ranked(_query: &str, _under: &Path, _include_hidden: bool, _max: usize, _rank: &(dyn Fn(&str) -> Option<i32> + Sync)) -> Option<Vec<(i32, PathBuf)>> { None }
    pub fn release_drive(_letter: char) -> usize { 0 }
}

pub mod inputlang {
    pub const SETTINGS_ARG: &str = "--ime-settings";
    pub fn settings_helper_main(_args: &[String]) -> i32 { 0 }
}

pub mod internet_shortcut {
    use std::path::Path;
    #[derive(Debug, Clone, Default)]
    pub struct InternetShortcut {
        pub url: String,
    }
    pub fn read(path: &Path) -> Result<InternetShortcut, String> {
        let txt = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        for line in txt.lines() {
            if let Some(u) = line.trim().strip_prefix("URL=") {
                return Ok(InternetShortcut { url: u.trim().to_string() });
            }
        }
        Ok(InternetShortcut::default())
    }
    pub fn save(path: &Path, _shortcut: &InternetShortcut, url: &str) -> Result<InternetShortcut, String> {
        std::fs::write(path, format!("[InternetShortcut]\nURL={url}\n")).map_err(|e| e.to_string())?;
        Ok(InternetShortcut { url: url.to_string() })
    }
}

pub mod journal {}

pub mod jumplist {
    use std::path::{Path, PathBuf};
    pub const NEW_WINDOW_ARG: &str = "--new-window";
    pub type Category = (String, Vec<(String, PathBuf)>);
    pub fn set(_exe: &Path, _tasks: &[(&str, &str)], _categories: &[Category]) -> anyhow::Result<()> { Ok(()) }
}

pub mod jumplists {}

pub mod keys {
    pub fn shift_down() -> bool { false }
    pub fn ctrl_down() -> bool { false }
    pub fn alt_down() -> bool { false }
    pub fn left_button_down() -> bool { false }
    pub fn shifted_char(_vk: u16) -> Option<String> { None }
}

pub mod libraries {
    use std::path::PathBuf;
    #[derive(Debug, Clone)]
    pub struct Library {
        pub file: PathBuf,
        pub name: String,
        pub folders: Vec<PathBuf>,
        pub default_save: Option<PathBuf>,
    }
    pub fn list() -> Vec<Library> { Vec::new() }
    pub fn load(_path: &std::path::Path) -> Option<Library> { None }
}

pub mod localized {
    use std::path::{Path, PathBuf};
    pub fn expand_env(s: &str) -> String { s.to_string() }
    pub fn is_network(p: &Path) -> bool { crate::drives::is_network_path(p) }
    pub fn is_known(_p: &Path) -> bool { false }
    pub fn folder_label(_p: &Path, _attrs: Option<u32>) -> Option<std::sync::Arc<str>> { None }
    pub fn label_if_known(_p: &Path) -> Option<std::sync::Arc<str>> { None }
    pub fn warm<I: IntoIterator<Item = PathBuf>>(_dirs: I) -> usize { 0 }
}

pub mod menu_theme {
    pub fn set_wanted(_dark: Option<bool>) {}
}

pub mod mft {
    //! NTFS's master file table: a Windows volume's, read by the administrator helper. Linux has
    //! no MFT (and no helper), so the types exist for the shared code and the table stays empty.

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Name {
        pub parent: u64,
        pub name: String,
    }

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Record {
        pub number: u64,
        pub seq: u16,
        pub base: Option<u64>,
        pub dir: bool,
        pub names: Vec<Name>,
        pub size: u64,
        pub has_size: bool,
        pub attrs: u32,
    }

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Link;

    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Entry;

    #[derive(Debug, Clone, Default)]
    pub struct Table {
        pub entries: Vec<Entry>,
        pub links: Vec<Link>,
        pub dir_security: Vec<(u32, u32)>,
    }

    impl Table {
        /// Adds a parsed record (in any order): nothing to add to, here.
        pub fn add(&mut self, _r: Record) {}
    }
}

pub mod nameindex {
    use std::path::PathBuf;
    pub fn default_excluded_names() -> &'static [&'static str] {
        &[".git", "node_modules", "target", ".cache", "__pycache__"]
    }
    pub fn set_excluded(_dirs: &[PathBuf]) {}
}

pub mod neighbours {
    pub const ARG: &str = "--open-with-folder";
    pub fn helper_main() -> i32 { 0 }
    pub fn opens_in_packaged_app(_p: &std::path::Path) -> bool { false }
    pub fn sort_property(_k: rf_core::sort::SortKey) -> &'static str { "" }
    pub fn launch(_file: &std::path::Path, _prop: &str, _all: bool) -> anyhow::Result<()> { Ok(()) }
}

pub mod netprobe {}

pub mod network {
    use std::path::{Path, PathBuf};
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LinkType { Wifi, Ethernet, Other }
    #[derive(Debug, Clone)]
    pub struct Share {
        pub name: String,
        pub remark: String,
        pub printer: bool,
    }
    pub fn server_root(_p: &Path) -> Option<String> { None }
    pub fn shares(_server: &str) -> std::io::Result<Vec<Share>> { Ok(Vec::new()) }
    /// The link toward the outside and its rate in Mbit/s, as on Windows: the interface of the default route
    /// (/proc/net/route), Wi-Fi when it has a `wireless` folder in sysfs (its transmit rate from `iw`), else Ethernet's
    /// `speed`. Issue 2: Ferry's speed estimate had no link to start from on Linux.
    pub fn lan_link() -> Option<(LinkType, u32)> {
        let routes = std::fs::read_to_string("/proc/net/route").ok()?;
        let iface = default_route(&routes)?;
        let sys = Path::new("/sys/class/net").join(&iface);
        if sys.join("wireless").exists() {
            let out = std::process::Command::new("iw").args(["dev", &iface, "link"]).output().ok()?;
            return wifi_rate(&String::from_utf8_lossy(&out.stdout)).map(|m| (LinkType::Wifi, m));
        }
        let mbps = std::fs::read_to_string(sys.join("speed")).ok()?.trim().parse::<i64>().ok().filter(|m| *m > 0)?;
        let kind = if sys.join("device").exists() { LinkType::Ethernet } else { LinkType::Other };
        Some((kind, mbps.min(i64::from(u32::MAX)) as u32))
    }
    /// The interface of the first default route (destination 0.0.0.0) in /proc/net/route's text.
    fn default_route(table: &str) -> Option<String> {
        table.lines().skip(1).map(|l| l.split_whitespace().collect::<Vec<_>>()).find(|f| f.len() > 2 && f[1] == "00000000").map(|f| f[0].to_string())
    }
    /// "tx bitrate: 135.0 MBit/s ..." in `iw dev <if> link`'s text, in whole Mbit/s.
    fn wifi_rate(text: &str) -> Option<u32> {
        let rest = text.lines().find_map(|l| l.trim().strip_prefix("tx bitrate:"))?;
        let m = rest.split_whitespace().next()?.parse::<f32>().ok()?;
        (m >= 1.).then_some(m as u32)
    }
    #[cfg(test)]
    #[test]
    fn the_link_is_read_from_the_route_table_and_iw() {
        let table = "Iface\tDestination\tGateway\tFlags\nwlp3s0\t0044A8C0\t00000000\t0001\nwlp3s0\t00000000\t0144A8C0\t0003\n";
        assert_eq!(default_route(table).as_deref(), Some("wlp3s0"));
        assert_eq!(default_route("Iface\tDestination\n"), None);
        assert_eq!(wifi_rate("Connected to x\n\trx bitrate: 150.0 MBit/s\n\ttx bitrate: 135.0 MBit/s MCS 6\n"), Some(135));
        assert_eq!(wifi_rate("Not connected.\n"), None);
    }
    /// Where a folder the network refused for lack of a sign-in can be signed in to. On Linux the
    /// network is mounted (gvfs, sshfs, nfs...): there is no Windows connection to sign in to.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub enum SignInPlace {
        Drive(char),
        Share(String),
    }
    pub fn sign_in_place(_path: &Path) -> Option<SignInPlace> { None }
    pub fn sign_in_wanted(_path: &Path, _text: &str) -> bool { false }
    pub fn sign_in(_place: &SignInPlace) -> bool { false }

    pub fn network_shortcuts() -> Vec<(String, PathBuf)> {
        let Some(file) = places_file() else { return Vec::new() };
        read_places(&file)
            .into_iter()
            .map(|url| (place_name(&url), PathBuf::from(url)))
            .collect()
    }

    /// Saved FTP/SFTP places the app opens itself (no GVFS needed): one address per line in the
    /// config folder. The drive poll hashes the file so the sidebar reloads it when it changes.
    pub(crate) fn places_file() -> Option<PathBuf> {
        let dir = if let Some(d) = std::env::var_os("RUSTYFILES_CONFIG_DIR").filter(|d| !d.is_empty()) {
            PathBuf::from(d)
        } else {
            dirs::config_dir()?.join("rustyfiles")
        };
        Some(dir.join("network_places"))
    }

    fn read_places(file: &Path) -> Vec<String> {
        let Ok(text) = std::fs::read_to_string(file) else { return Vec::new() };
        let mut out: Vec<String> = text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_string).collect();
        out.sort();
        out.dedup();
        out
    }

    fn write_places(file: &Path, places: &[String]) -> std::io::Result<()> {
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut text = String::new();
        for url in places {
            text.push_str(url.trim());
            text.push('\n');
        }
        let tmp = file.with_extension("tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, file)
    }

    fn add_place(file: &Path, url: &str) -> std::io::Result<()> {
        let url = url.trim().to_string();
        let mut places = read_places(file);
        if !places.iter().any(|p| p == &url) {
            places.push(url);
            places.sort();
            write_places(file, &places)?;
        }
        Ok(())
    }

    fn remove_place(file: &Path, url: &str) -> std::io::Result<()> {
        let url = url.trim();
        let places: Vec<String> = read_places(file).into_iter().filter(|p| p != url).collect();
        write_places(file, &places)
    }

    fn place_name(url: &str) -> String {
        let rest = url.split_once("://").map_or(url, |(_, r)| r);
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let last = path.trim_end_matches('/').rsplit('/').next().unwrap_or("");
        let last = crate::ftp::percent_decode(last);
        if last.is_empty() || last == "." { authority.to_string() } else { format!("{last} ({authority})") }
    }

    /// Whether `path` is one of the app's saved FTP/SFTP network places.
    pub fn is_saved_place(path: &Path) -> bool {
        let Some(file) = places_file() else { return false };
        read_places(&file).iter().any(|u| Path::new(u) == path)
    }

    fn is_valid_remote(url: &str) -> bool {
        if crate::sftp::is_sftp(Path::new(url)) {
            crate::sftp::SftpUrl::parse(url).is_some()
        } else if crate::ftp::is_ftp(Path::new(url)) {
            crate::ftp::Url::parse(url).is_ok()
        } else {
            false
        }
    }
    // The desktop's own mount service (GVFS, through `gio`) is what connects an SMB/NFS share on
    // Linux: it asks for the password in its own dialog and mounts the share under
    // $XDG_RUNTIME_DIR/gvfs, where the drive list then shows it. FTP and SFTP places are saved for
    // the app's own server browser instead (GVFS and its backends are often not installed).
    // The question and the answer use zenity or kdialog, as the other Linux dialogs do.

    fn ask_text(title: &str, text: &str) -> Option<String> {
        let out = if crate::on_path("zenity") {
            std::process::Command::new("zenity").args(["--entry", &format!("--title={title}"), &format!("--text={text}")]).output().ok()?
        } else if crate::on_path("kdialog") {
            std::process::Command::new("kdialog").args(["--title", title, "--inputbox", text]).output().ok()?
        } else {
            log::warn!("network: no zenity or kdialog to ask the address with");
            return None;
        };
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
    }

    fn ask_choice(title: &str, text: &str, choices: &[String]) -> Option<String> {
        let out = if crate::on_path("zenity") {
            let mut c = std::process::Command::new("zenity");
            c.args(["--list", &format!("--title={title}"), &format!("--text={text}"), "--column=Address"]);
            c.args(choices);
            c.output().ok()?
        } else if crate::on_path("kdialog") {
            let mut c = std::process::Command::new("kdialog");
            c.args(["--title", title, "--menu", text]);
            for one in choices {
                c.arg(one).arg(one);
            }
            c.output().ok()?
        } else {
            return None;
        };
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
    }

    fn tell(title: &str, text: &str) {
        if crate::on_path("zenity") {
            let _ = std::process::Command::new("zenity").args(["--info", &format!("--title={title}"), &format!("--text={text}")]).status();
        } else if crate::on_path("kdialog") {
            let _ = std::process::Command::new("kdialog").args(["--title", title, "--msgbox", text]).status();
        } else {
            log::info!("network: {title}: {text}");
        }
    }

    /// Connects a server: FTP and SFTP addresses are saved as app network places (shown under
    /// Network in the sidebar); SMB and NFS addresses go through the desktop's mount service.
    pub fn map_drive_dialog(_owner: isize) {
        let Some(address) = ask_text("Connect to a server", "Address (sftp://user@host/folder, ftp://…, smb://server/share):") else { return };
        let address = address.trim();
        let url = if address.contains("://") {
            address.trim_end_matches('/').to_string()
        } else {
            // a Windows-style name of an SMB share
            format!("smb://{}", address.trim_start_matches("//").trim_end_matches('/'))
        };
        if is_valid_remote(&url) {
            let Some(file) = places_file() else {
                tell("Could not connect", "No config folder for saved network places.");
                return;
            };
            match add_place(&file, &url) {
                Ok(()) => tell("Connected", &format!("{url} is connected: it appears under Network.")),
                Err(e) => tell("Could not connect", &e.to_string()),
            }
            return;
        }
        if url.starts_with("sftp://") || url.starts_with("ftp://") || url.starts_with("SFTP://") || url.starts_with("FTP://") {
            tell("Could not connect", "The address is not valid. Use sftp://user@host/folder or ftp://host/folder.");
            return;
        }
        let out = std::process::Command::new("gio").args(["mount", &url]).output();
        match out {
            Ok(o) if o.status.success() => tell("Connected", &format!("{url} is connected: it appears under Drives.")),
            Ok(o) => tell("Could not connect", String::from_utf8_lossy(&o.stderr).trim()),
            Err(e) => tell("Could not connect", &e.to_string()),
        }
    }

    /// Disconnects one of the mounted network places, or forgets a saved FTP/SFTP place.
    pub fn disconnect_drive_dialog(_owner: isize) {
        let text = std::process::Command::new("gio")
            .args(["mount", "-l"])
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default();
        let mounted: Vec<String> = text
            .lines()
            .filter_map(|l| l.split_once("-> ").map(|(_, u)| u.trim().trim_end_matches('/').to_string()))
            .filter(|u| !u.is_empty() && !u.starts_with("file://"))
            .collect();
        let saved = places_file().map(|f| read_places(&f)).unwrap_or_default();
        let mut uris: Vec<String> = saved.iter().chain(mounted.iter()).cloned().collect();
        uris.sort();
        uris.dedup();
        if uris.is_empty() {
            tell("Disconnect", "No network place is mounted.");
            return;
        }
        let Some(chosen) = ask_choice("Disconnect a network drive", "Which one?", &uris) else { return };
        let mut error = None;
        if saved.contains(&chosen)
            && let Some(file) = places_file()
            && let Err(e) = remove_place(&file, &chosen)
        {
            error = Some(e.to_string());
        }
        if mounted.contains(&chosen)
            && let Err(e) = std::process::Command::new("gio").args(["mount", "-u", &chosen]).status()
        {
            error = Some(e.to_string());
        }
        if let Some(e) = error {
            tell("Could not disconnect", &e);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn saved_places_round_trip_and_get_readable_names() {
            let dir = std::env::temp_dir().join(format!("rf-linux-netplaces-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let file = dir.join("network_places");
            add_place(&file, "sftp://ada@nas/home/ada/My Files").unwrap();
            add_place(&file, "ftp://nas/pub").unwrap();
            add_place(&file, "sftp://ada@nas/home/ada/My Files").unwrap();
            assert_eq!(
                read_places(&file),
                vec!["ftp://nas/pub".to_string(), "sftp://ada@nas/home/ada/My Files".to_string()]
            );
            assert_eq!(place_name("sftp://ada@nas/home/ada/My Files"), "My Files (ada@nas)");
            assert_eq!(place_name("sftp://ada@nas"), "ada@nas");
            assert!(is_valid_remote("sftp://ada@nas/home"));
            assert!(is_valid_remote("ftp://nas/pub"));
            assert!(!is_valid_remote("sftp:///nothing"));
            remove_place(&file, "ftp://nas/pub").unwrap();
            assert_eq!(read_places(&file), vec!["sftp://ada@nas/home/ada/My Files".to_string()]);
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}

pub mod overlays {
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    pub fn indexes(_dir: &Path, _names: Vec<String>, _cancel: Arc<AtomicBool>) -> Vec<(String, i32)> { Vec::new() }
    pub fn picture(_index: i32, _size: u32) -> Option<crate::thumbs::Bgra> { None }
}

pub mod pkgverbs {
    use std::path::PathBuf;
    #[derive(Debug, Clone)]
    pub struct IconSpec {
        pub path: PathBuf,
        pub index: Option<i32>,
    }
    #[derive(Debug, Clone)]
    pub struct Shown {
        pub id: usize,
        pub title: String,
        pub icon: Option<IconSpec>,
        pub enabled: bool,
        pub sub: Vec<Shown>,
    }
    pub fn for_items(_paths: &[PathBuf], _background: bool) -> Vec<Shown> { Vec::new() }
    pub fn invoke(_id: usize) -> anyhow::Result<()> { Ok(()) }
    pub fn load_icon(_spec: &IconSpec, _size: u32) -> Option<crate::thumbs::Bgra> { None }
}

pub mod press_activate {
    pub fn install(_hwnd: isize) {}
    pub fn press_on_item() {}
}

pub mod preview_host {
    use std::path::Path;
    #[derive(Debug, Clone, Copy, Default)]
    pub struct Colors { pub background: u32, pub text: u32 }
    #[derive(Debug, Clone, Copy, PartialEq, Default)]
    pub struct MediaState {
        pub playing: bool,
        pub position: f64,
        pub duration: f64,
    }
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MediaEvent { Playing(bool), DoubleClick }
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum HandlerLookup {
        Found(u32),
        None,
        EmptyKey { ext: String },
        Unregistered { ext: String, clsid: String },
    }

    /// Win32's RECT, the shape the hole list is given in.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct RECT {
        pub left: i32,
        pub top: i32,
        pub right: i32,
        pub bottom: i32,
    }

    pub fn media_set_sound(_volume: f32, _muted: bool) {}
    pub fn host_exists() -> bool { false }
    pub fn set_holes(_holes: Vec<RECT>) {}
    pub fn handler_for(_path: &Path) -> Option<u32> { None }
    pub fn lookup_handler(_path: &Path) -> HandlerLookup { HandlerLookup::None }
    pub fn is_playable(_path: &Path) -> bool { false }
    pub fn mf_decodes(_codec: &str) -> bool { false }
    pub fn begin_show(_hwnd: isize) -> u64 { 0 }
    pub fn show_gen(_epoch: u64, _hwnd: isize, _path: &Path, _rect: RECT, _colors: &Colors) -> bool { false }
    pub fn reposition(_rect: RECT) {}
    pub fn hide() {}
    pub fn release_paths(_paths: &[std::path::PathBuf], _limit: std::time::Duration) -> bool { true }
    pub fn detach_for_hide() {}
    pub fn detach_from(_hwnd: isize) {}
    pub fn set_media_events(_cb: impl Fn(MediaEvent) + Send + 'static) {}
    pub fn media_play(_hwnd: isize, _path: &Path, _rect: Option<RECT>) {}
    pub fn media_play_from(_hwnd: isize, _path: &Path, _rect: Option<RECT>, _from: Option<f64>) {}
    pub fn media_pause() {}
    pub fn media_toggle() -> Option<bool> { None }
    pub fn media_seek(_fraction: f64) {}
    pub fn media_reposition(_rect: RECT) {}
    pub fn media_state() -> Option<MediaState> { None }
}

pub mod propcols {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    use rf_core::propcols::{PropCell, PropKind};

    #[derive(Debug, Clone)]
    pub struct PropInfo {
        pub canonical: String,
        pub display: String,
        pub kind: PropKind,
        pub default_width: u16,
        pub multiple: bool,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Listing { Viewable, Column }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ReadFail { Timeout, Unavailable, OnlineOnly }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum BatchEnd { Finished, Cancelled, Stalled }

    pub trait PropSource: Send + Sync {
        fn read(&self, path: &Path, names: &[Arc<str>]) -> Result<Vec<PropCell>, ReadFail>;
    }

    /// A source for tests: an answer function, and how many times it was asked.
    pub struct FakeSource {
        answer: Box<dyn Fn(&Path, &[Arc<str>]) -> Result<Vec<PropCell>, ReadFail> + Send + Sync>,
        pub calls: std::sync::atomic::AtomicUsize,
    }
    impl FakeSource {
        pub fn new(answer: impl Fn(&Path, &[Arc<str>]) -> Result<Vec<PropCell>, ReadFail> + Send + Sync + 'static) -> Self {
            Self { answer: Box::new(answer), calls: std::sync::atomic::AtomicUsize::new(0) }
        }
    }
    impl PropSource for FakeSource {
        fn read(&self, path: &Path, names: &[Arc<str>]) -> Result<Vec<PropCell>, ReadFail> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            (self.answer)(path, names)
        }
    }

    pub struct SystemSource;
    impl SystemSource {
        pub fn new(_limit: Duration) -> Self { Self }
        pub fn with_flags(_limit: Duration, _flags: i32) -> Self { Self }
    }
    impl PropSource for SystemSource {
        fn read(&self, _path: &Path, _names: &[Arc<str>]) -> Result<Vec<PropCell>, ReadFail> {
            Err(ReadFail::Unavailable)
        }
    }

    #[derive(Debug, Clone)]
    pub struct QueueJob {
        pub path: PathBuf,
        pub size: u64,
        pub modified_ms: i64,
    }

    pub struct Done {
        pub job: QueueJob,
        pub names: Arc<[Arc<str>]>,
        pub result: Result<Vec<PropCell>, ReadFail>,
    }

    /// How long a stalled queue reads nothing.
    pub const STALL_PAUSE: std::time::Duration = std::time::Duration::from_secs(10);

    struct QueueState {
        jobs: std::collections::VecDeque<QueueJob>,
        names: Arc<[Arc<str>]>,
        quit: bool,
        paused_until: Option<std::time::Instant>,
        running: bool,
        current: Option<PathBuf>,
    }

    struct QueueShared {
        state: std::sync::Mutex<QueueState>,
        wake: std::sync::Condvar,
    }

    /// The files the visible rows of a list want, read one after another on a thread of its own. A
    /// new request replaces what has not started yet (rows that scrolled away are not read); the
    /// file being read is finished. The thread starts with the first job and ends when the queue is
    /// dropped.
    pub struct ReadQueue {
        src: Arc<dyn PropSource>,
        sink: Arc<dyn Fn(Done) + Send + Sync>,
        shared: Arc<QueueShared>,
    }

    impl ReadQueue {
        /// `sink` gets every answer, on the queue's thread.
        pub fn new(src: Arc<dyn PropSource>, sink: impl Fn(Done) + Send + Sync + 'static) -> Self {
            let shared = Arc::new(QueueShared {
                state: std::sync::Mutex::new(QueueState {
                    jobs: std::collections::VecDeque::new(),
                    names: Arc::from(Vec::new()),
                    quit: false,
                    paused_until: None,
                    running: false,
                    current: None,
                }),
                wake: std::sync::Condvar::new(),
            });
            Self { src, sink: Arc::new(sink), shared }
        }

        /// Replaces the waiting jobs. Does nothing while the queue is paused after a stall.
        pub fn replace(&self, names: Arc<[Arc<str>]>, jobs: Vec<QueueJob>) {
            let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            if st.paused_until.is_some_and(|t| std::time::Instant::now() < t) {
                return;
            }
            st.paused_until = None;
            st.names = names;
            let current = st.current.clone();
            st.jobs = jobs.into_iter().filter(|j| Some(&j.path) != current.as_ref()).collect();
            let start = !st.running && !st.jobs.is_empty();
            if start {
                st.running = true;
            }
            drop(st);
            if start {
                let (src, sink, shared) = (self.src.clone(), self.sink.clone(), self.shared.clone());
                let spawned = std::thread::Builder::new().name("rf-propread".into()).spawn(move || run_queue(src, sink, shared));
                if spawned.is_err() {
                    self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).running = false;
                }
            } else {
                self.shared.wake.notify_one();
            }
        }

        /// Drops every waiting job.
        pub fn clear(&self) {
            self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).jobs.clear();
        }

        /// Jobs waiting (the one being read is not counted).
        pub fn waiting(&self) -> usize {
            self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).jobs.len()
        }

        /// Whether the queue is paused after a stall.
        pub fn paused(&self) -> bool {
            self.shared.state.lock().unwrap_or_else(|e| e.into_inner()).paused_until.is_some_and(|t| std::time::Instant::now() < t)
        }
    }

    impl Drop for ReadQueue {
        fn drop(&mut self) {
            let mut st = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            st.quit = true;
            st.jobs.clear();
            drop(st);
            self.shared.wake.notify_all();
        }
    }

    fn run_queue(src: Arc<dyn PropSource>, sink: Arc<dyn Fn(Done) + Send + Sync>, shared: Arc<QueueShared>) {
        let mut strikes = 0;
        loop {
            let (job, names) = {
                let mut st = shared.state.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    if st.quit {
                        st.running = false;
                        return;
                    }
                    if let Some(j) = st.jobs.pop_front() {
                        st.current = Some(j.path.clone());
                        break (j, st.names.clone());
                    }
                    // idle: wait for work, and leave for good when nobody asks for a minute
                    let (guard, timeout) = shared.wake.wait_timeout(st, std::time::Duration::from_secs(60)).unwrap_or_else(|e| e.into_inner());
                    st = guard;
                    if timeout.timed_out() && st.jobs.is_empty() {
                        st.running = false;
                        return;
                    }
                }
            };
            let result = src.read(&job.path, &names);
            if result == Err(ReadFail::Timeout) {
                strikes += 1;
            } else {
                strikes = 0;
            }
            sink(Done { job, names, result });
            let mut st = shared.state.lock().unwrap_or_else(|e| e.into_inner());
            st.current = None;
            if strikes >= STRIKES {
                strikes = 0;
                st.jobs.clear();
                st.paused_until = Some(std::time::Instant::now() + STALL_PAUSE);
            }
        }
    }

    /// The comment column's property name (the same canonical name Windows uses).
    pub const COMMENT: &str = "System.Comment";

    pub fn list_properties(_which: Listing) -> Vec<PropInfo> { Vec::new() }
    pub fn describe(names: &[Arc<str>]) -> Vec<Option<PropInfo>> { vec![None; names.len()] }
    /// Consecutive timeouts after which a batch is given up on.
    pub const STRIKES: usize = 3;

    pub fn read_batch<T>(
        src: &dyn PropSource,
        jobs: impl IntoIterator<Item = (T, PathBuf)>,
        names: &[Arc<str>],
        cancel: &AtomicBool,
        mut on_result: impl FnMut(T, Result<Vec<PropCell>, ReadFail>),
    ) -> BatchEnd {
        let mut strikes = 0;
        for (tag, path) in jobs {
            if cancel.load(Ordering::Relaxed) {
                return BatchEnd::Cancelled;
            }
            let r = src.read(&path, names);
            if r == Err(ReadFail::Timeout) {
                strikes += 1;
                on_result(tag, r);
                if strikes >= STRIKES {
                    return BatchEnd::Stalled;
                }
            } else {
                strikes = 0;
                on_result(tag, r);
            }
        }
        BatchEnd::Finished
    }
}

pub mod props {
    use std::path::Path;
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Editable {
        pub title: String,
        pub subject: String,
        pub tags: String,
        pub comment: String,
        pub authors: String,
    }
    pub fn media_props(_path: &Path) -> Vec<(&'static str, String)> { Vec::new() }
    pub fn editable(_path: &Path) -> Option<Editable> { None }
    pub fn set_editable(_path: &Path, _old: &Editable, _new: &Editable) -> anyhow::Result<()> { Ok(()) }
}

pub mod recycle_settings {
    pub struct SystemBinSettings;
    impl rf_core::recycle_bin::BinSettingsStore for SystemBinSettings {
        fn read(&self) -> anyhow::Result<rf_core::recycle_bin::BinSettings> {
            Ok(rf_core::recycle_bin::BinSettings {
                volumes: Vec::new(),
                confirm_delete: false,
                confirm_locked: true,
            })
        }
        fn write(&self, _changes: &rf_core::recycle_bin::Changes) -> anyhow::Result<()> {
            Ok(())
        }
    }
}

pub mod removal {
    pub fn start(_on_eject: impl Fn(char, std::sync::mpsc::Sender<()>) + Send + 'static) {}
}

pub mod scrollbars {
    pub fn always_shown() -> bool { false }
}

pub mod security {
    use std::ffi::CStr;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::Path;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Right { Full, Modify, ReadExecute, List, Read, Write, Special }
    pub const RIGHTS: [Right; 7] = [Right::Full, Right::Modify, Right::ReadExecute, Right::List, Right::Read, Right::Write, Right::Special];
    #[derive(Debug, Clone, Default)]
    pub struct Entry {
        pub name: String,
        pub sid: String,
        pub allow: u32,
        pub deny: u32,
    }
    #[derive(Debug, Clone, Default)]
    pub struct Security {
        pub owner: Option<String>,
        pub group: Option<String>,
        pub uid: u32,
        pub gid: u32,
        pub mode: u32,
        pub entries: Vec<Entry>,
        pub null_dacl: bool,
        pub protected: bool,
    }

    fn user_name(uid: u32) -> String {
        unsafe {
            let pw = libc::getpwuid(uid as libc::uid_t);
            if !pw.is_null() && !(*pw).pw_name.is_null() {
                if let Ok(s) = CStr::from_ptr((*pw).pw_name).to_str() {
                    return format!("{s} ({uid})");
                }
            }
        }
        format!("uid:{uid}")
    }

    fn group_name(gid: u32) -> String {
        unsafe {
            let gr = libc::getgrgid(gid as libc::gid_t);
            if !gr.is_null() && !(*gr).gr_name.is_null() {
                if let Ok(s) = CStr::from_ptr((*gr).gr_name).to_str() {
                    return format!("{s} ({gid})");
                }
            }
        }
        format!("gid:{gid}")
    }

    /// Formats a POSIX mode bitmask as e.g. `rwxr-xr-x (0755)`.
    pub fn format_mode(mode: u32) -> String {
        let bits = mode & 0o7777;
        let mut s = String::with_capacity(9);
        for shift in [6, 3, 0] {
            s.push(if bits & (4 << shift) != 0 { 'r' } else { '-' });
            s.push(if bits & (2 << shift) != 0 { 'w' } else { '-' });
            s.push(if bits & (1 << shift) != 0 { 'x' } else { '-' });
        }
        format!("{s} ({bits:04o})")
    }

    pub fn read(path: &Path) -> anyhow::Result<Security> {
        let m = std::fs::metadata(path)?;
        let uid = m.uid();
        let gid = m.gid();
        let mode = m.mode() & 0o7777;
        Ok(Security {
            owner: Some(user_name(uid)),
            group: Some(group_name(gid)),
            uid,
            gid,
            mode,
            entries: Vec::new(),
            null_dacl: false,
            protected: false,
        })
    }

    pub fn set_mode(path: &Path, mode: u32) -> anyhow::Result<()> {
        let perms = std::fs::Permissions::from_mode(mode & 0o7777);
        std::fs::set_permissions(path, perms)?;
        Ok(())
    }

    pub fn ticks(_mask: u32, _is_dir: bool) -> Vec<Right> { Vec::new() }
}

pub mod sendto {
    use std::path::PathBuf;
    #[derive(Debug, Clone)]
    pub struct Target {
        pub name: String,
        pub path: PathBuf,
    }
    pub fn folder() -> Option<PathBuf> { None }
    pub fn targets() -> Vec<Target> { Vec::new() }
    pub fn send(_owner: isize, _target: &std::path::Path, _paths: &[PathBuf]) -> anyhow::Result<()> { Ok(()) }
    pub fn drop_on(_owner: isize, _target: &std::path::Path, _paths: &[PathBuf]) -> anyhow::Result<()> {
        anyhow::bail!("drop_on not implemented on Linux yet")
    }
}

pub mod settingscat {
    use std::path::Path;
    use std::sync::Arc;
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Launch {
        Page(String),
        Control(String),
        Command(String),
        Shell(String),
    }
    impl Launch {
        pub fn encode(&self) -> String { String::new() }
        pub fn decode(_s: &str) -> Option<Launch> { None }
        pub fn is_classic(&self) -> bool { false }
    }
    #[derive(Debug, Clone)]
    pub struct Entry {
        pub name: String,
        pub place: String,
        pub keywords: String,
        pub launch: Launch,
    }
    pub fn get_or_start(_cache_dir: &Path) -> Option<Arc<Vec<Entry>>> { None }
    pub fn open(_l: &Launch) -> anyhow::Result<()> { Ok(()) }
}

pub mod share {
    use std::path::PathBuf;
    pub struct Prepared;
    pub fn prepare(_paths: &[PathBuf]) -> anyhow::Result<Prepared> {
        anyhow::bail!("Windows share sheet is not available on Linux")
    }
    pub fn show(_hwnd: isize, _items: Prepared, _title: &str) -> anyhow::Result<()> { Ok(()) }
}

pub mod shell_switch {
    use std::path::{Path, PathBuf};
    pub fn is_on(_guard: &Path) -> bool { false }
    pub fn set(_guard: &Path, _on: bool) -> anyhow::Result<()> { Ok(()) }
    pub fn guard_next_to(_exe: &Path) -> Option<PathBuf> { None }
    /// Our shell host is a Windows program (the Explorer replacement): no runtime for it here.
    pub fn has_shell_app_runtime() -> bool { false }
    pub fn undo_for_uninstall() -> bool { false }
}

pub mod shell_window {
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    pub fn wait_for_select(_dir: &Path, _timeout: Duration) -> Option<PathBuf> { None }
}

pub mod shellfolder {
    use std::path::PathBuf;
    pub const THIS_PC: &str = "::{20D04FE0-3AEA-1069-A2D8-08002B30309D}";
    pub const NETWORK: &str = "::{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}";
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Place {
        pub parsing: String,
        pub name: String,
        pub fs_path: Option<PathBuf>,
    }
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ShellChild {
        pub name: String,
        pub parsing: String,
        pub is_folder: bool,
        pub fs_path: Option<PathBuf>,
        pub size: Option<u64>,
        pub modified_ms: Option<i64>,
        pub created_ms: Option<i64>,
    }
    pub fn is_namespace_name(_s: &str) -> bool { false }
    pub fn browsable(_s: &str) -> Option<Place> { None }
    pub fn display_name(_parsing: &str) -> Option<String> { None }
    pub fn parent(_parsing: &str) -> Option<Place> { None }
    pub fn devices() -> Vec<ShellChild> { Vec::new() }
    pub fn list(_parsing: &str, _cancel: &dyn Fn() -> bool, _on_batch: &mut dyn FnMut(Vec<ShellChild>)) -> anyhow::Result<usize> { Ok(0) }
    pub fn to_lines(_children: &[ShellChild]) -> String { String::new() }
    pub fn from_lines(_s: &str) -> Vec<ShellChild> { Vec::new() }
    pub fn copy_out(_sources: &[String], _dest: &std::path::Path) -> anyhow::Result<bool> { Ok(false) }
    pub fn open(_parsing: &str) -> anyhow::Result<()> { Ok(()) }
    pub fn last_segment(parsing: &str) -> &str { parsing.rsplit('/').next().unwrap_or(parsing) }
}

pub mod shellhost {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ShellMode {
        /// Another program owns the shell window: the app runs beside it.
        Beside,
        /// We are, or would be, the shell.
        Shell,
    }
    impl ShellMode {
        pub fn name(self) -> &'static str {
            match self {
                ShellMode::Beside => "beside",
                ShellMode::Shell => "shell",
            }
        }
        pub fn parse(s: &str) -> Option<ShellMode> {
            match s.trim().to_ascii_lowercase().as_str() {
                "beside" => Some(ShellMode::Beside),
                "shell" => Some(ShellMode::Shell),
                _ => None,
            }
        }
    }
    pub mod mode {
        use super::ShellMode;
        /// There is no Windows shell window to look at: the app runs beside whatever the desktop is.
        pub fn detect() -> ShellMode { ShellMode::Beside }
    }
    pub mod ready {
        pub const VAR: &str = "RUSTYFILES_SHELL_READY_EVENT";
    }
    pub mod appcmd {
        /// Who answers Windows' app commands (media keys): Explorer, another shell, or nobody.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Shell {
            Explorer,
            Foreign,
            Nobody,
        }
        /// There is no Windows shell window on Linux: nobody answers, so the app does.
        pub fn shell_now() -> Shell { Shell::Nobody }
    }
}

pub mod shortcut {
    use std::path::{Path, PathBuf};
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct ShortcutInfo {
        pub target: PathBuf,
        pub args: String,
        pub working_dir: PathBuf,
        pub icon: String,
        pub icon_index: i32,
    }
    #[derive(Debug, Clone, Default, PartialEq, Eq)]
    pub struct Details {
        pub target: String,
        pub args: String,
        pub working_dir: String,
        pub comment: String,
        pub show: i32,
        pub hotkey: u16,
        pub icon: String,
        pub icon_index: i32,
        pub run_as_admin: bool,
    }
    pub fn resolve(path: &Path) -> anyhow::Result<ShortcutInfo> {
        let target = std::fs::read_link(path)?;
        Ok(ShortcutInfo { target, ..Default::default() })
    }
    pub fn create(link_path: &Path, target: &Path) -> anyhow::Result<()> {
        std::os::unix::fs::symlink(target, link_path)?;
        Ok(())
    }
    pub fn details(_path: &Path) -> anyhow::Result<Details> { Ok(Details::default()) }
    pub fn save(_path: &Path, _d: &Details) -> anyhow::Result<()> { Ok(()) }
    pub fn hotkey_text(_hotkey: u16) -> String { String::new() }
    pub fn is_access_denied(_err: &anyhow::Error) -> bool { false }
}

pub mod signature {
    use std::path::Path;
    #[derive(Debug, Clone, Default)]
    pub struct Signature {
        pub signer: String,
        pub issuer: String,
        pub digest: String,
        pub timestamp_ms: Option<i64>,
    }
    #[derive(Debug, Clone)]
    pub struct Signatures {
        pub list: Vec<Signature>,
        pub verdict: Result<(), String>,
    }
    impl Default for Signatures {
        fn default() -> Self { Self { list: Vec::new(), verdict: Ok(()) } }
    }
    pub fn read(_path: &Path) -> Option<Signatures> { None }
}

pub mod snip {}

pub mod sound {
    pub fn notify() {}
    pub fn error() {}
}

pub mod startup {}

pub mod statepipe {
    //! The app's state for scripts (`rustyfiles --state`): a Unix socket in $XDG_RUNTIME_DIR that the running
    //! app answers on, one line of JSON per question. Only this user can connect (0600).

    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::time::Duration;

    fn path() -> std::path::PathBuf {
        crate::handover::socket_path(&format!("{}-state", crate::single_instance::instance_name()))
    }

    /// The pipe's name: the socket's path.
    pub fn pipe_name() -> String { path().to_string_lossy().into_owned() }

    /// Answers every asker with `answer()`, on a thread of its own; false when the socket cannot be made.
    pub fn serve(answer: impl Fn() -> String + Send + 'static) -> bool {
        let p = path();
        let _ = std::fs::remove_file(&p);
        let Ok(listener) = UnixListener::bind(&p) else { return false };
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o600));
        std::thread::Builder::new()
            .name("rf-statepipe".into())
            .spawn(move || {
                for mut stream in listener.incoming().flatten() {
                    let text = answer();
                    let _ = stream.write_all(text.as_bytes());
                    let _ = stream.write_all(b"\n");
                }
            })
            .is_ok()
    }

    /// Asks the running app, waiting at most `wait` for the answer.
    pub fn ask(wait: Duration) -> Option<String> {
        let mut s = UnixStream::connect(path()).ok()?;
        s.set_read_timeout(Some(wait)).ok()?;
        s.set_write_timeout(Some(wait)).ok()?;
        s.write_all(b"state\n").ok()?;
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line).ok()?;
        let line = line.trim_end().to_string();
        (!line.is_empty()).then_some(line)
    }
}

pub mod stayup {}

pub mod switcher {
    pub mod activate {
        pub trait ActivateOps {}
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Outcome { Done, Gone, Flashed }
        pub struct Win32Ops;
        impl ActivateOps for Win32Ops {}
        pub fn activate(_ops: &mut dyn ActivateOps, _hwnd: isize) -> Outcome { Outcome::Gone }
    }
    pub mod source {
        use std::path::PathBuf;
        pub fn exe_of(_pid: u32) -> Option<PathBuf> { None }
    }
}

pub mod syncroots {
    use std::path::PathBuf;
    #[derive(Debug, Clone)]
    pub struct SyncRoot {
        pub id: String,
        pub name: String,
        pub path: PathBuf,
    }
    impl SyncRoot {
        /// The shell item ("::{...}") Explorer shows it as, when it has one: not here.
        pub fn shell_item(&self) -> Option<String> { None }
    }
    pub fn list() -> Vec<SyncRoot> { Vec::new() }
    pub fn pinned_folders() -> Vec<SyncRoot> { Vec::new() }
    /// The pinned ones that are not among `roots` (a folder listed twice is shown once).
    pub fn without_root_items(pinned: Vec<SyncRoot>, roots: &[SyncRoot]) -> Vec<SyncRoot> {
        pinned.into_iter().filter(|p| !roots.iter().any(|r| r.path == p.path)).collect()
    }
}

pub mod sysparams {
    pub fn client_area_animation() -> bool { true }
    pub fn snap_to_default_button() -> bool { false }
    pub fn put_pointer_in(_hwnd: isize, _x: i32, _y: i32) -> bool { false }
}

pub mod sysstatus {}
pub mod taskbar_autohide {
    pub fn release(_dir: &std::path::Path) {}
}
pub mod taskbar_hide {}

pub mod taskbar_progress {
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub enum State { None, Busy, Normal(f32), Paused(f32), Error(f32) }
    pub fn set(_hwnd: isize, _state: State) {}
}

pub mod tasklist {
    use std::path::PathBuf;

    /// How a window asks to be started again when the program that owns it is not the one to start.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct Relaunch {
        pub program: PathBuf,
        pub args: String,
        pub display_name: Option<String>,
    }

    /// The processes of a program that have a taskbar window: none is looked for here.
    pub fn processes_with_task_windows(_exe: &std::path::Path) -> Vec<u32> { Vec::new() }

    /// One taskbar button's window.
    #[derive(Clone, Debug, Default)]
    pub struct Task {
        pub hwnd: isize,
        pub title: String,
        pub pid: u32,
        pub exe: Option<PathBuf>,
        pub app_id: Option<String>,
        pub minimized: bool,
        pub relaunch: Option<Relaunch>,
    }
}
pub mod toasts {}

pub mod tray {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TrayEvent { Open, NewWindow, Settings, Quit }
    #[derive(Debug, Clone, Default)]
    pub struct Labels {
        pub tooltip: String,
        pub open: String,
        pub new_window: String,
        pub settings: String,
        pub quit: String,
    }
    pub fn set_handler(_f: impl Fn(TrayEvent) + Send + 'static) {}
    pub fn show(_labels: Labels) {}
    pub fn hide() {}
    pub fn set_icon_file(_file: Option<&str>) {}
    pub fn notify(title: &str, body: &str) {
        let _ = std::process::Command::new("notify-send").args(["--app-name=RustyFiles", title, body]).spawn();
    }
}

pub mod tray_wire {}
pub mod trayhost {}

pub mod ui_watch {
    pub fn start(_what: &'static str) {}
}

pub mod usn {
    #[derive(Debug, Clone, Copy)]
    pub struct Gap;
}

pub mod vfiles {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::AtomicBool;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Clash { KeepBoth, Skip, Replace }
    #[derive(Debug, Clone, Default)]
    pub struct Progress<'a> {
        pub bytes: (u64, u64),
        pub files: (usize, usize),
        pub current: Option<&'a str>,
    }
    #[derive(Debug, Clone, Default)]
    pub struct Pasted {
        pub arrived: Vec<PathBuf>,
        pub failed: usize,
        pub first_error: Option<String>,
        pub cancelled: bool,
    }
    pub fn clipboard_has() -> bool { false }
    pub fn clipboard_clashes(_dest: &Path) -> anyhow::Result<Vec<String>> { Ok(Vec::new()) }
    pub fn paste_clipboard_with(_dest: &Path, _clash: Clash, _progress: &mut dyn FnMut(Progress), _cancel: &AtomicBool) -> anyhow::Result<Pasted> {
        Ok(Pasted::default())
    }
    pub fn drag_paths(_data: *mut std::ffi::c_void, _fetch: bool) -> Option<Vec<PathBuf>> { None }
    pub fn keep_dropped(paths: Vec<PathBuf>) -> Vec<PathBuf> { paths }
}

pub mod weather {}

pub mod weather_location {
    pub fn windows_permission_cached() -> bool { false }
}

pub mod winkey {}
pub mod workfit {}

pub mod wsearch {
    use std::path::{Path, PathBuf};
    #[derive(Debug, Clone)]
    pub struct Hit {
        pub path: PathBuf,
        pub entry: rf_core::Entry,
    }
    pub fn is_indexed(_root: &Path) -> bool { false }
    pub fn search(
        _root: &Path,
        _query: &str,
        _max: usize,
        _cancel: &dyn Fn() -> bool,
        _on_batch: &mut dyn FnMut(Vec<Hit>),
    ) -> anyhow::Result<u64> {
        Ok(0)
    }
}

pub mod package {
    use std::path::{Path, PathBuf};
    pub fn full_name() -> Option<String> { None }
    pub fn store_update_available() -> anyhow::Result<bool> { Ok(false) }
    pub fn launch_path(exe: &Path) -> PathBuf { exe.to_path_buf() }
    pub fn is_packaged() -> bool { false }
}

pub mod folder_procs {
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    pub fn lies_in(exe: &Path, dir: &Path) -> bool { exe.starts_with(dir) }
    pub fn running_in(_dir: &Path) -> Vec<(u32, PathBuf)> { Vec::new() }
    pub fn end_in(_dir: &Path, _wait: Duration) -> usize { 0 }
}

pub mod holders {
    pub fn own_handles_on(_letter: char) -> Vec<String> { Vec::new() }
    pub fn all_handles_on(_letter: char) -> (Vec<String>, Vec<String>) { (Vec::new(), Vec::new()) }
}

pub mod duplicates {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
    use crate::diskusage::DiskTree;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Phase {
        Sizes = 0,
        Starts = 1,
        Whole = 2,
        Done = 3,
    }

    #[derive(Default)]
    pub struct Progress {
        phase: AtomicU8,
        pub files_done: AtomicU64,
        pub files_total: AtomicU64,
        pub bytes_done: AtomicU64,
        pub bytes_total: AtomicU64,
    }
    impl Progress {
        pub fn phase(&self) -> Phase {
            match self.phase.load(Ordering::Relaxed) {
                0 => Phase::Sizes,
                1 => Phase::Starts,
                2 => Phase::Whole,
                _ => Phase::Done,
            }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Dup {
        pub path: PathBuf,
        pub modified: u64,
        pub links: Vec<PathBuf>,
        pub protected: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Group {
        pub size: u64,
        pub files: Vec<Dup>,
    }
    impl Group {
        pub fn wasted(&self) -> u64 {
            let plain = self.files.iter().filter(|d| d.links.is_empty()).count() as u64;
            let keep = if plain as usize == self.files.len() { 1 } else { 0 };
            self.size * plain.saturating_sub(keep)
        }
    }

    #[derive(Debug, Default, Clone)]
    pub struct Outcome {
        pub groups: Vec<Group>,
        pub skipped: u32,
        pub cancelled: bool,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Candidate {
        pub path: PathBuf,
        pub size: u64,
    }

    pub struct DupScan {
        progress: Arc<Progress>,
        outcome: Arc<std::sync::Mutex<Option<Outcome>>>,
        cancel: Arc<std::sync::atomic::AtomicBool>,
    }
    impl DupScan {
        /// Walks `under` (an entry of `tree`) on a thread of its own: files of one size are
        /// hashed, and those of one content become a group. Files under `min` bytes (and empty
        /// ones) are not looked at.
        pub fn start(tree: Arc<DiskTree>, under: u32, min: u64) -> DupScan {
            let progress = Arc::new(Progress::default());
            let outcome = Arc::new(std::sync::Mutex::new(None));
            let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let (p, o, c) = (progress.clone(), outcome.clone(), cancel.clone());
            let _ = std::thread::Builder::new().name("rf-duplicates".into()).spawn(move || {
                let out = scan(&tree, under, min, &p, &c);
                p.phase.store(Phase::Done as u8, Ordering::Relaxed);
                *o.lock().unwrap() = Some(out);
            });
            DupScan { progress, outcome, cancel }
        }
        pub fn progress(&self) -> &Progress { &self.progress }
        pub fn take(&self) -> Option<Outcome> { self.outcome.lock().unwrap().clone() }
        pub fn cancel(&self) { self.cancel.store(true, Ordering::Relaxed); }
    }

    fn stopped(cancel: &std::sync::atomic::AtomicBool) -> bool {
        cancel.load(Ordering::Relaxed)
    }

    fn scan(tree: &DiskTree, under: u32, min: u64, progress: &Progress, cancel: &std::sync::atomic::AtomicBool) -> Outcome {
        use std::collections::HashMap;
        let mut out = Outcome::default();
        // one entry per file: (path, modified, (device, inode))
        let mut by_size: HashMap<u64, Vec<(PathBuf, u64, (u64, u64))>> = HashMap::new();
        let mut stack = vec![under];
        while let Some(id) = stack.pop() {
            if stopped(cancel) {
                out.cancelled = true;
                return out;
            }
            for c in tree.children(id) {
                if tree.is_dir(c) {
                    stack.push(c);
                    continue;
                }
                let size = tree.size(c);
                if size < min || size == 0 {
                    continue;
                }
                let path = tree.path(c);
                let Ok(md) = std::fs::metadata(&path) else {
                    out.skipped += 1;
                    continue;
                };
                use std::os::unix::fs::MetadataExt as _;
                let modified = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
                by_size.entry(size).or_default().push((path, modified, (md.dev(), md.ino())));
            }
        }
        let same_size = || by_size.values().filter(|v| v.len() > 1);
        progress.files_total.store(same_size().map(|v| v.len() as u64).sum(), Ordering::Relaxed);
        progress.bytes_total.store(same_size().flatten().map(|e| tree_size(&e.0)).sum(), Ordering::Relaxed);
        progress.phase.store(Phase::Whole as u8, Ordering::Relaxed);

        let mut groups = Vec::new();
        for (size, files) in by_size {
            if files.len() < 2 {
                continue;
            }
            let mut by_hash: HashMap<String, Vec<(PathBuf, u64, (u64, u64))>> = HashMap::new();
            for (path, modified, ino) in files {
                if stopped(cancel) {
                    out.cancelled = true;
                    return out;
                }
                match hash_file(&path, cancel) {
                    Ok(h) => {
                        progress.files_done.fetch_add(1, Ordering::Relaxed);
                        progress.bytes_done.fetch_add(size, Ordering::Relaxed);
                        by_hash.entry(h).or_default().push((path, modified, ino));
                    }
                    Err(_) => out.skipped += 1,
                }
            }
            for (_, list) in by_hash {
                // hard links of one file are one file: the first path keeps the others as links
                let mut by_inode: HashMap<(u64, u64), Vec<(PathBuf, u64)>> = HashMap::new();
                for (path, modified, ino) in list {
                    by_inode.entry(ino).or_default().push((path, modified));
                }
                let files: Vec<Dup> = by_inode
                    .into_values()
                    .map(|mut v| {
                        v.sort();
                        let (path, modified) = v.remove(0);
                        Dup { path, modified, links: v.into_iter().map(|(p, _)| p).collect(), protected: false }
                    })
                    .collect();
                if files.len() >= 2 {
                    groups.push(Group { size, files });
                }
            }
        }
        groups.sort_by(|a, b| b.wasted().cmp(&a.wasted()).then_with(|| a.files[0].path.cmp(&b.files[0].path)));
        out.groups = groups;
        out
    }

    fn tree_size(p: &Path) -> u64 {
        std::fs::metadata(p).map(|m| m.len()).unwrap_or(0)
    }

    /// MD5 of the file's bytes, a chunk at a time (a cancel stops it).
    fn hash_file(path: &Path, cancel: &std::sync::atomic::AtomicBool) -> std::io::Result<String> {
        use std::io::Read;
        let mut f = std::fs::File::open(path)?;
        let mut h = md5::Md5::new();
        let mut buf = vec![0u8; 1 << 20];
        loop {
            if stopped(cancel) {
                return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled"));
            }
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            use md5::Digest as _;
            h.update(&buf[..n]);
        }
        use md5::Digest as _;
        Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
    }

    pub fn unchanged(_path: &Path, _size: u64, _modified: u64) -> bool { false }
    pub fn readers_for(_root: &Path) -> usize { 1 }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::diskusage::{DiskTree, Progress};

        #[test]
        fn files_of_one_content_are_grouped_and_hard_links_are_kept_aside() {
            let root = std::env::temp_dir().join(format!("rf-linux-dupes-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("a")).unwrap();
            std::fs::write(root.join("one.txt"), b"same").unwrap();
            std::fs::write(root.join("a/two.txt"), b"same").unwrap();
            std::fs::write(root.join("a/three.txt"), b"other").unwrap();
            std::fs::write(root.join("unique.txt"), b"alone").unwrap();
            std::fs::hard_link(root.join("one.txt"), root.join("hard.txt")).unwrap();
            let tree = Arc::new(DiskTree::build(&root, &std::sync::atomic::AtomicBool::new(false), &Progress::default()));
            let scan = DupScan::start(tree, 0, 1);
            let mut got = None;
            for _ in 0..500 {
                if let Some(o) = scan.take() {
                    got = Some(o);
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let out = got.expect("the scan finished");
            assert!(!out.cancelled);
            assert_eq!(out.groups.len(), 1, "{:?}", out.groups);
            let g = &out.groups[0];
            assert_eq!((g.size, g.files.len()), (4, 2), "one.txt (with hard.txt as its link) and a/two.txt");
            let with_links = g.files.iter().find(|d| !d.links.is_empty()).unwrap();
            let mut linked = vec![with_links.path.clone()];
            linked.extend(with_links.links.iter().cloned());
            linked.sort();
            let mut want = vec![root.join("one.txt"), root.join("hard.txt")];
            want.sort();
            assert_eq!(linked, want, "the two hard links of one file are one entry");
            assert_eq!(g.wasted(), 4, "one copy is kept");
            std::fs::remove_dir_all(&root).unwrap();
        }
    }
}

/// Pictures on Linux: the source is decoded here (the `image` crate covers the formats this
/// app opens) and `rf-convert` writes it in the asked format next to the original, as the
/// Windows layer does. Part of the Linux port (issue 1362).
pub mod convert {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};

    use rf_convert::{Frame, Picture, PictureFormat, PictureOptions};

    pub struct Outcome {
        pub source: PathBuf,
        pub result: anyhow::Result<PathBuf>,
    }

    /// The source's EXIF note as the result is to carry it, when the options ask for it and the format holds one (JPEG, PNG,
    /// WebP): the same rule as the Windows layer's converter.
    fn exif_for(source: &Path, format: PictureFormat, options: &PictureOptions) -> Option<Vec<u8>> {
        if options.metadata == rf_convert::Metadata::Remove || !matches!(format, PictureFormat::Jpeg | PictureFormat::Png | PictureFormat::Webp) {
            return None;
        }
        rf_convert::read_exif(source).and_then(|raw| rf_convert::prepare_exif(&raw, options.metadata))
    }

    /// The frames of an animated source (GIF, APNG, WebP), each a full canvas of the animation's size, or `None` when the source
    /// holds one frame or its decoder is not here. A frame is drawn at its own place on the canvas (`left`, `top`) over the one
    /// before it, which is what a GIF that does not clear its frames expects.
    fn animation(source: &Path) -> Option<Vec<Frame>> {
        use image::AnimationDecoder as _;
        let reader = image::ImageReader::open(source).ok()?.with_guessed_format().ok()?;
        let format = reader.format()?;
        let file = reader.into_inner();
        let frames = match format {
            image::ImageFormat::Gif => image::codecs::gif::GifDecoder::new(file).ok()?.into_frames().collect_frames().ok()?,
            image::ImageFormat::Png => image::codecs::png::PngDecoder::new(file).ok()?.apng().ok()?.into_frames().collect_frames().ok()?,
            image::ImageFormat::WebP => image::codecs::webp::WebPDecoder::new(file).ok()?.into_frames().collect_frames().ok()?,
            _ => return None,
        };
        if frames.len() < 2 {
            return None;
        }
        let (w, h) = frames.iter().fold((0u32, 0u32), |(w, h), f| {
            (w.max(f.left().saturating_add(f.buffer().width())), h.max(f.top().saturating_add(f.buffer().height())))
        });
        if w == 0 || h == 0 {
            return None;
        }
        let mut out = Vec::with_capacity(frames.len());
        let mut canvas = image::RgbaImage::new(w, h);
        for f in frames {
            let (num, den) = f.delay().numer_denom_ms();
            image::imageops::replace(&mut canvas, f.buffer(), i64::from(f.left()), i64::from(f.top()));
            out.push(Frame { width: w, height: h, rgba: canvas.clone().into_raw(), delay_ms: num / den.max(1) });
        }
        Some(out)
    }

    /// One picture: `source` decoded, written as `format` into the folder it is in. Gives the new file, which is never the
    /// original (`rf_convert::write_new` numbers a name that is taken). An animated source keeps its frames for a format that
    /// holds them, unless the options ask for the first frame only.
    pub fn picture(source: &Path, format: PictureFormat, options: &PictureOptions) -> anyhow::Result<PathBuf> {
        let dir = source.parent().ok_or_else(|| anyhow::anyhow!("{} has no folder", source.display()))?;
        let name = rf_convert::target_name(source, format.ext());
        let exif = exif_for(source, format, options);
        if !options.first_frame_only && rf_convert::holds_animation(format)
            && let Some(frames) = animation(source)
        {
            let bytes = rf_convert::encode_animation(&frames, format, options)?;
            return Ok(rf_convert::write_new(dir, &name, &bytes)?);
        }
        let decoded = image::ImageReader::open(source)?.with_guessed_format()?.decode()?;
        let rgba = decoded.to_rgba8();
        let bytes = rf_convert::encode_picture_with(
            Picture { width: rgba.width(), height: rgba.height(), rgba: rgba.as_raw() },
            format,
            options,
            exif.as_deref(),
        )?;
        Ok(rf_convert::write_new(dir, &name, &bytes)?)
    }

    /// Converts a batch, one file after another: `progress(done, total, name)` as each file ends, and `cancel` stops the files not
    /// yet begun (one in work is finished, so no half-written file is left). The outcomes are in the order of `sources`, and a
    /// file that was not begun is not among them.
    pub fn pictures(
        sources: &[PathBuf],
        format: PictureFormat,
        options: &PictureOptions,
        cancel: &AtomicBool,
        progress: &(dyn Fn(u32, u32, &str) + Sync),
    ) -> Vec<Outcome> {
        let total = sources.len() as u32;
        let mut out = Vec::with_capacity(sources.len());
        for (i, source) in sources.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let result = picture(source, format, options);
            let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            progress(i as u32 + 1, total, &name);
            out.push(Outcome { source: source.clone(), result });
        }
        out
    }

    /// [`pictures`] with any per-file conversion: `convert` is given each source and gives its new file (or why not).
    /// One file after another; `progress(done, total, name)` as each ends, and a cancel stops the files not yet begun.
    pub fn pictures_with(
        sources: &[PathBuf],
        cancel: &AtomicBool,
        progress: &(dyn Fn(u32, u32, &str) + Sync),
        convert: &(dyn Fn(&Path) -> anyhow::Result<PathBuf> + Sync + std::panic::RefUnwindSafe),
    ) -> Vec<Outcome> {
        let total = sources.len() as u32;
        let mut out = Vec::with_capacity(sources.len());
        for (i, source) in sources.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            // a decoder that panics on a broken file ends that file, not the batch
            let result = std::panic::catch_unwind(|| convert(source))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("the file could not be read as a picture")));
            let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            progress(i as u32 + 1, total, &name);
            out.push(Outcome { source: source.clone(), result });
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use std::path::{Path, PathBuf};
        use std::sync::atomic::AtomicBool;

        use rf_convert::{PictureFormat, PictureOptions};

        use super::{picture, pictures};

        fn scratch(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-linux-convert-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        fn png(path: &Path, w: u32, h: u32) {
            image::RgbaImage::from_pixel(w, h, image::Rgba([200, 30, 40, 255])).save(path).unwrap();
        }

        /// A two-frame animated GIF, 8x8.
        fn gif(path: &Path) {
            use image::codecs::gif::GifEncoder;
            let mut bytes = Vec::new();
            {
                let mut enc = GifEncoder::new(&mut bytes);
                for color in [[255, 0, 0, 255], [0, 0, 255, 255]] {
                    let img = image::RgbaImage::from_pixel(8, 8, image::Rgba(color));
                    enc.encode_frame(image::Frame::from_parts(img, 0, 0, image::Delay::from_numer_denom_ms(100, 1))).unwrap();
                }
            }
            std::fs::write(path, bytes).unwrap();
        }

        #[test]
        fn a_picture_is_converted_next_to_its_original() {
            let d = scratch("one");
            let src = d.join("photo.png");
            png(&src, 40, 20);
            let out = picture(&src, PictureFormat::Jpeg, &PictureOptions::default()).unwrap();
            assert_eq!(out.parent(), Some(d.as_path()));
            assert_eq!(out.file_name().unwrap(), "photo.jpg");
            let back = image::open(&out).unwrap();
            assert_eq!((back.width(), back.height()), (40, 20));
            assert!(src.exists(), "the original stays");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn the_asked_longest_side_is_kept() {
            let d = scratch("side");
            let src = d.join("big.png");
            png(&src, 400, 200);
            let options = PictureOptions { max_side: Some(40), ..Default::default() };
            let out = picture(&src, PictureFormat::Png, &options).unwrap();
            let back = image::open(&out).unwrap();
            assert_eq!((back.width(), back.height()), (40, 20));
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn an_icon_holds_the_usual_sizes() {
            let d = scratch("ico");
            let src = d.join("logo.png");
            png(&src, 300, 150);
            let out = picture(&src, PictureFormat::Ico, &PictureOptions::default()).unwrap();
            let bytes = std::fs::read(&out).unwrap();
            // ICONDIR: reserved 0, type 1, then the number of pictures inside
            assert_eq!(&bytes[..4], [0, 0, 1, 0]);
            let count = u16::from_le_bytes([bytes[4], bytes[5]]);
            assert!(count >= 4, "an icon of a 300 px picture holds several sizes, not {count}");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn an_animated_gif_keeps_its_frames() {
            use image::AnimationDecoder as _;
            let d = scratch("anim");
            let src = d.join("anim.gif");
            gif(&src);
            let out = picture(&src, PictureFormat::Gif, &PictureOptions::default()).unwrap();
            let bytes = std::fs::read(&out).unwrap();
            let frames = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).unwrap().into_frames().collect_frames().unwrap();
            assert_eq!(frames.len(), 2);
            // and the first frame only, when asked
            let still = picture(&src, PictureFormat::Gif, &PictureOptions { first_frame_only: true, ..Default::default() }).unwrap();
            let bytes = std::fs::read(&still).unwrap();
            let frames = image::codecs::gif::GifDecoder::new(std::io::Cursor::new(bytes)).unwrap().into_frames().collect_frames().unwrap();
            assert_eq!(frames.len(), 1);
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_batch_reports_each_file_and_stops_when_cancelled() {
            let d = scratch("batch");
            for n in ["a.png", "b.png", "c.png"] {
                png(&d.join(n), 10, 10);
            }
            let sources = [d.join("a.png"), d.join("b.png"), d.join("c.png")];
            let seen = std::sync::Mutex::new(Vec::new());
            let progress = |done: u32, total: u32, name: &str| seen.lock().unwrap().push((done, total, name.to_string()));
            let out = pictures(&sources, PictureFormat::Jpeg, &PictureOptions::default(), &AtomicBool::new(false), &progress);
            assert_eq!(out.len(), 3);
            assert!(out.iter().all(|o| o.result.is_ok()));
            assert_eq!(seen.lock().unwrap().len(), 3);
            assert_eq!(seen.lock().unwrap().last().unwrap(), &(3, 3, "c.png".to_string()));
            // cancelled before it starts: nothing is begun, nothing is reported
            let seen = std::sync::Mutex::new(Vec::new());
            let progress = |done: u32, total: u32, name: &str| seen.lock().unwrap().push((done, total, name.to_string()));
            let out = pictures(&sources, PictureFormat::Jpeg, &PictureOptions::default(), &AtomicBool::new(true), &progress);
            assert!(out.is_empty());
            assert!(seen.lock().unwrap().is_empty());
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}

pub mod convert_audio {
    use std::io::BufWriter;
    use std::path::{Path, PathBuf};
    use rf_convert::audio::{AudioReader, FlacSink, PcmSink, WavSink, output_bits, plain_output, transcode};
    use rf_convert::mp3::Mp3Encoder;
    use rf_convert::{AudioFormat, AudioOptions};

    /// The MP3 encoder behind [`PcmSink`]: the interleaved samples are split into channels, as it takes them.
    struct Mp3Sink {
        encoder: Mp3Encoder,
        out: BufWriter<std::fs::File>,
        channels: usize,
    }

    impl PcmSink for Mp3Sink {
        fn write(&mut self, interleaved: &[f32]) -> anyhow::Result<()> {
            use std::io::Write as _;
            let ch = self.channels;
            let mut planar: Vec<Vec<f32>> = vec![Vec::with_capacity(interleaved.len() / ch); ch];
            for frame in interleaved.chunks_exact(ch) {
                for (c, s) in frame.iter().enumerate() {
                    planar[c].push(*s);
                }
            }
            let slices: Vec<&[f32]> = planar.iter().map(Vec::as_slice).collect();
            let bytes = self.encoder.encode(&slices);
            self.out.write_all(&bytes)?;
            Ok(())
        }
        fn finish(mut self: Box<Self>) -> anyhow::Result<()> {
            use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
            let bytes = self.encoder.finish();
            self.out.write_all(&bytes)?;
            self.out.flush()?;
            // the Info frame at the start says the frame count and the music's length; without it a decoder trims the whole sound
            let mut file = self.out.into_inner().map_err(|e| anyhow::anyhow!("{e}"))?;
            file.seek(SeekFrom::Start(0))?;
            let mut head = Vec::new();
            (&mut file).take(4096).read_to_end(&mut head)?;
            self.encoder.info(&mut head);
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&head)?;
            file.flush()?;
            Ok(())
        }
    }

    /// Converts one audio file next to itself, in `format`: `on_dest` hears the new file at once (while it is
    /// written), `progress` goes 0 to 1, and `cancel` stops it (the half-written file is removed; `None`).
    pub fn convert_file(
        source: &Path,
        format: AudioFormat,
        options: &AudioOptions,
        on_dest: &dyn Fn(&Path),
        progress: &mut dyn FnMut(f32),
        cancel: &dyn Fn() -> bool,
    ) -> anyhow::Result<Option<PathBuf>> {
        let reader = AudioReader::open(source)?;
        let (src_rate, src_ch, src_bits) = (reader.sample_rate, reader.channels, reader.bits_per_sample);
        let dir = source.parent().ok_or_else(|| anyhow::anyhow!("{} has no folder", source.display()))?;
        let (rate, channels) = match format {
            AudioFormat::Wav | AudioFormat::Flac => plain_output(src_rate, src_ch, format, options),
            _ => (options.sample_rate.unwrap_or(src_rate), options.channels.unwrap_or(src_ch.min(2))),
        };
        let (file, dest) = rf_convert::audio::create_new_in(dir, &rf_convert::target_name(source, format.ext()))?;
        on_dest(&dest);
        let sink: Box<dyn PcmSink> = match format {
            AudioFormat::Wav => Box::new(WavSink::new(BufWriter::new(file), rate, channels, output_bits(options, src_bits))?),
            AudioFormat::Flac => Box::new(FlacSink::new(BufWriter::new(file), rate, channels, output_bits(options, src_bits))?),
            AudioFormat::Mp3 => {
                // the Info frame is patched at the end, so this file is opened for reading too
                drop(file);
                let file = std::fs::OpenOptions::new().read(true).write(true).open(&dest)?;
                Box::new(Mp3Sink {
                    encoder: Mp3Encoder::new(rate, channels as usize, options.bitrate_kbps)?,
                    out: BufWriter::new(file),
                    channels: channels as usize,
                })
            }
            AudioFormat::M4a => anyhow::bail!("M4A (AAC) conversion is not available on Linux; choose MP3, FLAC or WAV"),
        };
        let done = transcode(reader, rate, channels, sink, progress, cancel)?;
        if !done {
            let _ = std::fs::remove_file(&dest);
            return Ok(None);
        }
        if options.keep_tags
            && let Err(e) = rf_convert::audio::copy_tags(source, &dest, format)
        {
            log::warn!("tags of {}: {e}", source.display());
        }
        Ok(Some(dest))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn scratch(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-linux-audio-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        /// A short 440 Hz stereo WAV, written by the WAV sink itself.
        fn wav(path: &Path) {
            let file = std::fs::File::create(path).unwrap();
            let mut sink = WavSink::new(BufWriter::new(file), 48_000, 2, 16).unwrap();
            let samples: Vec<f32> = (0..48_000)
                .flat_map(|i| {
                    let s = (i as f32 * 440.0 * std::f32::consts::TAU / 48_000.0).sin() * 0.5;
                    [s, s]
                })
                .collect();
            sink.write(&samples).unwrap();
            Box::new(sink).finish().unwrap();
        }

        #[test]
        fn a_wav_becomes_a_flac_and_an_mp3_next_to_it() {
            let d = scratch("formats");
            let src = d.join("tone.wav");
            wav(&src);
            for (format, ext) in [(AudioFormat::Flac, "flac"), (AudioFormat::Mp3, "mp3")] {
                let dest = std::cell::RefCell::new(None);
                let out = convert_file(&src, format, &AudioOptions::default(), &|p| *dest.borrow_mut() = Some(p.to_path_buf()), &mut |_| {}, &|| false)
                    .unwrap()
                    .unwrap();
                assert_eq!(out.extension().unwrap(), ext);
                assert_eq!(dest.into_inner().as_deref(), Some(out.as_path()), "the destination is known while it is written");
                assert!(std::fs::metadata(&out).unwrap().len() > 100);
                // and it reads back as sound
                let reader = AudioReader::open(&out).unwrap_or_else(|e| panic!("{ext}: {e}"));
                assert_eq!((reader.channels, reader.sample_rate), (2, 48_000));
            }
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_cancel_removes_the_half_written_file() {
            let d = scratch("cancel");
            let src = d.join("tone.wav");
            wav(&src);
            let count = || std::fs::read_dir(&d).unwrap().count();
            let before = count();
            let out = convert_file(&src, AudioFormat::Flac, &AudioOptions::default(), &|_| {}, &mut |_| {}, &|| true).unwrap();
            assert!(out.is_none());
            assert_eq!(count(), before, "the half-written file was removed");
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}

pub mod convert_documents {
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;
    use rf_convert::{PictureFormat, PictureOptions};
    use crate::convert::Outcome;

    pub struct PdfMade {
        pub path: PathBuf,
        pub skipped: Vec<(PathBuf, String)>,
        pub pages: usize,
    }

    pub struct PagesOutcome {
        pub source: PathBuf,
        pub result: anyhow::Result<Vec<PathBuf>>,
    }

    /// Pictures, one to a page, in one PDF beside the first of them. `None` when it was cancelled or nothing could
    /// be read; a picture that could not be read is named in `skipped`, the rest still goes in.
    pub fn pictures_to_pdf(
        sources: &[PathBuf],
        options: &PictureOptions,
        cancel: &AtomicBool,
        progress: &(dyn Fn(u32, u32, &str) + Sync),
    ) -> anyhow::Result<Option<PdfMade>> {
        use std::sync::atomic::Ordering;
        let mut pdf = rf_convert::pdf::PicturePdf::new();
        let mut skipped = Vec::new();
        for (i, source) in sources.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(None);
            }
            match crate::thumbnails::open_oriented(source) {
                Ok(img) => {
                    let img = match options.max_side {
                        Some(max) => crate::thumbnails::fit(img, max),
                        None => img,
                    };
                    let (w, h) = img.dimensions();
                    if let Err(e) = pdf.add(img.as_raw(), w, h, options.quality >= 100, options.quality.clamp(1, 100)) {
                        skipped.push((source.clone(), e.to_string()));
                    }
                }
                Err(e) => skipped.push((source.clone(), e.to_string())),
            }
            let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            progress(i as u32 + 1, sources.len() as u32, &name);
        }
        if pdf.is_empty() {
            return Ok(None);
        }
        let pages = pdf.len();
        let title = sources.first().and_then(|p| p.file_stem()).map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Pictures".into());
        let bytes = pdf.finish(&title);
        let dir = sources[0].parent().ok_or_else(|| anyhow::anyhow!("{} has no folder", sources[0].display()))?;
        let path = rf_convert::write_new(dir, &format!("{title}.pdf"), &bytes)?;
        Ok(Some(PdfMade { path, skipped, pages }))
    }

    /// Each picture in a PDF of its own.
    pub fn pictures_to_pdfs(
        sources: &[PathBuf],
        options: &PictureOptions,
        cancel: &AtomicBool,
        progress: &(dyn Fn(u32, u32, &str) + Sync),
    ) -> Vec<Outcome> {
        let total = sources.len() as u32;
        let mut out = Vec::with_capacity(sources.len());
        for (i, source) in sources.iter().enumerate() {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                break;
            }
            let result = pictures_to_pdf(std::slice::from_ref(source), options, cancel, &|_, _, _| {})
                .and_then(|made| made.map(|m| m.path).ok_or_else(|| anyhow::anyhow!("no picture could be read")));
            let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            progress(i as u32 + 1, total, &name);
            out.push(Outcome { source: source.clone(), result });
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn scratch(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-linux-pdf-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        #[test]
        fn pictures_become_pages_of_one_pdf() {
            let d = scratch("pages");
            for n in ["a.png", "b.png"] {
                image::RgbaImage::from_pixel(40, 20, image::Rgba([200, 30, 40, 255])).save(d.join(n)).unwrap();
            }
            std::fs::write(d.join("broken.png"), b"not a picture").unwrap();
            let sources = [d.join("a.png"), d.join("broken.png"), d.join("b.png")];
            let made = pictures_to_pdf(&sources, &PictureOptions::default(), &AtomicBool::new(false), &|_, _, _| {}).unwrap().unwrap();
            assert_eq!(made.pages, 2);
            assert_eq!(made.skipped.len(), 1, "the broken one is named, not fatal");
            let bytes = std::fs::read(&made.path).unwrap();
            assert!(bytes.starts_with(b"%PDF"));
            assert_eq!(made.path.extension().unwrap(), "pdf");
            // cancelled before anything: no file
            assert!(pictures_to_pdf(&sources, &PictureOptions::default(), &AtomicBool::new(true), &|_, _, _| {}).unwrap().is_none());
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    pub fn pdf_pages(
        sources: &[PathBuf],
        _format: PictureFormat,
        _options: &PictureOptions,
        _dpi: u32,
        _cancel: &AtomicBool,
        _progress: &(dyn Fn(u32, u32, &str) + Sync),
    ) -> Vec<PagesOutcome> {
        sources.iter().map(|s| PagesOutcome {
            source: s.clone(),
            result: Err(anyhow::anyhow!("PDF conversion is not implemented on Linux yet")),
        }).collect()
    }
}


pub mod picker_uia {
    //! The UI Automation provider of the app's own Open/Save dialog: a Windows accessibility API. On
    //! Linux the dialog is drawn as ever and no provider is attached (AT-SPI is not wired).

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PickerPart {
        Name,
        Accept,
        Cancel,
    }

    #[derive(Debug, Clone)]
    pub struct PickerUiaConfig {
        pub title: String,
        pub edit_label: String,
        pub ok_label: String,
        pub cancel_label: String,
        pub initial_name: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PickerUiaCmd {
        SetName(String),
        Accept,
        Cancel,
    }

    #[derive(Debug, Clone)]
    pub struct PickerUiaHandle;

    impl PickerUiaHandle {
        pub fn set_bounds(&self, _part: PickerPart, _rect: (i32, i32, i32, i32)) {}
        pub fn set_name(&self, _name: &str) {}
    }

    /// Attaches a provider to the dialog's window: none here.
    pub fn attach(_hwnd: isize, _config: PickerUiaConfig, _on_cmd: impl Fn(PickerUiaCmd) + Send + 'static) -> Option<PickerUiaHandle> {
        None
    }
}

pub mod openwith {
    //! "Open with" from the desktop's application entries: the list for a file type, and starting one on it.

    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone)]
    pub struct App {
        pub name: String,
        pub id: String,
        pub icon_location: String,
        pub icon_index: i32,
        pub icon: Option<crate::ctxmenu::ShellIcon>,
    }

    /// The extension all the items share (".glb"), when they are files of one type.
    pub fn ext_for_items(items: &[PathBuf]) -> Option<String> {
        let mut ext: Option<String> = None;
        for p in items {
            let e = p.extension().map(|e| format!(".{}", e.to_string_lossy().to_ascii_lowercase()))?;
            match &ext {
                Some(known) if *known != e => return None,
                _ => ext = Some(e),
            }
        }
        ext
    }

    fn apps_for(ext: &str) -> Vec<App> {
        let mime = crate::thumbnails::mime_of(Path::new(&format!("x{ext}"))).unwrap_or("");
        crate::apps::handlers_for(mime)
            .into_iter()
            .map(|a| App { name: a.name, id: a.id, icon_location: String::new(), icon_index: 0, icon: None })
            .collect()
    }

    /// The applications the desktop offers for `ext` (".glb"), by name.
    pub fn handlers(ext: &str) -> Vec<App> {
        apps_for(ext)
    }

    /// Starts the application called `name` on each item.
    pub fn invoke(ext: &str, name: &str, items: &[PathBuf]) -> anyhow::Result<()> {
        let app = apps_for(ext).into_iter().find(|a| a.name == name).ok_or_else(|| anyhow::anyhow!("{name}: no such application"))?;
        let app = crate::apps::App { name: app.name, id: app.id };
        for item in items {
            crate::apps::launch_with(&app, item)?;
        }
        Ok(())
    }
}

pub mod thumb_disk {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use crate::thumbs::Bgra;

    #[derive(Clone, Debug, PartialEq, Eq, Hash)]
    pub struct Key;
    pub struct Store;

    pub fn configure(_dir: Option<PathBuf>, _enabled: bool, _limit_mb: u64) {}
    pub fn store() -> Option<Arc<Store>> { None }
    pub fn usage() -> Option<(u64, u64)> { None }
    pub fn clear_async(_dir: Option<PathBuf>) {}
    pub fn key_for(_path: &Path, _px: u32, _fit: u32, _kind: u8) -> Option<(Arc<Store>, Key)> { None }
    pub fn get_safe(_store: &Store, _key: &Key) -> Option<Bgra> { None }
    pub fn put_safe(_store: &Store, _key: &Key, _b: &Bgra) {}
}

pub mod embedded_thumb {
    use std::path::Path;
    use crate::thumbs::Bgra;
    pub fn set_enabled(_on: bool) {}
    pub fn handles(_path: &Path) -> bool { false }
    pub fn thumbnail(_path: &Path, _size: u32) -> Option<Bgra> { None }
}

pub mod tr {
    pub fn set_translator(_f: fn(&'static str) -> &'static str) {}
    pub fn tr(text: &'static str) -> &'static str { text }
}

pub mod wt_profiles {
    use crate::thumbs::Bgra;
    #[derive(Clone)]
    pub struct Profile {
        pub name: String,
        pub id: String,
        pub icon: Option<Bgra>,
    }
    pub fn profiles(_px: u32) -> Vec<Profile> { Vec::new() }
}

