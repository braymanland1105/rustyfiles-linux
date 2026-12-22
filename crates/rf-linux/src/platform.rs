//! Scaffolding implementations for the Linux platform layer.
//!
//! Only the minimum needed to compile `rf-app` and open a working window on
//! Linux lives here for now (`known`, `drives`, `listing`, `encoding`, `osver`,
//! `single_instance`, `handover`). Full freedesktop implementations (Trash,
//! UDisks2, inotify, `copy_file_range`, icon themes, `xdg-mime`) will replace
//! these stubs in follow-up PRs.
#![allow(dead_code, unused_variables)]

pub mod accent {
    use std::sync::atomic::{AtomicU32, Ordering};

    pub const DEFAULT_ACCENT: u32 = 0x0078D4;
    static OVERRIDE: AtomicU32 = AtomicU32::new(u32::MAX);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct AccentPalette {
        pub shades: [u32; 7],
    }

    impl AccentPalette {
        pub fn light2(&self) -> u32 { self.shades[1] }
        pub fn dark1(&self) -> u32 { self.shades[4] }
        pub fn base(&self) -> u32 { self.shades[3] }
    }

    pub fn parse_palette(raw: &[u8]) -> Option<AccentPalette> {
        if raw.len() < 28 { return None; }
        let mut shades = [0u32; 7];
        for (i, chunk) in raw.chunks_exact(4).take(7).enumerate() {
            shades[i] = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        }
        Some(AccentPalette { shades })
    }

    // The desktop's accent colour (issue 2): KDE's AccentColor, a pywal palette (the colour a riced Hyprland or Sway desktop is
    // drawn in), GNOME's accent-color. Files are read at once; GNOME's setting needs `gsettings`, asked on a thread of its own so the
    // first paint never waits for it (the next paint has it).
    static GNOME: std::sync::OnceLock<(Option<u32>, Option<bool>)> = std::sync::OnceLock::new();
    static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    fn home() -> std::path::PathBuf { std::env::var_os("HOME").map(Into::into).unwrap_or_default() }

    fn rgb_of(text: &str) -> Option<u32> {
        let p: Vec<u32> = text.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        (p.len() >= 3).then(|| (p[0].min(255) << 16) | (p[1].min(255) << 8) | p[2].min(255))
    }

    fn kde_value(section: &str, key: &str) -> Option<String> {
        kde_value_in(&std::fs::read_to_string(dirs::config_dir()?.join("kdeglobals")).ok()?, section, key)
    }

    /// A value of KDE's `kdeglobals` (an ini file).
    fn kde_value_in(text: &str, section: &str, key: &str) -> Option<String> {
        let mut inside = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                inside = line == format!("[{section}]");
            } else if inside {
                if let Some(v) = line.strip_prefix(key).and_then(|r| r.strip_prefix('=')) {
                    return Some(v.to_string());
                }
            }
        }
        None
    }

    fn pywal() -> Option<(u32, bool)> {
        pywal_in(&std::fs::read_to_string(home().join(".cache/wal/colors.json")).ok()?)
    }

    /// pywal's `colors.json`: its `color4` is the colour a pywal theme draws its accents in (bars, borders), and its background
    /// says dark or light.
    fn pywal_in(text: &str) -> Option<(u32, bool)> {
        let v: serde_json::Value = serde_json::from_str(text).ok()?;
        let accent = parse_hex(v["colors"]["color4"].as_str()?)?;
        let bg = parse_hex(v["special"]["background"].as_str()?)?;
        Some((accent, luminance(bg) < 0.5))
    }

    pub fn gnome_named(name: &str) -> Option<u32> {
        Some(match name.trim().trim_matches('\'') {
            "blue" => 0x3584E4,
            "teal" => 0x2190A4,
            "green" => 0x3A944A,
            "yellow" => 0xC88800,
            "orange" => 0xED5B00,
            "red" => 0xE62D42,
            "pink" => 0xD56199,
            "purple" => 0x9141AC,
            "slate" => 0x6F8396,
            _ => return None,
        })
    }

    fn gnome() -> (Option<u32>, Option<bool>) {
        if let Some(v) = GNOME.get() {
            return *v;
        }
        if !ASKED.swap(true, Ordering::Relaxed) {
            std::thread::spawn(|| {
                let ask = |key: &str| {
                    std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", key]).stderr(std::process::Stdio::null()).output().ok()
                        .filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                };
                let accent = ask("accent-color").and_then(|n| gnome_named(&n));
                let dark = ask("color-scheme").map(|s| s.contains("dark"));
                let _ = GNOME.set((accent, dark));
            });
        }
        (None, None)
    }

    fn luminance(c: u32) -> f32 {
        let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
        (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0
    }

    /// (accent, dark), read again at most every few seconds: the palette asks on every paint, and a changed wallpaper (pywal) or
    /// desktop setting is followed soon enough
    /// The desktop's colour as last read: (when, accent, dark, whether GNOME had answered).
    static LAST: parking_lot::Mutex<Option<(std::time::Instant, Option<u32>, bool, bool)>> = parking_lot::Mutex::new(None);

    /// Forgets the colour read last: the next look reads the desktop again (a new pywal palette was just written; without this
    /// it showed only once the 3 s were over).
    pub fn forget() { *LAST.lock() = None; }

    fn desktop() -> (Option<u32>, bool) {
        let mut last = LAST.lock();
        let gnome_now = GNOME.get().is_some();
        if let Some((at, a, d, had_gnome)) = *last {
            if at.elapsed() < std::time::Duration::from_secs(3) && had_gnome == gnome_now {
                return (a, d);
            }
        }
        let accent = kde_value("General", "AccentColor").and_then(|v| rgb_of(&v)).or_else(|| pywal().map(|p| p.0)).or_else(|| gnome().0);
        let dark = read_dark();
        *last = Some((std::time::Instant::now(), accent, dark, GNOME.get().is_some()));
        (accent, dark)
    }

    pub fn desktop_accent() -> Option<u32> { desktop().0 }

    fn mix(c: u32, with: u32, t: f32) -> u32 {
        let ch = |s: u32| -> u32 {
            let (a, b) = (((c >> s) & 255) as f32, ((with >> s) & 255) as f32);
            ((a + (b - a) * t).round() as u32).min(255) << s
        };
        ch(16) | ch(8) | ch(0)
    }

    pub fn system_palette() -> Option<AccentPalette> { Some(from_color(desktop_accent().unwrap_or(DEFAULT_ACCENT))) }

    pub fn set_override(color: Option<u32>) {
        OVERRIDE.store(color.unwrap_or(u32::MAX), Ordering::Relaxed);
    }

    pub fn override_color() -> Option<u32> {
        let v = OVERRIDE.load(Ordering::Relaxed);
        (v != u32::MAX).then_some(v)
    }

    pub fn palette() -> Option<AccentPalette> {
        Some(from_color(color()))
    }

    /// Windows' seven accent shades (light 3, 2, 1, the colour, dark 1, 2, 3), made from one colour.
    pub fn from_color(base: u32) -> AccentPalette {
        let w = 0xFFFFFF;
        AccentPalette { shades: [mix(base, w, 0.60), mix(base, w, 0.40), mix(base, w, 0.20), base, mix(base, 0, 0.20), mix(base, 0, 0.40), mix(base, 0, 0.60)] }
    }

    pub fn parse_hex(text: &str) -> Option<u32> {
        let s = text.trim().trim_start_matches('#');
        if s.len() != 6 { return None; }
        u32::from_str_radix(s, 16).ok()
    }

    pub fn to_hex(color: u32) -> String { format!("#{:06X}", color & 0x00FF_FFFF) }
    pub fn color() -> u32 { override_color().or_else(desktop_accent).unwrap_or(DEFAULT_ACCENT) }
    pub fn dark_from_value(light_theme: Option<u32>) -> bool { light_theme == Some(0) }
    /// KDE's window colour, a pywal background, GNOME's colour scheme, a GTK theme named dark; dark when nothing says.
    pub fn system_is_dark() -> bool { desktop().1 }
    fn read_dark() -> bool {
        if let Some(bg) = kde_value("Colors:Window", "BackgroundNormal").and_then(|v| rgb_of(&v)) {
            return luminance(bg) < 0.5;
        }
        if let Some((_, dark)) = pywal() {
            return dark;
        }
        if let Some(dark) = gnome().1 {
            return dark;
        }
        std::env::var("GTK_THEME").map_or(true, |t| t.to_ascii_lowercase().contains("dark"))
    }
    pub fn apps_use_dark() -> bool { system_is_dark() }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn kde_accent_and_window_colour_are_read() {
            let text = "[General]\nAccentColor=61,174,233\n\n[Colors:Window]\nBackgroundNormal=32,35,38\n";
            assert_eq!(kde_value_in(text, "General", "AccentColor").and_then(|v| rgb_of(&v)), Some(0x3DAEE9));
            let bg = kde_value_in(text, "Colors:Window", "BackgroundNormal").and_then(|v| rgb_of(&v)).unwrap();
            assert!(luminance(bg) < 0.5);
            assert_eq!(kde_value_in(text, "Colors:View", "BackgroundNormal"), None);
        }

        #[test]
        fn a_pywal_palette_gives_the_accent_and_dark() {
            let text = r##"{"special": {"background": "#0b0d10", "foreground": "#c2c2c3"}, "colors": {"color0": "#0b0d10", "color4": "#3D5E85"}}"##;
            assert_eq!(pywal_in(text), Some((0x3D5E85, true)));
            assert_eq!(pywal_in("{}"), None);
        }

        #[test]
        fn gnome_names_and_shades() {
            assert_eq!(gnome_named("'purple'"), Some(0x9141AC));
            assert_eq!(gnome_named("'nope'"), None);
            let p = from_color(0x3D5E85);
            assert_eq!(p.base(), 0x3D5E85);
            // lighter shades before the colour, darker after it
            assert!(luminance(p.light2()) > luminance(p.base()) && luminance(p.dark1()) < luminance(p.base()));
        }
    }
}

pub mod apppkg {
    use std::path::Path;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Msix, MsixBundle, Apk, Ipa, Nuget }

    #[derive(Debug, Clone, Default)]
    pub struct AppInfo {
        pub name: Option<String>,
        pub id: Option<String>,
        pub version: Option<String>,
        pub publisher: Option<String>,
        pub arch: Vec<String>,
        pub min_os: Option<String>,
        pub permissions: usize,
        pub description: Option<String>,
        pub icon_png: Option<Vec<u8>>,
    }

    pub fn icon(_bytes: &[u8], _max: u32) -> Option<crate::thumbs::Bgra> { None }
    pub fn kind_of(_path: &Path) -> Option<Kind> { None }
    pub fn info(_path: &Path) -> Option<(Kind, AppInfo)> { None }
}

pub mod apps {
    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct App {
        pub name: String,
        pub id: String,
    }

    impl App {
        pub fn parsing(&self) -> String { self.id.clone() }
    }

    #[derive(Debug, Clone)]
    pub enum Direct {
        Shortcut(PathBuf),
        Packaged(String),
        Nothing,
    }

    pub fn direct_way(_id: &str, _target: Option<PathBuf>, _args: Option<String>, _shortcut: Option<PathBuf>) -> Direct {
        Direct::Nothing
    }
    pub fn direct_way_of(_app: &App) -> Direct { Direct::Nothing }
    pub fn launch_directly_for_probe(_app: &App) -> anyhow::Result<()> { anyhow::bail!("not implemented on Linux yet") }

    /// The folders applications' `.desktop` entries are read from: the user's first, then the system's (XDG Base Directory).
    fn data_dirs() -> Vec<PathBuf> {
        let mut v = Vec::new();
        if let Some(d) = dirs::data_dir() {
            v.push(d);
        }
        let sys = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        v.extend(sys.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
        v
    }

    /// One application's `[Desktop Entry]`, as much of it as the app list and starting it need.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Entry {
        /// The `.desktop` file's name ("firefox.desktop"): the id the list gives and the app gives back.
        id: String,
        name: String,
        exec: String,
        icon: String,
        /// The types it says it opens (`MimeType=`), for the "Open with" chooser.
        mimes: Vec<String>,
    }

    /// The entry a `.desktop` file's text holds, when it is one to show: a program with a name and a command, neither hidden
    /// nor `NoDisplay`, and its `TryExec=` (when it has one) really installed.
    fn entry_of(id: &str, text: &str) -> Option<Entry> {
        let mut section = false;
        let (mut name, mut exec, mut icon, mut kind) = (String::new(), String::new(), String::new(), String::new());
        let (mut try_exec, mut hidden, mut no_display, mut mimes) = (None, false, false, Vec::new());
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                section = line == "[Desktop Entry]";
                continue;
            }
            if !section || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "Name" => name = v.to_string(),
                "Exec" => exec = v.to_string(),
                "Icon" => icon = v.to_string(),
                "TryExec" => try_exec = Some(v.to_string()),
                "Type" => kind = v.to_string(),
                "MimeType" => mimes = v.split(';').filter(|m| !m.is_empty()).map(str::to_string).collect(),
                "NoDisplay" => no_display = v.eq_ignore_ascii_case("true"),
                "Hidden" => hidden = v.eq_ignore_ascii_case("true"),
                _ => {}
            }
        }
        if kind != "Application" || hidden || no_display || name.is_empty() || exec.is_empty() {
            return None;
        }
        if let Some(t) = try_exec.filter(|t| !t.is_empty()) {
            let there = if t.contains('/') { Path::new(&t).is_file() } else { crate::on_path(&t) };
            if !there {
                return None;
            }
        }
        Some(Entry { id: id.to_string(), name, exec, icon, mimes })
    }

    /// The applications of these data folders, each `.desktop` id once (the first folder keeps one it shares with a later
    /// folder, as the XDG spec says), sorted by name.
    fn entries_in(dirs: &[PathBuf]) -> Vec<Entry> {
        let mut by_id: std::collections::BTreeMap<String, Entry> = std::collections::BTreeMap::new();
        for d in dirs {
            let Ok(rd) = std::fs::read_dir(d.join("applications")) else { continue };
            for e in rd.flatten() {
                let path = e.path();
                if path.extension().and_then(|x| x.to_str()) != Some("desktop") {
                    continue;
                }
                let Some(id) = path.file_name().and_then(|n| n.to_str()).map(str::to_string) else { continue };
                if by_id.contains_key(&id) {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                if let Some(entry) = entry_of(&id, &text) {
                    by_id.insert(id, entry);
                }
            }
        }
        let mut v: Vec<Entry> = by_id.into_values().collect();
        v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.cmp(&b.id)));
        v
    }

    /// The installed applications of the desktop: what "All apps" lists and what the default-app chooser offers.
    pub fn list() -> anyhow::Result<Vec<App>> {
        Ok(entries_in(&data_dirs()).into_iter().map(|e| App { name: e.name, id: e.id }).collect())
    }

    /// An `Exec=` line as a program and its arguments, with the field codes the spec gives: `%f %F %u %U` are the file (none
    /// here: the app list starts a program, not a file), `%i` the icon, `%c` the name, `%k` the desktop file, `%%` a percent.
    fn exec_argv(exec: &str, icon: &str, name: &str, desktop_file: &str) -> Option<Vec<String>> {
        exec_argv_for(exec, icon, name, desktop_file, None)
    }

    /// [`exec_argv`] with a file to fill `%f`/`%F`/`%u`/`%U` with (one file, so a list code is one argument).
    fn exec_argv_for(exec: &str, icon: &str, name: &str, desktop_file: &str, file: Option<&str>) -> Option<Vec<String>> {
        let mut out = Vec::new();
        for w in crate::thumbnails::split_args(exec) {
            // A field code may stand inside an argument ("--title=%c"), so each argument is rebuilt with its
            // codes expanded, and one left empty is dropped (issue 1362, the Desktop Entry spec).
            let mut word = String::new();
            let mut chars = w.chars();
            while let Some(c) = chars.next() {
                if c != '%' {
                    word.push(c);
                    continue;
                }
                match chars.next() {
                    // the file, when one is opened; the app list starts a program, not a file
                    Some('f' | 'F' | 'u' | 'U') => {
                        if let Some(f) = file {
                            word.push_str(f);
                        }
                    }
                    // %i stands for two arguments, so it is only expanded where it is the whole one
                    Some('i') if w == "%i" => {
                        if !icon.is_empty() {
                            out.push("--icon".into());
                            out.push(icon.into());
                        }
                    }
                    Some('c') => word.push_str(name),
                    Some('k') => word.push_str(desktop_file),
                    Some('%') => word.push('%'),
                    // deprecated by the spec: removed
                    Some('d' | 'D' | 'n' | 'N' | 'v' | 'm') => {}
                    // an unknown code stays as it was typed
                    Some(other) => {
                        word.push('%');
                        word.push(other);
                    }
                    None => word.push('%'),
                }
            }
            if !word.is_empty() {
                out.push(word);
            }
        }
        (!out.is_empty()).then_some(out)
    }

    /// Starts `argv` and leaves it running on its own: without a terminal, and reaped on a thread of its own so it is no
    /// zombie of this window.
    fn spawn(argv: &[String]) -> anyhow::Result<()> {
        let mut child = std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| anyhow::anyhow!("{}: {e}", argv[0]))?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    /// Starts one application of the list.
    pub fn launch(app: &App) -> anyhow::Result<()> {
        let dirs = data_dirs();
        let entry = entries_in(&dirs).into_iter().find(|e| e.id == app.id).ok_or_else(|| anyhow::anyhow!("{}: no application entry", app.id))?;
        let file = dirs.iter().map(|d| d.join("applications").join(&entry.id)).find(|p| p.is_file()).unwrap_or_default();
        let argv = exec_argv(&entry.exec, &entry.icon, &entry.name, &file.to_string_lossy())
            .ok_or_else(|| anyhow::anyhow!("{}: empty Exec=", entry.id))?;
        spawn(&argv)
    }

    /// The applications whose entry says it opens `mime` (its `MimeType=` list), for "Open with".
    pub fn handlers_for(mime: &str) -> Vec<App> {
        entries_in(&data_dirs())
            .into_iter()
            .filter(|e| e.mimes.iter().any(|m| m == mime))
            .map(|e| App { name: e.name, id: e.id })
            .collect()
    }

    /// Starts `app` on `path`: the file fills the entry's `%f`/`%F`/`%u`/`%U`.
    pub fn launch_with(app: &App, path: &Path) -> anyhow::Result<()> {
        let dirs = data_dirs();
        let entry = entries_in(&dirs).into_iter().find(|e| e.id == app.id).ok_or_else(|| anyhow::anyhow!("{}: no application entry", app.id))?;
        let file = dirs.iter().map(|d| d.join("applications").join(&entry.id)).find(|p| p.is_file()).unwrap_or_default();
        let file_arg = path.to_string_lossy();
        let argv = exec_argv_for(&entry.exec, &entry.icon, &entry.name, &file.to_string_lossy(), Some(&file_arg))
            .ok_or_else(|| anyhow::anyhow!("{}: empty Exec=", entry.id))?;
        spawn(&argv)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn scratch(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-apps-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        fn desktop(name: &str, exec: &str) -> String {
            format!("[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\n")
        }

        /// The list the app asks for is the desktop's own applications (the public call, over XDG's folders).
        #[test]
        fn the_installed_applications_are_listed() {
            let d = scratch("xdg");
            let apps = d.join("applications");
            std::fs::create_dir_all(&apps).unwrap();
            std::fs::write(apps.join("firefox.desktop"), desktop("Firefox", "/usr/bin/firefox %u")).unwrap();
            std::fs::write(apps.join("hidden.desktop"), "[Desktop Entry]\nType=Application\nName=Hidden\nExec=x\nNoDisplay=true\n").unwrap();
            // SAFETY: this test alone sets these two variables, and it puts them back before it ends
            unsafe {
                std::env::set_var("XDG_DATA_HOME", &d);
                std::env::set_var("XDG_DATA_DIRS", d.join("system"));
            }
            let got = list();
            unsafe {
                std::env::remove_var("XDG_DATA_HOME");
                std::env::remove_var("XDG_DATA_DIRS");
            }
            let names: Vec<String> = got.unwrap().into_iter().map(|a| a.name).collect();
            assert_eq!(names, ["Firefox"]);
            let _ = std::fs::remove_dir_all(&d);
        }

        /// The list is read from the data folders: the user's entry wins over the system's of the same id, hidden and
        /// non-program entries are not apps, and the list is by name.
        #[test]
        fn the_application_list_is_read_once_per_id_and_sorted() {
            let d = scratch("list");
            let (user, system) = (d.join("user").join("applications"), d.join("system").join("applications"));
            std::fs::create_dir_all(&user).unwrap();
            std::fs::create_dir_all(&system).unwrap();
            std::fs::write(user.join("firefox.desktop"), desktop("Firefox", "/usr/bin/firefox %u")).unwrap();
            std::fs::write(system.join("firefox.desktop"), desktop("Firefox (system)", "/usr/bin/firefox")).unwrap();
            std::fs::write(system.join("gimp.desktop"), desktop("GIMP", "gimp %U")).unwrap();
            std::fs::write(system.join("hidden.desktop"), "[Desktop Entry]\nType=Application\nName=Hidden\nExec=x\nNoDisplay=true\n").unwrap();
            std::fs::write(system.join("gone.desktop"), "[Desktop Entry]\nType=Application\nName=Gone\nExec=x\nHidden=true\n").unwrap();
            std::fs::write(system.join("link.desktop"), "[Desktop Entry]\nType=Link\nName=A link\nURL=https://example.com\n").unwrap();
            std::fs::write(system.join("nothere.desktop"), "[Desktop Entry]\nType=Application\nName=Not here\nExec=x\nTryExec=/nonexistent/program\n").unwrap();
            std::fs::write(system.join("notes.txt"), "not a desktop entry").unwrap();
            let got: Vec<String> = entries_in(&[d.join("user"), d.join("system")]).into_iter().map(|e| e.name).collect();
            assert_eq!(got, ["Firefox", "GIMP"]);
            let _ = std::fs::remove_dir_all(&d);
        }

        /// `Exec=` becomes the program and its arguments; the field codes that stand for a file go (no file is opened), and
        /// the others are filled in.
        #[test]
        fn an_exec_line_becomes_the_program_and_its_arguments() {
            let argv = |exec, icon, name, file| exec_argv(exec, icon, name, file).unwrap();
            assert_eq!(argv("/usr/bin/firefox --new-window %u", "firefox", "Firefox", "/x/f.desktop"), ["/usr/bin/firefox", "--new-window"]);
            assert_eq!(argv("gimp %i %c %k %%", "gimp", "GIMP", "/x/g.desktop"), ["gimp", "--icon", "gimp", "GIMP", "/x/g.desktop", "%"]);
            // an empty icon gets no --icon with an empty argument
            assert_eq!(argv("app %i", "", "App", ""), ["app"]);
            assert_eq!(exec_argv("%f", "", "", ""), None, "nothing to start");
        }

        /// The Desktop Entry spec expands a field code wherever it stands in an argument ("--title=%c"), and
        /// the deprecated ones (%d %D %n %N %v %m) are removed. %i stands for two arguments, so it is only
        /// expanded where it is the whole one.
        #[test]
        fn field_codes_inside_an_argument_are_expanded() {
            let argv = |exec, icon, name, file| exec_argv(exec, icon, name, file).unwrap();
            assert_eq!(
                argv("app --title=%c --icon=%k %d", "appicon", "My App", "/x/a.desktop"),
                ["app", "--title=My App", "--icon=/x/a.desktop"]
            );
            assert_eq!(argv("app %%f", "", "", ""), ["app", "%f"], "%% is a percent, not a code");
            assert_eq!(argv("app --icon=%i", "appicon", "", ""), ["app", "--icon=%i"], "a two-argument code only whole");
        }

        /// A program of the list really starts, detached, with the arguments its entry asks for.
        #[test]
        fn an_application_starts_from_its_entry() {
            let d = scratch("launch");
            let apps = d.join("applications");
            std::fs::create_dir_all(&apps).unwrap();
            let mark = d.join("started");
            std::fs::write(apps.join("probe.desktop"), desktop("Probe", &format!("/bin/sh -c \"echo hi > {}\" %U", mark.display()))).unwrap();
            let entry = entries_in(&[d.clone()]).into_iter().find(|e| e.id == "probe.desktop").unwrap();
            let argv = exec_argv(&entry.exec, &entry.icon, &entry.name, "").unwrap();
            spawn(&argv).unwrap();
            for _ in 0..100 {
                if mark.exists() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            assert_eq!(std::fs::read_to_string(&mark).unwrap(), "hi\n");
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}


pub mod clipboard {
    //! The clipboard through the desktop's own tools, shared with every other program: `wl-copy`/`wl-paste` on
    //! Wayland, `xclip` (or `xsel` for text) on X11. No crate for it: a program that owns the selection has to stay
    //! running anyway, and these tools already do that.
    //!
    //! Copied files go in GNOME's `x-special/gnome-copied-files` form (the action, then one URI per line), which
    //! Nautilus, Thunar, Nemo, PCManFM and Dolphin read. A `text/uri-list` another program left is read as a plain
    //! copy.

    use std::io::Write;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::sync::atomic::{AtomicU32, Ordering};

    use crate::fileops::Transfer;

    pub enum Content {
        Png(Vec<u8>),
        Rgba { w: u32, h: u32, rgba: Vec<u8> },
        Text(String),
    }

    #[derive(Default)]
    struct Internal {
        files: Option<(Vec<PathBuf>, Transfer)>,
        text: Option<String>,
        png: Option<Vec<u8>>,
    }

    fn internal() -> &'static parking_lot::Mutex<Internal> {
        static INNER: std::sync::OnceLock<parking_lot::Mutex<Internal>> = std::sync::OnceLock::new();
        INNER.get_or_init(|| parking_lot::Mutex::new(Internal::default()))
    }

    fn internal_set_files(state: &mut Internal, paths: &[PathBuf], kind: Transfer) {
        state.files = Some((paths.to_vec(), kind));
        state.text = None;
        state.png = None;
    }

    fn internal_get_files(state: &Internal) -> Option<(Vec<PathBuf>, Transfer)> {
        state.files.clone()
    }

    /// Our own changes, so that a cut mark or a paste button can tell the clipboard changed since it looked (the
    /// desktop tools give no sequence number to read).
    static SEQUENCE: AtomicU32 = AtomicU32::new(1);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Tool {
        Wl,
        Xclip,
        Xsel,
    }

    /// The tool that speaks this session's clipboard, if any is installed.
    fn tool() -> Option<Tool> {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
        let x11 = std::env::var_os("DISPLAY").is_some();
        if wayland && crate::on_path("wl-copy") && crate::on_path("wl-paste") {
            return Some(Tool::Wl);
        }
        if x11 && crate::on_path("xclip") {
            return Some(Tool::Xclip);
        }
        if x11 && crate::on_path("xsel") {
            return Some(Tool::Xsel);
        }
        None
    }

    fn no_tool() -> anyhow::Error {
        anyhow::anyhow!("no clipboard tool found (install wl-clipboard on Wayland, xclip on X11)")
    }

    fn write(kind: &str, bytes: &[u8]) -> anyhow::Result<()> {
        let tool = tool().ok_or_else(no_tool)?;
        let mut cmd = match tool {
            Tool::Wl => {
                let mut c = Command::new("wl-copy");
                c.args(["--type", kind]);
                c
            }
            Tool::Xclip => {
                let mut c = Command::new("xclip");
                c.args(["-selection", "clipboard", "-t", kind, "-i"]);
                c
            }
            Tool::Xsel => {
                let mut c = Command::new("xsel");
                c.args(["--clipboard", "--input"]);
                c
            }
        };
        let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        if let Some(mut input) = child.stdin.take() {
            input.write_all(bytes)?;
        }
        // wl-copy and xclip go to the background to own the selection; one that stays is waited for here
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        SEQUENCE.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn read(kind: &str) -> Option<Vec<u8>> {
        let tool = tool()?;
        let out = match tool {
            Tool::Wl => Command::new("wl-paste").args(["--no-newline", "--type", kind]).output(),
            Tool::Xclip => Command::new("xclip").args(["-selection", "clipboard", "-t", kind, "-o"]).output(),
            Tool::Xsel => Command::new("xsel").args(["--clipboard", "--output"]).output(),
        }
        .ok()?;
        (out.status.success() && !out.stdout.is_empty()).then_some(out.stdout)
    }

    /// The types the clipboard's owner offers now.
    fn targets() -> Vec<String> {
        let Some(tool) = tool() else { return Vec::new() };
        let out = match tool {
            Tool::Wl => Command::new("wl-paste").arg("--list-types").output(),
            Tool::Xclip => Command::new("xclip").args(["-selection", "clipboard", "-t", "TARGETS", "-o"]).output(),
            Tool::Xsel => return Vec::new(),
        };
        let Ok(out) = out else { return Vec::new() };
        if !out.status.success() {
            return Vec::new();
        }
        String::from_utf8_lossy(&out.stdout).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
    }

    fn read_text() -> Option<String> {
        let offered = targets();
        let kinds = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING"];
        let kind = kinds.iter().find(|k| offered.is_empty() || offered.iter().any(|o| o == *k))?;
        let raw = read(kind)?;
        Some(String::from_utf8_lossy(&raw).into_owned())
    }

    pub fn clear(_owner: isize) -> anyhow::Result<()> {
        *internal().lock() = Internal::default();
        match tool() {
            Some(Tool::Wl) => {
                let _ = Command::new("wl-copy").arg("--clear").status();
            }
            Some(_) => {
                let _ = write("text/plain;charset=utf-8", b"");
            }
            None => {}
        }
        SEQUENCE.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    pub fn sequence() -> u32 {
        SEQUENCE.load(Ordering::Relaxed)
    }

    pub fn set_files(_owner: isize, paths: &[PathBuf], kind: Transfer) -> anyhow::Result<()> {
        if paths.is_empty() {
            return clear(_owner);
        }
        if tool().is_none() {
            // No wl-clipboard/xclip on the system: keep an in-app clipboard so Ctrl+C/X and
            // Ctrl+V still work inside RustyFiles.
            internal_set_files(&mut internal().lock(), paths, kind);
            SEQUENCE.fetch_add(1, Ordering::Relaxed);
            return Ok(());
        }
        let action = if kind == Transfer::Move { "cut" } else { "copy" };
        let mut text = format!("{action}\n");
        for p in paths {
            text.push_str(&crate::thumbnails::uri_of(p));
            text.push('\n');
        }
        write("x-special/gnome-copied-files", text.as_bytes())
    }

    pub fn has_files() -> bool {
        get_files(0).ok().flatten().is_some()
    }

    pub fn can_paste() -> bool {
        has_files()
    }

    pub fn get_files(_owner: isize) -> anyhow::Result<Option<(Vec<PathBuf>, Transfer)>> {
        let had_tool = tool().is_some();
        if had_tool {
            if let Some(raw) = read("x-special/gnome-copied-files")
                && let Some(got) = parse_gnome(&String::from_utf8_lossy(&raw))
            {
                return Ok(Some(got));
            }
            if let Some(raw) = read("text/uri-list") {
                let paths = parse_uri_list(&String::from_utf8_lossy(&raw));
                if !paths.is_empty() {
                    return Ok(Some((paths, Transfer::Copy)));
                }
            }
            return Ok(None);
        }
        Ok(internal_get_files(&internal().lock()))
    }

    pub fn get_content(_owner: isize) -> anyhow::Result<Option<Content>> {
        if tool().is_none() {
            let state = internal().lock();
            if let Some(png) = &state.png {
                return Ok(Some(Content::Png(png.clone())));
            }
            return Ok(state.text.as_ref().map(|t| Content::Text(t.clone())));
        }
        let offered = targets();
        if offered.iter().any(|t| t == "image/png")
            && let Some(raw) = read("image/png")
        {
            return Ok(Some(Content::Png(raw)));
        }
        Ok(read_text().map(Content::Text))
    }

    pub fn set_image(_owner: isize, w: u32, h: u32, rgba: &[u8], png: &[u8]) -> anyhow::Result<()> {
        let bytes = if png.is_empty() { encode_png(w, h, rgba)? } else { png.to_vec() };
        if tool().is_none() {
            let mut state = internal().lock();
            *state = Internal { png: Some(bytes), ..Default::default() };
            SEQUENCE.fetch_add(1, Ordering::Relaxed);
            return Ok(());
        }
        write("image/png", &bytes)
    }

    fn encode_png(w: u32, h: u32, rgba: &[u8]) -> anyhow::Result<Vec<u8>> {
        let mut out = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut out, w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut writer = enc.write_header()?;
            writer.write_image_data(rgba)?;
            writer.finish()?;
        }
        Ok(out)
    }

    /// GNOME's copied-files text: the action on the first line, then one URI per line.
    fn parse_gnome(text: &str) -> Option<(Vec<PathBuf>, Transfer)> {
        let mut lines = text.lines();
        let kind = match lines.next()?.trim() {
            "cut" => Transfer::Move,
            "copy" => Transfer::Copy,
            _ => return None,
        };
        let paths: Vec<PathBuf> = lines.filter_map(uri_to_path).collect();
        (!paths.is_empty()).then_some((paths, kind))
    }

    /// An RFC 2483 uri-list: comments (`#`) and blank lines are not files.
    fn parse_uri_list(text: &str) -> Vec<PathBuf> {
        text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).filter_map(uri_to_path).collect()
    }

    /// A `file://` URI as the path it names: escapes decoded as bytes, so a name that is not UTF-8 survives.
    fn uri_to_path(uri: &str) -> Option<PathBuf> {
        let rest = uri.strip_prefix("file://")?;
        // file://host/path: the host is only ours when it is empty or "localhost"
        let path = match rest.strip_prefix("localhost") {
            Some(p) => p,
            None if rest.starts_with('/') => rest,
            None => return None,
        };
        use std::os::unix::ffi::OsStringExt;
        let bytes = path.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'%' && i + 2 < bytes.len()
                && let (Some(hi), Some(lo)) = (hex(bytes[i + 1]), hex(bytes[i + 2]))
            {
                out.push(hi << 4 | lo);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        }
        Some(PathBuf::from(std::ffi::OsString::from_vec(out)))
    }

    fn hex(b: u8) -> Option<u8> {
        (b as char).to_digit(16).map(|d| d as u8)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_copied_file_list_keeps_its_action_and_uris() {
            let text = "cut\nfile:///home/ada/a.txt\nfile:///home/ada/My%20Folder/b%C3%BCy%C3%BCk\n";
            let (paths, kind) = parse_gnome(text).unwrap();
            assert_eq!(kind, Transfer::Move);
            assert_eq!(paths, [PathBuf::from("/home/ada/a.txt"), PathBuf::from("/home/ada/My Folder/büyük")]);
            assert_eq!(parse_gnome("nonsense\nfile:///x"), None);
            assert_eq!(parse_gnome("copy\n"), None, "no files: nothing to paste");
        }

        #[test]
        fn a_uri_list_leaves_comments_and_blank_lines_out() {
            assert_eq!(
                parse_uri_list("# copied\r\nfile:///x/a\r\n\r\nfile://localhost/y/b\r\n"),
                [PathBuf::from("/x/a"), PathBuf::from("/y/b")]
            );
            assert!(parse_uri_list("file://otherhost/x").is_empty(), "another machine's path is not ours");
        }

        #[test]
        fn the_in_app_clipboard_keeps_files_and_their_cut_or_copy_action() {
            if tool().is_some() {
                return;
            }
            let files = vec![PathBuf::from("/tmp/rf-clip-a.txt"), PathBuf::from("/tmp/rf-clip-b.txt")];
            let before = sequence();
            set_files(0, &files, Transfer::Move).unwrap();
            assert!(has_files() && can_paste());
            let (got, kind) = get_files(0).unwrap().unwrap();
            assert_eq!(got, files);
            assert_eq!(kind, Transfer::Move);
            assert!(sequence() > before);
            clear(0).unwrap();
            assert!(get_files(0).unwrap().is_none());
            assert!(!can_paste());
        }
    }
}

pub mod complete {
    use std::path::PathBuf;

    /// Folder completions for `input`: the folders whose name starts with what was typed after
    /// the last separator, in any case, sorted the way the file list sorts names and at most
    /// `limit` of them. `~` at the start is the user's folder; hidden folders are left out unless
    /// `include_hidden`, or the typed name itself starts with a dot. Only folders, and only for an
    /// absolute place (what `completable` takes).
    pub fn complete_dirs(input: &str, limit: usize, include_hidden: bool) -> Vec<PathBuf> {
        if limit == 0 {
            return Vec::new();
        }
        let input = input.trim().trim_matches('"');
        let home = std::env::var("HOME").unwrap_or_default();
        let input = expand_home(input, &home);
        let Some(cut) = input.rfind('/') else { return Vec::new() };
        let (dir, prefix) = (&input[..=cut], input[cut + 1..].to_lowercase());
        if !dir.starts_with('/') {
            return Vec::new();
        }
        let mut out = Vec::new();
        let Ok(entries) = std::fs::read_dir(dir) else { return out };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            // A typed dot asks for the hidden ones (issue 2909): the rest stay out unless asked for.
            if !include_hidden && name.starts_with('.') && !prefix.starts_with('.') {
                continue;
            }
            if !name.to_lowercase().starts_with(&prefix) {
                continue;
            }
            // (a link to a folder counts, as it does in the file list)
            let path = PathBuf::from(dir).join(entry.file_name());
            if !path.is_dir() {
                continue;
            }
            out.push(path);
        }
        out.sort_by(|a, b| {
            rf_core::sort::natural_cmp(&a.file_name().unwrap_or_default().to_string_lossy(), &b.file_name().unwrap_or_default().to_string_lossy())
        });
        out.truncate(limit);
        out
    }

    /// `~` and `~/...` with the user's folder, as a shell and the address bar read them; any other
    /// text (another user's `~name`, a path) is kept as it is.
    fn expand_home(input: &str, home: &str) -> String {
        let home = home.trim_end_matches('/');
        if home.is_empty() {
            return input.to_string();
        }
        match input.strip_prefix('~') {
            Some("") => home.to_string(),
            Some(rest) if rest.starts_with('/') => format!("{home}{rest}"),
            _ => input.to_string(),
        }
    }
    pub fn completable(p: &str) -> bool { p.starts_with('/') || p.starts_with('~') }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn scratch(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-complete-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        #[test]
        fn typed_paths_complete_to_their_folders() {
            let base = scratch("dirs");
            for dir in ["Alpha", "alphabet", "Beta", ".hidden"] {
                std::fs::create_dir_all(base.join(dir)).unwrap();
            }
            std::fs::write(base.join("Alpha.txt"), b"x").unwrap();

            let names = |input: &str, limit: usize, hidden: bool| -> Vec<String> {
                complete_dirs(input, limit, hidden).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
            };
            assert_eq!(names(&format!("{}/Al", base.display()), 10, false), ["Alpha", "alphabet"], "prefix in any case, files left out");
            assert_eq!(names(&format!("{}/", base.display()), 10, false), ["Alpha", "alphabet", "Beta"], "hidden folders only when asked");
            assert!(names(&format!("{}/", base.display()), 10, true).contains(&".hidden".to_string()));
            assert_eq!(names(&format!("{}/", base.display()), 2, true).len(), 2, "the limit is kept");
            std::os::unix::fs::symlink(base.join("Alpha"), base.join("link")).unwrap();
            assert!(names(&format!("{}/li", base.display()), 10, false).contains(&"link".to_string()), "a link to a folder completes too");
            assert!(complete_dirs("relative/Al", 5, false).is_empty());
            assert!(complete_dirs(&format!("{}/missing/", base.display()), 5, false).is_empty());
            assert!(complete_dirs(&format!("{}/Al", base.display()), 0, false).is_empty(), "no limit, nothing");
            std::fs::remove_dir_all(&base).unwrap();
        }

        /// Issue 2909: a typed dot means the hidden folders are what is asked for. With
        /// hidden items off the rest stay out, but ".con" completes ".config".
        #[test]
        fn a_typed_dot_completes_hidden_folders() {
            let base = scratch("hidden-prefix");
            std::fs::create_dir_all(base.join(".config")).unwrap();
            std::fs::create_dir_all(base.join("config")).unwrap();
            let names = |input: &str| -> Vec<String> {
                complete_dirs(input, 10, false).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
            };
            assert_eq!(names(&format!("{}/.con", base.display())), [".config"], "the dot asks for the hidden one");
            assert_eq!(names(&format!("{}/con", base.display())), ["config"], "without it hidden folders stay out");
            std::fs::remove_dir_all(&base).unwrap();
        }

        #[test]
        fn a_tilde_is_the_home_folder() {
            assert_eq!(expand_home("~/Pictures", "/home/ada"), "/home/ada/Pictures");
            assert_eq!(expand_home("~", "/home/ada"), "/home/ada");
            assert_eq!(expand_home("~", "/home/ada/"), "/home/ada");
            assert_eq!(expand_home("/tmp/x", "/home/ada"), "/tmp/x");
            assert_eq!(expand_home("~other/x", "/home/ada"), "~other/x");
            assert_eq!(expand_home("~/x", ""), "~/x", "no home known: as typed");
        }
    }
}

pub mod datefmt {
    use chrono::{DateTime, Local};

    pub fn short_date_time(dt: &DateTime<Local>) -> Option<String> {
        Some(dt.format("%Y-%m-%d %H:%M").to_string())
    }
    pub fn short_date(dt: &DateTime<Local>) -> Option<String> {
        Some(dt.format("%Y-%m-%d").to_string())
    }
}

pub mod design {
    use std::path::Path;

    pub const EXTENSIONS: &[&str] = &[
        "cdr", "cdrt", "ai", "eps", "epsf", "fig", "kra", "ora", "sketch", "xd", "xmind", "pdn", "pip", "pix", "procreate",
    ];
    pub fn is_design_ext(ext: &str) -> bool {
        EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext))
    }
    pub fn sniff(_ext: &str, _head: &[u8]) -> bool { false }
    pub fn preview(_path: &Path) -> Option<image::RgbaImage> { None }
}

pub mod dialogs {
    use std::path::{Path, PathBuf};

    pub enum Pick<'a> {
        Folder,
        File { filters: &'a [(&'a str, &'a str)] },
        Save { filters: &'a [(&'a str, &'a str)], default_name: &'a str },
    }

    /// The desktop's own chooser: zenity (GTK) or, on KDE, kdialog. Issue 2: as a stub every "Choose a folder" (Ferry's folder
    /// for received files among them) did nothing on Linux. None when cancelled or when neither program is there.
    pub fn pick(_owner: isize, title: &str, kind: Pick<'_>) -> Option<PathBuf> {
        let out = if crate::on_path("zenity") {
            let mut c = std::process::Command::new("zenity");
            c.args(["--file-selection", &format!("--title={title}")]);
            match &kind {
                Pick::Folder => {
                    c.arg("--directory");
                }
                Pick::File { filters } => {
                    c.args(zenity_filters(filters));
                }
                Pick::Save { filters, default_name } => {
                    c.args(["--save", "--confirm-overwrite", &format!("--filename={default_name}")]).args(zenity_filters(filters));
                }
            }
            c.output().ok()?
        } else if crate::on_path("kdialog") {
            let mut c = std::process::Command::new("kdialog");
            c.args(["--title", title]);
            match &kind {
                Pick::Folder => c.args(["--getexistingdirectory", "."]),
                Pick::File { .. } => c.args(["--getopenfilename", "."]),
                Pick::Save { default_name, .. } => c.args(["--getsavefilename", default_name]),
            };
            c.output().ok()?
        } else {
            log::warn!("pick: neither zenity nor kdialog is installed");
            return None;
        };
        let path = String::from_utf8_lossy(&out.stdout).trim_end_matches(['\r', '\n']).to_string();
        (out.status.success() && !path.is_empty()).then(|| PathBuf::from(path))
    }
    /// Windows' filters ("Pictures", "*.png;*.jpg") as zenity's ("--file-filter=Pictures | *.png *.jpg").
    fn zenity_filters(filters: &[(&str, &str)]) -> Vec<String> {
        filters.iter().map(|(name, pattern)| format!("--file-filter={name} | {}", pattern.replace(';', " "))).collect()
    }
    #[cfg(test)]
    #[test]
    fn filters_are_written_the_zenity_way() {
        assert_eq!(zenity_filters(&[("Pictures", "*.png;*.jpg")]), vec!["--file-filter=Pictures | *.png *.jpg".to_string()]);
    }
    pub fn starts_with_windows() -> bool { false }
    pub fn starts_with_windows_as(_name: &str) -> bool { false }
    pub fn set_start_with_windows(_exe: &Path, _on: bool) -> anyhow::Result<()> { Ok(()) }
    pub fn set_sign_in_task(_exe: &Path, _on: bool) -> std::io::Result<()> { Ok(()) }
    pub fn set_start_with_windows_as(_name: &str, _exe: &Path, _args: &[&str], _on: bool) -> anyhow::Result<()> { Ok(()) }
}

pub mod diskusage {
    //! Disk usage: where the space under a folder goes.
    //!
    //! The folder is walked (links are neither counted nor entered, as the folder sizes do it)
    //! and kept as entries with their parent. Ids are given as a folder is listed, so a parent
    //! is always before its children and one backwards pass adds every entry to its parent: a
    //! folder's size is its whole subtree, without recursion.

    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Metric {
        #[default]
        Logical,
        OnDisk,
    }

    #[derive(Default)]
    pub struct Progress {
        pub entries: AtomicU64,
        pub bytes: AtomicU64,
    }

    #[derive(Clone)]
    struct Node {
        name: String,
        parent: Option<u32>,
        size: u64,
        allocated: u64,
        is_dir: bool,
        children: Vec<u32>,
        /// Files below this entry (a file counts itself).
        files: u32,
    }

    /// The finished tree. Id 0 is the folder that was walked.
    #[derive(Clone)]
    pub struct DiskTree {
        root: PathBuf,
        nodes: Vec<Node>,
        skipped: u32,
        cancelled: bool,
    }

    impl DiskTree {
        /// Walks `root` (blocking; `cancel` stops it early and the tree keeps what was found so
        /// far, see [`DiskTree::cancelled`]). `progress` is updated as entries are found.
        pub fn build(root: &Path, cancel: &AtomicBool, progress: &Progress) -> DiskTree {
            let root_name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| root.display().to_string());
            let mut t = DiskTree {
                root: root.to_path_buf(),
                nodes: vec![Node { name: root_name, parent: None, size: 0, allocated: 0, is_dir: true, children: Vec::new(), files: 0 }],
                skipped: 0,
                cancelled: false,
            };
            let mut stack: Vec<(u32, PathBuf)> = vec![(0, root.to_path_buf())];
            while let Some((id, dir)) = stack.pop() {
                if cancel.load(Ordering::Relaxed) {
                    t.cancelled = true;
                    break;
                }
                let Ok(rd) = std::fs::read_dir(&dir) else {
                    t.skipped += 1;
                    continue;
                };
                let mut entries: Vec<(String, PathBuf, bool, u64, u64)> = Vec::new();
                for e in rd.flatten() {
                    let Ok(ft) = e.file_type() else { continue };
                    // a link is not entered (it can lead anywhere, even back up) nor counted
                    if ft.is_symlink() {
                        continue;
                    }
                    let Ok(md) = e.metadata() else { continue };
                    use std::os::unix::fs::MetadataExt as _;
                    let size = if ft.is_dir() { 0 } else { md.len() };
                    entries.push((e.file_name().to_string_lossy().into_owned(), e.path(), ft.is_dir(), size, md.blocks().saturating_mul(512)));
                }
                // a stable order, so the same folder gives the same ids every time
                entries.sort_by(|a, b| a.0.cmp(&b.0));
                for (name, path, is_dir, size, allocated) in entries {
                    let child = t.nodes.len() as u32;
                    t.nodes.push(Node { name, parent: Some(id), size, allocated, is_dir, children: Vec::new(), files: u32::from(!is_dir) });
                    t.nodes[id as usize].children.push(child);
                    if is_dir {
                        stack.push((child, path));
                    }
                }
                progress.entries.store(t.nodes.len() as u64 - 1, Ordering::Relaxed);
                progress.bytes.store(t.nodes.iter().map(|n| n.size).sum(), Ordering::Relaxed);
            }
            // a parent is always before its children: one backwards pass adds each to its parent
            for i in (1..t.nodes.len()).rev() {
                let (size, alloc, files) = (t.nodes[i].size, t.nodes[i].allocated, t.nodes[i].files);
                if let Some(p) = t.nodes[i].parent {
                    let p = &mut t.nodes[p as usize];
                    p.size = p.size.saturating_add(size);
                    p.allocated = p.allocated.saturating_add(alloc);
                    p.files = p.files.saturating_add(files);
                }
            }
            t
        }

        pub fn root_path(&self) -> &Path { &self.root }
        /// Entries, the root included.
        pub fn len(&self) -> usize { self.nodes.len() }
        pub fn is_empty(&self) -> bool { self.nodes.len() <= 1 }
        /// The walk was stopped before it finished.
        pub fn cancelled(&self) -> bool { self.cancelled }
        /// Folders that could not be read.
        pub fn skipped(&self) -> u32 { self.skipped }
        /// Bytes held (the entries and their names).
        pub fn memory(&self) -> usize {
            self.nodes.capacity() * std::mem::size_of::<Node>() + self.nodes.iter().map(|n| n.name.capacity() + n.children.capacity() * 4).sum::<usize>()
        }
        pub fn name(&self, i: u32) -> &str { self.nodes.get(i as usize).map_or("", |n| n.name.as_str()) }
        pub fn is_dir(&self, i: u32) -> bool { self.nodes.get(i as usize).is_some_and(|n| n.is_dir) }
        pub fn parent(&self, i: u32) -> Option<u32> { self.nodes.get(i as usize).and_then(|n| n.parent) }
        /// What this entry and everything below it holds.
        pub fn size(&self, i: u32) -> u64 { self.nodes.get(i as usize).map_or(0, |n| n.size) }
        /// What it takes on the disk, in whole blocks.
        pub fn allocated(&self, i: u32) -> u64 { self.nodes.get(i as usize).map_or(0, |n| n.allocated) }
        pub fn weight(&self, i: u32, m: Metric) -> u64 {
            match m {
                Metric::Logical => self.size(i),
                Metric::OnDisk => self.allocated(i),
            }
        }
        pub fn files(&self, i: u32) -> u32 { self.nodes.get(i as usize).map_or(0, |n| n.files) }
        pub fn children(&self, i: u32) -> impl Iterator<Item = u32> + '_ {
            self.nodes.get(i as usize).into_iter().flat_map(|n| n.children.iter().copied())
        }
        /// Takes an entry out: its parent (and every folder above) no longer counts it.
        pub fn remove(&mut self, i: u32) {
            let Some(node) = self.nodes.get_mut(i as usize) else { return };
            let Some(p) = node.parent.take() else { return };
            let (size, alloc, files) = (node.size, node.allocated, node.files);
            self.nodes[p as usize].children.retain(|&c| c != i);
            let mut above = Some(p);
            while let Some(a) = above {
                let n = &mut self.nodes[a as usize];
                n.size = n.size.saturating_sub(size);
                n.allocated = n.allocated.saturating_sub(alloc);
                n.files = n.files.saturating_sub(files);
                above = n.parent;
            }
        }
        pub fn lies_in(&self, i: u32, dir: u32) -> bool {
            std::iter::successors(Some(i), |&c| self.parent(c)).any(|c| c == dir)
        }
        /// `i`'s children, biggest first (ties by name).
        pub fn sorted_children(&self, i: u32, m: Metric) -> Vec<u32> {
            let mut v: Vec<u32> = self.children(i).collect();
            v.sort_unstable_by(|&a, &b| self.weight(b, m).cmp(&self.weight(a, m)).then_with(|| self.name(a).cmp(self.name(b))));
            v
        }
        pub fn path(&self, i: u32) -> PathBuf {
            let mut parts = Vec::new();
            let mut cur = i;
            while let Some(p) = self.parent(cur) {
                parts.push(cur);
                cur = p;
            }
            let mut out = self.root.clone();
            for id in parts.into_iter().rev() {
                out.push(self.name(id));
            }
            out
        }
        pub fn find(&self, path: &Path) -> Option<u32> {
            let rel = path.strip_prefix(&self.root).ok()?;
            let mut cur = 0u32;
            for comp in rel.components() {
                let want = comp.as_os_str().to_string_lossy();
                cur = self.children(cur).find(|&c| self.name(c) == want)?;
            }
            Some(cur)
        }
        /// A tree from a volume's file table (Windows' NTFS MFT): there is no such table here, so the walk is used.
        pub fn from_mft(_root: &Path, _table: &crate::mft::Table, _cancel: &AtomicBool, _progress: &Progress) -> Option<DiskTree> { None }
    }

    /// The drive whose file table the administrator helper could read: NTFS on Windows only.
    pub fn mft_volume(_root: &Path) -> Option<char> { None }

    /// A walk running on a thread of its own, its progress readable meanwhile.
    pub struct DiskScan {
        cancel: Arc<AtomicBool>,
        progress: Arc<Progress>,
        result: Arc<Mutex<Option<DiskTree>>>,
    }

    impl DiskScan {
        pub fn start(root: PathBuf) -> DiskScan {
            Self::start_with(root, |_, _, _| None)
        }
        /// Like [`DiskScan::start`], but `fast` is tried first (another way to the tree, such as a
        /// file table); when it gives nothing the walk is done.
        pub fn start_with(root: PathBuf, fast: impl FnOnce(&Path, &AtomicBool, &Progress) -> Option<DiskTree> + Send + 'static) -> DiskScan {
            let scan = DiskScan { cancel: Arc::default(), progress: Arc::default(), result: Arc::default() };
            let (cancel, progress, result) = (scan.cancel.clone(), scan.progress.clone(), scan.result.clone());
            let _ = std::thread::Builder::new().name("rf-diskusage".into()).spawn(move || {
                // a fast source that panics is no source: the walk still runs
                let quick = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fast(&root, &cancel, &progress))).ok().flatten();
                let tree = quick.unwrap_or_else(|| DiskTree::build(&root, &cancel, &progress));
                *result.lock().unwrap() = Some(tree);
            });
            scan
        }
        /// Entries and bytes found so far.
        pub fn progress(&self) -> (u64, u64) {
            (self.progress.entries.load(Ordering::Relaxed), self.progress.bytes.load(Ordering::Relaxed))
        }
        /// The tree once the walk has finished (taken: later calls return `None`).
        pub fn take(&self) -> Option<DiskTree> { self.result.lock().unwrap().take() }
        pub fn cancel(&self) { self.cancel.store(true, Ordering::Relaxed); }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn tree(tag: &str) -> PathBuf {
            let root = std::env::temp_dir().join(format!("rf-linux-diskusage-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("big/sub")).unwrap();
            std::fs::create_dir_all(root.join("small")).unwrap();
            std::fs::write(root.join("big/a.bin"), vec![1u8; 4000]).unwrap();
            std::fs::write(root.join("big/sub/b.bin"), vec![2u8; 6000]).unwrap();
            std::fs::write(root.join("small/c.bin"), vec![3u8; 100]).unwrap();
            std::os::unix::fs::symlink(root.join("big"), root.join("link")).unwrap();
            root
        }

        #[test]
        fn a_walk_sums_each_folder_and_keeps_the_tree() {
            let root = tree("tree");
            let t = DiskTree::build(&root, &AtomicBool::new(false), &Progress::default());
            assert!(!t.cancelled());
            assert_eq!(t.len(), 1 + 6, "root, big, small, a, sub, b, c (the link is left out)");
            assert_eq!(t.size(0), 4000 + 6000 + 100);
            assert_eq!(t.files(0), 3);
            let big = t.find(&root.join("big")).unwrap();
            assert_eq!((t.name(big), t.parent(big)), ("big", Some(0)));
            assert_eq!((t.size(big), t.files(big)), (10_000, 2));
            assert_eq!(t.path(t.find(&root.join("big/sub/b.bin")).unwrap()), root.join("big/sub/b.bin"));
            assert!(t.find(&root.join("link")).is_none(), "a link is not in the tree");
            // biggest first
            assert_eq!(t.name(t.sorted_children(0, Metric::Logical)[0]), "big");
            assert_eq!(t.sorted_children(big, Metric::Logical).iter().map(|&c| t.name(c)).collect::<Vec<_>>(), ["sub", "a.bin"]);
            std::fs::remove_dir_all(&root).unwrap();
        }

        #[test]
        fn removing_an_entry_takes_it_out_of_its_folders_totals() {
            let root = tree("remove");
            let mut t = DiskTree::build(&root, &AtomicBool::new(false), &Progress::default());
            let big = t.find(&root.join("big")).unwrap();
            let before = t.size(0);
            assert!(t.lies_in(t.find(&root.join("big/sub/b.bin")).unwrap(), big));
            t.remove(big);
            assert_eq!(t.size(0), before - 10_000);
            assert_eq!(t.files(0), 1);
            assert!(t.parent(big).is_none());
            assert!(!t.lies_in(big, 0));
            std::fs::remove_dir_all(&root).unwrap();
        }

        #[test]
        fn a_scan_walks_on_its_thread_and_gives_the_tree_once() {
            let root = tree("scan");
            let scan = DiskScan::start(root.clone());
            let mut got = None;
            for _ in 0..500 {
                if let Some(t) = scan.take() {
                    got = Some(t);
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            let t = got.expect("the scan finished");
            assert_eq!(t.size(0), 10_100);
            assert!(scan.progress().0 > 0, "progress was reported");
            assert!(scan.take().is_none(), "taken once");
            std::fs::remove_dir_all(&root).unwrap();
        }
    }
}

pub mod docs {
    use std::path::Path;

    pub mod binary {}

    pub enum Doc {
        Markdown(String),
        Html(String),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Docx, Xlsx, Pptx, Odf, Rtf, Html, Markdown, Sqlite, Minidump, Prefetch }

    pub type Tr<'a> = &'a dyn Fn(&'static str) -> String;

    pub fn kind_of(ext: &str, _head: &[u8]) -> Option<Kind> {
        match ext.to_ascii_lowercase().as_str() {
            "md" | "markdown" | "txt" => Some(Kind::Markdown),
            "html" | "htm" => Some(Kind::Html),
            "docx" => Some(Kind::Docx),
            "odt" | "ods" | "odp" => Some(Kind::Odf),
            "epub" => Some(Kind::Odf),
            "xlsx" => Some(Kind::Xlsx),
            "pptx" => Some(Kind::Pptx),
            "rtf" => Some(Kind::Rtf),
            "sqlite" | "sqlite3" | "db" => Some(Kind::Sqlite),
            _ => None,
        }
    }

    /// A document's blocks as Markdown, the form the preview shows.
    fn blocks_md(blocks: &[rf_convert::Block]) -> String {
        use rf_convert::Block;
        let mut out = String::new();
        for b in blocks {
            match b {
                Block::Heading(level, spans) => {
                    out.push_str(&"#".repeat((*level as usize).clamp(1, 6)));
                    out.push(' ');
                    out.push_str(&rf_convert::doc::spans_text(spans));
                    out.push_str("\n\n");
                }
                Block::Para(spans) => {
                    out.push_str(&rf_convert::doc::spans_text(spans));
                    out.push_str("\n\n");
                }
                Block::List { ordered, start, items } => {
                    for (i, item) in items.iter().enumerate() {
                        let first = if *ordered { format!("{}. ", start + i as u32) } else { "- ".to_string() };
                        let text = blocks_md(item);
                        let mut lines = text.trim_end().lines();
                        out.push_str(&first);
                        out.push_str(lines.next().unwrap_or(""));
                        out.push('\n');
                        for l in lines {
                            out.push_str("  ");
                            out.push_str(l);
                            out.push('\n');
                        }
                    }
                    out.push('\n');
                }
                Block::Code(code) => {
                    out.push_str("```\n");
                    out.push_str(code);
                    out.push_str("\n```\n\n");
                }
                Block::Quote(inner) => {
                    for l in blocks_md(inner).trim_end().lines() {
                        out.push_str("> ");
                        out.push_str(l);
                        out.push('\n');
                    }
                    out.push('\n');
                }
                Block::Table { rows, header } => {
                    for (i, row) in rows.iter().enumerate() {
                        let cells: Vec<String> = row.iter().map(|c| rf_convert::doc::spans_text(c)).collect();
                        out.push_str(&format!("| {} |\n", cells.join(" | ")));
                        if *header && i == 0 {
                            out.push_str(&format!("|{}|\n", " --- |".repeat(cells.len())));
                        }
                    }
                    out.push('\n');
                }
                Block::Rule => out.push_str("---\n\n"),
                Block::Image(_) => {}
            }
        }
        out
    }

    pub fn read(path: &Path, kind: Kind, _tr: Tr) -> anyhow::Result<Doc> {
        match kind {
            Kind::Markdown | Kind::Html => {
                let text = String::from_utf8_lossy(&std::fs::read(path)?).into_owned();
                Ok(if kind == Kind::Markdown { Doc::Markdown(text) } else { Doc::Html(text) })
            }
            // the converter reads docx, odt, epub and more; its blocks are shown as Markdown
            Kind::Docx | Kind::Odf => {
                let doc = rf_convert::doc::read_document(path)?;
                Ok(Doc::Markdown(blocks_md(&doc.blocks)))
            }
            _ => anyhow::bail!("this kind of document is not previewed on Linux yet"),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_word_processor_document_is_previewed_as_text() {
            let d = std::env::temp_dir().join(format!("rf-linux-docs-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            let md = d.join("note.md");
            std::fs::write(&md, "# Title\n\nHello document.\n\n- one\n- two\n").unwrap();
            let made = rf_convert::doc::convert_document_file(&md, rf_convert::DocFormat::Docx).unwrap();
            let docx = &made.files[0];
            let kind = kind_of("docx", &[]).unwrap();
            let Doc::Markdown(text) = read(docx, kind, &|s: &'static str| s.to_string()).unwrap() else { panic!("a document reads as Markdown") };
            assert!(text.contains("Hello document."), "{text}");
            assert!(text.contains("one") && text.contains("two"), "the list is kept: {text}");
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}

pub mod drives {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU32, Ordering};

    static HIDDEN_MASK: AtomicU32 = AtomicU32::new(0);

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum DriveKind { Fixed, Removable, Network, Optical, RamDisk, Unknown }

    #[derive(Debug, Clone)]
    pub struct Drive {
        pub root: PathBuf,
        pub letter: char,
        pub label: String,
        pub kind: DriveKind,
        pub total: u64,
        pub free: u64,
        pub fs: String,
        pub external: bool,
        /// Listed but not mounted (an unmounted partition, a card reader with no card), as on Windows.
        pub no_media: bool,
    }

    impl Drive {
        pub fn display_name(&self) -> String {
            if self.label.is_empty() {
                self.root.display().to_string()
            } else {
                self.label.clone()
            }
        }
        pub fn used_fraction(&self) -> f32 {
            if self.total == 0 { return 0.0; }
            (self.total.saturating_sub(self.free) as f64 / self.total as f64) as f32
        }
    }

    pub fn letter_bit(letter: char) -> Option<u32> {
        let up = letter.to_ascii_uppercase();
        if up.is_ascii_uppercase() { Some(1u32 << (up as u32 - 'A' as u32)) } else { None }
    }
    pub fn mask_of_letters<S: AsRef<str>>(letters: &[S]) -> u32 {
        letters.iter().filter_map(|s| s.as_ref().chars().next().and_then(letter_bit)).fold(0, |a, b| a | b)
    }
    pub fn letters_of_mask(mask: u32) -> Vec<char> {
        (0..26).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i) as char).collect()
    }
    pub fn set_hidden(mask: u32) { HIDDEN_MASK.store(mask, Ordering::Relaxed); }
    pub fn hidden() -> u32 { HIDDEN_MASK.load(Ordering::Relaxed) }
    pub fn policy_hidden() -> u32 { 0 }
    pub fn visible_drives() -> Vec<Drive> {
        let hidden = hidden();
        list_drives().into_iter().filter(|d| letter_bit(d.letter).is_none_or(|b| hidden & b == 0)).collect()
    }
    pub fn letter_present(letter: char) -> bool { list_drives().iter().any(|d| d.letter.eq_ignore_ascii_case(&letter)) }

    /// The mounted and mountable volumes (crate::devices: sysfs, udev and mountinfo).
    pub fn list_drives() -> Vec<Drive> { crate::devices::drives().into_iter().map(|(d, _)| d).collect() }

    /// Free and total bytes of the volume `root` is on.
    pub fn space_of(root: &Path) -> Option<(u64, u64)> { crate::devices::free_and_total(root) }
    /// The volume's label and file system, when it is one of the listed ones.
    pub fn label_and_fs_of(root: &Path) -> Option<(String, String)> {
        let v = volume_of(root)?;
        Some((v.label.clone(), v.fs.clone()))
    }

    pub fn share_label(_share: &str) -> Option<String> { None }
    pub fn mapped_label(_share: &str) -> Option<String> { None }
    pub fn set_mapped_label(_share: &str, _label: &str) -> std::io::Result<()> { Ok(()) }
    pub fn share_of(_letter: char) -> Option<String> { None }
    pub fn mapped_drives() -> Vec<(char, String)> { Vec::new() }
    fn volume_of(p: &Path) -> Option<crate::devices::Volume> {
        // the volume whose mount point is the longest prefix of the path
        crate::devices::scan().into_iter().filter(|v| v.mount.as_ref().is_some_and(|m| p.starts_with(m))).max_by_key(|v| v.mount.as_ref().map_or(0, |m| m.as_os_str().len()))
    }
    pub fn is_network_path(p: &Path) -> bool { crate::devices::network_mounts().iter().any(|m| p.starts_with(m)) }
    pub fn external_bus(letter: char) -> bool { list_drives().iter().any(|d| d.letter.eq_ignore_ascii_case(&letter) && d.external) }
    pub fn is_removable(path: &Path) -> bool { volume_of(path).is_some_and(|v| v.removable) }
    pub fn slow_to_read(path: &Path) -> bool { volume_of(path).is_some_and(|v| v.network || v.rotational) }
    pub fn drive_mask() -> u32 { crate::devices::mask() }
    pub fn seek_penalty(path: &Path) -> Option<bool> { volume_of(path).filter(|v| !v.network).map(|v| v.rotational) }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Bus { Nvme, Sata, Usb, Sd, Raid, Spaces, Scsi, Virtual, Other(u32) }

    #[derive(Debug, Clone, Default)]
    pub struct DiskInfo {
        pub bus: Option<Bus>,
        pub model: Option<String>,
        pub seek_penalty: Option<bool>,
        pub removable: bool,
        pub host_memory_buffer_kib: Option<(u32, u32)>,
    }

    impl DiskInfo {
        pub fn dramless(&self) -> Option<bool> { None }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
    pub enum DiskKind { Hdd, SataSsd, NvmeSsd, DramlessSsd, UsbStick, Network, Unknown }

    impl DiskKind {
        pub const CHOICES: [DiskKind; 6] = [
            DiskKind::Hdd, DiskKind::SataSsd, DiskKind::NvmeSsd, DiskKind::DramlessSsd, DiskKind::UsbStick, DiskKind::Network,
        ];
    }

    pub fn disk_info(path: &Path) -> DiskInfo {
        let Some(v) = volume_of(path) else { return DiskInfo::default() };
        let bus = if v.network { None } else if v.usb { Some(Bus::Usb) } else if v.disk.starts_with("nvme") { Some(Bus::Nvme) } else if v.disk.starts_with("mmcblk") { Some(Bus::Sd) } else if v.disk.starts_with("sd") { Some(Bus::Sata) } else { Some(Bus::Other(0)) };
        DiskInfo { bus, model: (!v.model.is_empty()).then(|| v.model.clone()), seek_penalty: (!v.network).then_some(v.rotational), removable: v.removable, host_memory_buffer_kib: None }
    }
    pub fn disk_kind(path: &Path) -> DiskKind {
        if volume_of(path).is_some_and(|v| v.network) { return DiskKind::Network; }
        kind_from(&disk_info(path))
    }
    pub fn kind_from(i: &DiskInfo) -> DiskKind {
        match (i.bus, i.seek_penalty) {
            (Some(Bus::Usb | Bus::Sd), Some(false)) if i.removable => DiskKind::UsbStick,
            (_, Some(true)) => DiskKind::Hdd,
            (Some(Bus::Nvme), _) => DiskKind::NvmeSsd,
            (Some(_), Some(false)) => DiskKind::SataSsd,
            _ => DiskKind::Unknown,
        }
    }
}

pub mod editors {
    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Editor {
        pub name: &'static str,
        pub exe: PathBuf,
    }

    /// The editors we know on a Linux desktop, by display name and program name (the first of each found on PATH).
    const KNOWN: &[(&str, &str)] = &[
        ("Visual Studio Code", "code"),
        ("VSCodium", "codium"),
        ("Zed", "zed"),
        ("Sublime Text", "subl"),
        ("Kate", "kate"),
        ("GNOME Text Editor", "gnome-text-editor"),
        ("gedit", "gedit"),
        ("Neovim", "nvim"),
        ("Vim", "vim"),
        ("Helix", "hx"),
        ("Micro", "micro"),
        ("Emacs", "emacs"),
        ("Nano", "nano"),
    ];

    fn detect() -> Vec<Editor> {
        let dirs: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
        KNOWN
            .iter()
            .filter_map(|(name, program)| {
                dirs.iter().map(|d| d.join(program)).find(|p| p.is_file()).map(|exe| Editor { name, exe })
            })
            .collect()
    }

    fn state() -> &'static parking_lot::Mutex<(Vec<Editor>, Option<std::time::Instant>)> {
        static S: std::sync::OnceLock<parking_lot::Mutex<(Vec<Editor>, Option<std::time::Instant>)>> = std::sync::OnceLock::new();
        S.get_or_init(|| parking_lot::Mutex::new((Vec::new(), None)))
    }

    pub fn peek() -> (Vec<Editor>, bool) {
        let s = state().lock();
        (s.0.clone(), s.1.is_some())
    }
    /// Looks for the editors again and says whether the list changed.
    pub fn refresh() -> bool {
        let list = detect();
        let mut s = state().lock();
        let changed = s.0 != list;
        *s = (list, Some(std::time::Instant::now()));
        changed
    }
    pub fn installed() -> Vec<Editor> {
        if peek().1 {
            return peek().0;
        }
        refresh();
        peek().0
    }
    pub fn name_of(list: &[Editor], exe: &Path) -> Option<&'static str> {
        list.iter().find(|e| e.exe == exe).map(|e| e.name)
    }
    pub fn registered_program(_name: &str, _exe: &str) -> Option<PathBuf> { None }
}

pub mod elf {
    use std::path::Path;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Unknown, Relocatable, Executable, Shared, Core }

    #[derive(Debug, Clone)]
    pub struct ElfInfo {
        pub bits: u8,
        pub little_endian: bool,
        pub machine: String,
        pub kind: Kind,
        pub os: Option<&'static str>,
        pub interpreter: Option<String>,
        pub soname: Option<String>,
        pub needed: Vec<String>,
    }

    pub fn is_elf(_path: &Path) -> bool { false }
    pub fn info(_path: &Path) -> Option<ElfInfo> { None }
    pub fn parse(_b: &[u8]) -> Option<ElfInfo> { None }
}

pub mod encoding {
    pub fn legacy_ansi_codepage() -> u32 { 65001 }
    pub fn decode_text(raw: &[u8]) -> String { String::from_utf8_lossy(raw).into_owned() }
    pub fn user_locale_is_turkish() -> bool {
        ["LC_ALL", "LC_COLLATE", "LANG"]
            .iter()
            .filter_map(|k| std::env::var(k).ok())
            .find(|v| !v.is_empty())
            .is_some_and(|v| v.to_ascii_lowercase().starts_with("tr"))
    }
}

pub mod fastcopy {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::SystemTime;
    use crate::drives::DiskKind;
    use crate::fileops::{Tracker, Transfer};

    pub static DROP_WSL_ZONE: AtomicBool = AtomicBool::new(false);
    pub const NOT_VERIFIED: &str = "Unverified files";
    pub const VERIFYING: &str = "Verifying…";

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Verify { Off, Quick, Full }

    #[derive(Debug, Clone)]
    pub struct Conflict {
        pub src: PathBuf,
        pub dst: PathBuf,
        pub src_dir: bool,
        pub dst_dir: bool,
        pub src_size: u64,
        pub dst_size: u64,
        pub src_time: Option<SystemTime>,
        pub dst_time: Option<SystemTime>,
    }

    impl Conflict {
        pub fn mismatched(&self) -> bool { self.src_dir != self.dst_dir }
    }

    /// As on Windows: `As` is "keep both" under a name the user typed.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Resolve { Replace, Skip, KeepBoth, As(String) }

    #[derive(Debug, Clone, Default)]
    pub struct Outcome {
        pub undo: Vec<(PathBuf, PathBuf)>,
        pub failed: Vec<(PathBuf, PathBuf)>,
        pub whole: Vec<PathBuf>,
    }

    #[derive(Debug, Clone)]
    pub struct Interrupted {
        pub journal: PathBuf,
        pub kind: Transfer,
        pub verify: Verify,
        pub sources: Vec<PathBuf>,
        pub dest: PathBuf,
        pub files: usize,
        pub done: usize,
    }

    pub fn on_wsl(_p: &Path) -> bool { false }
    pub fn set_journal_dir(_dir: PathBuf) {}
    pub fn interrupted() -> Vec<Interrupted> { Vec::new() }
    pub fn discard(_journal: &Path) {}
    pub fn resume(_journal: &Path, _tracker: Arc<Tracker>) -> anyhow::Result<bool> { Ok(false) }
    pub fn set_disk_overrides(_list: Vec<(String, DiskKind)>) {}
    pub fn kind_for(_p: &Path) -> DiskKind { DiskKind::Unknown }
    pub fn threads_for_kind(_kind: DiskKind, _cores: usize) -> usize { 1 }
    pub fn copy(sources: &[PathBuf], dest_dir: &Path, tracker: &Tracker, _threads: usize) -> Outcome {
        let before = tracker.results.lock().unwrap().len();
        let ok = crate::ops::transfer(Transfer::Copy, sources, dest_dir, tracker).is_ok();
        let undo = tracker.results.lock().unwrap()[before..].to_vec();
        let failed = if ok { Vec::new() } else { tracker.failures.lock().unwrap().iter().filter_map(|(_, p)| p.clone().map(|p| (p, dest_dir.to_path_buf()))).collect() };
        Outcome { undo, failed, whole: Vec::new() }
    }
    pub fn transfer(kind: Transfer, sources: &[PathBuf], dest_dir: &Path, tracker: Arc<Tracker>) -> anyhow::Result<bool> {
        crate::ops::transfer(kind, sources, dest_dir, &tracker)
    }
}

pub mod fastdelete {
    use std::path::PathBuf;
    use std::sync::Arc;
    use crate::fileops::Tracker;

    pub fn delete_permanent(paths: &[PathBuf], tracker: Arc<Tracker>, _threads: usize) -> anyhow::Result<bool> {
        crate::ops::delete_permanent(paths, &tracker)
    }
    pub fn delete_without_shell(paths: &[PathBuf], tracker: Arc<Tracker>, _threads: usize) -> anyhow::Result<bool> {
        crate::ops::delete_permanent(paths, &tracker)
    }
    pub fn remove_verified(_files: &[PathBuf], _dirs: &[PathBuf]) -> bool { false }
    pub fn threads_for(_paths: &[PathBuf]) -> usize { 1 }
}

pub mod fastrecycle {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use crate::fileops::Tracker;

    pub fn info_bytes(_size: u64, _deleted: u64, _original: &str) -> Vec<u8> { Vec::new() }
    pub fn bin_names(_item: &Path, _six: &str) -> (String, String) { (String::new(), String::new()) }
    pub fn recycle(paths: &[PathBuf], _tracker: &Arc<Tracker>) -> Vec<PathBuf> { paths.to_vec() }
    pub fn bin_refuses_any(_paths: &[PathBuf]) -> bool { false }
}

pub mod fileactions {
    use std::path::{Path, PathBuf};

    pub fn is_image(p: &Path) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            matches!(e.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "bmp" | "webp" | "gif")
        })
    }
    pub fn is_font(p: &Path) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
            matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc" | "woff" | "woff2")
        })
    }
    pub fn is_runnable(_p: &Path) -> bool { false }
    pub fn is_msi(_p: &Path) -> bool { false }
    pub fn is_disk_image(p: &Path) -> bool {
        p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("iso"))
    }
    pub fn has_verb(_p: &Path, _verb: &str) -> bool { false }
    pub fn has_drop_handler(_p: &Path) -> bool { false }

    /// One program that puts a picture on the background, with its arguments.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct WallpaperCommand {
        pub program: String,
        pub args: Vec<String>,
    }

    /// The desktops the session names, lower case, each once, in the order they are named: `XDG_CURRENT_DESKTOP` is a
    /// colon-separated list ("ubuntu:GNOME"), `XDG_SESSION_DESKTOP` and `DESKTOP_SESSION` name one each ("plasma", "xfce").
    /// A full path in `DESKTOP_SESSION` ("/usr/share/xsessions/plasma") gives its last part. Pure.
    pub fn desktop_names(current: Option<&str>, session: Option<&str>, desktop_session: Option<&str>) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for text in [current, session, desktop_session].into_iter().flatten() {
            for name in text.split([':', ';']) {
                let name = name.rsplit('/').next().unwrap_or(name).trim().to_lowercase();
                if !name.is_empty() && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// `path` as a `file://` URI, the form the GSettings schemas take: everything outside the unreserved characters is
    /// percent-encoded (`%20` for a space, the UTF-8 bytes of a Turkish letter), so a picture whose name has spaces or non-ASCII
    /// letters still reaches the desktop. Pure.
    pub fn file_uri(path: &Path) -> String {
        let mut out = String::from("file://");
        for &b in path.as_os_str().as_encoded_bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~') {
                out.push(b as char);
            } else {
                out.push_str(&format!("%{b:02X}"));
            }
        }
        out
    }

    /// The programs to run to put `path` on the background, in order: the desktop's own tool, else a generic X11 one. `has` says
    /// whether a program is in $PATH. Empty when nothing here can do it. Pure: nothing runs.
    pub fn wallpaper_commands(path: &Path, desktops: &[String], has: &dyn Fn(&str) -> bool) -> Vec<WallpaperCommand> {
        let plain = path.display().to_string();
        let uri = file_uri(path);
        let named = |names: &[&str]| desktops.iter().any(|d| names.contains(&d.as_str()));
        let cmd = |program: &str, args: &[&str]| WallpaperCommand {
            program: program.into(),
            args: args.iter().map(|a| a.to_string()).collect(),
        };
        let mut out: Vec<WallpaperCommand> = Vec::new();
        if named(&["gnome", "ubuntu", "unity", "budgie", "pantheon", "pop"]) && has("gsettings") {
            // both the light and the dark picture: without the second, a desktop in dark mode keeps its old one
            out.push(cmd("gsettings", &["set", "org.gnome.desktop.background", "picture-uri", &uri]));
            out.push(cmd("gsettings", &["set", "org.gnome.desktop.background", "picture-uri-dark", &uri]));
        } else if named(&["cinnamon"]) && has("gsettings") {
            out.push(cmd("gsettings", &["set", "org.cinnamon.desktop.background", "picture-uri", &uri]));
        } else if named(&["mate"]) && has("gsettings") {
            out.push(cmd("gsettings", &["set", "org.mate.background", "picture-filename", &plain]));
        } else if named(&["kde", "plasma"]) && has("qdbus") {
            // each desktop's background is its own plasma item: a script asks every one for its configuration.
            // The URI is percent-encoded, so no quote of the user's file name can end the script's string.
            let script = format!(
                concat!(
                    "var ds = desktops(); ",
                    "for (i = 0; i < ds.length; i++) {{ ",
                    "d = ds[i]; d.wallpaperPlugin = \"org.kde.image\"; ",
                    "d.currentConfigGroup = Array(\"Wallpaper\", \"org.kde.image\", \"General\"); ",
                    "d.writeConfig(\"Image\", \"{}\"); }}"
                ),
                uri
            );
            out.push(cmd("qdbus", &["org.kde.plasmashell", "/PlasmaShell", "org.kde.PlasmaShell.evaluateScript", &script]));
        } else if named(&["xfce", "xfce5"]) && has("xfconf-query") {
            out.push(cmd("xfconf-query", &["-c", "xfce4-desktop", "-p", "/backdrop/screen0/monitor0/workspace0/last-image", "-s", &plain]));
        } else if named(&["sway"]) && has("swaymsg") {
            out.push(cmd("swaymsg", &["output", "*", "bg", &plain, "fill"]));
        } else if named(&["hyprland"]) && has("hyprctl") {
            out.push(cmd("hyprctl", &["hyprpaper", "wallpaper", &format!(",{plain}")]));
        } else if named(&["lxde", "lxqt"]) && has("pcmanfm") {
            out.push(cmd("pcmanfm", &["--set-wallpaper", &plain]));
        }
        if out.is_empty() {
            // a desktop with no tool of its own (or an unknown one): the X11 tools that set the root picture
            if has("feh") {
                out.push(cmd("feh", &["--bg-fill", &plain]));
            } else if has("hsetroot") {
                out.push(cmd("hsetroot", &["-fill", &plain]));
            } else if has("xwallpaper") {
                out.push(cmd("xwallpaper", &["--zoom", &plain]));
            }
        }
        out
    }

    /// Puts `path` on the background with the first tool that works ([`wallpaper_commands`]). The picture must be a file of its
    /// own: a picture inside an archive is extracted by the app before this is called.
    pub fn set_wallpaper(path: &Path) -> anyhow::Result<()> {
        if !path.is_file() {
            anyhow::bail!("the picture {} is not a file", path.display());
        }
        let desktops = desktop_names(
            std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
            std::env::var("XDG_SESSION_DESKTOP").ok().as_deref(),
            std::env::var("DESKTOP_SESSION").ok().as_deref(),
        );
        let commands = wallpaper_commands(path, &desktops, &crate::on_path);
        if commands.is_empty() {
            anyhow::bail!(
                "no program here sets the wallpaper (desktop: {})",
                if desktops.is_empty() { "unknown".to_string() } else { desktops.join(", ") }
            );
        }
        // every command is tried (GNOME's dark picture may not exist on an old desktop) and one that worked is enough;
        // the first error is kept for when none did
        let mut first_error: Option<anyhow::Error> = None;
        let mut worked = false;
        for c in &commands {
            match std::process::Command::new(&c.program).args(&c.args).status() {
                Ok(s) if s.success() => worked = true,
                Ok(s) => {
                    first_error.get_or_insert(anyhow::anyhow!("{} exited with {s}", c.program));
                }
                Err(e) => {
                    first_error.get_or_insert(anyhow::anyhow!("{}: {e}", c.program));
                }
            };
        }
        if worked { Ok(()) } else { Err(first_error.unwrap_or_else(|| anyhow::anyhow!("the wallpaper was not set"))) }
    }

    /// Copies a font into the user's font folder (`$XDG_DATA_HOME/fonts`) and has fontconfig look again.
    pub fn install_font_for_user(path: &Path) -> anyhow::Result<PathBuf> {
        let dir = dirs::data_dir().ok_or_else(|| anyhow::anyhow!("no data folder"))?.join("fonts");
        std::fs::create_dir_all(&dir)?;
        let name = path.file_name().ok_or_else(|| anyhow::anyhow!("{} has no name", path.display()))?;
        let dest = dir.join(name);
        std::fs::copy(path, &dest)?;
        let _ = std::process::Command::new("fc-cache").arg("-f").arg(&dir).status();
        Ok(dest)
    }

    #[cfg(test)]
    mod wallpaper_tests {
        use super::*;

        fn tools(names: &'static [&'static str]) -> impl Fn(&str) -> bool {
            move |p| names.contains(&p)
        }

        fn argv(c: &WallpaperCommand) -> Vec<&str> {
            c.args.iter().map(String::as_str).collect()
        }

        #[test]
        fn the_session_names_its_desktops_once_each_in_order() {
            assert_eq!(desktop_names(Some("ubuntu:GNOME"), Some("ubuntu"), None), ["ubuntu", "gnome"]);
            assert_eq!(desktop_names(None, None, Some("/usr/share/xsessions/plasma")), ["plasma"]);
            assert_eq!(desktop_names(Some("KDE"), None, Some("plasma")), ["kde", "plasma"]);
            assert!(desktop_names(None, None, None).is_empty());
        }

        #[test]
        fn a_file_uri_encodes_what_a_shell_would_not_take() {
            assert_eq!(file_uri(Path::new("/home/ali/Pictures/cat.jpg")), "file:///home/ali/Pictures/cat.jpg");
            assert_eq!(file_uri(Path::new("/home/ali/My Pictures/cat 1.jpg")), "file:///home/ali/My%20Pictures/cat%201.jpg");
            assert_eq!(file_uri(Path::new("/tmp/göl.jpg")), "file:///tmp/g%C3%B6l.jpg");
        }

        #[test]
        fn gnome_takes_the_picture_for_both_modes() {
            let cmds = wallpaper_commands(Path::new("/tmp/a.png"), &["gnome".into()], &tools(&["gsettings"]));
            assert_eq!(cmds.len(), 2);
            assert_eq!(cmds[0].program, "gsettings");
            assert_eq!(argv(&cmds[0])[..3], ["set", "org.gnome.desktop.background", "picture-uri"]);
            assert_eq!(argv(&cmds[0])[3], "file:///tmp/a.png");
            assert_eq!(argv(&cmds[1])[2], "picture-uri-dark");
        }

        #[test]
        fn kde_gets_a_script_that_sets_every_desktops_picture() {
            let cmds = wallpaper_commands(Path::new("/tmp/a b.png"), &["kde".into()], &tools(&["qdbus"]));
            assert_eq!(cmds.len(), 1);
            assert_eq!(cmds[0].program, "qdbus");
            let script = cmds[0].args.last().unwrap();
            assert!(script.contains("org.kde.image") && script.contains("file:///tmp/a%20b.png"), "{script}");
        }

        #[test]
        fn the_desktops_own_tool_wins_and_a_missing_one_falls_back() {
            let p = Path::new("/tmp/a.png");
            let own = wallpaper_commands(p, &["sway".into()], &tools(&["swaymsg", "feh"]));
            assert_eq!(own.len(), 1);
            assert_eq!(own[0].program, "swaymsg");
            assert_eq!(argv(&own[0])[..3], ["output", "*", "bg"]);
            let fallback = wallpaper_commands(p, &["sway".into()], &tools(&["feh"]));
            assert_eq!(fallback[0].program, "feh");
        }

        #[test]
        fn the_generic_x11_tools_are_tried_in_order() {
            let p = Path::new("/tmp/a.png");
            assert_eq!(wallpaper_commands(p, &[], &tools(&["hsetroot", "feh"]))[0].program, "feh");
            assert_eq!(wallpaper_commands(p, &[], &tools(&["hsetroot"]))[0].program, "hsetroot");
            assert_eq!(wallpaper_commands(p, &[], &tools(&["xwallpaper"]))[0].program, "xwallpaper");
            assert!(wallpaper_commands(p, &[], &tools(&[])).is_empty());
            assert!(wallpaper_commands(p, &["unknown-desktop".into()], &tools(&[])).is_empty());
        }
    }
}

pub mod fileinfo {
    use std::path::Path;

    pub const ARCHIVE: u32 = 0x20;
    pub const NOT_INDEXED: u32 = 0x2000;
    pub const COMPRESSED: u32 = 0x800;
    pub const ENCRYPTED: u32 = 0x4000;

    #[derive(Debug, Clone, Default)]
    pub struct Info {
        pub is_dir: bool,
        pub size: u64,
        pub size_on_disk: Option<u64>,
        pub created_ms: i64,
        pub modified_ms: i64,
        pub accessed_ms: i64,
        pub attrs: u32,
        pub opens_with: Option<String>,
        pub type_name: Option<String>,
    }

    fn ms(t: std::io::Result<std::time::SystemTime>) -> i64 {
        t.ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as i64)
    }

    fn attrs_of(path: &Path, meta: &std::fs::Metadata) -> u32 {
        use std::os::unix::fs::MetadataExt as _;
        let mut attrs = 0;
        if meta.is_dir() {
            attrs |= rf_core::entry::attrs::DIRECTORY;
        }
        // the Unix way of hiding a name: a leading dot
        if path.file_name().is_some_and(|n| n.as_encoded_bytes().starts_with(b".")) {
            attrs |= rf_core::entry::attrs::HIDDEN;
        }
        if meta.mode() & 0o200 == 0 {
            attrs |= rf_core::entry::attrs::READONLY;
        }
        if meta.file_type().is_symlink() {
            attrs |= rf_core::entry::attrs::REPARSE_POINT;
        }
        attrs
    }

    /// [`info`] without the default app's and the type's names: totals show neither, and those two ask
    /// programs and read the MIME database.
    pub fn info_for_totals(path: &Path) -> std::io::Result<Info> {
        if crate::sftp::is_sftp(path) {
            return crate::sftp::stat(&path.to_string_lossy());
        }
        use std::os::unix::fs::MetadataExt as _;
        let meta = std::fs::metadata(path)?;
        let is_dir = meta.is_dir();
        Ok(Info {
            is_dir,
            size: if is_dir { 0 } else { meta.len() },
            size_on_disk: if is_dir { None } else { Some(meta.blocks() * 512) },
            created_ms: ms(meta.created()),
            modified_ms: ms(meta.modified()),
            accessed_ms: ms(meta.accessed()),
            attrs: attrs_of(path, &meta),
            opens_with: None,
            type_name: None,
        })
    }

    pub fn info(path: &Path) -> std::io::Result<Info> {
        let mut info = info_for_totals(path)?;
        if !info.is_dir {
            info.opens_with = opens_with(path);
            info.type_name = type_name(path);
        }
        Ok(info)
    }
    /// The blocks the file really takes (`st_blocks`, 512-byte units), as `du` counts them.
    pub fn size_on_disk(path: &Path) -> Option<u64> {
        use std::os::unix::fs::MetadataExt as _;
        std::fs::metadata(path).ok().map(|m| m.blocks() * 512)
    }

    /// The name of the application the desktop opens this type with (`xdg-mime`), from its `.desktop` file.
    pub fn opens_with(path: &Path) -> Option<String> {
        let mime = crate::thumbnails::mime_of(path)?;
        let out = std::process::Command::new("xdg-mime").args(["query", "default", mime]).output().ok()?;
        if !out.status.success() {
            return None;
        }
        let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if id.is_empty() {
            return None;
        }
        app_name(&id)
    }

    fn app_name(id: &str) -> Option<String> {
        let mut dirs = vec![dirs::data_dir().unwrap_or_default()];
        let sys = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
        dirs.extend(sys.split(':').filter(|s| !s.is_empty()).map(std::path::PathBuf::from));
        let text = dirs.iter().find_map(|d| std::fs::read_to_string(d.join("applications").join(id)).ok())?;
        text.lines().find_map(|l| l.strip_prefix("Name=")).map(|n| n.trim().to_string())
    }

    /// The type's name as the shared MIME database gives it ("image/png"); None for an unknown extension.
    pub fn type_name(path: &Path) -> Option<String> {
        crate::thumbnails::mime_of(path).map(str::to_string)
    }
    pub fn zone_blocked(_path: &Path) -> bool { false }
    pub fn streams(_path: &Path) -> Vec<(String, u64)> { Vec::new() }
    pub fn mark_downloaded(_path: &Path, _from: &str) -> std::io::Result<()> { Ok(()) }
    pub fn unblock(_path: &Path) -> std::io::Result<()> { Ok(()) }
    pub fn set_flags(path: &Path, readonly: Option<bool>, hidden: Option<bool>) -> std::io::Result<()> {
        if let Some(ro) = readonly {
            let mut perms = std::fs::symlink_metadata(path)?.permissions();
            perms.set_readonly(ro);
            std::fs::set_permissions(path, perms)?;
        }
        if let Some(want) = hidden {
            set_hidden(path, want)?;
        }
        Ok(())
    }

    /// Hides a name the Unix way, with a leading dot (and shows it again by taking the dot off).
    fn set_hidden(path: &Path, hidden: bool) -> std::io::Result<()> {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return Ok(()) };
        if name.starts_with('.') == hidden {
            return Ok(());
        }
        let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let new_name = if hidden { format!(".{name}") } else { name[1..].to_string() };
        std::fs::rename(path, parent.join(new_name))
    }
    pub fn set_attrs(_path: &Path, _set: u32, _clear: u32) -> std::io::Result<()> { Ok(()) }
    pub fn set_attrs_tree(_dir: &Path, _set: u32, _clear: u32, _cancel: &dyn Fn() -> bool) -> std::io::Result<usize> { Ok(0) }
    pub fn set_compressed(_path: &Path, _on: bool) -> std::io::Result<()> { Ok(()) }
    pub fn set_encrypted(_path: &Path, _on: bool) -> std::io::Result<()> { Ok(()) }
    pub fn volume_caps(_path: &Path) -> (bool, bool) { (false, false) }
    pub fn share_of(_dir: &Path) -> Option<String> { None }
}

pub mod fileops {
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};
    use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Transfer { Copy, Move }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Held { Delete, Move }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum NoRoom { Retry, Anyway, Cancel }

    #[derive(Debug)]
    pub struct InUse;
    impl std::fmt::Display for InUse {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("file is in use")
        }
    }
    impl std::error::Error for InUse {}

    /// A delete or a move whose items another program held were skipped in the app's "in use" window: everything
    /// else was done.
    #[derive(Debug, Clone)]
    pub struct HeldSkipped {
        pub held: Held,
        /// The items left where they were.
        pub left: Vec<PathBuf>,
    }
    impl std::fmt::Display for HeldSkipped {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            let verb = if self.held == Held::Delete { "deleted" } else { "moved" };
            write!(f, "{} item(s) skipped because another program has them open; the rest was {verb}", self.left.len())
        }
    }
    impl std::error::Error for HeldSkipped {}

    /// A folder was asked to go into itself or into one of its own subfolders (refused before anything is touched).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct IntoOwnFolder {
        pub folder: PathBuf,
    }
    impl std::fmt::Display for IntoOwnFolder {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "The destination folder is a subfolder of the source folder ({}). Nothing was changed.", self.folder.display())
        }
    }
    impl std::error::Error for IntoOwnFolder {}

    #[derive(Default)]
    pub struct ByteProgress {
        done: AtomicU64,
        total: AtomicU64,
    }

    impl ByteProgress {
        pub fn set(&self, done: u64, total: u64) {
            // total first: a reader that sees the new `done` never pairs it with an older, smaller total
            self.total.store(total, Ordering::Relaxed);
            self.done.store(done.min(total), Ordering::Relaxed);
        }
        pub fn get(&self) -> (u64, u64) {
            let done = self.done.load(Ordering::Relaxed);
            let total = self.total.load(Ordering::Relaxed);
            (done.min(total), total)
        }
    }

    pub struct Tracker {
        pub bytes: Arc<ByteProgress>,
        pub on_progress: Box<dyn Fn(u32, u32, Option<String>) + Send + Sync>,
        pub cancel: Arc<AtomicBool>,
        pub results: Mutex<Vec<(PathBuf, PathBuf)>>,
        pub paused: Arc<AtomicBool>,
        pub limit: AtomicU64,
        pub verify: AtomicU8,
        pub ask: Option<Box<dyn Fn(&[crate::fastcopy::Conflict]) -> Option<Vec<crate::fastcopy::Resolve>> + Send + Sync>>,
        pub failures: Mutex<Vec<(i32, Option<PathBuf>)>>,
        pub in_use: Option<Box<dyn Fn(&[PathBuf], Held) -> bool + Send + Sync>>,
        pub no_room: Option<Box<dyn Fn(&Path, u64, u64) -> NoRoom + Send + Sync>>,
        pub retitle: Option<Box<dyn Fn(String) + Send + Sync>>,
    }

    impl Tracker {
        pub fn set_verify(&self, v: crate::fastcopy::Verify) {
            let n = match v {
                crate::fastcopy::Verify::Off => 0,
                crate::fastcopy::Verify::Quick => 1,
                crate::fastcopy::Verify::Full => 2,
            };
            self.verify.store(n, Ordering::Relaxed);
        }
        pub fn verify_mode(&self) -> crate::fastcopy::Verify {
            match self.verify.load(Ordering::Relaxed) {
                1 => crate::fastcopy::Verify::Quick,
                2 => crate::fastcopy::Verify::Full,
                _ => crate::fastcopy::Verify::Off,
            }
        }
        pub fn new(on_progress: Box<dyn Fn(u32, u32, Option<String>) + Send + Sync>, cancel: Arc<AtomicBool>) -> Self {
            Self {
                bytes: Arc::new(ByteProgress::default()),
                on_progress,
                cancel,
                results: Mutex::new(Vec::new()),
                paused: Arc::new(AtomicBool::new(false)),
                limit: AtomicU64::new(0),
                verify: AtomicU8::new(0),
                ask: None,
                failures: Mutex::new(Vec::new()),
                in_use: None,
                no_room: None,
                retitle: None,
            }
        }
    }

    pub fn set_dialog_owner(_hwnd: isize) {}
    pub fn shell_copy(_sources: &[PathBuf], _dest_dir: &Path, _flags: u32) -> anyhow::Result<()> {
        anyhow::bail!("not implemented on Linux yet")
    }
    fn quiet() -> Tracker { Tracker::new(Box::new(|_, _, _| {}), Arc::new(AtomicBool::new(false))) }
    pub fn transfer(kind: Transfer, sources: &[PathBuf], dest_dir: &Path) -> anyhow::Result<bool> {
        crate::ops::transfer(kind, sources, dest_dir, &quiet())
    }
    pub fn transfer_tracked(kind: Transfer, sources: &[PathBuf], dest_dir: &Path, tracker: Arc<Tracker>) -> anyhow::Result<bool> {
        crate::ops::transfer(kind, sources, dest_dir, &tracker)
    }
    pub fn delete(paths: &[PathBuf], permanent: bool) -> anyhow::Result<bool> {
        crate::ops::delete_tracked(paths, permanent, &quiet())
    }
    pub fn delete_tracked(paths: &[PathBuf], permanent: bool, tracker: Arc<Tracker>) -> anyhow::Result<bool> {
        crate::ops::delete_tracked(paths, permanent, &tracker)
    }
    /// (Windows only: there a name such as `nul` is a device's; here it is a file like any other)
    pub fn device_named(_p: &Path) -> bool { false }
    /// Renames an item inside its folder. Never replaces another item (the caller has already
    /// asked about a clash; a case-only change is fine on a case-sensitive file system).
    pub fn rename(path: &Path, new_name: &str) -> anyhow::Result<bool> {
        let new_name = new_name.trim();
        anyhow::ensure!(!new_name.is_empty(), "the name is empty");
        anyhow::ensure!(!new_name.contains(['/', '\0']), "a name cannot hold a slash");
        anyhow::ensure!(new_name != "." && new_name != "..", "a name cannot be a dot");
        let to = path.with_file_name(new_name);
        if to == path {
            return Ok(true);
        }
        match rename_no_replace(path, &to) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                anyhow::bail!("{} already exists", to.display())
            }
            Err(e) => Err(e.into()),
        }
    }
    pub fn rename_no_replace(from: &Path, to: &Path) -> std::io::Result<()> {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt;
        let src = CString::new(from.as_os_str().as_bytes())
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "source path contains NUL byte"))?;
        let dst = CString::new(to.as_os_str().as_bytes())
            .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "destination path contains NUL byte"))?;
        let rc = unsafe {
            libc::syscall(
                libc::SYS_renameat2,
                libc::AT_FDCWD,
                src.as_ptr(),
                libc::AT_FDCWD,
                dst.as_ptr(),
                libc::RENAME_NOREPLACE,
            )
        };
        if rc == 0 {
            Ok(())
        } else {
            Err(std::io::Error::last_os_error())
        }
    }
    /// `stem` + `ext` (the dot is part of `ext`), with " (2)", " (3)"… when the name is taken.
    pub fn unique_name(dir: &Path, stem: &str, ext: &str) -> PathBuf {
        let first = dir.join(format!("{stem}{ext}"));
        if !first.exists() {
            return first;
        }
        (2..)
            .map(|i| dir.join(format!("{stem} ({i}){ext}")))
            .find(|p| !p.exists())
            .unwrap()
    }
    pub fn new_folder(dir: &Path, name: &str) -> anyhow::Result<PathBuf> {
        let p = unique_name(dir, name, "");
        std::fs::create_dir(&p)?;
        Ok(p)
    }
    pub fn new_folder_in_shell(_parsing: &str, _name: &str) -> anyhow::Result<bool> {
        anyhow::bail!("shell folders are not implemented on Linux yet")
    }
    pub fn new_text_file(dir: &Path, name: &str) -> anyhow::Result<PathBuf> {
        let p = unique_name(dir, name, ".txt");
        std::fs::write(&p, b"")?;
        Ok(p)
    }

    #[cfg(test)]
    mod tests {
        use super::ByteProgress;

        /// The interface reads the counters while the copy thread writes them. A `done` read
        /// beside an older, smaller `total` must not read as past the end, or the bar shows the
        /// whole of it while the copy still runs (issue 1408). The Windows tracker clamps the same way.
        #[test]
        fn done_never_reads_past_the_total() {
            let p = ByteProgress::default();
            p.set(150, 100);
            assert_eq!(p.get(), (100, 100));
            p.set(40, 100);
            assert_eq!(p.get(), (40, 100));
        }

        #[test]
        fn a_rename_changes_the_name_and_never_replaces_another_item() {
            let d = std::env::temp_dir().join(format!("rf-linux-rename-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            let f = d.join("a.txt");
            std::fs::write(&f, b"a").unwrap();
            assert!(super::rename(&f, "b.txt").unwrap());
            assert!(!f.exists() && std::fs::read(d.join("b.txt")).unwrap() == b"a");
            // a name that is taken is refused, and neither file changes
            std::fs::write(&f, b"second").unwrap();
            assert!(super::rename(&f, "b.txt").is_err());
            assert_eq!(std::fs::read(&f).unwrap(), b"second");
            assert_eq!(std::fs::read(d.join("b.txt")).unwrap(), b"a");
            // the same name is no work; a slash is not a name
            assert!(super::rename(&f, "a.txt").unwrap());
            assert!(super::rename(&f, "x/y").is_err());
            // a folder too, and a case-only change
            std::fs::create_dir(d.join("Folder")).unwrap();
            assert!(super::rename(&d.join("Folder"), "folder").unwrap());
            assert!(d.join("folder").is_dir());
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}

pub mod foldersize {
    use std::collections::HashMap;
    use std::ffi::OsString;
    use std::io::Read;
    use std::os::unix::ffi::{OsStrExt, OsStringExt};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::{Duration, Instant};

    pub use crate::hash::Cancelled;
    pub const PERSIST_LIMIT: usize = 20_000;

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct FolderSize {
        pub bytes: u64,
        pub files: u64,
        pub dirs: u64,
        pub allocated: Option<u64>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SizeState {
        Partial(u64),
        Provisional(FolderSize),
        Done(FolderSize),
    }

    /// Everything under one folder, counted without following links: a symbolic link is neither
    /// counted nor entered (Windows leaves its reparse points out the same way), an unreadable
    /// sub-folder is skipped silently. `stop` is asked before every entry, `progress` gets the
    /// running totals once a folder has been listed.
    fn walk(root: &Path, stop: &dyn Fn() -> bool, progress: &mut dyn FnMut(&FolderSize)) -> FolderSize {
        if crate::sftp::is_sftp(root) {
            let mut last = FolderSize::default();
            let result = crate::sftp::folder_size(&root.to_string_lossy(), stop, &mut |s: &FolderSize| {
                last = *s;
                progress(s);
            });
            return result.unwrap_or(last);
        }
        use std::os::unix::fs::MetadataExt as _;
        let (mut bytes, mut files, mut dirs) = (0u64, 0u64, 0u64);
        let (mut allocated, mut any_alloc) = (0u64, false);
        let mut todo = vec![root.to_path_buf()];
        while let Some(dir) = todo.pop() {
            if stop() {
                break;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                if stop() {
                    break;
                }
                let Ok(kind) = entry.file_type() else { continue };
                if kind.is_symlink() {
                    continue;
                }
                if kind.is_dir() {
                    dirs += 1;
                    todo.push(entry.path());
                } else if kind.is_file() {
                    let Ok(md) = entry.metadata() else { continue };
                    bytes = bytes.saturating_add(md.len());
                    files += 1;
                    allocated = allocated.saturating_add(md.blocks().saturating_mul(512));
                    any_alloc = true;
                }
            }
            progress(&FolderSize { bytes, files, dirs, allocated: any_alloc.then_some(allocated) });
        }
        FolderSize { bytes, files, dirs, allocated: any_alloc.then_some(allocated) }
    }

    #[derive(Default)]
    struct Slot {
        bytes: AtomicU64,
        files: AtomicU64,
        dirs: AtomicU64,
        allocated: AtomicU64,
        any_alloc: AtomicBool,
        done: AtomicBool,
        /// A value remembered from an earlier run: shown until the fresh one ends.
        seed: Option<FolderSize>,
    }

    impl Slot {
        fn snapshot(&self) -> FolderSize {
            FolderSize {
                bytes: self.bytes.load(Ordering::Relaxed),
                files: self.files.load(Ordering::Relaxed),
                dirs: self.dirs.load(Ordering::Relaxed),
                allocated: self.any_alloc.load(Ordering::Relaxed).then(|| self.allocated.load(Ordering::Relaxed)),
            }
        }

        fn fill(&self, s: FolderSize) {
            self.bytes.store(s.bytes, Ordering::Relaxed);
            self.files.store(s.files, Ordering::Relaxed);
            self.dirs.store(s.dirs, Ordering::Relaxed);
            if let Some(a) = s.allocated {
                self.allocated.store(a, Ordering::Relaxed);
                self.any_alloc.store(true, Ordering::Relaxed);
            }
        }
    }

    /// Sizes of several folders, measured together by a few threads. Each folder finishes on its
    /// own; a folder already measured and unchanged comes from [`shared_cache`].
    pub struct SizeBatch {
        slots: Vec<Slot>,
        roots: Vec<PathBuf>,
        next: AtomicUsize,
        stop: AtomicBool,
    }

    impl SizeBatch {
        /// Starts at once and returns immediately: nothing touches the disk on the calling thread.
        pub fn start(dirs: Vec<PathBuf>) -> Arc<Self> {
            let b = Arc::new(SizeBatch {
                slots: dirs.iter().map(|d| Slot { seed: shared_cache().provisional(d), ..Default::default() }).collect(),
                roots: dirs,
                next: AtomicUsize::new(0),
                stop: AtomicBool::new(false),
            });
            let workers = std::thread::available_parallelism().map_or(2, |n| n.get()).min(4).min(b.roots.len().max(1));
            for _ in 0..workers {
                let b = b.clone();
                let _ = std::thread::Builder::new().name("rf-foldersize".into()).spawn(move || {
                    loop {
                        let i = b.next.fetch_add(1, Ordering::Relaxed);
                        let Some(root) = b.roots.get(i) else { break };
                        let slot = &b.slots[i];
                        let stop = || b.stop.load(Ordering::Relaxed);
                        slot.fill(walk(root, &stop, &mut |_| {}));
                        slot.done.store(true, Ordering::Release);
                    }
                });
            }
            b
        }

        pub fn len(&self) -> usize {
            self.slots.len()
        }

        pub fn is_empty(&self) -> bool {
            self.slots.is_empty()
        }

        pub fn state(&self, i: usize) -> SizeState {
            let s = &self.slots[i];
            if s.done.load(Ordering::Acquire) {
                SizeState::Done(s.snapshot())
            } else if let Some(seed) = s.seed {
                SizeState::Provisional(seed)
            } else {
                SizeState::Partial(s.bytes.load(Ordering::Relaxed))
            }
        }

        /// Running totals (final once [`finished`](Self::finished)).
        pub fn totals(&self, i: usize) -> FolderSize {
            self.slots[i].snapshot()
        }

        pub fn finished(&self) -> bool {
            self.slots.iter().all(|s| s.done.load(Ordering::Acquire))
        }

        /// Stops all walks soon; a stopped result is not put in the cache.
        pub fn cancel(&self) {
            self.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Totals for everything under `dir` (blocking: call it off the UI thread). `on_progress` gets
    /// the running totals about every 100 ms, `cancel` is asked at the same pace; on cancel the
    /// error downcasts to [`Cancelled`].
    pub fn folder_size(dir: &Path, cancel: &dyn Fn() -> bool, on_progress: &mut dyn FnMut(&FolderSize)) -> anyhow::Result<FolderSize> {
        if crate::sftp::is_sftp(dir) {
            let size = match crate::sftp::folder_size(&dir.to_string_lossy(), cancel, on_progress) {
                Ok(s) => s,
                Err(_) if cancel() => return Err(Cancelled.into()),
                Err(e) => return Err(anyhow::anyhow!("{e}")),
            };
            anyhow::ensure!(!cancel(), Cancelled);
            on_progress(&size);
            return Ok(size);
        }
        anyhow::ensure!(dir.is_dir(), rf_core::tr::tr("Klasör bulunamadı: {path}").replace("{path}", &dir.display().to_string()));
        let mut since = Instant::now();
        let size = walk(dir, cancel, &mut |s| {
            if since.elapsed() >= Duration::from_millis(100) {
                since = Instant::now();
                on_progress(s);
            }
        });
        anyhow::ensure!(!cancel(), Cancelled);
        on_progress(&size);
        Ok(size)
    }

    struct CacheEntry {
        size: FolderSize,
        seq: u64,
        /// Read from the cache file, not measured in this run: good for showing, not for trusting.
        provisional: bool,
    }

    #[derive(Default)]
    struct Inner {
        map: HashMap<PathBuf, CacheEntry>,
        seq: u64,
    }

    /// Folder sizes shared by the Size column, the preview pane and Properties. Sizes keep
    /// least-recently inserted first out; a value read from the file is provisional until the
    /// folder is measured again.
    pub struct FolderSizeCache {
        capacity: usize,
        inner: Mutex<Inner>,
    }

    impl FolderSizeCache {
        pub fn new(capacity: usize) -> Self {
            Self { capacity: capacity.max(1), inner: Mutex::new(Inner::default()) }
        }

        fn trim(g: &mut Inner, capacity: usize) {
            while g.map.len() > capacity {
                let Some(oldest) = g.map.iter().min_by_key(|(_, e)| e.seq).map(|(k, _)| k.clone()) else { break };
                g.map.remove(&oldest);
            }
        }

        pub fn get(&self, dir: &Path) -> Option<FolderSize> {
            let g = self.inner.lock().ok()?;
            g.map.get(dir).filter(|e| !e.provisional).map(|e| e.size)
        }

        pub fn provisional(&self, dir: &Path) -> Option<FolderSize> {
            let g = self.inner.lock().ok()?;
            g.map.get(dir).filter(|e| e.provisional).map(|e| e.size)
        }

        pub fn insert(&self, dir: &Path, size: FolderSize) {
            let Ok(mut g) = self.inner.lock() else { return };
            g.seq += 1;
            let seq = g.seq;
            g.map.insert(dir.to_path_buf(), CacheEntry { size, seq, provisional: false });
            Self::trim(&mut g, self.capacity);
        }

        pub fn invalidate(&self, dir: &Path) {
            if let Ok(mut g) = self.inner.lock() {
                g.map.remove(dir);
            }
        }

        /// Forgets `dir` and every folder above it (a change inside one moves all their sizes), not the ones beside them.
        pub fn invalidate_up(&self, dir: &Path) {
            let Ok(mut g) = self.inner.lock() else { return };
            for a in dir.ancestors() {
                g.map.remove(a);
            }
        }

        pub fn clear(&self) {
            if let Ok(mut g) = self.inner.lock() {
                g.map.clear();
            }
        }

        pub fn get_or_compute(&self, dir: &Path, cancel: &dyn Fn() -> bool, on_progress: &mut dyn FnMut(&FolderSize)) -> anyhow::Result<FolderSize> {
            if let Some(size) = self.get(dir) {
                return Ok(size);
            }
            let size = folder_size(dir, cancel, on_progress)?;
            self.insert(dir, size);
            Ok(size)
        }

        pub fn save_to(&self, path: &Path, limit: usize) -> std::io::Result<()> {
            let entries: Vec<(PathBuf, FolderSize)> = {
                let Ok(g) = self.inner.lock() else { return Ok(()) };
                let mut entries: Vec<(&PathBuf, &CacheEntry)> = g.map.iter().collect();
                entries.sort_by_key(|(_, e)| std::cmp::Reverse(e.seq));
                entries.into_iter().take(limit).map(|(p, e)| (p.clone(), e.size)).collect()
            };
            let mut out = Vec::new();
            out.extend_from_slice(b"RFFS1");
            out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
            for (p, s) in entries {
                out.extend_from_slice(&s.bytes.to_le_bytes());
                out.extend_from_slice(&s.files.to_le_bytes());
                out.extend_from_slice(&s.dirs.to_le_bytes());
                out.extend_from_slice(&s.allocated.unwrap_or(u64::MAX).to_le_bytes());
                let p = p.as_os_str().as_bytes();
                out.extend_from_slice(&(p.len() as u32).to_le_bytes());
                out.extend_from_slice(p);
            }
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            std::fs::write(path, out)
        }

        pub fn load_from(&self, path: &Path) -> usize {
            let Ok(bytes) = std::fs::File::open(path).and_then(|mut f| {
                let mut b = Vec::new();
                f.read_to_end(&mut b).map(|_| b)
            }) else {
                return 0;
            };
            if bytes.get(..5) != Some(b"RFFS1") {
                return 0;
            }
            let mut at = 5;
            let mut take = |n: usize| -> Option<&[u8]> {
                let out = bytes.get(at..at + n)?;
                at += n;
                Some(out)
            };
            let Some(n) = take(4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes) else { return 0 };
            let Ok(mut g) = self.inner.lock() else { return 0 };
            let mut loaded = 0;
            for _ in 0..n {
                let Some(num) = take(32) else { break };
                let word = |i: usize| u64::from_le_bytes(num[i * 8..i * 8 + 8].try_into().unwrap());
                let size = FolderSize {
                    bytes: word(0),
                    files: word(1),
                    dirs: word(2),
                    allocated: (word(3) != u64::MAX).then(|| word(3)),
                };
                let Some(len) = take(4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes) else { break };
                let Some(p) = take(len as usize) else { break };
                let p = PathBuf::from(OsString::from_vec(p.to_vec()));
                g.seq += 1;
                let seq = g.seq;
                g.map.entry(p).and_modify(|e| {
                    if e.provisional {
                        e.size = size;
                        e.seq = seq;
                    }
                }).or_insert(CacheEntry { size, seq, provisional: true });
                loaded += 1;
            }
            Self::trim(&mut g, self.capacity);
            loaded
        }

        /// Writes the cache in the background (called when the app ends).
        pub fn persist(&'static self, path: PathBuf) {
            std::thread::spawn(move || {
                let _ = self.save_to(&path, PERSIST_LIMIT);
            });
        }
    }

    pub fn shared_cache() -> &'static FolderSizeCache {
        static CACHE: OnceLock<FolderSizeCache> = OnceLock::new();
        CACHE.get_or_init(|| FolderSizeCache::new(PERSIST_LIMIT))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn tree(tag: &str) -> PathBuf {
            let root = std::env::temp_dir().join(format!("rf-linux-fsize-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("a/b")).unwrap();
            std::fs::create_dir_all(root.join("empty")).unwrap();
            std::fs::write(root.join("x.bin"), vec![1u8; 1000]).unwrap();
            std::fs::write(root.join("a/y.bin"), vec![2u8; 5000]).unwrap();
            std::fs::write(root.join("a/b/z.bin"), vec![3u8; 70_000]).unwrap();
            root
        }

        #[test]
        fn sums_a_tree_and_counts_its_folders() {
            let root = tree("sum");
            let s = folder_size(&root, &|| false, &mut |_| {}).unwrap();
            assert_eq!((s.bytes, s.files, s.dirs), (76_000, 3, 3));
            assert!(s.allocated.is_some_and(|a| a >= s.bytes), "block sizes: {s:?}");
            std::fs::remove_dir_all(&root).unwrap();
        }

        #[test]
        fn cancel_and_missing() {
            let root = tree("cancel");
            let e = folder_size(&root, &|| true, &mut |_| {}).unwrap_err();
            assert!(e.downcast_ref::<Cancelled>().is_some(), "{e}");
            assert!(folder_size(Path::new("/definitely/not/here/rf"), &|| false, &mut |_| {}).is_err());
            std::fs::remove_dir_all(&root).unwrap();
        }

        fn wait(b: &SizeBatch) {
            let t = Instant::now();
            while !b.finished() {
                assert!(t.elapsed() < Duration::from_secs(10), "batch did not finish");
                std::thread::sleep(Duration::from_millis(2));
            }
        }

        #[test]
        fn a_batch_sizes_each_folder() {
            let (r1, r2) = (tree("batch1"), tree("batch2"));
            std::fs::write(r2.join("extra.bin"), vec![0u8; 24_000]).unwrap();
            let missing = PathBuf::from("/definitely/not/here/rf");
            let b = SizeBatch::start(vec![r1.clone(), r2.clone(), r1.join("empty"), missing]);
            wait(&b);
            let got = |i| match b.state(i) {
                SizeState::Done(s) => (s.bytes, s.files, s.dirs),
                s => panic!("{s:?}"),
            };
            assert_eq!(got(0), (76_000, 3, 3));
            assert_eq!(got(1), (100_000, 4, 3));
            assert_eq!(got(2), (0, 0, 0));
            assert_eq!(got(3), (0, 0, 0), "unreadable: empty, but finished");
            std::fs::remove_dir_all(&r1).unwrap();
            std::fs::remove_dir_all(&r2).unwrap();
        }

        #[test]
        fn the_cache_remembers_forgets_upwards_and_reads_back_provisional() {
            let root = tree("cache");
            let c = FolderSizeCache::new(10);
            let s = c.get_or_compute(&root, &|| false, &mut |_| {}).unwrap();
            assert_eq!(c.get(&root), Some(s));
            assert_eq!(c.provisional(&root), None);
            // a change deep inside forgets every folder above, not the ones beside
            let beside = root.join("empty");
            c.insert(&beside, FolderSize::default());
            c.invalidate_up(&root.join("a/b"));
            assert_eq!(c.get(&root), None);
            assert_eq!(c.get(&root.join("a")), None);
            assert_eq!(c.get(&beside), Some(FolderSize::default()));
            // what the file holds is shown, but measured again when asked for
            let file = root.join("foldersizes.bin");
            c.insert(&root, s);
            c.save_to(&file, 100).unwrap();
            let d = FolderSizeCache::new(10);
            assert!(d.load_from(&file) >= 1);
            assert_eq!(d.get(&root), None);
            assert_eq!(d.provisional(&root), Some(s));
            std::fs::remove_dir_all(&root).unwrap();
        }
    }
}

pub mod git {
    //! Git integration for the details view (per-file state column / colours) and the status bar
    //! (branch, ahead/behind). Shells out to the user's `git` with `status --porcelain=v2 -z`
    //! instead of linking libgit2: no extra binary size, and identical results to the command line
    //! (ignore rules, submodules, sparse checkout, ...). Blocking: call off the UI thread.

    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use anyhow::{Context, Result, bail};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum FileState { Modified, Added, Deleted, Renamed, Untracked, Ignored, Conflicted }

    impl FileState {
        /// Priority when folding several descendants into one folder state.
        fn rank(self) -> u8 {
            match self {
                FileState::Conflicted => 4,
                FileState::Modified | FileState::Added | FileState::Deleted | FileState::Renamed => 3,
                FileState::Untracked => 2,
                FileState::Ignored => 1,
            }
        }
        pub fn label(self) -> &'static str {
            match self {
                Self::Modified => "M",
                Self::Added => "A",
                Self::Deleted => "D",
                Self::Renamed => "R",
                Self::Untracked => "?",
                Self::Ignored => "!",
                Self::Conflicted => "U",
            }
        }
    }

    #[derive(Debug, Clone, Default)]
    pub struct GitStatus {
        /// Repository root the paths below are relative to.
        pub root: PathBuf,
        /// Current branch, or `HEAD (abc1234)` when detached.
        pub branch: String,
        pub ahead: u32,
        pub behind: u32,
        /// Repo-relative path -> state. Untracked / ignored folders appear as one entry for the
        /// whole folder (git collapses them), not per file.
        pub files: HashMap<PathBuf, FileState>,
        /// Derived: repo-relative folder -> aggregated state of tracked-or-untracked descendants
        /// (ignored descendants do not propagate). Built by [`GitStatus::reindex`].
        pub dirs: HashMap<PathBuf, FileState>,
    }

    impl GitStatus {
        /// Rebuilds [`dirs`](Self::dirs) from [`files`](Self::files). Call after editing `files`.
        pub fn reindex(&mut self) {
            let mut dirs: HashMap<PathBuf, FileState> = HashMap::new();
            for (p, &st) in &self.files {
                if st == FileState::Ignored {
                    continue;
                }
                // Any change below a folder shows the folder as Modified; Untracked / Conflicted stay.
                let folded = match st {
                    FileState::Conflicted => FileState::Conflicted,
                    FileState::Untracked => FileState::Untracked,
                    _ => FileState::Modified,
                };
                for a in p.ancestors().skip(1) {
                    if a.as_os_str().is_empty() {
                        break;
                    }
                    dirs.entry(a.to_path_buf())
                        .and_modify(|cur| {
                            if folded.rank() > cur.rank() || (folded.rank() == cur.rank() && folded == FileState::Modified) {
                                *cur = folded;
                            }
                        })
                        .or_insert(folded);
                }
            }
            self.dirs = dirs;
        }

        /// True when nothing differs from HEAD (ignored files do not count).
        pub fn is_clean(&self) -> bool {
            self.files.values().all(|&s| s == FileState::Ignored)
        }
    }

    // ------------------------------------------------------------------------------------------------------------------
    // Running git
    // ------------------------------------------------------------------------------------------------------------------

    fn command(root: &Path) -> std::process::Command {
        let mut c = crate::git_program::command();
        c.arg("-C").arg(root).env("GIT_TERMINAL_PROMPT", "0").stdin(std::process::Stdio::null());
        c
    }

    fn output(root: &Path, args: &[&str]) -> Result<std::process::Output> {
        let out = command(root).args(args).output().with_context(|| format!("git {} could not be started", args.join(" ")))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            bail!("git {}: {}", args.join(" "), err.trim());
        }
        Ok(out)
    }

    fn text(root: &Path, args: &[&str]) -> Result<String> {
        Ok(String::from_utf8_lossy(&output(root, args)?.stdout).into_owned())
    }

    fn run(root: &Path, args: &[&str]) -> Result<()> {
        output(root, args).map(|_| ())
    }

    /// Runs a command that can take long (fetch, pull, push, clone), giving its stderr lines to `on_progress`.
    fn run_progress(root: &Path, args: &[&str], on_progress: &mut dyn FnMut(&str)) -> Result<()> {
        use std::io::Read as _;
        use std::process::Stdio;
        let mut child = command(root)
            .args(args)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("git {} could not be started", args.join(" ")))?;
        if let Some(mut err) = child.stderr.take() {
            let mut buf = [0u8; 4096];
            let mut line: Vec<u8> = Vec::new();
            loop {
                let n = err.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                for &b in &buf[..n] {
                    // git writes its progress with carriage returns
                    if b == b'\n' || b == b'\r' {
                        if !line.is_empty() {
                            let text = String::from_utf8_lossy(&line).trim().to_string();
                            if !text.is_empty() {
                                on_progress(&text);
                            }
                            line.clear();
                        }
                    } else {
                        line.push(b);
                    }
                }
            }
            if !line.is_empty() {
                on_progress(String::from_utf8_lossy(&line).trim());
            }
        }
        let status = child.wait()?;
        if !status.success() {
            bail!("git {} ended with {status}", args.join(" "));
        }
        Ok(())
    }

    fn current_branch(root: &Path) -> Option<String> {
        let name = text(root, &["rev-parse", "--abbrev-ref", "HEAD"]).ok()?.trim().to_string();
        (!name.is_empty() && name != "HEAD").then_some(name)
    }

    fn upstream_of(root: &Path, branch: &str) -> Option<String> {
        let up = format!("{branch}@{{upstream}}");
        let name = text(root, &["rev-parse", "--abbrev-ref", &up]).ok()?.trim().to_string();
        (!name.is_empty()).then_some(name)
    }

    fn remotes(root: &Path) -> Result<Vec<String>> {
        Ok(text(root, &["remote"])?.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())
    }

    fn require_remote(root: &Path) -> Result<Vec<String>> {
        let remotes = remotes(root)?;
        if remotes.is_empty() {
            bail!("this repository has no remote");
        }
        Ok(remotes)
    }

    // ------------------------------------------------------------------------------------------------------------------
    // Reading
    // ------------------------------------------------------------------------------------------------------------------

    /// Walks up from `dir` looking for a `.git` entry (directory, or file for worktrees and submodules).
    pub fn repo_root(dir: &Path) -> Option<PathBuf> {
        dir.ancestors().find(|a| a.join(".git").exists()).map(Path::to_path_buf)
    }

    pub fn status(repo_root: &Path) -> Result<GitStatus> {
        let raw = output(repo_root, &["status", "--porcelain=v2", "--branch", "-z"])?.stdout;
        Ok(parse_porcelain_v2(repo_root, &raw))
    }

    fn map_xy(kind: char, x: char, y: char) -> FileState {
        if kind == '2' {
            FileState::Renamed
        } else if x == 'D' || y == 'D' {
            FileState::Deleted
        } else if x == 'A' || y == 'A' {
            FileState::Added
        } else {
            FileState::Modified
        }
    }

    /// Parses `git status --porcelain=v2 --branch -z` output. Tolerant: unknown or malformed
    /// records are skipped.
    pub fn parse_porcelain_v2(root: &Path, raw: &[u8]) -> GitStatus {
        let text = String::from_utf8_lossy(raw);
        let mut st = GitStatus { root: root.to_path_buf(), ..Default::default() };
        let mut oid = String::new();
        let mut recs = text.split('\0');
        while let Some(rec) = recs.next() {
            if rec.is_empty() {
                continue;
            }
            if let Some(h) = rec.strip_prefix("# ") {
                if let Some(v) = h.strip_prefix("branch.oid ") {
                    oid = v.to_string();
                } else if let Some(v) = h.strip_prefix("branch.head ") {
                    st.branch = v.to_string();
                } else if let Some(v) = h.strip_prefix("branch.ab ") {
                    for tok in v.split_whitespace() {
                        if let Some(n) = tok.strip_prefix('+') {
                            st.ahead = n.parse().unwrap_or(0);
                        } else if let Some(n) = tok.strip_prefix('-') {
                            st.behind = n.parse().unwrap_or(0);
                        }
                    }
                }
                continue;
            }
            let mut chars = rec.chars();
            let kind = chars.next().unwrap_or(' ');
            let (state, path) = match kind {
                '1' => {
                    // 1 XY sub mH mI mW hH hI path  (path may contain spaces => splitn(9))
                    let f: Vec<&str> = rec.splitn(9, ' ').collect();
                    if f.len() < 9 {
                        continue;
                    }
                    let mut xy = f[1].chars();
                    (map_xy('1', xy.next().unwrap_or('.'), xy.next().unwrap_or('.')), f[8])
                }
                '2' => {
                    // 2 XY sub mH mI mW hH hI Xscore path \0 origPath
                    let f: Vec<&str> = rec.splitn(10, ' ').collect();
                    let _orig = recs.next(); // consumed: the old path is not a separate record
                    if f.len() < 10 {
                        continue;
                    }
                    (FileState::Renamed, f[9])
                }
                'u' => {
                    // u XY sub m1 m2 m3 mW h1 h2 h3 path
                    let f: Vec<&str> = rec.splitn(11, ' ').collect();
                    if f.len() < 11 {
                        continue;
                    }
                    (FileState::Conflicted, f[10])
                }
                '?' => match rec.get(2..) {
                    Some(p) => (FileState::Untracked, p),
                    None => continue,
                },
                '!' => match rec.get(2..) {
                    Some(p) => (FileState::Ignored, p),
                    None => continue,
                },
                _ => continue,
            };
            let p = path.trim_end_matches('/');
            if !p.is_empty() {
                st.files.insert(PathBuf::from(p), state);
            }
        }
        if st.branch == "(detached)" {
            let short: String = oid.chars().take(7).collect();
            st.branch = if short.is_empty() { "HEAD".into() } else { format!("HEAD ({short})") };
        }
        st.reindex();
        st
    }

    /// `path` relative to `root` (the root itself is the empty path).
    fn rel_to(root: &Path, path: &Path) -> Option<PathBuf> {
        path.strip_prefix(root).ok().map(Path::to_path_buf)
    }

    /// State of the entry `name` inside the listed folder `dir` (absolute path inside the repo).
    pub fn state_for_child(status: &GitStatus, dir: &Path, name: &str) -> Option<FileState> {
        let child = rel_to(&status.root, dir)?.join(name);
        if let Some(&s) = status.files.get(&child) {
            return Some(s);
        }
        // Inside a collapsed untracked / ignored folder?
        for a in child.ancestors().skip(1) {
            if a.as_os_str().is_empty() {
                break;
            }
            if let Some(&s @ (FileState::Untracked | FileState::Ignored)) = status.files.get(a) {
                return Some(s);
            }
        }
        status.dirs.get(&child).copied()
    }

    /// The different states the direct children of `dir` show, found from the status alone.
    pub fn states_in(status: &GitStatus, dir: &Path) -> Vec<FileState> {
        let Some(rel) = rel_to(&status.root, dir) else { return Vec::new() };
        let mut out: Vec<FileState> = Vec::new();
        let mut add = |s: FileState| {
            if !out.contains(&s) {
                out.push(s);
            }
        };
        for a in rel.ancestors().take_while(|a| !a.as_os_str().is_empty()) {
            if let Some(&s @ (FileState::Untracked | FileState::Ignored)) = status.files.get(a) {
                add(s);
            }
        }
        for (p, s) in status.files.iter().chain(status.dirs.iter()) {
            if p.parent() == Some(rel.as_path()) {
                add(*s);
            }
        }
        out
    }

    #[derive(Debug, Clone)]
    pub struct Branch {
        pub name: String,
        pub is_remote: bool,
        pub is_head: bool,
        pub upstream: Option<String>,
        pub ahead: u32,
        pub behind: u32,
    }

    /// "[ahead 1, behind 2]" (or "[gone]") as numbers.
    fn track(s: &str) -> (u32, u32) {
        let (mut ahead, mut behind) = (0, 0);
        for part in s.trim_matches(['[', ']']).split(',') {
            let part = part.trim();
            if let Some(n) = part.strip_prefix("ahead ") {
                ahead = n.parse().unwrap_or(0);
            } else if let Some(n) = part.strip_prefix("behind ") {
                behind = n.parse().unwrap_or(0);
            }
        }
        (ahead, behind)
    }

    pub fn branches(root: &Path) -> Result<Vec<Branch>> {
        let out = text(
            root,
            &["branch", "--all", "--format=%(refname)%00%(refname:short)%00%(upstream:short)%00%(upstream:track)%00%(HEAD)"],
        )?;
        let mut v = Vec::new();
        for line in out.lines() {
            let f: Vec<&str> = line.split('\0').collect();
            if f.len() < 5 || f[0].is_empty() {
                continue;
            }
            let name = f[1].to_string();
            // origin/HEAD is a symbol, not a branch
            if name.ends_with("/HEAD") {
                continue;
            }
            let (ahead, behind) = track(f[3]);
            v.push(Branch {
                name,
                is_remote: f[0].starts_with("refs/remotes/"),
                is_head: f[4] == "*",
                upstream: (!f[2].is_empty()).then(|| f[2].to_string()),
                ahead,
                behind,
            });
        }
        // the current one first, then the local ones, then the remote ones
        v.sort_by(|a, b| (!a.is_head, a.is_remote, a.name.to_lowercase()).cmp(&(!b.is_head, b.is_remote, b.name.to_lowercase())));
        Ok(v)
    }

    // ------------------------------------------------------------------------------------------------------------------
    // Changing
    // ------------------------------------------------------------------------------------------------------------------

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CheckoutMode { Normal, Stash, Discard }

    fn switch_to(root: &Path, branch: &str, discard: bool) -> Result<()> {
        let mut args = vec!["checkout"];
        if discard {
            args.push("-f");
        }
        args.push(branch);
        match run(root, &args) {
            Ok(()) => Ok(()),
            Err(first) if !discard && branch.contains('/') => {
                // a remote branch: a local branch of the last part follows it
                let local = branch.rsplit('/').next().unwrap_or(branch);
                run(root, &["checkout", "-b", local, "--track", branch]).map_err(|_| first)
            }
            Err(e) => Err(e),
        }
    }

    pub fn checkout(root: &Path, branch: &str, mode: CheckoutMode) -> Result<()> {
        match mode {
            CheckoutMode::Normal => switch_to(root, branch, false),
            CheckoutMode::Discard => switch_to(root, branch, true),
            CheckoutMode::Stash => {
                let dirty = !text(root, &["status", "--porcelain"])?.trim().is_empty();
                if dirty {
                    run(root, &["stash", "push", "--include-untracked", "-m", "rustyfiles checkout"])?;
                }
                if let Err(e) = switch_to(root, branch, false) {
                    if dirty {
                        let _ = run(root, &["stash", "pop"]);
                    }
                    return Err(e);
                }
                if dirty {
                    run(root, &["stash", "pop"]).context("the branch changed but the stashed changes could not be put back (they are in git stash)")?;
                }
                Ok(())
            }
        }
    }

    /// Local check mirroring `git check-ref-format --branch` (without spawning git).
    pub fn is_valid_branch_name(name: &str) -> bool {
        if name.is_empty() || name == "@" || name.starts_with('-') || name.starts_with('/') {
            return false;
        }
        if name.ends_with('/') || name.ends_with(".lock") || name.ends_with('.') {
            return false;
        }
        if name.contains("..") || name.contains("@{") || name.contains("//") {
            return false;
        }
        !name.chars().any(|c| c.is_control() || " ~^:?*[\\".contains(c)) && !name.split('/').any(|p| p.is_empty() || p.starts_with('.'))
    }

    pub fn create_branch(root: &Path, name: &str, from: Option<&str>, checkout: bool) -> Result<()> {
        if !is_valid_branch_name(name) {
            bail!("invalid branch name: {name}");
        }
        if let Some(f) = from
            && (f.is_empty() || f.starts_with('-'))
        {
            bail!("invalid starting point: {f}");
        }
        let mut args: Vec<&str> = if checkout { vec!["switch", "-c", name] } else { vec!["branch", name] };
        if let Some(f) = from {
            args.push(f);
        }
        run(root, &args)
    }

    pub fn delete_branch(root: &Path, name: &str, force: bool) -> Result<()> {
        if name.is_empty() || name.starts_with('-') {
            bail!("invalid branch name: {name}");
        }
        run(root, &["branch", if force { "-D" } else { "-d" }, name]).context("the branch could not be deleted")
    }

    pub fn fetch(root: &Path, on_progress: &mut dyn FnMut(&str)) -> Result<()> {
        require_remote(root)?;
        run_progress(root, &["fetch", "--all", "--prune", "--progress"], on_progress)
    }

    /// `git pull --no-edit` (merging unless the user configured `pull.rebase`).
    pub fn pull(root: &Path, on_progress: &mut dyn FnMut(&str)) -> Result<()> {
        require_remote(root)?;
        let Some(branch) = current_branch(root) else {
            bail!("cannot pull on a detached HEAD");
        };
        if upstream_of(root, &branch).is_none() {
            bail!("'{branch}' follows no remote branch");
        }
        let has_rebase = std::process::Command::new(crate::git_program::program())
            .current_dir(root)
            .args(["config", "--get", "pull.rebase"])
            .output()
            .is_ok_and(|o| o.status.success());
        let mut args = vec!["pull", "--no-edit", "--progress"];
        if !has_rebase {
            args.insert(0, "-c");
            args.insert(1, "pull.rebase=false");
        }
        run_progress(root, &args, on_progress)
    }

    pub fn push(root: &Path, on_progress: &mut dyn FnMut(&str)) -> Result<()> {
        let remotes = require_remote(root)?;
        let Some(branch) = current_branch(root) else {
            bail!("cannot push a detached HEAD");
        };
        let mut args: Vec<String> = vec!["push".into(), "--progress".into()];
        if upstream_of(root, &branch).is_none() {
            let remote = remotes.iter().find(|r| *r == "origin").unwrap_or(&remotes[0]);
            args.extend(["-u".to_string(), remote.clone(), branch.clone()]);
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        run_progress(root, &args, on_progress)
    }

    pub fn sync(root: &Path, on_progress: &mut dyn FnMut(&str)) -> Result<()> {
        require_remote(root)?;
        if let Some(b) = current_branch(root)
            && upstream_of(root, &b).is_some()
        {
            pull(root, on_progress)?;
        }
        push(root, on_progress)
    }

    /// URL of `origin` (or the first remote); `None` when there is no remote.
    pub fn remote_url(root: &Path) -> Option<String> {
        let remotes = remotes(root).ok()?;
        let remote = remotes.iter().find(|r| *r == "origin").or(remotes.first())?;
        let url = text(root, &["remote", "get-url", remote]).ok()?.trim().to_string();
        (!url.is_empty()).then_some(url)
    }

    pub fn connect_remote(root: &Path, url: &str) -> Result<()> {
        let url = url.trim();
        if url.is_empty() {
            bail!("the repository address is empty");
        }
        // (an address is never an option of `git remote`: a private security report)
        if url.starts_with('-') {
            bail!("the repository address is invalid");
        }
        let verb = if remotes(root)?.iter().any(|r| r == "origin") { "set-url" } else { "add" };
        run(root, &["remote", verb, "--", "origin", url]).context("the remote could not be connected")
    }

    pub fn has_changes(root: &Path) -> bool {
        !text(root, &["status", "--porcelain"]).map(|t| t.trim().is_empty()).unwrap_or(true)
    }

    pub fn commit_all(root: &Path, message: &str) -> Result<()> {
        run(root, &["add", "-A"])?;
        run(root, &["commit", "-m", message])
    }

    pub fn init(dir: &Path) -> Result<()> {
        std::fs::create_dir_all(dir)?;
        run(dir, &["init"])
    }

    /// Clones `url` into a new folder under `dest_parent` and gives it.
    pub fn clone(url: &str, dest_parent: &Path, on_progress: &mut dyn FnMut(&str)) -> Result<PathBuf> {
        let url = url.trim();
        if url.is_empty() {
            bail!("the repository address is empty");
        }
        let last = url.trim_end_matches(['/', '\\']).rsplit(['/', '\\', ':']).next().unwrap_or("");
        let name = last.strip_suffix(".git").unwrap_or(last);
        let name = if name.is_empty() { "repo" } else { name };
        std::fs::create_dir_all(dest_parent).context("the destination folder could not be made")?;
        run_progress(dest_parent, &["clone", "--progress", "--", url, name], on_progress)?;
        Ok(dest_parent.join(name))
    }

    #[derive(Debug, Clone)]
    pub struct Commit {
        pub sha: String,
        pub message: String,
        pub author: String,
        pub time_ms: i64,
    }

    pub fn last_commit(root: &Path, path: Option<&Path>) -> Option<Commit> {
        let mut args = vec!["log", "-1", "--format=%h%x00%s%x00%an%x00%ct"];
        if let Some(p) = path {
            args.push("--");
            args.push(p.to_str()?);
        }
        let out = output(root, &args).ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let f: Vec<&str> = text.trim_end_matches(['\r', '\n']).split('\0').collect();
        if f.len() < 4 || f[0].is_empty() {
            return None;
        }
        Some(Commit { sha: f[0].into(), message: f[1].into(), author: f[2].into(), time_ms: f[3].trim().parse::<i64>().ok()?.saturating_mul(1000) })
    }

    /// The latest commit touching each of `names` (children of `dir`), from one `git log` streamed
    /// newest first and stopped as soon as every name is found (or after `max_commits`).
    pub fn last_commits_of_children(root: &Path, dir: &Path, names: &[String], max_commits: usize) -> HashMap<String, Commit> {
        use std::io::BufRead as _;
        use std::process::Stdio;
        let mut out = HashMap::new();
        let Some(rel) = rel_to(root, dir) else { return out };
        let prefix = if rel.as_os_str().is_empty() { String::new() } else { format!("{}/", rel.display()) };
        let wanted: HashMap<String, &String> = names.iter().map(|n| (n.to_lowercase(), n)).collect();
        if wanted.is_empty() {
            return out;
        }
        let mut child = match command(root)
            .args(["-c", "core.quotepath=false", "log", "--no-renames", "--name-only", "--format=%x01%h%x1f%s%x1f%an%x1f%ct", "--"])
            .arg(if rel.as_os_str().is_empty() { ".".to_string() } else { rel.display().to_string() })
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(c) => c,
            Err(_) => return out,
        };
        let Some(stdout) = child.stdout.take() else { return out };
        let mut current: Option<Commit> = None;
        let mut commits = 0usize;
        for line in std::io::BufReader::new(stdout).split(b'\n') {
            let Ok(line) = line else { break };
            let line = String::from_utf8_lossy(&line);
            let line = line.trim_end_matches('\r');
            if let Some(h) = line.strip_prefix('\u{1}') {
                commits += 1;
                if commits > max_commits {
                    break;
                }
                let f: Vec<&str> = h.split('\u{1f}').collect();
                current = (f.len() >= 4).then(|| Commit {
                    sha: f[0].into(),
                    message: f[1].into(),
                    author: f[2].into(),
                    time_ms: f[3].trim().parse::<i64>().unwrap_or(0).saturating_mul(1000),
                });
                continue;
            }
            let (Some(cm), Some(rest)) = (&current, line.strip_prefix(prefix.as_str())) else { continue };
            let first = rest.split('/').next().unwrap_or("");
            if first.is_empty() {
                continue;
            }
            // git reports paths in its own case; a name is found in any case
            if let Some(name) = wanted.get(&first.to_lowercase()) {
                out.entry((*name).clone()).or_insert_with(|| cm.clone());
            }
            if out.len() == wanted.len() {
                break;
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn repo(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-linux-git-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            run(&d, &["init", "-q"]).unwrap();
            run(&d, &["config", "user.email", "test@example.com"]).unwrap();
            run(&d, &["config", "user.name", "Test"]).unwrap();
            d
        }

        #[test]
        fn a_repository_is_found_from_a_folder_inside_it() {
            let d = repo("root");
            let sub = d.join("a/b");
            std::fs::create_dir_all(&sub).unwrap();
            assert_eq!(repo_root(&sub), Some(d.clone()));
            assert_eq!(repo_root(Path::new("/")), None);
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn status_names_the_branch_and_each_file_state() {
            let d = repo("status");
            std::fs::write(d.join("kept.txt"), b"one").unwrap();
            run(&d, &["add", "."]).unwrap();
            run(&d, &["commit", "-qm", "first"]).unwrap();
            std::fs::write(d.join("kept.txt"), b"two").unwrap();
            std::fs::write(d.join("new.txt"), b"x").unwrap();
            std::fs::write(d.join("gone.txt"), b"x").unwrap();
            run(&d, &["add", "gone.txt"]).unwrap();
            std::fs::remove_file(d.join("gone.txt")).unwrap();
            let st = status(&d).unwrap();
            assert!(st.branch == "main" || st.branch == "master", "{}", st.branch);
            assert_eq!(st.files.get(Path::new("kept.txt")), Some(&FileState::Modified));
            assert_eq!(st.files.get(Path::new("new.txt")), Some(&FileState::Untracked));
            assert_eq!(st.files.get(Path::new("gone.txt")), Some(&FileState::Deleted));
            assert!(!st.is_clean());
            assert_eq!(state_for_child(&st, &d, "kept.txt"), Some(FileState::Modified));
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn porcelain_v2_records_are_parsed() {
            let raw = b"# branch.oid abc123\0# branch.head main\0# branch.ab +2 -3\01 .M N... 100644 100644 100644 aaa bbb dir/modified.txt\0? untracked.txt\0";
            let st = parse_porcelain_v2(Path::new("/repo"), raw);
            assert_eq!((st.branch.as_str(), st.ahead, st.behind), ("main", 2, 3));
            assert_eq!(st.files.get(Path::new("dir/modified.txt")), Some(&FileState::Modified));
            assert_eq!(st.files.get(Path::new("untracked.txt")), Some(&FileState::Untracked));
            assert_eq!(st.dirs.get(Path::new("dir")), Some(&FileState::Modified));
        }

        #[test]
        fn branches_are_made_switched_and_deleted() {
            let d = repo("branches");
            std::fs::write(d.join("a.txt"), b"x").unwrap();
            run(&d, &["add", "."]).unwrap();
            run(&d, &["commit", "-qm", "first"]).unwrap();
            create_branch(&d, "feature", None, true).unwrap();
            let list = branches(&d).unwrap();
            assert!(list.iter().any(|b| b.name == "feature" && b.is_head));
            assert!(!is_valid_branch_name("bad name") && !is_valid_branch_name("a..b") && is_valid_branch_name("good/one"));
            checkout(&d, "main", CheckoutMode::Normal).or_else(|_| checkout(&d, "master", CheckoutMode::Normal)).unwrap();
            delete_branch(&d, "feature", true).unwrap();
            assert!(!branches(&d).unwrap().iter().any(|b| b.name == "feature"));
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_remote_can_be_connected_and_read() {
            let d = repo("remote");
            assert_eq!(remote_url(&d), None);
            connect_remote(&d, "https://example.com/me/repo.git").unwrap();
            assert_eq!(remote_url(&d).as_deref(), Some("https://example.com/me/repo.git"));
            connect_remote(&d, "https://example.com/me/other.git").unwrap();
            assert_eq!(remote_url(&d).as_deref(), Some("https://example.com/me/other.git"));
            assert!(connect_remote(&d, "-oops").is_err());
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn commits_are_made_and_read_back_per_child() {
            let d = repo("commits");
            std::fs::create_dir_all(d.join("src/one")).unwrap();
            std::fs::create_dir_all(d.join("src/two")).unwrap();
            std::fs::write(d.join("src/one/a.txt"), b"a").unwrap();
            run(&d, &["add", "."]).unwrap();
            run(&d, &["commit", "-qm", "one"]).unwrap();
            std::fs::write(d.join("src/two/b.txt"), b"b").unwrap();
            run(&d, &["add", "."]).unwrap();
            run(&d, &["commit", "-qm", "two"]).unwrap();
            let last = last_commit(&d, None).unwrap();
            assert_eq!(last.message, "two");
            assert!(last.time_ms > 0);
            let names = vec!["one".to_string(), "two".to_string(), "never".to_string()];
            let m = last_commits_of_children(&d, &d.join("src"), &names, 50);
            assert_eq!(m.get("one").map(|c| c.message.as_str()), Some("one"));
            assert_eq!(m.get("two").map(|c| c.message.as_str()), Some("two"));
            assert!(!m.contains_key("never"));
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_clone_makes_its_folder() {
            let src = repo("clone-src");
            std::fs::write(src.join("a.txt"), b"x").unwrap();
            run(&src, &["add", "."]).unwrap();
            run(&src, &["commit", "-qm", "first"]).unwrap();
            let parent = std::env::temp_dir().join(format!("rf-linux-git-clone-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&parent);
            std::fs::create_dir_all(&parent).unwrap();
            let url = src.to_string_lossy().into_owned();
            let dest = clone(&url, &parent, &mut |_| {}).unwrap();
            assert!(dest.join("a.txt").is_file());
            assert!(repo_root(&dest).is_some());
            let _ = std::fs::remove_dir_all(&parent);
            let _ = std::fs::remove_dir_all(&src);
        }
    }
}

pub mod git_program {
    //! Which `git` the app runs: the one the user chose in Settings, else `git` from $PATH.

    use parking_lot::Mutex;

    static PROGRAM: Mutex<Option<String>> = Mutex::new(None);

    /// The program to run (`git` when none was chosen).
    pub(crate) fn program() -> String {
        PROGRAM.lock().clone().filter(|p| !p.trim().is_empty()).unwrap_or_else(|| "git".into())
    }

    /// A command for it.
    pub(crate) fn command() -> std::process::Command {
        std::process::Command::new(program())
    }

    pub fn set(program: &str) {
        *PROGRAM.lock() = Some(program.trim().to_string());
    }

    pub fn peek(_setting: &str) -> (Option<Option<String>>, bool) {
        let p = PROGRAM.lock().clone().filter(|p| !p.is_empty());
        (Some(p), true)
    }

    pub fn refresh(_setting: &str) -> bool {
        false
    }

    pub fn forget(_setting: &str) {
        *PROGRAM.lock() = None;
    }
}

pub mod handover {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    use crate::single_instance::{InstanceGuard, Role};

    pub struct Limits {
        pub connect: Duration,
        pub stall: Duration,
        pub exit_wait: Duration,
    }

    pub const LIMITS: Limits = Limits {
        connect: Duration::from_secs(2),
        stall: Duration::from_secs(5),
        exit_wait: Duration::from_secs(5),
    };

    pub struct Gate {
        leaving: AtomicBool,
    }

    impl Gate {
        pub const fn new() -> Gate { Gate { leaving: AtomicBool::new(false) } }
        pub fn admit(&self) -> bool { !self.leaving.load(Ordering::Relaxed) }
        pub fn finished(&self) -> bool { false }
        pub fn try_leave(&self) -> bool {
            self.leaving.store(true, Ordering::Relaxed);
            true
        }
        pub fn leave_now(&self) { self.leaving.store(true, Ordering::Relaxed); }
        pub fn is_leaving(&self) -> bool { self.leaving.load(Ordering::Relaxed) }
        pub fn stay(&self) { self.leaving.store(false, Ordering::Relaxed); }
    }

    pub static GATE: Gate = Gate::new();
    /// For the sockets of programs that never leave half-way (DirectLook, the dock's search): always admits.
    pub static OPEN: Gate = Gate::new();

    /// Whether `RUSTYFILES_TRACE_HANDOVER` is on, as on Windows; the steps then go to the log.
    pub fn tracing() -> bool { std::env::var_os("RUSTYFILES_TRACE_HANDOVER").is_some() }
    pub fn trace(step: &str) {
        if tracing() {
            log::info!("handover: {step}");
        }
    }

    // One running rustyfiles per user: a second launch hands its folder to the first through a Unix socket in
    // $XDG_RUNTIME_DIR and ends (the Windows side does this with a named pipe). A line goes over, a line ("ok" or
    // "no") comes back. Issue 2: without it every folder opened from another program was a new process.
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::PathBuf;

    /// The socket each first instance listens on, by app name, from `acquire_in` until `serve_with` takes it.
    static LISTENERS: parking_lot::Mutex<Vec<(String, UnixListener)>> = parking_lot::Mutex::new(Vec::new());

    fn take_listener(app: &str) -> Option<UnixListener> {
        let mut l = LISTENERS.lock();
        let i = l.iter().position(|(a, _)| a == app)?;
        Some(l.remove(i).1)
    }

    /// Binds `app`'s socket for `serve_with` to take, taking over one a crash left behind.
    pub(crate) fn bind(app: &str) {
        if let Some(l) = listen(app) {
            LISTENERS.lock().push((app.to_string(), l));
        }
    }
    fn listen(app: &str) -> Option<UnixListener> {
        let path = socket_path(app);
        let _ = std::fs::remove_file(&path);
        let l = UnixListener::bind(&path).map_err(|e| log::warn!("single instance socket {}: {e}", path.display())).ok()?;
        // only this user may hand folders over (the socket falls back to the shared temp folder without $XDG_RUNTIME_DIR)
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
        Some(l)
    }
    #[cfg(test)]
    pub(crate) fn unbind(app: &str) { let _ = std::fs::remove_file(socket_path(app)); }
    /// Sends one line to `app`: None when nobody listens, else whether it answered "ok".
    pub(crate) fn send_line(app: &str, message: &str, limit: Duration) -> Option<bool> {
        send(app, message, &Limits { connect: limit, stall: limit, exit_wait: limit })
    }

    pub(crate) fn socket_path(app: &str) -> PathBuf {
        let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        dir.join(format!("{app}-{}.sock", unsafe { libc::getuid() }))
    }

    pub struct Ack(Option<UnixStream>);
    impl Ack {
        fn answer(&mut self, word: &str) -> bool {
            self.0.take().is_some_and(|mut s| s.write_all(word.as_bytes()).is_ok())
        }
        /// (the return is whether a quit was held back for this request: never here, `Gate::try_leave` holds none back)
        pub fn done(mut self) -> bool { self.answer("ok\n"); false }
        pub fn refuse(mut self) -> bool { trace("first: request refused, the second launch shows it itself"); self.answer("no\n"); false }
    }
    impl Drop for Ack {
        fn drop(&mut self) { let _ = self.answer("ok\n"); }
    }

    pub fn serve(on_message: impl Fn(String, Ack) + Send + Sync + 'static) { serve_with("rustyfiles", &GATE, on_message) }
    pub fn serve_with(app: &str, gate: &'static Gate, on_message: impl Fn(String, Ack) + Send + Sync + 'static) {
        // (a program that took no socket in `acquire_in`, such as the dock's search, makes it here)
        let Some(listener) = take_listener(app).or_else(|| listen(app)) else { return };
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(LIMITS.connect));
                let mut line = String::new();
                if BufReader::new(&stream).read_line(&mut line).is_err() {
                    continue;
                }
                let msg = line.trim_end_matches(['\r', '\n']).to_string();
                let mut ack = Ack(Some(stream));
                if !gate.admit() {
                    ack.answer("no\n");
                    continue;
                }
                on_message(msg, ack);
            }
        });
    }

    fn send(app: &str, message: &str, lim: &Limits) -> Option<bool> {
        let mut s = UnixStream::connect(socket_path(app)).ok()?;
        let _ = s.set_write_timeout(Some(lim.connect));
        let _ = s.set_read_timeout(Some(lim.stall));
        s.write_all(format!("{}\n", message.replace('\n', " ")).as_bytes()).ok()?;
        let mut reply = String::new();
        BufReader::new(&s).read_line(&mut reply).ok()?;
        Some(reply.trim() == "ok")
    }

    /// The class of our window as the compositors name it: the binary's ("rustyfiles"), and the desktop
    /// entry's `StartupWMClass` some of them use ("com.rustyfiles.linux").
    const WINDOW_CLASSES: [&str; 2] = ["rustyfiles", "com.rustyfiles.linux"];

    /// The KWin script that brings our window forward: it unminimizes and activates every window of
    /// ours. Wayland gives no program the right to activate another's window, and the running copy
    /// has no fresh user interaction for `xdg_activation` to accept; KWin's own scripting API does
    /// it (the same way kdotool does).
    const KWIN_RAISE: &str = concat!(
        "const wins = workspace.stackingOrder;\n",
        "for (const w of wins) {\n",
        "    const c = (w.resourceClass || '').toLowerCase();\n",
        "    if (c === 'rustyfiles' || c === 'com.rustyfiles.linux') {\n",
        "        w.minimized = false;\n",
        "        workspace.activeWindow = w;\n",
        "    }\n",
        "}\n",
    );

    /// The desktops this session names, lower case (see `fileactions::desktop_names`).
    fn desktops() -> Vec<String> {
        crate::fileactions::desktop_names(
            std::env::var("XDG_CURRENT_DESKTOP").ok().as_deref(),
            std::env::var("XDG_SESSION_DESKTOP").ok().as_deref(),
            std::env::var("DESKTOP_SESSION").ok().as_deref(),
        )
    }

    /// Brings the running window forward. Wayland gives no program that right, so each desktop's own
    /// command does it; where none is known, the running copy's own activation request is all there is.
    fn raise_running() {
        let desktops = desktops();
        if desktops.iter().any(|d| matches!(d.as_str(), "kde" | "plasma")) {
            raise_kde();
        } else if std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            for class in WINDOW_CLASSES {
                let _ = std::process::Command::new("hyprctl")
                    .args(["dispatch", "focuswindow", &format!("class:{class}")])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
        } else if std::env::var_os("SWAYSOCK").is_some() {
            for class in WINDOW_CLASSES {
                let _ = std::process::Command::new("swaymsg")
                    .args([format!("[app_id=\"{class}\"] focus")])
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status();
            }
        }
    }

    /// Brings our window forward on KDE through a KWin script (see [`KWIN_RAISE`]).
    fn raise_kde() {
        let qdbus = if crate::on_path("qdbus6") {
            "qdbus6"
        } else if crate::on_path("qdbus") {
            "qdbus"
        } else {
            return;
        };
        let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
        // one fixed file: a launch overwrites the last one instead of leaving a pile behind
        let script = dir.join("rustyfiles-raise.js");
        if std::fs::write(&script, KWIN_RAISE).is_err() {
            return;
        }
        let Some(script) = script.to_str() else { return };
        let call = |method: &str, args: &[&str]| {
            let _ = std::process::Command::new(qdbus)
                .args(["org.kde.KWin", "/Scripting", method])
                .args(args)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        };
        // (an earlier raise's script is unloaded first: a name is loaded once)
        call("org.kde.kwin.Scripting.unloadScript", &["rustyfiles-raise"]);
        call("org.kde.kwin.Scripting.loadScript", &[script, "rustyfiles-raise"]);
        call("org.kde.kwin.Scripting.start", &[]);
    }

    pub fn acquire(message: &str) -> Role { acquire_in("rustyfiles", message, &LIMITS) }
    pub fn send_followup(message: &str) -> bool { send("rustyfiles", message, &LIMITS).unwrap_or(false) }
    pub fn acquire_in(app: &str, message: &str, lim: &Limits) -> Role {
        // A "no" is asked again for a moment: the running one may be between two states (a window closing, one being made). Going on
        // at once made a second rustyfiles with a window of its own, which then lived on in the background (issue 2).
        let mut answer = send(app, message, lim);
        let mut tries = 0;
        while answer == Some(false) && tries < 6 {
            std::thread::sleep(Duration::from_millis(250));
            tries += 1;
            answer = send(app, message, lim);
        }
        match answer {
            Some(true) => {
                trace(&format!("second: handed over (after {tries} retries)"));
                std::thread::sleep(Duration::from_millis(150));
                raise_running();
                return Role::Forwarded;
            }
            // the running one is leaving: this one shows the folder itself (without the socket)
            Some(false) => {
                trace("second: refused, showing it here");
                return Role::Primary(InstanceGuard);
            }
            None => trace("second: nobody answered, this one is the first"),
        }
        // nobody answered: a socket left by a crash is taken over
        bind(app);
        Role::Primary(InstanceGuard)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        static TEST_GATE: Gate = Gate::new();

        #[test]
        fn a_second_launch_is_handed_to_the_first() {
            let app = format!("rf-test-{}", std::process::id());
            let lim = Limits { connect: Duration::from_secs(1), stall: Duration::from_secs(2), exit_wait: Duration::from_secs(1) };
            // nobody there: this one is the first, and holds the socket
            assert!(matches!(acquire_in(&app, "", &lim), Role::Primary(_)));
            let (tx, rx) = std::sync::mpsc::channel();
            serve_with(&app, &TEST_GATE, move |m, ack| {
                let _ = tx.send(m);
                ack.done();
            });
            assert!(matches!(send(&app, "/tmp/some folder", &lim), Some(true)));
            assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), "/tmp/some folder");
            let _ = std::fs::remove_file(socket_path(&app));
        }

        /// The compositors name our window after the binary or the desktop entry: the KWin raise
        /// script has to know both, or a window it does not match stays where it is.
        #[test]
        fn the_kde_raise_script_matches_both_window_classes() {
            for class in WINDOW_CLASSES {
                assert!(KWIN_RAISE.contains(class), "the script does not match {class}");
            }
        }

        #[test]
        fn a_socket_left_by_a_crash_is_taken_over() {
            let app = format!("rf-test-stale-{}", std::process::id());
            let lim = Limits { connect: Duration::from_secs(1), stall: Duration::from_secs(1), exit_wait: Duration::from_secs(1) };
            // a socket file nobody listens on
            drop(UnixListener::bind(socket_path(&app)).unwrap());
            assert!(matches!(acquire_in(&app, "", &lim), Role::Primary(_)));
            assert!(take_listener(&app).is_some());
            let _ = std::fs::remove_file(socket_path(&app));
        }
    }
}

pub mod hash {
    use std::io::Read;
    use std::path::Path;

    #[derive(Debug, Clone, Default)]
    pub struct Hashes {
        pub md5: String,
        pub sha1: String,
        pub sha256: String,
        pub sha384: String,
        pub sha512: String,
        pub crc32: String,
        pub size: u64,
    }

    #[derive(Debug)]
    pub struct Cancelled;

    impl std::fmt::Display for Cancelled {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("Cancelled")
        }
    }
    impl std::error::Error for Cancelled {}

    const BUF: usize = 1 << 20;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    pub fn compute(
        path: &Path,
        on_progress: &mut dyn FnMut(u64, u64),
        cancel: &dyn Fn() -> bool,
    ) -> anyhow::Result<Hashes> {
        let mut f = std::fs::File::open(path)?;
        let total = f.metadata()?.len();
        compute_reader(&mut f, total, on_progress, cancel)
    }

    pub fn compute_reader(
        reader: &mut dyn Read,
        total: u64,
        on_progress: &mut dyn FnMut(u64, u64),
        cancel: &dyn Fn() -> bool,
    ) -> anyhow::Result<Hashes> {
        use md5::Md5;
        use sha1::Sha1;
        use sha2::{Digest, Sha256, Sha384, Sha512};
        let (mut md5, mut sha1, mut sha256, mut sha384, mut sha512) =
            (Md5::new(), Sha1::new(), Sha256::new(), Sha384::new(), Sha512::new());
        let mut crc = crc32fast::Hasher::new();
        let mut buf = vec![0u8; BUF];
        let mut done = 0u64;
        loop {
            if cancel() {
                return Err(Cancelled.into());
            }
            // Read a whole chunk where the reader has it, so progress is reported per MiB and not per pipe read.
            let mut n = 0;
            while n < BUF {
                let k = reader.read(&mut buf[n..])?;
                if k == 0 {
                    break;
                }
                n += k;
            }
            if n == 0 {
                break;
            }
            let chunk = &buf[..n];
            // one pass over the file fills all six
            md5.update(chunk);
            sha1.update(chunk);
            sha256.update(chunk);
            sha384.update(chunk);
            sha512.update(chunk);
            crc.update(chunk);
            done += n as u64;
            on_progress(done, total.max(done));
            if n < BUF {
                break;
            }
        }
        Ok(Hashes {
            md5: hex(&md5.finalize()),
            sha1: hex(&sha1.finalize()),
            sha256: hex(&sha256.finalize()),
            sha384: hex(&sha384.finalize()),
            sha512: hex(&sha512.finalize()),
            crc32: format!("{:08x}", crc.finalize()),
            size: done,
        })
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn known_vectors() {
            let mut data: &[u8] = b"abc";
            let h = compute_reader(&mut data, 3, &mut |_, _| {}, &|| false).unwrap();
            assert_eq!(h.md5, "900150983cd24fb0d6963f7d28e17f72");
            assert_eq!(h.sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
            assert_eq!(h.sha256, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
            assert_eq!(h.sha384, "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7");
            assert_eq!(h.sha512, "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f");
            assert_eq!(h.crc32, "352441c2");
            assert_eq!(h.size, 3);
        }

        #[test]
        fn an_empty_reader_hashes_the_empty_string() {
            let mut data: &[u8] = b"";
            let h = compute_reader(&mut data, 0, &mut |_, _| {}, &|| false).unwrap();
            assert_eq!(h.md5, "d41d8cd98f00b204e9800998ecf8427e");
            assert_eq!(h.sha1, "da39a3ee5e6b4b0d3255bfef95601890afd80709");
            assert_eq!(h.sha256, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
            assert_eq!(h.sha384, "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b");
            assert_eq!(h.sha512, "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e");
            assert_eq!(h.crc32, "00000000");
            assert_eq!(h.size, 0);
        }

        #[test]
        fn progress_is_reported_per_chunk_and_a_cancel_stops() {
            let p = std::env::temp_dir().join(format!("rf-linux-hash-{}.bin", std::process::id()));
            std::fs::write(&p, vec![7u8; (1 << 20) * 2 + (1 << 19)]).unwrap();
            let mut calls = Vec::new();
            compute(&p, &mut |d, t| calls.push((d, t)), &|| false).unwrap();
            assert_eq!(calls.len(), 3);
            assert_eq!(calls.last().unwrap().0, (1 << 20) * 2 + (1 << 19));
            let e = compute(&p, &mut |_, _| {}, &|| true).unwrap_err();
            assert!(e.downcast_ref::<Cancelled>().is_some());
            let _ = std::fs::remove_file(&p);
        }
    }
}


pub mod known {
    use std::path::PathBuf;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum KnownFolder { Desktop, Downloads, Documents, Pictures, Music, Videos, Profile }

    impl KnownFolder {
        pub const PINNED_DEFAULTS: [KnownFolder; 6] = [
            KnownFolder::Desktop,
            KnownFolder::Downloads,
            KnownFolder::Documents,
            KnownFolder::Pictures,
            KnownFolder::Music,
            KnownFolder::Videos,
        ];

        pub fn title(self) -> &'static str {
            match self {
                Self::Desktop => "Desktop",
                Self::Downloads => "Downloads",
                Self::Documents => "Documents",
                Self::Pictures => "Pictures",
                Self::Music => "Music",
                Self::Videos => "Videos",
                Self::Profile => "Home",
            }
        }

        pub fn this_pc_name(self) -> &'static str {
            self.title()
        }

        /// The folder's place: the XDG user dir when it is configured, else the usual name under Home (a desktop
        /// without `user-dirs.dirs` still has `~/Downloads` in practice).
        pub fn path(self) -> Option<PathBuf> {
            let xdg = match self {
                Self::Desktop => dirs::desktop_dir(),
                Self::Downloads => dirs::download_dir(),
                Self::Documents => dirs::document_dir(),
                Self::Pictures => dirs::picture_dir(),
                Self::Music => dirs::audio_dir(),
                Self::Videos => dirs::video_dir(),
                Self::Profile => return dirs::home_dir(),
            };
            xdg.or_else(|| dirs::home_dir().map(|h| h.join(self.title())))
        }
    }

    pub fn known_folders() -> Vec<(KnownFolder, PathBuf)> {
        [
            KnownFolder::Profile,
            KnownFolder::Desktop,
            KnownFolder::Downloads,
            KnownFolder::Documents,
            KnownFolder::Pictures,
            KnownFolder::Music,
            KnownFolder::Videos,
        ]
        .into_iter()
        .filter_map(|k| k.path().filter(|p| p.exists()).map(|p| (k, p)))
        .collect()
    }
}

pub mod listing {
    use std::path::Path;
    use std::time::UNIX_EPOCH;
    use rf_core::{Entry, EntryKind};

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ListError {
        NotFound,
        AccessDenied,
        InvalidName,
        NotReady,
        NetworkPath,
        ServerSilent,
        Os(u32),
        Cancelled,
    }

    impl std::fmt::Display for ListError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                Self::NotFound => f.write_str("not found"),
                Self::AccessDenied => f.write_str("access denied"),
                Self::InvalidName => f.write_str("invalid name"),
                Self::NotReady => f.write_str("not ready"),
                Self::NetworkPath => f.write_str("network path"),
                Self::ServerSilent => f.write_str("server did not answer"),
                Self::Os(code) => write!(f, "OS error {code}"),
                Self::Cancelled => f.write_str("cancelled"),
            }
        }
    }
    impl std::error::Error for ListError {}

    fn map_err(e: std::io::Error) -> ListError {
        match e.kind() {
            std::io::ErrorKind::NotFound => ListError::NotFound,
            std::io::ErrorKind::PermissionDenied => ListError::AccessDenied,
            _ => ListError::Os(e.raw_os_error().unwrap_or(0) as u32),
        }
    }

    pub(crate) fn entry_from(name: &str, meta: &std::fs::Metadata, link: bool) -> Entry {
        let is_dir = meta.is_dir();
        let kind = if is_dir { EntryKind::Dir } else { EntryKind::File };
        let to_ms = |t: std::io::Result<std::time::SystemTime>| -> i64 {
            t.ok()
                .and_then(|s| s.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_millis() as i64)
        };
        let mut attrs = 0u32;
        if is_dir { attrs |= rf_core::entry::attrs::DIRECTORY; }
        if name.starts_with('.') { attrs |= rf_core::entry::attrs::HIDDEN; }
        if meta.permissions().readonly() { attrs |= rf_core::entry::attrs::READONLY; }
        if link { attrs |= rf_core::entry::attrs::REPARSE_POINT; }
        let mut e = Entry::new(
            name,
            kind,
            if is_dir { 0 } else { meta.len() },
            to_ms(meta.modified()),
            to_ms(meta.created()),
            attrs,
        );
        e.link = link;
        e
    }

    /// Minimal `read_dir` scaffolding so opening a folder works; full POSIX
    /// listing with tests lands in the next PR.
    pub fn list_dir(
        dir: &Path,
        batch_size: usize,
        cancel: &dyn Fn() -> bool,
        on_batch: &mut dyn FnMut(Vec<Entry>),
    ) -> Result<usize, ListError> {
        // a drive in the list that is not mounted yet: opening it mounts it (udisks2)
        if !dir.exists() {
            match crate::devices::mount_for(dir) {
                Ok(Some(at)) if at != dir => return list_dir(&at, batch_size, cancel, on_batch),
                Ok(Some(_)) => {}
                Ok(None) => return Err(ListError::NotFound),
                Err(e) => {
                    log::warn!("mount {}: {e:#}", dir.display());
                    return Err(ListError::NotReady);
                }
            }
        }
        let rd = std::fs::read_dir(dir).map_err(map_err)?;
        let cap = batch_size.max(1).min(4096);
        let mut batch = Vec::with_capacity(cap);
        let mut total = 0usize;
        for item in rd {
            if cancel() {
                return Err(ListError::Cancelled);
            }
            let Ok(de) = item else { continue };
            let name = de.file_name().to_string_lossy().into_owned();
            let link = de.file_type().map_or(false, |ft| ft.is_symlink());
            let Ok(meta) = de.metadata().or_else(|_| std::fs::symlink_metadata(de.path())) else { continue };
            batch.push(entry_from(&name, &meta, link));
            total += 1;
            if batch.len() >= cap {
                on_batch(std::mem::replace(&mut batch, Vec::with_capacity(cap)));
            }
        }
        if !batch.is_empty() {
            on_batch(batch);
        }
        Ok(total)
    }

    pub fn stat_entry(dir: &Path, name: &str) -> Result<Option<Entry>, ListError> {
        let path = dir.join(name);
        let link = std::fs::symlink_metadata(&path).map_or(false, |m| m.file_type().is_symlink());
        match std::fs::metadata(&path).or_else(|_| std::fs::symlink_metadata(&path)) {
            Ok(meta) => Ok(Some(entry_from(name, &meta, link))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(map_err(e)),
        }
    }
}

pub mod look {
    pub mod keys {
        pub const VK_RETURN: u32 = 0x0D;
        pub const VK_ESCAPE: u32 = 0x1B;
        pub const VK_SPACE: u32 = 0x20;
        pub const VK_LEFT: u32 = 0x25;
        pub const VK_UP: u32 = 0x26;
        pub const VK_RIGHT: u32 = 0x27;
        pub const VK_DOWN: u32 = 0x28;
        pub const VK_F5: u32 = 0x74;
        pub const VK_F11: u32 = 0x7A;
        pub const HOLD_CLOSE_MS: u64 = 750;
        pub const GUARD_MS: u64 = 1000;

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum LookKey { Space, Enter, Escape, Up, Down, Left, Right, F5, F11 }
        impl LookKey {
            pub fn from_vk(_vk: u32) -> Option<LookKey> { None }
        }

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum LookAction { Toggle, RunAndClose, Close, Reload, Fullscreen, SelectionMoved }

        #[derive(Default)]
        pub struct KeyGate;
        impl KeyGate {
            pub fn new() -> KeyGate { KeyGate }
            pub fn foreground_changed(&mut self) {}
            pub fn space_held(&self) -> bool { false }
            pub fn pointer_used(&mut self) {}
            pub fn on_key(&mut self, _vk: u32, _down: bool, _modifiers: bool, _now_ms: u64, _target_ok: bool) -> Option<LookAction> {
                None
            }
        }
    }

    pub mod target {
        use std::path::PathBuf;

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum TargetKind { Explorer, Desktop, Dialog, Everything, DirectoryOpus, None }

        pub enum ExplorerPlace {
            Path(PathBuf),
            Shell(String),
            None,
        }

        pub fn classify(_class: &str, _title: &str, _has_shell_view: bool, _has_dui_view: bool) -> TargetKind {
            TargetKind::None
        }
        pub fn foreground_target() -> (TargetKind, isize) { (TargetKind::None, 0) }
        /// No Explorer on Linux: no folders it has open.
        pub fn open_explorer_folders() -> Vec<PathBuf> { Vec::new() }
        pub fn is_typing(_hwnd: isize) -> bool { false }
        pub fn selected_path(_kind: TargetKind, _hwnd: isize) -> Option<PathBuf> { None }
        pub fn explorer_place(_hwnd: isize) -> Option<crate::explorer_catch::Caught> { None }
        pub fn explorer_place_now(_hwnd: isize) -> ExplorerPlace { ExplorerPlace::None }
    }

    pub mod hook {
        use super::keys::LookAction;
        use super::target::TargetKind;

        pub struct LookEvent {
            pub action: LookAction,
            pub target: TargetKind,
            pub hwnd: isize,
        }

        pub struct HookHandle;
        impl HookHandle {
            pub fn stop(self) {}
        }

        pub fn set_own_windows(_hwnds: Vec<isize>) {}
        pub fn pointer_in_preview() {}
        pub fn start(_on_event: impl Fn(LookEvent) + Send + 'static) -> HookHandle { HookHandle }
    }

    pub mod win {
        pub fn work_area_at_cursor() -> [f32; 4] { [0.0, 0.0, 1920.0, 1080.0] }
        pub fn work_area_of(_hwnd: isize) -> [f32; 4] { [0.0, 0.0, 1920.0, 1080.0] }
        pub fn allow_any_foreground() {}
        pub fn set_topmost(_hwnd: isize, _on: bool) {}
        pub fn set_rect(_hwnd: isize, _rect: [f32; 4], _scale: f32) {}
        pub fn set_show_in_taskbar(_hwnd: isize, _show: bool) {}
        pub fn process_running(_exe: &str) -> bool { false }
        pub fn in_top_strip(_p: (i32, i32), _width: i32, _strip: i32) -> bool { false }
        pub fn pointer_in_top_strip(_hwnd: isize, _strip: i32) -> bool { false }
        pub fn raise_without_focus(_hwnd: isize) {}
    }

    pub mod decode {
        use std::path::Path;
        use crate::thumbs::Bgra;

        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum DecodedSource {
            Image,
            WindowsCodec,
            EmbeddedJpeg,
            ShellThumbnail,
            ShellImage,
        }

        pub struct Decoded {
            pub source: DecodedSource,
            pub frames: Vec<(Bgra, u32)>,
            pub orientation: u8,
            pub exif: Vec<(String, String)>,
            pub width: u32,
            pub height: u32,
        }

        /// No RAW decoder is here: those files are shown by their extension's icon, as on a machine without a codec.
        /// The extensions of camera RAW files (their full picture needs a RAW decoder; their preview is a JPEG inside).
        pub fn is_raw(ext: &str) -> bool {
            matches!(
                ext.trim_start_matches('.').to_ascii_lowercase().as_str(),
                "cr2" | "cr3" | "nef" | "nrw" | "arw" | "srf" | "sr2" | "orf" | "rw2" | "raf" | "pef" | "dng" | "x3f" | "rwl" | "raw" | "kdc"
                    | "mrw" | "3fr" | "mef" | "mos" | "iiq" | "erf" | "srw"
            )
        }

        /// The biggest JPEG inside a RAW file (the camera's preview): the file's bytes are scanned for one.
        pub(crate) fn raw_preview_jpeg(path: &Path) -> Option<Vec<u8>> {
            const LIMIT: u64 = 512 << 20;
            let meta = std::fs::metadata(path).ok()?;
            if meta.len() == 0 || meta.len() > LIMIT {
                return None;
            }
            let bytes = std::fs::read(path).ok()?;
            let mut best: &[u8] = &[];
            let mut i = 0;
            while i + 2 < bytes.len() {
                if bytes[i] == 0xFF && bytes[i + 1] == 0xD8 {
                    match bytes[i + 2..].windows(2).position(|w| w == [0xFF, 0xD9]) {
                        Some(off) => {
                            let end = i + 2 + off + 2;
                            if end - i > best.len() {
                                best = &bytes[i..end];
                            }
                            i = end;
                            continue;
                        }
                        // an unterminated start: nothing after it is a whole picture
                        None => break,
                    }
                }
                i += 1;
            }
            (!best.is_empty()).then(|| best.to_vec())
        }

        /// The camera's preview picture, fitted to `max_side`.
        pub fn raw_preview(path: &Path, max_side: u32) -> Option<image::RgbaImage> {
            let jpeg = raw_preview_jpeg(path)?;
            let img = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).ok()?.into_rgba8();
            Some(crate::thumbnails::fit(img, max_side))
        }

        pub fn decode_raw_preview(path: &Path, max_side: u32) -> Option<Decoded> {
            let jpeg = raw_preview_jpeg(path)?;
            let full = image::load_from_memory_with_format(&jpeg, image::ImageFormat::Jpeg).ok()?.into_rgba8();
            let (width, height) = full.dimensions();
            let fitted = crate::thumbnails::fit(full, max_side);
            Some(Decoded {
                source: DecodedSource::EmbeddedJpeg,
                frames: vec![(crate::thumbnails::to_bgra(&fitted), 0)],
                orientation: 0,
                exif: Vec::new(),
                width,
                height,
            })
        }
        pub fn dimensions(path: &Path) -> Option<(u32, u32)> { image::image_dimensions(path).ok() }

        /// One picture, already turned the way its EXIF says, as the preview shows it.
        fn decode(path: &Path, max_side: u32) -> anyhow::Result<Decoded> {
            let full = crate::thumbnails::open_oriented(path)?;
            let (width, height) = full.dimensions();
            let fitted = crate::thumbnails::fit(full, max_side);
            Ok(Decoded {
                source: DecodedSource::Image,
                frames: vec![(crate::thumbnails::to_bgra(&fitted), 0)],
                orientation: 0,
                exif: Vec::new(),
                width,
                height,
            })
        }

        pub fn decode_full(path: &Path, max_side: u32) -> anyhow::Result<Decoded> {
            decode(path, max_side).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))
        }
        pub fn decode_picture(path: &Path, max_side: u32) -> anyhow::Result<Decoded> {
            decode(path, max_side).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))
        }
        /// More than the preview would give: there is no RAW decoder here, so the camera's preview is the best there is.
        pub fn decode_raw_detail(path: &Path, max_side: u32, _preview_orientation: u8, _preview_size: (u32, u32)) -> anyhow::Result<Decoded> {
            decode_raw_preview(path, max_side).ok_or_else(|| anyhow::anyhow!("no preview inside {}", path.display()))
        }
        pub fn same_raw_aspect(_a: (u32, u32), _b: (u32, u32)) -> bool { true }
    }

    pub mod pdf {
        //! PDF preview through the desktop's own renderer (poppler's `pdfinfo` and `pdftocairo`/`pdftoppm`):
        //! no PDF engine of our own, and the same pages the desktop's viewer shows.

        use std::path::{Path, PathBuf};
        use std::process::Command;

        use crate::thumbs::Bgra;

        pub const MAX_WIDTH: u32 = 4096;

        #[derive(Debug, PartialEq, Eq)]
        pub enum PdfError {
            Password,
            Unreadable,
        }
        impl std::fmt::Display for PdfError {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                match self {
                    PdfError::Password => f.write_str("the PDF is password protected"),
                    PdfError::Unreadable => f.write_str("the PDF could not be read (poppler-utils is needed)"),
                }
            }
        }
        impl std::error::Error for PdfError {}

        fn is_password_error(text: &str) -> bool {
            let t = text.to_ascii_lowercase();
            t.contains("password") || t.contains("encrypted")
        }

        /// `pdfinfo`'s text (stdout and stderr), or why it could not be read.
        fn info(path: &Path, password: Option<&str>) -> anyhow::Result<String> {
            let mut c = Command::new("pdfinfo");
            if let Some(p) = password {
                c.args(["-upw", p]);
            }
            let out = c.arg(path).output().map_err(|e| anyhow::anyhow!("{}: pdfinfo: {e}", PdfError::Unreadable))?;
            let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            if !out.status.success() {
                if is_password_error(&text) {
                    return Err(PdfError::Password.into());
                }
                anyhow::bail!("{}: {}", PdfError::Unreadable, text.trim());
            }
            Ok(text)
        }

        pub struct Pdf {
            path: PathBuf,
            pages: u32,
            password: Option<String>,
            /// Page sizes already read, in pixels at 96 dpi.
            sizes: parking_lot::Mutex<std::collections::HashMap<u32, (f32, f32)>>,
        }

        impl Pdf {
            pub fn open(path: &Path, password: Option<&str>) -> anyhow::Result<Pdf> {
                let text = info(path, password)?;
                let pages = text.lines().find_map(|l| l.strip_prefix("Pages:")).and_then(|v| v.trim().parse().ok()).unwrap_or(0);
                Ok(Pdf { path: path.to_path_buf(), pages, password: password.map(str::to_string), sizes: Default::default() })
            }

            pub fn page_count(&self) -> u32 {
                self.pages
            }

            /// The page's size in pixels at 96 dpi (what the interface lays out in).
            pub fn page_size(&self, index: u32) -> anyhow::Result<(f32, f32)> {
                if let Some(s) = self.sizes.lock().get(&index) {
                    return Ok(*s);
                }
                let text = info(&self.path, self.password.as_deref())?;
                // "Page size:       595.276 x 841.89 pts (A4)": points, 72 to the inch; the app works at 96
                let line = text.lines().find_map(|l| l.strip_prefix("Page size:")).ok_or_else(|| anyhow::anyhow!("{}: no page size", PdfError::Unreadable))?;
                let mut nums = line.split_whitespace().filter_map(|w| w.parse::<f32>().ok());
                let size = (nums.next().unwrap_or(595.0) * 96.0 / 72.0, nums.next().unwrap_or(842.0) * 96.0 / 72.0);
                self.sizes.lock().insert(index, size);
                Ok(size)
            }

            /// The page drawn `width` pixels wide (its height follows the page's shape).
            pub fn render(&self, index: u32, width: u32) -> anyhow::Result<Bgra> {
                let width = width.clamp(1, MAX_WIDTH);
                let png = self.render_png(index, width)?;
                let img = image::load_from_memory_with_format(&png, image::ImageFormat::Png)?.into_rgba8();
                Ok(crate::thumbnails::to_bgra(&img))
            }

            fn render_png(&self, index: u32, width: u32) -> anyhow::Result<Vec<u8>> {
                let page = (index + 1).to_string();
                let width = width.to_string();
                // pdftocairo writes to stdout
                if crate::on_path("pdftocairo") {
                    let mut c = Command::new("pdftocairo");
                    c.args(["-png", "-singlefile", "-scale-to-x", &width, "-scale-to-y", "-1", "-f", &page, "-l", &page]);
                    if let Some(p) = &self.password {
                        c.args(["-upw", p]);
                    }
                    let out = c.arg(&self.path).arg("-").output()?;
                    anyhow::ensure!(out.status.success(), "pdftocairo: {}", String::from_utf8_lossy(&out.stderr).trim());
                    anyhow::ensure!(!out.stdout.is_empty(), "pdftocairo drew nothing");
                    return Ok(out.stdout);
                }
                // pdftoppm writes a file: into a folder only this user can enter
                let dir = crate::thumbnails::private_dir().ok_or_else(|| anyhow::anyhow!("no private folder for the picture"))?;
                let prefix = dir.join(format!("pdf-{}-{index}", std::process::id()));
                let mut c = Command::new("pdftoppm");
                c.args(["-png", "-singlefile", "-scale-to-x", &width, "-scale-to-y", "-1", "-f", &page, "-l", &page]);
                if let Some(p) = &self.password {
                    c.args(["-upw", p]);
                }
                let out = c.arg(&self.path).arg(&prefix).output()?;
                anyhow::ensure!(out.status.success(), "pdftoppm: {}", String::from_utf8_lossy(&out.stderr).trim());
                let file = prefix.with_extension("png");
                let bytes = std::fs::read(&file)?;
                let _ = std::fs::remove_file(&file);
                Ok(bytes)
            }
        }

        #[cfg(test)]
        mod tests {
            use super::*;

            /// A one-page PDF of a red picture, drawn by the converter.
            fn test_pdf(dir: &Path) -> PathBuf {
                let img = image::RgbaImage::from_pixel(200, 100, image::Rgba([200, 30, 40, 255]));
                let mut pdf = rf_convert::pdf::PicturePdf::new();
                pdf.add(img.as_raw(), 200, 100, true, 90).unwrap();
                let path = dir.join("page.pdf");
                std::fs::write(&path, pdf.finish("test")).unwrap();
                path
            }

            #[test]
            fn a_pdf_is_counted_measured_and_drawn() {
                if !crate::on_path("pdfinfo") || !(crate::on_path("pdftocairo") || crate::on_path("pdftoppm")) {
                    return; // the tools are the desktop's
                }
                let d = std::env::temp_dir().join(format!("rf-linux-pdf-preview-{}", std::process::id()));
                let _ = std::fs::remove_dir_all(&d);
                std::fs::create_dir_all(&d).unwrap();
                let path = test_pdf(&d);
                let doc = Pdf::open(&path, None).unwrap();
                assert_eq!(doc.page_count(), 1);
                let (w, h) = doc.page_size(0).unwrap();
                assert!((w - 200.0).abs() < 1.5 && (h - 100.0).abs() < 1.5, "{w} x {h}");
                let pic = doc.render(0, 100).unwrap();
                assert_eq!(pic.width, 100);
                assert!(pic.height >= 49 && pic.height <= 51, "{}", pic.height);
                assert_eq!(pic.data.len(), pic.width as usize * pic.height as usize * 4);
                // not a PDF: a clear error, not a panic
                let bad = d.join("bad.pdf");
                std::fs::write(&bad, b"not a pdf").unwrap();
                assert!(Pdf::open(&bad, None).is_err());
                let _ = std::fs::remove_dir_all(&d);
            }
        }
    }
}

pub mod memory {
    pub fn trim_working_set() {}
}

pub mod openrules {
    use std::path::Path;
    use std::sync::{Arc, OnceLock};
    use parking_lot::RwLock;
    use rf_core::openrules::OpenRule;

    fn store() -> &'static RwLock<Arc<Vec<OpenRule>>> {
        static RULES: OnceLock<RwLock<Arc<Vec<OpenRule>>>> = OnceLock::new();
        RULES.get_or_init(|| RwLock::new(Arc::new(Vec::new())))
    }

    pub fn set(rules: Vec<OpenRule>) { *store().write() = Arc::new(rules); }
    pub fn set_open_alone(_on: bool) {}
    pub fn rules() -> Arc<Vec<OpenRule>> { store().read().clone() }
    pub fn programs_for(_path: &Path) -> Vec<String> { Vec::new() }
    pub fn open_many(files: Vec<std::path::PathBuf>, _sort: rf_core::SortSpec) {
        for f in files {
            let _ = open(&f);
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Opened { Default, With(String) }

    pub fn default_for(_path: &Path, _rules: &[OpenRule], _is_dir: impl Fn(&Path) -> bool) -> Option<String> { None }
    pub fn open(path: &Path) -> anyhow::Result<Opened> {
        crate::shell::open(path)?;
        Ok(Opened::Default)
    }
    pub fn open_in_order(path: &Path, _key: rf_core::sort::SortKey, _ascending: bool) -> anyhow::Result<Opened> {
        open(path)
    }
    pub fn open_in(program: &str, file: &Path) -> anyhow::Result<()> {
        let mut cmd = std::process::Command::new(program);
        cmd.arg(file);
        crate::shell::spawn_detached(cmd).map_err(|e| anyhow::anyhow!("{program}: {e}"))
    }
}

pub mod organize {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use rf_core::organize::{FileFact, FileKind, ProtectedPaths, Step};

    pub trait Recycler {
        fn can_recycle(&self, path: &Path) -> bool;
        fn bin_takes(&self, _path: &Path) -> bool { true }
        fn recycle(&self, paths: &[PathBuf]) -> anyhow::Result<Vec<(PathBuf, PathBuf)>>;
    }

    pub const SETTLE_MS: i64 = 10_000;
    pub const AUTO_CAP: usize = 500;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Why { Gone, NotAFile, Hidden, Partial, OutsideRoot, Link, InUse, TooYoung, NoRecycleBin, BinRefuses, Changed }
    impl Why {
        pub fn text(self) -> &'static str { "" }
        pub fn retry_later(self) -> bool { false }
    }

    #[derive(Debug, Clone)]
    pub struct Skip { pub path: PathBuf, pub why: Why }
    #[derive(Debug, Clone)]
    pub struct Failure { pub path: PathBuf, pub message: String }

    #[derive(Debug, Clone, Default)]
    pub struct Record {
        pub token: u64,
        pub moves: Vec<(PathBuf, PathBuf)>,
        pub recycled: Vec<(PathBuf, PathBuf)>,
        pub created_dirs: Vec<PathBuf>,
    }
    impl Record {
        pub fn count(&self) -> usize { self.moves.len() + self.recycled.len() }
    }

    #[derive(Debug, Clone, Default)]
    pub struct Report {
        pub record: Record,
        pub failed: Vec<Failure>,
        pub skipped: Vec<Skip>,
        pub deferred_by_cap: usize,
        pub cancelled: bool,
    }
    impl Report {
        pub fn retry_later(&self) -> Vec<PathBuf> { Vec::new() }
    }

    #[derive(Debug, Clone)]
    pub struct RunOptions { pub automatic: bool, pub cap: usize, pub now_ms: i64 }
    impl RunOptions {
        pub fn manual(now_ms: i64) -> Self { Self { automatic: false, cap: usize::MAX, now_ms } }
        pub fn automatic(now_ms: i64) -> Self { Self { automatic: true, cap: AUTO_CAP, now_ms } }
    }

    pub struct ShellRecycler { pub tracker: Arc<crate::fileops::Tracker> }
    impl Recycler for ShellRecycler {
        fn can_recycle(&self, _path: &Path) -> bool { false }
        fn recycle(&self, _paths: &[PathBuf]) -> anyhow::Result<Vec<(PathBuf, PathBuf)>> {
            anyhow::bail!("not implemented on Linux yet")
        }
    }

    #[derive(Debug, Clone, Copy, Default)]
    pub struct BinSettings { pub disabled: bool, pub max_bytes: Option<u64>, pub drive_bytes: u64 }
    pub fn bin_accepts(_s: BinSettings, _size: u64) -> bool { false }
    pub fn bin_settings(_path: &Path) -> BinSettings { BinSettings::default() }
    pub fn move_no_replace(from: &Path, to: &Path) -> std::io::Result<()> { crate::fileops::rename_no_replace(from, to) }
    pub fn run(_steps: &[Step], _opts: &RunOptions, _recycler: &dyn Recycler, _progress: &dyn Fn(usize, usize, &str), _cancel: &AtomicBool) -> Report {
        Report::default()
    }

    #[derive(Debug, Clone, Default)]
    pub struct UndoReport { pub restored: usize, pub failed: Vec<Failure> }
    pub fn undo_moves(_rec: &Record) -> UndoReport { UndoReport::default() }
    pub fn redo_moves(_rec: &Record) -> UndoReport { UndoReport::default() }
    pub fn scan(_root: &Path, _subfolders: bool, _classify: fn(&str) -> FileKind, _protected: &ProtectedPaths, _cancelled: &dyn Fn() -> bool) -> Vec<FileFact> {
        Vec::new()
    }
    pub fn facts_for_names(_dir: &Path, _names: &[String], _classify: fn(&str) -> FileKind) -> Vec<FileFact> { Vec::new() }
    pub fn facts_for_paths(_paths: &[PathBuf], _classify: fn(&str) -> FileKind) -> Vec<FileFact> { Vec::new() }
    pub fn folder_problem(_root: &Path) -> Option<String> { None }
    pub fn exists(p: &Path) -> bool { p.exists() }
}

pub mod osver {
    pub const SYSTEM_BACKDROP_BUILD: u32 = 22621;
    pub fn build() -> u32 { 0 }
    pub fn system_backdrops() -> bool { false }
    pub fn has_system_backdrops(_build: u32) -> bool { false }
}

pub mod ownfolder {
    use std::path::{Path, PathBuf};

    pub fn is_inside(dir: &Path, root: &Path) -> bool { dir.starts_with(root) }
    pub fn install_root(_exe: &Path) -> Option<PathBuf> { None }
    pub fn neutral(profile: Option<PathBuf>, temp: PathBuf) -> PathBuf { profile.unwrap_or(temp) }
    pub fn must_leave(_exe: &Path, _cwd: &Path) -> bool { false }
    pub fn leave() -> Option<PathBuf> { None }
}

pub mod pane_picture {
    use std::path::Path;
    use crate::thumbs::Bgra;

    pub fn handles(path: &Path) -> bool { crate::thumbnails::decodable(path) }
    pub fn decode(path: &Path, max_side: u32) -> anyhow::Result<Bgra> {
        let img = crate::thumbnails::open_oriented(path)?;
        Ok(crate::thumbnails::to_bgra(&crate::thumbnails::fit(img, max_side)))
    }
}

pub mod pe {
    use std::path::Path;

    #[derive(Debug, Clone, Default)]
    pub struct PeInfo {
        pub arch: &'static str,
        pub version: Option<String>,
        pub product: Option<String>,
        pub company: Option<String>,
        pub description: Option<String>,
        pub product_version: Option<String>,
        pub copyright: Option<String>,
        pub original_filename: Option<String>,
        pub language: Option<String>,
        pub trademarks: Option<String>,
        pub internal_name: Option<String>,
    }

    pub fn info(_path: &Path) -> Option<PeInfo> { None }
}

pub mod portable {
    use std::path::{Path, PathBuf};

    pub fn data_dir_for(_exe: &Path, _is_file: &dyn Fn(&Path) -> bool) -> Option<PathBuf> { None }
    pub fn data_dir() -> Option<PathBuf> { None }
    pub fn launcher() -> Option<PathBuf> { None }
    pub fn mark_window(_hwnd: isize, _app_id: &str) {}
}

pub mod psd_thumb {
    use std::path::Path;
    use crate::thumbs::Bgra;

    pub fn handles(_path: &Path) -> bool { false }
    pub fn thumbnail(_path: &Path, _size: u32) -> Option<Bgra> { None }
}

pub mod recycle {
    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone)]
    pub struct RecycleItem {
        pub name: String,
        pub original_location: String,
        pub deleted_ms: i64,
        pub size: u64,
        pub parsing_path: String,
        pub is_dir: bool,
    }

    #[derive(Debug, Clone, Default)]
    pub struct Restored {
        pub done: usize,
        pub gone: usize,
        pub taken: Vec<(PathBuf, PathBuf)>,
    }

    /// What reading the bin found: items that could not be read, and errors.
    #[derive(Debug, Clone, Default)]
    pub struct Listing {
        pub skipped: usize,
        pub errors: usize,
    }

    /// The home trash (the freedesktop spec's `$XDG_DATA_HOME/Trash`), which rf-core implements.
    fn trash() -> anyhow::Result<rf_core::freedesktop_trash::Trash> {
        rf_core::freedesktop_trash::Trash::from_env().ok_or_else(|| anyhow::anyhow!("no home folder: the trash cannot be found"))
    }

    #[derive(Debug, Clone, Default)]
    pub struct ShellBin;
    impl ShellBin {
        /// A bin bound to these keys (what the view has selected): the trash is the whole bin, so there is nothing to bind.
        pub fn new(_keys: &[String]) -> ShellBin { ShellBin }
    }
    impl crate::organize::Recycler for ShellBin {
        fn can_recycle(&self, _path: &Path) -> bool { rf_core::freedesktop_trash::Trash::from_env().is_some() }
        fn recycle(&self, paths: &[PathBuf]) -> anyhow::Result<Vec<(PathBuf, PathBuf)>> {
            let t = trash()?;
            let mut out = Vec::new();
            let mut failed = Vec::new();
            for (orig, result) in t.trash(paths) {
                match result {
                    Ok(dest) => out.push((orig, dest)),
                    Err(e) => failed.push(format!("{}: {e}", orig.display())),
                }
            }
            anyhow::ensure!(failed.is_empty(), "{} item(s) could not be moved to the trash:\n{}", failed.len(), failed.join("\n"));
            Ok(out)
        }
    }
    impl rf_core::recycle_bin::BinBackend for ShellBin {
        fn list_keys(&self) -> anyhow::Result<Vec<String>> { list_keys_only() }
        fn delete_keys(&self, keys: &[String]) -> anyhow::Result<()> { delete_by_keys(keys) }
    }

    pub fn attribute_survey() -> anyhow::Result<(usize, usize, usize, usize, usize)> { Ok((0, 0, 0, 0, 0)) }
    pub fn list_keys_only() -> anyhow::Result<Vec<String>> {
        Ok(trash()?.list()?.iter().map(|i| rf_core::recycle_bin::key_of(&i.trashed_path.to_string_lossy())).collect())
    }
    pub fn list() -> anyhow::Result<Vec<RecycleItem>> {
        Ok(trash()?
            .list()?
            .into_iter()
            .map(|i| RecycleItem {
                original_location: i.original_location(),
                name: i.name,
                deleted_ms: i.deleted_ms,
                size: i.size,
                parsing_path: i.trashed_path.to_string_lossy().into_owned(),
                is_dir: i.is_dir,
            })
            .collect())
    }
    pub fn restore(items: &[RecycleItem]) -> anyhow::Result<()> {
        if items.is_empty() {
            return Ok(());
        }
        let t = trash()?;
        let all = t.list()?;
        let wanted: Vec<_> = items
            .iter()
            .filter_map(|i| all.iter().find(|t| t.trashed_path.to_string_lossy() == i.parsing_path).cloned())
            .collect();
        let mut failed = Vec::new();
        for (item, result) in t.restore(&wanted) {
            if let Err(e) = result {
                failed.push(format!("{}: {e}", item.original_path.display()));
            }
        }
        anyhow::ensure!(failed.is_empty(), "{} item(s) could not be restored:\n{}", failed.len(), failed.join("\n"));
        Ok(())
    }

    /// Puts back what a delete moved to the trash (the undo of a delete): each pair is (where it
    /// was, where the trash keeps it now). A file whose old place is taken again is left in the
    /// trash and reported in `taken`, never written over. `cancel` stops between two items.
    pub fn restore_moved(pairs: &[(PathBuf, PathBuf)], cancel: &dyn Fn() -> bool) -> Restored {
        restore_moved_choosing(trash_containing, pairs, cancel)
    }

    fn restore_moved_into(trash: Option<&rf_core::freedesktop_trash::Trash>, pairs: &[(PathBuf, PathBuf)], cancel: &dyn Fn() -> bool) -> Restored {
        restore_moved_choosing(|_| trash.cloned(), pairs, cancel)
    }

    /// The trash a bin path belongs to: the home one, or the one of the mount it is on (`<mount>/.Trash-<uid>`).
    fn trash_containing(path: &Path) -> Option<rf_core::freedesktop_trash::Trash> {
        let home = rf_core::freedesktop_trash::Trash::from_env();
        if home.as_ref().is_some_and(|h| path.starts_with(h.root())) {
            return home;
        }
        let uid = unsafe { libc::getuid() };
        let mount = crate::devices::scan()
            .into_iter()
            .filter_map(|v| v.mount)
            .filter(|m| path.starts_with(m))
            .max_by_key(|m| m.as_os_str().len())?;
        let root = mount.join(format!(".Trash-{uid}"));
        path.starts_with(&root).then(|| rf_core::freedesktop_trash::Trash::new(root))
    }

    fn restore_moved_choosing(choose: impl Fn(&Path) -> Option<rf_core::freedesktop_trash::Trash>, pairs: &[(PathBuf, PathBuf)], cancel: &dyn Fn() -> bool) -> Restored {
        let mut out = Restored::default();
        for (orig, bin) in pairs {
            if cancel() {
                break;
            }
            if std::fs::symlink_metadata(bin).is_err() {
                out.gone += 1;
                continue;
            }
            if std::fs::symlink_metadata(orig).is_ok() {
                out.taken.push((orig.clone(), bin.clone()));
                continue;
            }
            let r = match choose(bin) {
                // the trash knows its record file and how to cross a file system
                Some(t) => t
                    .restore(&[rf_core::freedesktop_trash::TrashItem {
                        name: bin.file_name().unwrap_or_default().to_string_lossy().into_owned(),
                        original_path: orig.clone(),
                        deletion_date: String::new(),
                        deleted_ms: 0,
                        size: 0,
                        trashed_path: bin.clone(),
                        is_dir: false,
                    }])
                    .pop()
                    .map(|(_, r)| r)
                    .unwrap_or_else(|| Err(std::io::Error::other("nothing to restore"))),
                None => crate::fileops::rename_no_replace(bin, orig).map(|()| orig.clone()),
            };
            match r {
                Ok(_) => out.done += 1,
                Err(e) => {
                    log::warn!("restore {}: {e}", orig.display());
                    out.taken.push((orig.clone(), bin.clone()));
                }
            }
        }
        out
    }

    /// The bin's items in batches, as the page lists them.
    pub fn load_records(batch: usize, cancel: &dyn Fn() -> bool, on_batch: &mut dyn FnMut(Vec<RecycleItem>)) -> anyhow::Result<Listing> {
        let items = list()?;
        for chunk in items.chunks(batch.max(1)) {
            if cancel() {
                break;
            }
            on_batch(chunk.to_vec());
        }
        Ok(Listing::default())
    }
    /// Whether there is something in the bin; `None` when it cannot be read.
    pub fn is_full() -> Option<bool> {
        let t = rf_core::freedesktop_trash::Trash::from_env()?;
        t.list().ok().map(|items| !items.is_empty())
    }
    /// The items whose keys ([`rf_core::recycle_bin::key_of`]) are given.
    pub fn items_by_keys(keys: &[String]) -> anyhow::Result<Vec<RecycleItem>> {
        Ok(list()?.into_iter().filter(|i| keys.contains(&rf_core::recycle_bin::key_of(&i.parsing_path))).collect())
    }
    /// The item deleted last.
    pub fn latest_item() -> anyhow::Result<Option<RecycleItem>> {
        Ok(list()?.into_iter().max_by_key(|i| i.deleted_ms))
    }

    /// Puts the items on the clipboard to be pasted elsewhere (they come back out of the trash there).
    pub fn cut(items: &[RecycleItem]) -> anyhow::Result<()> {
        let paths: Vec<PathBuf> = items.iter().map(|i| PathBuf::from(&i.parsing_path)).collect();
        crate::clipboard::set_files(0, &paths, crate::fileops::Transfer::Move)
    }
    pub fn in_bin(path: &Path) -> bool {
        trash_containing(path).is_some()
    }
    pub fn delete_by_keys(keys: &[String]) -> anyhow::Result<()> {
        let t = trash()?;
        let wanted: Vec<_> = t
            .list()?
            .into_iter()
            .filter(|i| keys.contains(&rf_core::recycle_bin::key_of(&i.trashed_path.to_string_lossy())))
            .collect();
        anyhow::ensure!(!wanted.is_empty(), "no items found in the trash");
        t.delete(&wanted)?;
        Ok(())
    }
    /// Empties the trash; with `confirm`, the user is asked first (and nothing goes when no one can ask).
    pub fn empty(confirm: bool) -> anyhow::Result<()> {
        if confirm && !ask_yes_no("Empty the trash?") {
            return Ok(());
        }
        trash()?.empty()?;
        Ok(())
    }
    fn ask_yes_no(question: &str) -> bool {
        if crate::on_path("zenity") {
            return std::process::Command::new("zenity").args(["--question", "--text", question]).status().is_ok_and(|s| s.success());
        }
        if crate::on_path("kdialog") {
            return std::process::Command::new("kdialog").args(["--yesno", question]).status().is_ok_and(|s| s.success());
        }
        false
    }
    pub fn info() -> anyhow::Result<(u64, u64)> {
        let items = trash()?.list()?;
        Ok((items.len() as u64, items.iter().map(|i| i.size).sum()))
    }
    pub fn drag_out(_owner: isize, _ui_thread: u32, _keys: &[String]) -> anyhow::Result<crate::dnd::DropEffect> {
        Ok(crate::dnd::DropEffect(0))
    }
    /// Moves items of the trash into `dir` under their own names, taking their `.trashinfo` with them.
    pub fn drop_into(_owner: isize, dir: &Path, bin_paths: &[PathBuf]) -> anyhow::Result<()> {
        let t = trash()?;
        let mut items = t.list()?;
        let mut failed = Vec::new();
        for bin in bin_paths {
            let Some(i) = items.iter().position(|it| &it.trashed_path == bin) else {
                failed.push(format!("{}: not in the trash", bin.display()));
                continue;
            };
            let item = items.remove(i);
            let name = item.original_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| item.name.clone());
            let (stem, ext) = name.rsplit_once('.').unwrap_or((&name, ""));
            let dest = crate::fileops::unique_name(dir, stem, ext);
            // the record goes with the item, from wherever its trash keeps it
            let info = trash_containing(bin).map(|t| t.info_dir().join(format!("{}.trashinfo", item.name)));
            match std::fs::rename(bin, &dest) {
                Ok(()) => {
                    if let Some(info) = info {
                        let _ = std::fs::remove_file(info);
                    }
                }
                Err(e) => failed.push(format!("{}: {e}", bin.display())),
            }
        }
        anyhow::ensure!(failed.is_empty(), "{}", failed.join("\n"));
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn scratch(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-linux-recycle-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        #[test]
        fn undoing_a_delete_puts_the_file_back_and_clears_its_trash_record() {
            let d = scratch("undo");
            let trash = rf_core::freedesktop_trash::Trash::new(d.join("Trash"));
            let f = d.join("notes.txt");
            std::fs::write(&f, b"hello").unwrap();
            let dest = trash.trash(std::slice::from_ref(&f)).pop().unwrap().1.unwrap();
            assert!(!f.exists() && dest.exists());
            let r = restore_moved_into(Some(&trash), &[(f.clone(), dest.clone())], &|| false);
            assert_eq!((r.done, r.gone, r.taken.len()), (1, 0, 0));
            assert_eq!(std::fs::read(&f).unwrap(), b"hello");
            assert!(!dest.exists());
            assert!(trash.list().unwrap().is_empty(), "the .trashinfo record goes too");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_taken_place_is_reported_and_the_trash_entry_kept() {
            let d = scratch("undo-taken");
            let trash = rf_core::freedesktop_trash::Trash::new(d.join("Trash"));
            let f = d.join("notes.txt");
            std::fs::write(&f, b"old").unwrap();
            let dest = trash.trash(std::slice::from_ref(&f)).pop().unwrap().1.unwrap();
            std::fs::write(&f, b"new").unwrap();
            let r = restore_moved_into(Some(&trash), &[(f.clone(), dest.clone())], &|| false);
            assert_eq!((r.done, r.taken.len()), (0, 1));
            assert_eq!(std::fs::read(&f).unwrap(), b"new", "the file there is not written over");
            assert_eq!(std::fs::read(&dest).unwrap(), b"old");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_missing_trash_entry_is_counted_as_gone() {
            let d = scratch("undo-gone");
            let gone = d.join("Trash/files/notes.txt");
            let r = restore_moved_into(None, &[(d.join("notes.txt"), gone)], &|| false);
            assert_eq!((r.done, r.gone, r.taken.len()), (0, 1, 0));
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}

pub mod rotate {
    use std::path::Path;

    pub fn can_rotate(_p: &Path) -> bool { false }
    pub fn next_orientation(cur: u16, _clockwise: bool) -> u16 { cur }
    pub fn rotate(_path: &Path, _clockwise: bool) -> anyhow::Result<()> {
        anyhow::bail!("rotate not implemented on Linux yet")
    }
}

pub mod runcmd {
    //! Running the program of a command typed into the address field (issue 3204: on Linux a typed program did nothing).
    use std::path::{Path, PathBuf};
    use std::time::Duration;
    use rf_core::addrcmd::{self, CommandLine};

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Found {
        pub exe: PathBuf,
        pub args: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Started { Yes, Declined, Pending, Failed(String) }

    /// Whether `p` is a file that can be run. On Unix that means a regular file with an
    /// execute bit: a script needs one too (Windows starts `.bat`/`.cmd` by their name).
    pub fn is_program_file(p: &Path) -> bool {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }

    /// The folders a bare program name is looked for in: `PATH`, each folder once, empty
    /// entries left out (an empty entry would mean the open folder, which is not searched).
    pub fn search_dirs() -> Vec<PathBuf> {
        dirs_from_path(std::env::var_os("PATH").as_deref())
    }

    fn dirs_from_path(path: Option<&std::ffi::OsStr>) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = Vec::new();
        for d in path.map(std::env::split_paths).into_iter().flatten() {
            // an entry may be quoted or hold a %VAR% (as Windows' PATH does)
            let d = PathBuf::from(addrcmd::expand_vars(d.to_string_lossy().trim_matches('"'), &|n| std::env::var(n).ok()));
            if !d.as_os_str().is_empty() && !dirs.contains(&d) {
                dirs.push(d);
            }
        }
        dirs
    }

    /// Looks for the program of the first reading that names one. `work_dir` is the folder a
    /// relative program with a folder part is taken from.
    pub fn find(readings: &[CommandLine], work_dir: &Path) -> Option<Found> {
        find_with(readings, work_dir, &search_dirs(), &is_program_file)
    }

    /// [`find`] with the world passed in (tests use folders they made themselves).
    ///
    /// A bare name (`htop`) is looked for in `dirs` only, never in the open folder: a file
    /// planted in a downloaded folder must not be started by typing a well-known name. A name
    /// with a folder part (`./tool`, `/usr/bin/tool`, `sub/tool`) is taken from there, and from
    /// nowhere else.
    pub fn find_with(readings: &[CommandLine], work_dir: &Path, dirs: &[PathBuf], exists: &dyn Fn(&Path) -> bool) -> Option<Found> {
        for r in readings {
            let program = addrcmd::expand_vars(r.program.trim(), &|n| std::env::var(n).ok());
            let program = addrcmd::expand_home(&program, &std::env::var("HOME").unwrap_or_default()).unwrap_or(program);
            if program.is_empty() {
                continue;
            }
            let hit = if program.contains('/') {
                let base = if Path::new(&program).is_absolute() { PathBuf::from(&program) } else { work_dir.join(&program) };
                exists(&base).then_some(base)
            } else {
                dirs.iter().map(|d| d.join(&program)).find(|p| exists(p))
            };
            if let Some(exe) = hit {
                return Some(Found { exe, args: r.args.clone() });
            }
        }
        None
    }

    /// Starts the program with the arguments as typed, in `work_dir`, and answers at once.
    /// A thread waits for it, so a program that has ended does not stay a zombie.
    pub fn start(found: &Found, work_dir: &Path) -> Started {
        let mut cmd = std::process::Command::new(&found.exe);
        cmd.args(crate::thumbnails::split_args(&found.args));
        if !work_dir.as_os_str().is_empty() {
            cmd.current_dir(work_dir);
        }
        match cmd.spawn() {
            Ok(mut child) => {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                Started::Yes
            }
            Err(e) => Started::Failed(e.to_string()),
        }
    }

    /// What the starting thread answered, or that it had not answered by `limit`.
    pub fn wait_for_start(rx: &std::sync::mpsc::Receiver<Result<(), (u32, String)>>, limit: Duration) -> Started {
        use std::sync::mpsc::RecvTimeoutError;
        match rx.recv_timeout(limit) {
            Ok(Ok(())) => Started::Yes,
            Ok(Err((_, message))) => Started::Failed(message),
            Err(RecvTimeoutError::Timeout) => Started::Pending,
            Err(RecvTimeoutError::Disconnected) => Started::Failed("the thread that starts programs ended without an answer".into()),
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn scratch(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-runcmd-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        fn cl(program: &str, args: &str) -> CommandLine {
            CommandLine { program: program.into(), args: args.into() }
        }

        fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
            use std::os::unix::fs::PermissionsExt as _;
            let p = dir.join(name);
            std::fs::write(&p, body).unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
            p
        }

        #[test]
        fn only_an_executable_file_is_a_program() {
            let d = scratch("prog");
            let p = script(&d, "hello", "#!/bin/sh\nexit 0\n");
            assert!(is_program_file(&p), "an executable file is a program");
            let plain = d.join("notes.txt");
            std::fs::write(&plain, b"x").unwrap();
            assert!(!is_program_file(&plain), "no execute bit");
            assert!(!is_program_file(&d), "a folder is not a program");
            assert!(!is_program_file(&d.join("missing")));
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn the_search_path_is_read_once_per_folder_and_without_empty_entries() {
            use std::ffi::OsStr;
            assert_eq!(dirs_from_path(Some(OsStr::new("/a:/b::/a"))), [PathBuf::from("/a"), PathBuf::from("/b")]);
            assert!(dirs_from_path(None).is_empty());
            let d = scratch("path");
            let quoted = format!("\"{}\"", d.display());
            assert_eq!(dirs_from_path(Some(OsStr::new(&quoted))), [d.clone()], "a quoted entry is still a folder");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_bare_name_is_found_on_the_search_path() {
            let d = scratch("bare");
            let p = script(&d, "mytool", "#!/bin/sh\nexit 0\n");
            let found = find_with(&[cl("mytool", "-x")], Path::new("/"), &[d.clone()], &|c: &Path| c.is_file());
            let found = found.expect("mytool is on the search path");
            assert_eq!(found.exe, p);
            assert_eq!(found.args, "-x");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_bare_name_is_not_taken_from_the_open_folder() {
            let work = scratch("work");
            let _ = script(&work, "planted", "#!/bin/sh\nexit 0\n");
            assert!(find_with(&[cl("planted", "")], &work, &[], &|c: &Path| c.is_file()).is_none(), "the open folder is not searched");
            let _ = std::fs::remove_dir_all(&work);
        }

        #[test]
        fn a_relative_program_is_taken_from_the_open_folder() {
            let d = scratch("rel");
            let sub = d.join("sub");
            std::fs::create_dir_all(&sub).unwrap();
            let p = script(&sub, "tool", "#!/bin/sh\nexit 0\n");
            let found = find_with(&[cl("sub/tool", "")], &d, &[], &|c: &Path| c.is_file()).expect("sub/tool is under the open folder");
            assert_eq!(found.exe, p);
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn the_first_reading_that_names_a_program_wins() {
            let d = scratch("first");
            let _ = script(&d, "second", "#!/bin/sh\nexit 0\n");
            let found = find_with(&[cl("missing", ""), cl("second", "z")], Path::new("/"), &[d.clone()], &|c: &Path| c.is_file());
            assert_eq!(found.map(|f| f.args), Some("z".to_string()));
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_started_program_runs_with_its_arguments_in_the_folder() {
            let d = scratch("start");
            let mark = d.join("mark.txt");
            let p = script(&d, "writer", "#!/bin/sh\nprintf %s \"$1\" > \"$2\"\n");
            let found = Found { exe: p, args: format!("hello \"{}\"", mark.display()) };
            assert!(matches!(start(&found, &d), Started::Yes));
            let mut waited = 0;
            while !mark.exists() && waited < 5_000 {
                std::thread::sleep(Duration::from_millis(20));
                waited += 20;
            }
            assert_eq!(std::fs::read_to_string(&mark).unwrap(), "hello");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn the_answer_of_the_starting_thread_is_read() {
            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(Ok(())).unwrap();
            assert!(matches!(wait_for_start(&rx, Duration::from_secs(1)), Started::Yes));

            let (tx, rx) = std::sync::mpsc::channel();
            tx.send(Err((1, "no".to_string()))).unwrap();
            assert!(matches!(wait_for_start(&rx, Duration::from_secs(1)), Started::Failed(m) if m == "no"));

            let (_tx, rx) = std::sync::mpsc::channel::<Result<(), (u32, String)>>();
            assert!(matches!(wait_for_start(&rx, Duration::from_millis(10)), Started::Pending));
        }
    }
}

pub mod runfind {
    pub use crate::runcmd::{Found, find, is_program_file, search_dirs};
}

pub mod search {
    use std::path::PathBuf;
    use rf_core::Entry;

    #[derive(Debug, Clone)]
    pub struct SearchQuery {
        pub root: PathBuf,
        pub pattern: String,
        pub include_hidden: bool,
        pub max_results: usize,
    }

    #[derive(Debug, Clone)]
    pub struct SearchHit {
        pub path: PathBuf,
        pub entry: Entry,
    }

    #[derive(Debug, Clone, Default)]
    pub struct SearchStats {
        pub dirs_scanned: usize,
        pub entries_scanned: usize,
        pub hits: usize,
        pub skipped_dirs: usize,
        pub truncated: bool,
        pub cancelled: bool,
    }

    /// Whether a name matches the search text: a plain text is looked for anywhere in the name, `*` and `?` make
    /// it a pattern, and a word that names a type ("pdf") matches that extension (rf-core's name rules). Case is
    /// folded, as the file list does.
    fn matches(pattern: &str, name: &str) -> bool {
        let pattern = pattern.trim();
        if pattern.is_empty() {
            return true;
        }
        if rf_core::namefilter::has_ext_word(pattern) {
            let f = rf_core::namefilter::parse(pattern);
            return f.ext_ok(name) && matches(&f.name, name);
        }
        let p: Vec<char> = rf_core::entry::fold_case(pattern).chars().collect();
        let n: Vec<char> = rf_core::entry::fold_case(name).chars().collect();
        if p.iter().any(|&c| c == '*' || c == '?') {
            glob(&p, &n)
        } else {
            n.len() >= p.len() && n.windows(p.len()).any(|w| w == p.as_slice())
        }
    }

    /// `*` any run (including empty), `?` exactly one character.
    fn glob(p: &[char], n: &[char]) -> bool {
        let (mut pi, mut ni) = (0, 0);
        let (mut star, mut mark) = (usize::MAX, 0);
        while ni < n.len() {
            if pi < p.len() && p[pi] == '*' {
                star = pi;
                mark = ni;
                pi += 1;
            } else if pi < p.len() && (p[pi] == '?' || p[pi] == n[ni]) {
                pi += 1;
                ni += 1;
            } else if star != usize::MAX {
                pi = star + 1;
                mark += 1;
                ni = mark;
            } else {
                return false;
            }
        }
        while pi < p.len() && p[pi] == '*' {
            pi += 1;
        }
        pi == p.len()
    }

    /// Walks `root` (links are not entered) and reports the entries whose name matches, a batch at a time.
    /// `cancel` stops it between two entries, `max_results` cuts it off.
    pub fn search(
        query: &SearchQuery,
        cancel: &dyn Fn() -> bool,
        on_batch: &mut dyn FnMut(Vec<SearchHit>),
    ) -> anyhow::Result<SearchStats> {
        anyhow::ensure!(query.root.is_dir(), "{}: not a folder", query.root.display());
        let mut stats = SearchStats::default();
        let mut batch = Vec::with_capacity(256);
        let mut stack = vec![query.root.clone()];
        'walk: while let Some(dir) = stack.pop() {
            if cancel() {
                stats.cancelled = true;
                break;
            }
            let Ok(rd) = std::fs::read_dir(&dir) else {
                stats.skipped_dirs += 1;
                continue;
            };
            stats.dirs_scanned += 1;
            for e in rd.flatten() {
                if cancel() {
                    stats.cancelled = true;
                    break 'walk;
                }
                if stats.hits >= query.max_results {
                    stats.truncated = true;
                    break 'walk;
                }
                let name = e.file_name().to_string_lossy().into_owned();
                if !query.include_hidden && name.starts_with('.') {
                    continue;
                }
                stats.entries_scanned += 1;
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() && !ft.is_symlink() {
                    stack.push(e.path());
                }
                if !matches(&query.pattern, &name) {
                    continue;
                }
                let Ok(md) = e.metadata() else { continue };
                let entry = crate::listing::entry_from(&name, &md, ft.is_symlink());
                batch.push(SearchHit { path: e.path(), entry });
                stats.hits += 1;
                if batch.len() >= 256 {
                    on_batch(std::mem::take(&mut batch));
                    batch = Vec::with_capacity(256);
                }
            }
        }
        if !batch.is_empty() {
            on_batch(batch);
        }
        Ok(stats)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn scratch(name: &str) -> std::path::PathBuf {
            let d = std::env::temp_dir().join(format!("rf-linux-search-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("sub")).unwrap();
            std::fs::write(d.join("report.pdf"), b"x").unwrap();
            std::fs::write(d.join("notes.txt"), b"x").unwrap();
            std::fs::write(d.join("sub/report-2.pdf"), b"x").unwrap();
            std::fs::write(d.join("sub/other.log"), b"x").unwrap();
            std::fs::write(d.join(".hidden-report.pdf"), b"x").unwrap();
            d
        }

        fn run(root: &std::path::Path, pattern: &str, hidden: bool, max: usize) -> (Vec<String>, SearchStats) {
            let q = SearchQuery { root: root.to_path_buf(), pattern: pattern.into(), include_hidden: hidden, max_results: max };
            let mut names = Vec::new();
            let stats = search(&q, &|| false, &mut |hits| {
                for h in hits {
                    names.push(h.entry.name.to_string());
                }
            })
            .unwrap();
            names.sort();
            (names, stats)
        }

        #[test]
        fn text_patterns_and_extensions_find_their_files() {
            let d = scratch("match");
            let (names, stats) = run(&d, "report", false, 100);
            assert_eq!(names, ["report-2.pdf", "report.pdf"]);
            assert_eq!((stats.hits, stats.dirs_scanned), (2, 2), "{stats:?}");
            // a wildcard is a pattern
            assert_eq!(run(&d, "*.log", false, 100).0, ["other.log"]);
            // a type word
            assert_eq!(run(&d, "pdf", false, 100).0, ["report-2.pdf", "report.pdf"]);
            // hidden files only when asked for
            assert!(!run(&d, "hidden", false, 100).0.iter().any(|n| n.contains("hidden")));
            assert_eq!(run(&d, "hidden", true, 100).0, [".hidden-report.pdf"]);
            std::fs::remove_dir_all(&d).unwrap();
        }

        #[test]
        fn the_limit_and_a_cancel_stop_the_walk() {
            let d = scratch("stop");
            let (names, stats) = run(&d, "*", false, 2);
            assert_eq!(names.len(), 2);
            assert!(stats.truncated, "{stats:?}");
            let q = SearchQuery { root: d.clone(), pattern: "*".into(), include_hidden: false, max_results: 100 };
            let stats = search(&q, &|| true, &mut |_| {}).unwrap();
            assert!(stats.cancelled);
            assert_eq!(stats.hits, 0);
            std::fs::remove_dir_all(&d).unwrap();
        }
    }
}

pub mod shell {
    use std::path::{Path, PathBuf};

    pub fn ensure_com() {}
    pub fn mark_ui_thread() {}
    pub fn suppress_critical_error_dialogs() {}
    pub fn notify_updated(_dir: &Path) {}
    pub fn note_recent(_path: &Path) {}
    pub fn records_recent(_path: &Path) -> bool { false }
    pub fn set_terminal(_program: &str, _profile: &str) {}
    pub fn is_windows_terminal(_program: &str) -> bool { false }
    /// The inalterm add-on is a Windows program: never there on Linux.
    pub fn is_inalterm(_program: &str) -> bool { false }
    pub fn is_inalterm_selected() -> bool { false }
    /// Starts `cmd` with no console of its own, and reaps it on a thread so it is no zombie of this window.
    pub(crate) fn spawn_detached(mut cmd: std::process::Command) -> anyhow::Result<()> {
        use std::process::Stdio;
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        let mut child = cmd.spawn()?;
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }

    /// The desktop's opener and the arguments before the path: `xdg-open` (xdg-utils) is the standard, `gio` is
    /// GLib's where xdg-utils is not installed, then the desktops' own.
    fn opener() -> Option<(&'static str, &'static [&'static str])> {
        if crate::on_path("xdg-open") {
            Some(("xdg-open", &[]))
        } else if crate::on_path("gio") {
            Some(("gio", &["open"]))
        } else if crate::on_path("kde-open") {
            Some(("kde-open", &[]))
        } else if crate::on_path("gnome-open") {
            Some(("gnome-open", &[]))
        } else {
            None
        }
    }

    /// Opens a file, folder or URL with the desktop's program for it (as a double click does).
    pub fn open(path: &Path) -> anyhow::Result<()> {
        let (program, args) = opener().ok_or_else(|| anyhow::anyhow!("no program opens files here (install xdg-utils)"))?;
        let mut cmd = std::process::Command::new(program);
        cmd.args(args).arg(path);
        spawn_detached(cmd)
    }

    /// Opens the "Open with" chooser, or the desktop's default when it has none.
    pub fn open_with(path: &Path) -> anyhow::Result<()> {
        open_with_dialog(0, path)
    }

    pub fn open_with_dialog(_owner: isize, path: &Path) -> anyhow::Result<()> {
        let mime = crate::thumbnails::mime_of(path).unwrap_or_default();
        let mut apps = crate::apps::handlers_for(mime);
        if apps.is_empty() {
            apps = crate::apps::list()?;
        }
        match choose_app(path, &apps)? {
            Some(app) => crate::apps::launch_with(&app, path),
            // no chooser: the default app, as a double click
            None => open(path),
        }
    }

    /// The desktop's chooser (zenity, else kdialog) over `apps`: the one picked, or None when cancelled.
    fn choose_app(path: &Path, apps: &[crate::apps::App]) -> anyhow::Result<Option<crate::apps::App>> {
        if apps.is_empty() {
            return Ok(None);
        }
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        let title = format!("Open {name} with");
        if crate::on_path("zenity") {
            let mut c = std::process::Command::new("zenity");
            c.args(["--list", "--title", &title, "--text", "Open with:", "--column", "Application", "--hide-header"]);
            c.args(apps.iter().map(|a| a.name.as_str()));
            let out = c.output()?;
            if !out.status.success() {
                return Ok(None);
            }
            let chosen = String::from_utf8_lossy(&out.stdout).trim().to_string();
            return Ok(apps.iter().find(|a| a.name == chosen).cloned());
        }
        if crate::on_path("kdialog") {
            let mut c = std::process::Command::new("kdialog");
            c.args(["--title", &title, "--menu", "Open with:"]);
            for (i, a) in apps.iter().enumerate() {
                c.arg(i.to_string()).arg(&a.name);
            }
            let out = c.output()?;
            if !out.status.success() {
                return Ok(None);
            }
            let chosen: usize = String::from_utf8_lossy(&out.stdout).trim().parse().unwrap_or(usize::MAX);
            return Ok(apps.get(chosen).cloned());
        }
        Ok(None)
    }

    pub fn properties(_path: &Path) -> anyhow::Result<()> { Ok(()) }

    /// Starts `program` with the arguments of `args` (split as a command line), in `dir`.
    pub fn run_program(program: &Path, args: &str, dir: Option<&Path>) -> anyhow::Result<()> {
        let mut cmd = std::process::Command::new(program);
        cmd.args(crate::thumbnails::split_args(args));
        if let Some(d) = dir {
            cmd.current_dir(d);
        }
        spawn_detached(cmd).map_err(|e| anyhow::anyhow!("{}: {e}", program.display()))
    }
    /// The terminal programs tried when `$TERMINAL` names none, in the order they are preferred: the desktop's own first,
    /// then the common ones.
    const TERMINALS: &[&str] = &["x-terminal-emulator", "gnome-terminal", "konsole", "xfce4-terminal", "alacritty", "kitty", "wezterm", "foot", "xterm"];

    /// The terminal to start: `$TERMINAL` when it is set and installed (the user's own choice), else the first of
    /// [`TERMINALS`] that is. `installed` says whether a program is there (the tests give their own answer).
    pub fn terminal_program(wanted: Option<&str>, installed: &dyn Fn(&str) -> bool) -> Option<String> {
        let wanted = wanted.map(str::trim).filter(|w| !w.is_empty());
        if let Some(w) = wanted
            && installed(w)
        {
            return Some(w.to_string());
        }
        TERMINALS.iter().find(|t| installed(t)).map(|t| t.to_string())
    }

    /// How a terminal is told to open in `dir`: the arguments that name the folder, for the ones that do not keep the
    /// working directory they are started in (a running GNOME Terminal or Konsole reuses its own window and ignores it).
    /// A program we know nothing special about gets none: it is started in the folder and opens there.
    pub fn terminal_args(program: &str, dir: &Path) -> Vec<String> {
        let d = dir.to_string_lossy().into_owned();
        match Path::new(program).file_name().and_then(|n| n.to_str()).unwrap_or(program) {
            "gnome-terminal" | "xfce4-terminal" => vec!["--working-directory".into(), d],
            "konsole" => vec!["--workdir".into(), d],
            "wezterm" => vec!["start".into(), "--cwd".into(), d],
            "kitty" => vec!["--directory".into(), d],
            "alacritty" => vec!["--working-directory".into(), d],
            "foot" => vec!["--working-directory".into(), d],
            _ => Vec::new(),
        }
    }

    pub fn open_terminal(dir: &Path) -> anyhow::Result<()> {
        let wanted = std::env::var("TERMINAL").ok();
        let installed = |p: &str| if p.contains('/') { Path::new(p).is_file() } else { crate::on_path(p) };
        let program = terminal_program(wanted.as_deref(), &installed).ok_or_else(|| anyhow::anyhow!("no terminal found (set $TERMINAL)"))?;
        let mut child = std::process::Command::new(&program)
            .args(terminal_args(&program, dir))
            .current_dir(dir)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(|e| anyhow::anyhow!("{program}: {e}"))?;
        // reaped on a thread of its own, so a terminal that stays open is no zombie of this window
        std::thread::spawn(move || {
            let _ = child.wait();
        });
        Ok(())
    }
    pub fn open_terminal_admin(_dir: &Path) -> anyhow::Result<()> {
        anyhow::bail!("open_terminal_admin not implemented on Linux yet")
    }
    pub fn resolve_shell_path(_s: &str) -> Option<PathBuf> { None }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::os::unix::fs::PermissionsExt;

        fn scratch(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-shell-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        #[test]
        fn the_users_terminal_wins_and_then_the_desktops() {
            let there = |p: &str| ["my-term", "konsole", "xterm"].contains(&p);
            assert_eq!(terminal_program(Some("my-term"), &there).as_deref(), Some("my-term"));
            // one that is not installed is passed over
            assert_eq!(terminal_program(Some("gone"), &there).as_deref(), Some("konsole"));
            assert_eq!(terminal_program(Some("  "), &there).as_deref(), Some("konsole"));
            assert_eq!(terminal_program(None, &there).as_deref(), Some("konsole"));
            // the desktop's own comes before the rest of the list
            assert_eq!(terminal_program(None, &|p| p == "xterm" || p == "x-terminal-emulator").as_deref(), Some("x-terminal-emulator"));
            assert_eq!(terminal_program(Some("konsole"), &|_| false), None);
        }

        #[test]
        fn the_folder_is_named_the_way_each_terminal_takes_it() {
            let d = Path::new("/tmp/a folder");
            assert_eq!(terminal_args("gnome-terminal", d), ["--working-directory", "/tmp/a folder"]);
            assert_eq!(terminal_args("/usr/bin/konsole", d), ["--workdir", "/tmp/a folder"]);
            assert_eq!(terminal_args("wezterm", d), ["start", "--cwd", "/tmp/a folder"]);
            assert_eq!(terminal_args("alacritty", d), ["--working-directory", "/tmp/a folder"]);
            // a terminal we know nothing special about opens where it is started
            assert_eq!(terminal_args("xterm", d), Vec::<String>::new());
        }

        #[test]
        fn open_terminal_starts_it_in_the_folder() {
            let d = scratch("terminal");
            let dir = d.join("work");
            std::fs::create_dir_all(&dir).unwrap();
            let mark = d.join("mark");
            let script = d.join("gnome-terminal");
            std::fs::write(&script, format!("#!/bin/sh\nprintf \"%s|%s\\n\" \"$PWD\" \"$*\" > {}\n", mark.display())).unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            let old = std::env::var_os("TERMINAL");
            // SAFETY: this test is the only one that sets TERMINAL, and it puts back what was there before it ends
            unsafe { std::env::set_var("TERMINAL", &script) };
            open_terminal(&dir).unwrap();
            let mut text = String::new();
            for _ in 0..200 {
                if let Ok(t) = std::fs::read_to_string(&mark) {
                    text = t;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            unsafe {
                match old {
                    Some(v) => std::env::set_var("TERMINAL", v),
                    None => std::env::remove_var("TERMINAL"),
                }
            }
            let (pwd, args) = text.trim().split_once('|').unwrap();
            assert_eq!(std::fs::canonicalize(pwd).unwrap(), std::fs::canonicalize(&dir).unwrap());
            assert_eq!(args, format!("--working-directory {}", dir.display()));
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}

pub mod single_instance {
    use std::time::Duration;

    pub enum Role {
        Primary(InstanceGuard),
        Forwarded,
    }

    pub struct InstanceGuard;
    pub struct Presence;

    pub fn session_id() -> u32 { 0 }
    pub fn instance_name() -> String { "rustyfiles".into() }
    pub fn announce(_what: &str) -> Option<Presence> { Some(Presence) }
    pub fn is_announced(_what: &str) -> bool { false }
    pub fn wait_until_gone(_what: &str) -> bool { true }
    pub fn acquire(_message: &str) -> Role { Role::Primary(InstanceGuard) }
    // The other programs (DirectLook, the dock's search) talk over the same kind of socket as the file manager's own launches
    // (`handover`): one per program and user in $XDG_RUNTIME_DIR, a line over and "ok" back. Issue 2: as stubs, Space in rustyfiles
    // never reached DirectLook, and a second DirectLook started for every file.

    /// The first copy of `app` takes its socket; a later one hands `message` to it and is told to end.
    pub fn acquire_app(app: &str, message: &str) -> Role {
        match crate::handover::send_line(app, message, Duration::from_secs(2)) {
            Some(true) => Role::Forwarded,
            _ => {
                crate::handover::bind(app);
                Role::Primary(InstanceGuard)
            }
        }
    }
    /// Whether a running `app` took the line.
    pub fn send_to(app: &str, message: &str) -> bool { crate::handover::send_line(app, message, Duration::from_secs(2)) == Some(true) }
    pub fn serve(on_message: impl Fn(String) + Send + Sync + 'static) { serve_app(&instance_name(), on_message) }
    /// Every line that comes to `app`'s socket, on a thread of its own; the socket is made here when `acquire_app` did not.
    pub fn serve_app(app: &str, on_message: impl Fn(String) + Send + Sync + 'static) {
        crate::handover::serve_with(app, &crate::handover::OPEN, move |m, ack| {
            on_message(m);
            ack.done();
        });
    }
    pub fn runs_elevated_elsewhere(_app: &str) -> bool { false }
    pub fn elevated_copy_runs() -> bool { false }

    /// Waits for a process to end (at most a minute), giving whether it is gone.
    pub fn wait_for_process(pid: u32) -> bool {
        let start = std::time::Instant::now();
        while crate::lockers::running(pid) {
            if start.elapsed() > Duration::from_secs(60) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        true
    }
    pub fn notice(_title: &str, _text: &str) {}

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_line_reaches_the_program_that_serves_it() {
            let app = format!("rf-test-look-{}", std::process::id());
            assert!(!send_to(&app, "x"), "nobody serves it yet");
            assert!(matches!(acquire_app(&app, "first"), Role::Primary(_)));
            let (tx, rx) = std::sync::mpsc::channel();
            serve_app(&app, move |m| {
                let _ = tx.send(m);
            });
            assert!(send_to(&app, "hello"));
            assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), "hello");
            assert!(matches!(acquire_app(&app, "second"), Role::Forwarded));
            assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), "second");
            crate::handover::unbind(&app);
        }
    }
}

pub mod sta {
    //! The app's own threads for work the Windows shell would do in a COM apartment. On Linux there is
    //! no COM to enter: each job runs on a thread of its own with no window handle (0).
    pub fn run(f: impl FnOnce(isize) + Send + 'static) { std::thread::spawn(move || f(0)); }
    pub fn run_drag(f: impl FnOnce(isize) + Send + 'static) { std::thread::spawn(move || f(0)); }
    pub fn run_preview(f: impl FnOnce(isize) + Send + 'static) { std::thread::spawn(move || f(0)); }
    pub fn run_clipboard(f: impl FnOnce(isize) + Send + 'static) { std::thread::spawn(move || f(0)); }
    pub fn run_menu(f: impl FnOnce(isize) + Send + 'static) { std::thread::spawn(move || f(0)); }
    pub fn call<R: Send + 'static>(limit: std::time::Duration, f: impl FnOnce() -> R + Send + 'static) -> Option<R> {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || { let _ = tx.send(f()); });
        rx.recv_timeout(limit).ok()
    }
}

pub mod thumbs {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::time::Duration;

    #[derive(Clone)]
    pub struct Bgra {
        pub width: u32,
        pub height: u32,
        pub data: Vec<u8>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Kind { Icon, Thumbnail, ThumbnailOnly }

    pub fn has_provider(ext: &str) -> bool { crate::thumbnails::has_provider(ext) }
    pub fn stand_in(_is_dir: bool, _ext: &str) -> PathBuf { PathBuf::new() }
    pub fn keep_gdiplus_alive() {}
    /// The video thumbnailer is a Windows helper: on Linux the desktop's own thumbnailers do videos.
    pub fn set_video_thumbnail(_f: fn(&Path, u32) -> Option<Bgra>) {}
    pub fn folder_has_own_icon(_attrs: u32) -> bool { false }
    pub fn has_unique_icon(_ext: &str) -> bool { false }
    pub fn picture_only(path: &Path, size: u32) -> Option<Bgra> { crate::thumbnails::thumbnail(path, size) }
    pub fn get_image(path: &Path, size: u32, kind: Kind) -> anyhow::Result<Bgra> {
        // (a file type's icon is the app's own on Linux, from its icon set: only a file's own picture is made here)
        if kind == Kind::Icon {
            anyhow::bail!("no file icons from the system on Linux");
        }
        crate::thumbnails::thumbnail(path, size).ok_or_else(|| anyhow::anyhow!("no thumbnail"))
    }

    #[derive(Clone)]
    pub struct Request {
        pub key: u64,
        pub path: PathBuf,
        pub size: u32,
        pub kind: Kind,
        pub urgent: bool,
        pub fit: Option<u32>,
        pub keep_icon: bool,
    }

    impl Request {
        pub fn new(key: u64, path: PathBuf, size: u32, kind: Kind) -> Self {
            Self { key, path, size, kind, urgent: false, fit: None, keep_icon: false }
        }
    }

    pub struct Response {
        pub key: u64,
        pub image: Option<Arc<Bgra>>,
        pub dropped: bool,
        pub waited: Duration,
        pub took: Duration,
        pub urgent: bool,
    }

    type Queue = Arc<(parking_lot::Mutex<Vec<(Request, std::time::Instant)>>, parking_lot::Condvar)>;

    /// Workers for thumbnails. The newest requests go first (they are the rows the user looks at now), an `urgent` one (the
    /// preview of the file just selected) before them all; the workers run at a lower priority (nice 10), so a folder of large
    /// pictures never slows the window down.
    pub struct ThumbPool {
        queue: Queue,
        on_done: Arc<dyn Fn(Response) + Send + Sync>,
    }

    /// Requests waiting past this many: the oldest half (scrolled away) is dropped and told, to be asked again when seen.
    const BACKLOG: usize = 512;

    impl ThumbPool {
        pub fn with_priority(workers: usize, _foreground: bool, on_done: impl Fn(Response) + Send + Sync + 'static) -> Self {
            Self::new(workers, on_done)
        }
        pub fn new(workers: usize, on_done: impl Fn(Response) + Send + Sync + 'static) -> Self {
            let queue: Queue = Arc::new(Default::default());
            let on_done: Arc<dyn Fn(Response) + Send + Sync> = Arc::new(on_done);
            for i in 0..workers.max(1) {
                let (queue, on_done) = (queue.clone(), on_done.clone());
                let _ = std::thread::Builder::new().name(format!("rf-thumb-{i}")).spawn(move || {
                    unsafe { libc::setpriority(libc::PRIO_PROCESS, 0, 10) };
                    loop {
                        let (req, queued) = {
                            let mut q = queue.0.lock();
                            loop {
                                if let Some(i) = q.iter().rposition(|(r, _)| r.urgent) {
                                    break q.remove(i);
                                }
                                if let Some(x) = q.pop() {
                                    break x;
                                }
                                queue.1.wait(&mut q);
                            }
                        };
                        let started = std::time::Instant::now();
                        let image = get_image(&req.path, req.fit.unwrap_or(req.size), req.kind).ok().map(Arc::new);
                        on_done(Response { key: req.key, image, dropped: false, waited: started - queued, took: started.elapsed(), urgent: req.urgent });
                    }
                });
            }
            Self { queue, on_done }
        }
        pub fn request(&self, req: Request) {
            let mut q = self.queue.0.lock();
            let dropped: Vec<(Request, std::time::Instant)> = if q.len() >= BACKLOG { q.drain(0..BACKLOG / 2).collect() } else { Vec::new() };
            q.push((req, std::time::Instant::now()));
            drop(q);
            self.queue.1.notify_one();
            for (d, at) in dropped {
                (self.on_done)(Response { key: d.key, image: None, dropped: true, waited: at.elapsed(), took: Duration::ZERO, urgent: d.urgent });
            }
        }
        pub fn clear(&self) { self.queue.0.lock().clear(); }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_pool_answers_every_request() {
            let d = std::env::temp_dir().join(format!("rf-thumbpool-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            let p = d.join("a.txt-not-a-picture");
            std::fs::write(&p, b"x").unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            let tx = parking_lot::Mutex::new(tx);
            let pool = ThumbPool::new(2, move |r| {
                let _ = tx.lock().send(r.key);
            });
            for k in 0..5 {
                pool.request(Request::new(k, p.clone(), 96, Kind::Thumbnail));
            }
            let mut got: Vec<u64> = (0..5).map(|_| rx.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
            got.sort();
            assert_eq!(got, vec![0, 1, 2, 3, 4]);
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}

pub mod toast_post {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

    pub struct Button {
        pub label: String,
        pub argument: String,
    }

    pub struct Toast<'a> {
        pub tag: &'a str,
        pub title: &'a str,
        pub lines: &'a [&'a str],
        pub launch: &'a str,
        pub buttons: &'a [Button],
        pub stays: bool,
    }

    // The desktop's own notifications (any freedesktop notification daemon: mako, dunst, swaync, GNOME's, KDE's) through
    // notify-send, which waits for a click and prints the chosen action. Issue 2: as a stub Ferry's "Accept?" question and its
    // "received" note never showed on Linux. notify-send rather than a D-Bus crate: no new dependency, and libnotify is on
    // practically every desktop.

    /// The notifications on screen, by tag, with the id the daemon gave them (to close or replace them).
    static SHOWN: parking_lot::Mutex<Vec<(String, u32)>> = parking_lot::Mutex::new(Vec::new());

    pub fn available() -> bool { crate::on_path("notify-send") }

    pub fn show(_app_id: &str, toast: &Toast<'_>, on_activate: impl Fn(String) + Send + Sync + 'static) -> anyhow::Result<()> {
        let mut cmd = Command::new("notify-send");
        cmd.args(["--app-name=rustyfiles", "--icon=rustyfiles", "--print-id"]);
        // (one that asks stays until answered, as the Windows toast with scenario "reminder" does)
        cmd.arg(if toast.stays { "--expire-time=0" } else { "--expire-time=8000" });
        if let Some(id) = id_of(toast.tag) {
            cmd.arg(format!("--replace-id={id}"));
        }
        let mut arguments = Vec::new();
        if !toast.launch.is_empty() {
            // ("default" is the click on the notification itself)
            cmd.arg("--action=default=Open");
            arguments.push(("default".to_string(), toast.launch.to_string()));
        }
        for (i, b) in toast.buttons.iter().enumerate() {
            cmd.arg(format!("--action=b{i}={}", b.label));
            arguments.push((format!("b{i}"), b.argument.clone()));
        }
        cmd.arg(toast.title).arg(toast.lines.join("\n"));
        let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let out = child.stdout.take().ok_or_else(|| anyhow::anyhow!("notify-send: no output"))?;
        let tag = toast.tag.to_string();
        std::thread::spawn(move || {
            let mut lines = BufReader::new(out).lines();
            // first the id, then (after a click) the action's name
            if let Some(Ok(id)) = lines.next()
                && let Ok(id) = id.trim().parse::<u32>()
            {
                let mut shown = SHOWN.lock();
                shown.retain(|(t, _)| *t != tag);
                shown.push((tag.clone(), id));
            }
            let chosen = lines.next().and_then(Result::ok);
            let _ = child.wait();
            SHOWN.lock().retain(|(t, _)| *t != tag);
            if let Some(argument) = chosen.and_then(|c| arguments.into_iter().find(|(n, _)| *n == c.trim()).map(|(_, a)| a)) {
                on_activate(argument);
            }
        });
        Ok(())
    }

    fn id_of(tag: &str) -> Option<u32> { SHOWN.lock().iter().find(|(t, _)| t == tag).map(|(_, id)| *id) }

    /// Takes the notification away (the question was answered in the window, or the other side stopped waiting).
    pub fn remove(_app_id: &str, tag: &str) {
        let Some(id) = id_of(tag) else { return };
        let _ = Command::new("gdbus")
            .args([
                "call", "--session", "--dest", "org.freedesktop.Notifications", "--object-path", "/org/freedesktop/Notifications",
                "--method", "org.freedesktop.Notifications.CloseNotification",
            ])
            .arg(id.to_string())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

pub mod tree_watch {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    pub struct TreeWatch;
    #[derive(Debug, Clone, Default)]
    pub struct TreeChanges {
        pub paths: Vec<PathBuf>,
        pub rescan: bool,
    }

    pub fn watch_tree(_dir: &Path, _debounce: Duration, _on_change: impl Fn(TreeChanges) + Send + Sync + 'static) -> anyhow::Result<TreeWatch> {
        Ok(TreeWatch)
    }
}

pub mod volume {
    use std::path::{Path, PathBuf};

    #[derive(Debug, Clone, Default)]
    pub struct VolumeInfo {
        pub root: PathBuf,
        pub label: String,
        pub filesystem: String,
        pub serial: u32,
        pub total: u64,
        pub free: u64,
        pub drive_type: String,
    }

    impl VolumeInfo {
        pub fn serial_string(&self) -> String { format!("{:08X}", self.serial) }
    }

    pub fn drive_type_name(_t: u32) -> &'static str { "Fixed" }
    pub fn volume_info(root: &Path) -> anyhow::Result<VolumeInfo> {
        let v = crate::devices::scan().into_iter().filter(|v| v.mount.as_ref().is_some_and(|m| root.starts_with(m))).max_by_key(|v| v.mount.as_ref().map_or(0, |m| m.as_os_str().len()));
        let (free, total) = crate::devices::free_and_total(root).unwrap_or((0, 0));
        let serial = v.as_ref().map_or(0, |v| u32::from_str_radix(&v.uuid.replace('-', "").chars().take(8).collect::<String>(), 16).unwrap_or(0));
        let drive_type = match &v { Some(v) if v.network => "Network", Some(v) if v.removable => "Removable", _ => "Fixed" };
        Ok(VolumeInfo { root: root.to_path_buf(), label: v.as_ref().map(|v| v.label.clone()).unwrap_or_default(), filesystem: v.map(|v| v.fs).unwrap_or_default(), serial, total, free, drive_type: drive_type.into() })
    }
    pub fn set_label(_root: &Path, _label: &str) -> std::io::Result<()> { Ok(()) }
    pub fn bitlocker_state(_letter: char) -> Option<u32> { None }
    pub fn bitlocker_locked(_letter: char) -> bool { false }
    pub fn bitlocker_unlock_prompt(_letter: char) -> std::io::Result<()> { Ok(()) }
    pub fn removable_drives() -> Vec<(char, String)> {
        crate::drives::list_drives().into_iter().filter(|d| d.kind == crate::drives::DriveKind::Removable).map(|d| (d.letter, d.display_name())).collect()
    }
    pub fn eject(drive_letter: char) -> anyhow::Result<()> { crate::devices::eject(drive_letter) }
}

pub mod watch {
    //! Folder watching: inotify where the kernel has events, and looking again every few seconds
    //! where it has none - a network folder gets no event from the server, and some file systems
    //! cannot be watched at all.

    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant, UNIX_EPOCH};

    /// Keeps the watch alive; drop to stop it.
    pub struct DirWatch(Inner);
    enum Inner {
        Inotify(#[allow(dead_code)] crate::inotify::Watch),
        Poll(Poll),
    }

    /// A folder looked at every few seconds.
    struct Poll {
        stop: Arc<AtomicBool>,
        thread: Option<std::thread::JoinHandle<()>>,
    }
    impl Drop for Poll {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
        }
    }

    /// What a folder holds, cheaply: its own change time, its entries and a hash of their names. An
    /// added, removed or renamed entry changes it (a file's content alone does not, which the list
    /// does not show either).
    fn fingerprint(dir: &Path) -> Option<(u128, usize, u64)> {
        let md = std::fs::metadata(dir).ok()?;
        let modified = md.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos());
        let mut names: Vec<String> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(dir) {
            for e in rd.flatten() {
                names.push(e.file_name().to_string_lossy().into_owned());
            }
        }
        names.sort();
        let mut hash = 1_469_598_103_934_665_603u64;
        for n in &names {
            for b in n.as_bytes() {
                hash = (hash ^ u64::from(*b)).wrapping_mul(1_099_511_628_211);
            }
            hash = (hash ^ 0xff).wrapping_mul(1_099_511_628_211);
        }
        Some((modified, names.len(), hash))
    }

    fn poll(dir: &Path, every: Duration, on_change: impl Fn() + Send + 'static) -> Poll {
        let dir = dir.to_path_buf();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        // the first look is taken now: a change made before the thread starts is still seen
        let mut last = fingerprint(&dir);
        let thread = std::thread::Builder::new()
            .name("rf-watch-poll".into())
            .spawn(move || {
                while !stop_thread.load(Ordering::Relaxed) {
                    // in short steps, so a drop stops it at once
                    let until = Instant::now() + every;
                    while Instant::now() < until {
                        if stop_thread.load(Ordering::Relaxed) {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    let now = fingerprint(&dir);
                    if now != last {
                        last = now;
                        on_change();
                    }
                }
            })
            .ok();
        Poll { stop, thread }
    }

    fn is_network(dir: &Path) -> bool {
        crate::drives::is_network_path(dir)
    }

    #[derive(Debug, Clone, Default)]
    pub struct Changes {
        pub names: Vec<String>,
        pub rescan: bool,
    }

    /// The shortest wait between two looks at a folder (the caller's debounce is for events, which
    /// come one at a time; a poll reads the whole folder).
    const POLL_EVERY: Duration = Duration::from_secs(2);

    pub fn watch_dir(dir: &Path, debounce: Duration, on_change: impl Fn() + Send + Sync + 'static) -> anyhow::Result<DirWatch> {
        let cb: Arc<dyn Fn() + Send + Sync> = Arc::new(on_change);
        let every = debounce.max(POLL_EVERY);
        if is_network(dir) {
            let cb = cb.clone();
            return Ok(DirWatch(Inner::Poll(poll(dir, every, move || cb()))));
        }
        let cb2 = cb.clone();
        match crate::inotify::watch(dir, debounce, move |_| cb2()) {
            Ok(w) => Ok(DirWatch(Inner::Inotify(w))),
            Err(e) => {
                log::warn!("watch {}: {e}; looking at it every few seconds instead", dir.display());
                Ok(DirWatch(Inner::Poll(poll(dir, every, move || cb()))))
            }
        }
    }

    pub fn watch_dir_tree(dir: &Path, debounce: Duration, on_change: impl Fn() + Send + Sync + 'static) -> anyhow::Result<DirWatch> {
        // a poll of the top folder is what a network tree gets: a walk of the whole tree every few seconds would be too much
        watch_dir(dir, debounce, on_change)
    }

    pub fn watch_dir_changes(dir: &Path, debounce: Duration, on_change: impl Fn(Changes) + Send + Sync + 'static) -> anyhow::Result<DirWatch> {
        let cb: Arc<dyn Fn(Changes) + Send + Sync> = Arc::new(on_change);
        let every = debounce.max(POLL_EVERY);
        if is_network(dir) {
            let cb = cb.clone();
            return Ok(DirWatch(Inner::Poll(poll(dir, every, move || cb(Changes { names: Vec::new(), rescan: true })))));
        }
        let cb2 = cb.clone();
        match crate::inotify::watch(dir, debounce, move |b| cb2(Changes { names: b.names, rescan: b.rescan })) {
            Ok(w) => Ok(DirWatch(Inner::Inotify(w))),
            Err(e) => {
                log::warn!("watch {}: {e}; looking at it every few seconds instead", dir.display());
                Ok(DirWatch(Inner::Poll(poll(dir, every, move || cb(Changes { names: Vec::new(), rescan: true })))))
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::sync::mpsc::channel;

        fn scratch(name: &str) -> PathBuf {
            let d = std::env::temp_dir().join(format!("rf-linux-watch-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            d
        }

        #[test]
        fn the_fingerprint_follows_added_and_removed_names() {
            let d = scratch("print");
            let (_, count, hash) = fingerprint(&d).unwrap();
            std::fs::write(d.join("a.txt"), b"x").unwrap();
            let after = fingerprint(&d).unwrap();
            assert_eq!(after.1, count + 1);
            assert_eq!(after, fingerprint(&d).unwrap(), "the same folder, the same print");
            std::fs::remove_file(d.join("a.txt")).unwrap();
            let (_, count2, hash2) = fingerprint(&d).unwrap();
            assert_eq!((count2, hash2), (count, hash), "the names are back");
            let _ = std::fs::remove_dir_all(&d);
        }

        #[test]
        fn a_poll_reports_a_change_and_stops_when_dropped() {
            let d = scratch("poll");
            let (tx, rx) = channel();
            let w = poll(&d, Duration::from_millis(200), move || {
                let _ = tx.send(());
            });
            std::fs::write(d.join("new.txt"), b"x").unwrap();
            rx.recv_timeout(Duration::from_secs(3)).expect("the change was seen");
            drop(w);
            std::fs::write(d.join("later.txt"), b"x").unwrap();
            assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "nothing is reported after the drop");
            let _ = std::fs::remove_dir_all(&d);
        }
    }
}

pub mod wide {
    use std::ffi::OsStr;
    use std::path::Path;

    pub fn wide<S: AsRef<OsStr>>(s: S) -> Vec<u16> {
        s.as_ref().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect()
    }
    pub fn from_wide(buf: &[u16]) -> String {
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }
    pub fn long_path(p: &Path) -> Vec<u16> { wide(p) }
    pub fn shell_name<S: AsRef<OsStr>>(s: S) -> Vec<u16> { wide(s) }
}

pub mod window {
    pub fn set_topmost(_hwnd: isize, _on: bool) -> anyhow::Result<()> { Ok(()) }
    pub fn is_topmost(_hwnd: isize) -> bool { false }
    pub fn app_in_front() -> bool { true }
    pub fn rect(_hwnd: isize) -> Option<([i32; 4], bool)> { None }
    pub fn place(_hwnd: isize, _r: [i32; 4]) {}
    pub fn place_quietly(_hwnd: isize, _r: [i32; 4]) {}
    pub fn other_window_at_cursor(_own: isize) -> bool { false }
    pub fn root_window_at(_own: isize, _x: i32, _y: i32) -> Option<(isize, (i32, i32))> { None }
    pub fn is_minimized(_hwnd: isize) -> bool { false }
    pub fn maximize(_hwnd: isize) {}
    pub fn set_min_size(_hwnd: isize, _size: Option<(u16, u16)>) {}
    pub fn set_app_id(_id: &str) {}

    // The window handles this layer gets are GPUI's own on Linux, not Win32 ones: what a compositor
    // offers of these is done by GPUI, and the rest (topmost, revealing a workspace) has no Linux
    // equivalent to call.
    /// The scale of the display at a screen point (GPUI knows the displays; the app asks it there).
    pub fn scale_at_screen(_x: i32, _y: i32) -> f32 { 1.0 }
    pub fn root_window_at_screen_excluding(_x: i32, _y: i32, _skip: isize) -> isize { 0 }
    pub fn raise_no_activate(_hwnd: isize) {}
    pub fn reveal_workspace(_hwnd: isize) {}
    pub fn look_active(_hwnd: isize) {}
    pub fn set_rounded_no_border(_hwnd: isize) {}
    pub fn set_border_color(_hwnd: isize, _colorref: u32) {}
    pub fn set_dark_mode(_hwnd: isize, _dark: bool) {}
    pub fn set_system_corners(_hwnd: isize) {}
    pub fn set_small_corners(_hwnd: isize) {}
    pub fn set_round_corners(_hwnd: isize) {}
    pub fn set_owner(_hwnd: isize, _owner: isize) {}
    pub fn raise_above_owner(_hwnd: isize) {}
    pub fn owner_chain_topmost(_hwnd: isize) -> bool { false }
    pub fn enable(_hwnd: isize) {}
    /// (the window now in front, whether it took it) - nothing to hand over here.
    pub fn hand_foreground(_owner: isize) -> (isize, bool) { (0, false) }
    pub fn bring_to_front(_hwnd: isize) {}
    pub fn bring_to_front_quietly(_hwnd: isize) {}
    pub fn is_foreground(_hwnd: isize) -> bool { true }
    pub fn screen_color(_hwnd: isize, _x: i32, _y0: i32, _y1: i32) -> Option<[u8; 3]> { None }
    pub fn describe(_hwnd: isize) -> String { String::new() }
    pub fn owner_of(_hwnd: isize) -> isize { 0 }
    pub fn is_above(_a: isize, _b: isize) -> Option<bool> { None }
    pub fn exists(_hwnd: isize) -> bool { false }
    pub fn foreground() -> isize { 0 }
    pub fn set_cloaked(_hwnd: isize, _cloaked: bool) {}
    pub fn set_click_through(_hwnd: isize) {}
    pub fn rect_of(_hwnd: isize) -> Option<[i32; 4]> { None }
}
