//! SFTP folders, browsed and changed through the system's OpenSSH (`ssh`): a listing is `ls -lA`
//! on the server and transfers use the server's ordinary file commands. Keys and the ssh-agent
//! work as they do in a terminal; a password the user types is handed to ssh through an askpass
//! helper (never on a command line), and a server whose key is not known yet is asked about, then
//! trusted by writing it into `known_hosts`.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use rf_core::Entry;

pub fn is_sftp(p: &Path) -> bool {
    p.to_str().is_some_and(|s| s.len() > 7 && s.as_bytes()[..7].eq_ignore_ascii_case(b"sftp://"))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SftpUrl {
    pub host: String,
    pub port: u16,
    pub user: Option<String>,
    pub path: String,
}

fn invalid(what: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, what.to_string())
}

impl SftpUrl {
    /// `sftp://[user@]host[:port]/path`.
    pub fn parse(s: &str) -> Option<SftpUrl> {
        let rest = s.strip_prefix("sftp://").or_else(|| s.strip_prefix("SFTP://"))?;
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let (user, hostport) = match authority.rsplit_once('@') {
            Some((u, h)) => (Some(u.to_string()), h),
            None => (None, authority),
        };
        let (host, port) = if let Some(rest) = hostport.strip_prefix('[') {
            let (h, after) = rest.split_once(']')?;
            (h.to_string(), after.strip_prefix(':').and_then(|p| p.parse().ok()).unwrap_or(22))
        } else {
            match hostport.rsplit_once(':') {
                Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h.to_string(), p.parse().unwrap_or(22)),
                _ => (hostport.to_string(), 22),
            }
        };
        if host.is_empty() {
            return None;
        }
        let path = crate::ftp::percent_decode(path);
        // the slash that separated the host from the path belongs to it (an absolute path)
        let path = if path.is_empty() { String::new() } else { format!("/{path}") };
        Some(SftpUrl { host, port, user, path })
    }

    /// The user to connect as: the one named, else this session's.
    pub fn user_name(&self) -> String {
        self.user
            .clone()
            .or_else(|| std::env::var("USER").ok().or_else(|| std::env::var("LOGNAME").ok()))
            .unwrap_or_default()
    }

    /// The name the questions and the password list go by.
    pub fn target(&self) -> String {
        format!("{}@{}:{}", self.user_name(), self.host, self.port)
    }

    fn login(&self) -> String {
        format!("{}@{}", self.user_name(), self.host)
    }
}

fn target_host(target: &str) -> (String, u16) {
    let without_user = target.rsplit_once('@').map_or(target, |(_, h)| h);
    match without_user.rsplit_once(':') {
        Some((h, p)) if p.chars().all(|c| c.is_ascii_digit()) => (h.to_string(), p.parse().unwrap_or(22)),
        _ => (without_user.to_string(), 22),
    }
}

/// The name of a host in `known_hosts`: the plain name for port 22, the bracketed one otherwise.
fn known_hosts_name(host: &str, port: u16) -> String {
    if port == 22 { host.to_string() } else { format!("[{host}]:{port}") }
}

// ---------------------------------------------------------------------------------------------------------------------
// Questions (a key to trust, a password to type)
// ---------------------------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    UnknownKey { target: String, algorithm: String, fingerprint: String },
    Password { target: String, wrong: bool, keys: bool },
}

impl Question {
    pub fn encode(&self) -> String {
        match self {
            Question::UnknownKey { target, algorithm, fingerprint } => format!("RF-SFTP-KEY\n{target}\n{algorithm}\n{fingerprint}"),
            Question::Password { target, wrong, keys } => format!("RF-SFTP-PASSWORD\n{target}\n{}\n{}", u8::from(*wrong), u8::from(*keys)),
        }
    }

    pub fn decode(error: &str) -> Option<Question> {
        let mut lines = error.lines();
        match lines.next()? {
            "RF-SFTP-KEY" => Some(Question::UnknownKey {
                target: lines.next()?.to_string(),
                algorithm: lines.next()?.to_string(),
                fingerprint: lines.next()?.to_string(),
            }),
            "RF-SFTP-PASSWORD" => Some(Question::Password { target: lines.next()?.to_string(), wrong: lines.next()? == "1", keys: lines.next()? == "1" }),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Passwords and host keys
// ---------------------------------------------------------------------------------------------------------------------

static PASSWORDS: parking_lot::Mutex<Option<std::collections::HashMap<String, String>>> = parking_lot::Mutex::new(None);

fn password(target: &str) -> Option<String> {
    PASSWORDS.lock().as_ref()?.get(target).cloned()
}

/// The password the user typed for `target` (host and user as [`SftpUrl::target`] gives them).
pub fn set_password(target: &str, password: String) {
    // a pasted password often carries the line end of where it came from; a terminal's Enter is
    // not part of the password it ends
    let password = password.trim_end_matches(['\r', '\n']).to_string();
    let mut all = PASSWORDS.lock();
    all.get_or_insert_with(Default::default).insert(target.to_string(), password);
}

fn known_hosts() -> Option<std::path::PathBuf> {
    Some(dirs::home_dir()?.join(".ssh/known_hosts"))
}

/// The key the server presents: its line in `ssh-keyscan` output and its fingerprint.
fn scanned_key(host: &str, port: u16) -> Option<(String, String, String)> {
    let out = Command::new("ssh-keyscan").args(["-T", "10", "-p", &port.to_string(), "-t", "ed25519,ecdsa,rsa", host]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find(|l| !l.trim().is_empty() && !l.starts_with('#'))?.to_string();
    let (algorithm, fingerprint) = fingerprint_of(&line)?;
    Some((line, algorithm, fingerprint))
}

/// "256 SHA256:abc… comment (ED25519)" of a key line, as (ED25519, SHA256:abc…).
fn fingerprint_of(key_line: &str) -> Option<(String, String)> {
    use std::io::Write as _;
    let mut child = Command::new("ssh-keygen").arg("-lf").arg("-").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().ok()?;
    child.stdin.take()?.write_all(key_line.as_bytes()).ok()?;
    let out = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    let f: Vec<&str> = text.split_whitespace().collect();
    let fingerprint = f.get(1)?.to_string();
    let algorithm = f.iter().rev().find_map(|w| w.strip_prefix('(').and_then(|w| w.strip_suffix(')'))).unwrap_or("ssh").to_string();
    Some((algorithm, fingerprint))
}

/// Trusts the server's key: it is scanned, its fingerprint must be the one the user was shown,
/// and it is written to `known_hosts` (this user's file, made private).
pub fn trust(target: &str, fingerprint: &str) -> std::io::Result<()> {
    let (host, port) = target_host(target);
    let (line, _, found) = scanned_key(&host, port)
        .ok_or_else(|| std::io::Error::other(format!("the key of {host} could not be read")))?;
    if found != fingerprint {
        return Err(std::io::Error::other(format!("the key of {host} changed (it was {fingerprint}, the server gives {found}): not trusted")));
    }
    let file = known_hosts().ok_or_else(|| std::io::Error::other("no home folder"))?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    }
    // a key line of known_hosts starts with the host name: the scanned one begins with the bare host
    let mut entry = line.replacen(host.as_str(), &known_hosts_name(&host, port), 1);
    entry.push('\n');
    use std::io::Write as _;
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&file)?;
    f.write_all(entry.as_bytes())?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// Running ssh
// ---------------------------------------------------------------------------------------------------------------------

/// The script ssh asks for a password through: it reads it from an environment variable, so the
/// password is never in a command line another user could read.
fn askpass() -> Option<std::path::PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let file = dir.join(format!("rf-askpass-{}.sh", unsafe { libc::getuid() }));
    if !file.exists() {
        std::fs::write(&file, "#!/bin/sh\nprintf '%s\\n' \"$RF_SFTP_PASSWORD\"\n").ok()?;
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o700)).ok()?;
    }
    Some(file)
}

fn ssh(u: &SftpUrl) -> Command {
    let mut c = Command::new("ssh");
    // one level of debug: the authentication steps, never a password
    c.arg("-v");
    c.args(["-o", "ConnectTimeout=10", "-o", "StrictHostKeyChecking=yes"]);
    // Only what the address says: ssh's own config (~/.ssh/config) knows the rest - a host alias's
    // User and Port, a jump host, an identity file - and forcing them here would break it.
    if u.port != 22 {
        c.args(["-p", &u.port.to_string()]);
    }
    if let Some(pw) = password(&u.target())
        && let Some(script) = askpass()
    {
        // (no BatchMode=yes before this: ssh keeps the FIRST value of an option, and a batch-mode
        // connection never asks the helper for the password)
        c.env("SSH_ASKPASS", &script)
            .env("SSH_ASKPASS_REQUIRE", "force")
            .env("RF_SFTP_PASSWORD", pw)
            // the password is what the user gave us: keys are not tried until the attempts run out
            .args(["-o", "BatchMode=no", "-o", "NumberOfPasswordPrompts=1", "-o", "PreferredAuthentications=password,keyboard-interactive"]);
        // askpass is only used without a terminal; a GUI process has none, but DISPLAY is what ssh looks for
        if let Some(display) = std::env::var_os("DISPLAY") {
            c.env("DISPLAY", display);
        }
    } else {
        // nothing to ask: no terminal, no prompt, a failure at once
        c.args(["-o", "BatchMode=yes"]);
    }
    match &u.user {
        Some(user) => c.arg(format!("{user}@{}", u.host)),
        None => c.arg(&u.host),
    };
    // nothing to type into: a password question goes through askpass, and without one ssh fails at once
    c.stdin(std::process::Stdio::null());
    c
}

/// Why a command failed, as a question when the user can answer it.
fn error_of(stderr: &str, u: &SftpUrl) -> std::io::Error {
    let text = stderr.trim();
    let low = text.to_ascii_lowercase();
    let key_problem = low.contains("host key verification failed")
        || low.contains("no matching host key")
        || low.contains("remote host identification has changed")
        || low.contains("no ed25519 host key is known")
        || low.contains("no ecdsa host key is known")
        || low.contains("no rsa host key is known");
    if key_problem {
        let (algorithm, fingerprint) = scanned_key(&u.host, u.port).map(|(_, a, f)| (a, f)).unwrap_or_else(|| ("ssh".into(), String::new()));
        return std::io::Error::other(Question::UnknownKey { target: u.target(), algorithm, fingerprint }.encode());
    }
    if low.contains("permission denied") || low.contains("no more authentication methods") {
        return std::io::Error::other(Question::Password { target: u.target(), wrong: password(&u.target()).is_some(), keys: low.contains("publickey") }.encode());
    }
    std::io::Error::other(text.to_string())
}

/// A path as the remote shell under ssh reads it: one argument, whatever it holds.
fn shq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// One step in a directory on the server: `name` inside `dir` (`dir` may be empty for the login folder).
fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else if dir == "/" {
        format!("/{name}")
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), name)
    }
}

/// The last part of a server path as a local name (for downloads).
fn leaf_name(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| "sftp".into())
}

/// Whether a server entry can be made inside a local folder without stepping out of it.
fn safe_leaf(name: &str) -> std::io::Result<&str> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\0') {
        return Err(invalid("unsafe sftp entry name"));
    }
    Ok(name)
}

fn valid_name(name: &str) -> std::io::Result<()> {
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\0') {
        return Err(invalid("invalid sftp entry name"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------
// Running remote commands
// ---------------------------------------------------------------------------------------------------------------------

fn log_ssh_failure(u: &SftpUrl, stderr: &str) {
    // the authentication steps only: which methods were offered and tried (never the password)
    let trace: Vec<&str> = stderr
        .lines()
        .map(str::trim)
        .filter(|l| {
            l.contains("Authenticating to")
                || l.contains("Authentications that can continue")
                || l.contains("Next authentication method")
                || l.contains("Authenticated to")
                || l.contains("Offering ")
                || l.contains("Will attempt key")
        })
        .collect();
    if !trace.is_empty() {
        log::warn!("sftp {}: ssh trace: {}", u.target(), trace.join(" | "));
    }
    log::warn!("sftp {}: ssh said {}", u.target(), stderr.lines().last().unwrap_or("").trim());
}

/// Whether ssh itself refused the connection or sign-in (rather than the remote command failing,
/// such as a file the user may not write: that must not ask for a password again).
fn connection_refused(stderr: &str) -> bool {
    let low = stderr.to_ascii_lowercase();
    low.contains("host key verification failed")
        || low.contains("remote host identification has changed")
        || low.contains("no matching host key")
        || low.contains("no ed25519 host key is known")
        || low.contains("no ecdsa host key is known")
        || low.contains("no rsa host key is known")
        || low.contains("permission denied (")
        || low.contains("permission denied, please try again")
        || low.contains("no more authentication methods")
        || low.contains("authentication failed")
        || low.contains("too many authentication failures")
}

/// The remote program's own error, without ssh's debug trace.
fn remote_message(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("debug")).collect();
    let tail: Vec<&str> = lines.iter().rev().take(3).rev().copied().collect();
    if tail.is_empty() { "ssh command failed".to_string() } else { tail.join("\n") }
}

fn failure(u: &SftpUrl, status: std::process::ExitStatus, stderr: &str) -> std::io::Error {
    log_ssh_failure(u, stderr);
    if status.code() == Some(255) || connection_refused(stderr) {
        error_of(stderr, u)
    } else {
        std::io::Error::other(remote_message(stderr))
    }
}

fn run(u: &SftpUrl, command: &str) -> std::io::Result<std::process::Output> {
    let out = ssh(u).arg(command).output()?;
    if !out.status.success() {
        return Err(failure(u, out.status, &String::from_utf8_lossy(&out.stderr)));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------------
// Listing
// ---------------------------------------------------------------------------------------------------------------------

fn list_at(u: &SftpUrl, path: &str) -> std::io::Result<Vec<Entry>> {
    // `command` skips aliases and shell functions (a login shell may wrap `ls` in a colouring tool)
    let out = ssh(u).arg("command").arg("ls").arg("-lA").arg("--").arg(shq(path)).output()?;
    if !out.status.success() {
        return Err(failure(u, out.status, &String::from_utf8_lossy(&out.stderr)));
    }
    Ok(crate::ftp::parse_list(&String::from_utf8_lossy(&out.stdout)))
}

pub fn list(url: &str) -> std::io::Result<Vec<Entry>> {
    let u = SftpUrl::parse(url).ok_or_else(|| invalid("not an sftp address"))?;
    let path = if u.path.is_empty() { ".".to_string() } else { u.path.clone() };
    list_at(&u, &path)
}

/// The item's metadata, for Properties and the multi-selection totals. GNU/BusyBox `stat` gives
/// permissions, sizes and times; an older server without it falls back to `ls -ld`.
pub fn stat(url: &str) -> std::io::Result<crate::fileinfo::Info> {
    let u = SftpUrl::parse(url).ok_or_else(|| invalid("not an sftp address"))?;
    let path = if u.path.is_empty() { ".".to_string() } else { u.path.clone() };
    let name = Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let command = format!("command stat -L -c '%A|%s|%Y|%W|%X|%b' -- {}", shq(&path));
    let out = ssh(&u).arg(&command).output()?;
    if out.status.success()
        && let Some(info) = parse_stat_line(&String::from_utf8_lossy(&out.stdout), &name)
    {
        return Ok(info);
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    if out.status.code() == Some(255) || connection_refused(&stderr) {
        return Err(failure(&u, out.status, &stderr));
    }
    let out = ssh(&u).arg(format!("command ls -ldL -- {}", shq(&path))).output()?;
    if !out.status.success() {
        return Err(failure(&u, out.status, &String::from_utf8_lossy(&out.stderr)));
    }
    parse_ls_ld(&String::from_utf8_lossy(&out.stdout), &name).ok_or_else(|| std::io::Error::other("unexpected stat answer from the server"))
}

fn parse_stat_line(text: &str, name: &str) -> Option<crate::fileinfo::Info> {
    let line = text.lines().next()?.trim_end_matches('\r');
    let f: Vec<&str> = line.split('|').collect();
    if f.len() < 6 {
        return None;
    }
    let mode = f[0];
    let first = mode.chars().next()?;
    if !matches!(first, '-' | 'd' | 'l' | 'c' | 'b' | 'p' | 's') || mode.len() < 10 {
        return None;
    }
    let is_dir = first == 'd';
    let size: u64 = f[1].parse().ok()?;
    let mtime: i64 = f[2].parse().unwrap_or(0);
    let btime: i64 = f[3].parse().unwrap_or(0);
    let atime: i64 = f[4].parse().unwrap_or(0);
    let blocks: Option<u64> = f[5].parse().ok();
    let mut attrs = 0u32;
    if is_dir {
        attrs |= rf_core::entry::attrs::DIRECTORY;
    }
    if name.starts_with('.') {
        attrs |= rf_core::entry::attrs::HIDDEN;
    }
    if mode.as_bytes().get(2) == Some(&b'-') {
        attrs |= rf_core::entry::attrs::READONLY;
    }
    if first == 'l' {
        attrs |= rf_core::entry::attrs::REPARSE_POINT;
    }
    Some(crate::fileinfo::Info {
        is_dir,
        size: if is_dir { 0 } else { size },
        size_on_disk: if is_dir { None } else { blocks.map(|b| b.saturating_mul(512)) },
        created_ms: if btime > 0 { btime.saturating_mul(1000) } else { 0 },
        modified_ms: mtime.max(0).saturating_mul(1000),
        accessed_ms: atime.max(0).saturating_mul(1000),
        attrs,
        opens_with: None,
        type_name: None,
    })
}

fn parse_ls_ld(text: &str, name: &str) -> Option<crate::fileinfo::Info> {
    let line = text.lines().next()?.trim_end_matches('\r');
    let mut f = line.split_whitespace();
    let mode = f.next()?;
    let first = mode.chars().next()?;
    if !matches!(first, '-' | 'd' | 'l' | 'c' | 'b' | 'p' | 's') || mode.len() < 10 {
        return None;
    }
    let _links = f.next()?;
    let _owner = f.next()?;
    let _group = f.next()?;
    let size: u64 = f.next()?.parse().ok()?;
    let is_dir = first == 'd';
    let mut attrs = 0u32;
    if is_dir {
        attrs |= rf_core::entry::attrs::DIRECTORY;
    }
    if name.starts_with('.') {
        attrs |= rf_core::entry::attrs::HIDDEN;
    }
    if mode.as_bytes().get(2) == Some(&b'-') {
        attrs |= rf_core::entry::attrs::READONLY;
    }
    if first == 'l' {
        attrs |= rf_core::entry::attrs::REPARSE_POINT;
    }
    Some(crate::fileinfo::Info {
        is_dir,
        size: if is_dir { 0 } else { size },
        size_on_disk: None,
        created_ms: 0,
        modified_ms: 0,
        accessed_ms: 0,
        attrs,
        opens_with: None,
        type_name: None,
    })
}

/// `find -exec stat` lines: `%A|%s` per entry, the root itself left out. One connection for the
/// whole tree (on a network share each new ssh can take a noticeable moment).
fn parse_find_stat(text: &str) -> Option<crate::foldersize::FolderSize> {
    let (mut bytes, mut files, mut dirs) = (0u64, 0u64, 0u64);
    for line in text.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty()) {
        let (mode, size) = line.split_once('|')?;
        let first = mode.chars().next()?;
        if mode.len() < 10 {
            return None;
        }
        match first {
            'd' => dirs = dirs.saturating_add(1),
            '-' => {
                let n: u64 = size.trim().parse().ok()?;
                bytes = bytes.saturating_add(n);
                files = files.saturating_add(1);
            }
            // links and special files are neither followed nor counted, as the local walk does
            'l' | 'c' | 'b' | 'p' | 's' => {}
            _ => return None,
        }
    }
    Some(crate::foldersize::FolderSize { bytes, files, dirs, allocated: None })
}

fn fast_folder_size(
    u: &SftpUrl,
    root: &str,
    cancel: &dyn Fn() -> bool,
) -> std::io::Result<Option<crate::foldersize::FolderSize>> {
    if cancel() {
        return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled"));
    }
    let command = format!(
        "command find {} -mindepth 1 -exec stat -c '%A|%s' -- {{}} +",
        shq(root)
    );
    let out = ssh(u).arg(&command).output()?;
    if out.status.success() {
        return Ok(parse_find_stat(&String::from_utf8_lossy(&out.stdout)));
    }
    let stderr = String::from_utf8_lossy(&out.stderr);
    if out.status.code() == Some(255) || connection_refused(&stderr) {
        return Err(failure(u, out.status, &stderr));
    }
    log::debug!("sftp folder size: find walk failed, using directory listings: {}", remote_message(&stderr));
    Ok(None)
}

/// Totals for everything under an SFTP folder, without following links. It first tries one `find`
/// pass on the server; an older server without that falls back to walking directory listings.
pub fn folder_size(
    url: &str,
    cancel: &dyn Fn() -> bool,
    on_progress: &mut dyn FnMut(&crate::foldersize::FolderSize),
) -> std::io::Result<crate::foldersize::FolderSize> {
    let u = SftpUrl::parse(url).ok_or_else(|| invalid("not an sftp address"))?;
    let root = if u.path.is_empty() { ".".to_string() } else { u.path.clone() };
    if let Some(size) = fast_folder_size(&u, &root, cancel)? {
        on_progress(&size);
        return Ok(size);
    }
    let mut todo = vec![root];
    let (mut bytes, mut files, mut dirs) = (0u64, 0u64, 0u64);
    let mut first = true;
    while let Some(dir) = todo.pop() {
        if cancel() {
            return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled"));
        }
        match list_at(&u, &dir) {
            Ok(entries) => {
                for e in entries {
                    if e.is_dir() {
                        dirs = dirs.saturating_add(1);
                        todo.push(join(&dir, &e.name));
                    } else if !e.link {
                        bytes = bytes.saturating_add(e.size);
                        files = files.saturating_add(1);
                    }
                }
            }
            Err(e) if first => return Err(e),
            Err(e) => log::debug!("sftp folder size: skipping {dir}: {e}"),
        }
        first = false;
        on_progress(&crate::foldersize::FolderSize { bytes, files, dirs, allocated: None });
    }
    Ok(crate::foldersize::FolderSize { bytes, files, dirs, allocated: None })
}

// ---------------------------------------------------------------------------------------------------------------------
// Transfers
// ---------------------------------------------------------------------------------------------------------------------

fn download_at(u: &SftpUrl, remote: &str, dest: &Path) -> std::io::Result<()> {
    let file = std::fs::File::create(dest)?;
    let child = ssh(u)
        .arg(format!("command cat -- {}", shq(remote)))
        .stdout(Stdio::from(file))
        .stderr(Stdio::piped())
        .spawn()?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        let _ = std::fs::remove_file(dest);
        return Err(failure(u, out.status, &String::from_utf8_lossy(&out.stderr)));
    }
    Ok(())
}

pub fn download(url: &str, dest: &Path) -> std::io::Result<()> {
    let u = SftpUrl::parse(url).ok_or_else(|| invalid("not an sftp address"))?;
    if u.path.is_empty() {
        return Err(invalid("not a file on the sftp server"));
    }
    download_at(&u, &u.path, dest)
}

fn fetch(u: &SftpUrl, remote: &str, is_dir: bool, local: &Path, depth: u32) -> std::io::Result<()> {
    if depth > 64 {
        return Err(std::io::Error::other("sftp download: folders too deep"));
    }
    if !is_dir {
        return download_at(u, remote, local);
    }
    std::fs::create_dir_all(local)?;
    for e in list_at(u, remote)? {
        let Ok(leaf) = safe_leaf(&e.name) else {
            log::warn!("sftp download: left out {:?} in {remote}", e.name);
            continue;
        };
        fetch(u, &join(remote, leaf), e.is_dir(), &local.join(leaf), depth + 1)?;
    }
    Ok(())
}

pub fn download_into(url: &str, is_dir: bool, dest_dir: &Path) -> std::io::Result<PathBuf> {
    let u = SftpUrl::parse(url).ok_or_else(|| invalid("not an sftp address"))?;
    let name = leaf_name(&u.path);
    let target = dest_dir.join(safe_leaf(&name)?);
    let remote = if u.path.is_empty() { ".".to_string() } else { u.path.clone() };
    fetch(&u, &remote, is_dir, &target, 0)?;
    Ok(target)
}

fn upload_at(local: &Path, u: &SftpUrl, remote: &str) -> std::io::Result<()> {
    let mut src = std::fs::File::open(local)?;
    let mut child = ssh(u)
        .arg(format!("command cat > {}", shq(remote)))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()?;
    let copied = match child.stdin.take() {
        Some(mut stdin) => std::io::copy(&mut src, &mut stdin),
        None => Ok(0),
    };
    let out = child.wait_with_output()?;
    // a refused sign-in closes the pipe early: report the question, not the broken pipe
    if !out.status.success() {
        return Err(failure(u, out.status, &String::from_utf8_lossy(&out.stderr)));
    }
    copied?;
    Ok(())
}

pub fn upload(local: &Path, dir_url: &str) -> std::io::Result<()> {
    let u = SftpUrl::parse(dir_url).ok_or_else(|| invalid("not an sftp address"))?;
    let name = local.file_name().ok_or_else(|| invalid("the file has no name"))?.to_string_lossy();
    upload_at(local, &u, &join(&u.path, &name))
}

fn upload_tree_at(local: &Path, u: &SftpUrl, remote_dir: &str, depth: u32) -> std::io::Result<()> {
    if depth > 64 {
        return Err(std::io::Error::other("sftp upload: folders too deep"));
    }
    if local.is_dir() {
        let name = local.file_name().ok_or_else(|| invalid("the folder has no name"))?.to_string_lossy();
        let here = join(remote_dir, &name);
        if let Err(e) = run(u, &format!("command mkdir -- {}", shq(&here))) {
            // an existing folder is fine
            log::debug!("sftp: mkdir {here}: {e}");
        }
        for child in std::fs::read_dir(local)? {
            upload_tree_at(&child?.path(), u, &here, depth + 1)?;
        }
    } else {
        let name = local.file_name().ok_or_else(|| invalid("the file has no name"))?.to_string_lossy();
        upload_at(local, u, &join(remote_dir, &name))?;
    }
    Ok(())
}

pub fn upload_tree(local: &Path, dir_url: &str) -> std::io::Result<()> {
    let u = SftpUrl::parse(dir_url).ok_or_else(|| invalid("not an sftp address"))?;
    upload_tree_at(local, &u, &u.path, 0)
}

pub fn delete(url: &str, is_dir: bool) -> std::io::Result<()> {
    let _ = is_dir;
    let u = SftpUrl::parse(url).ok_or_else(|| invalid("not an sftp address"))?;
    if u.path.is_empty() || u.path == "/" {
        return Err(invalid("refusing to delete the server root"));
    }
    // recursive works for a file too, and for a folder whose kind the caller could not tell (a sidebar folder)
    run(&u, &format!("command rm -rf -- {}", shq(&u.path)))?;
    Ok(())
}

pub fn make_dir(dir_url: &str, name: &str) -> std::io::Result<()> {
    valid_name(name)?;
    let u = SftpUrl::parse(dir_url).ok_or_else(|| invalid("not an sftp address"))?;
    let target = join(&u.path, name);
    run(&u, &format!("command mkdir -- {}", shq(&target)))?;
    Ok(())
}

pub fn rename(url: &str, new_name: &str) -> std::io::Result<()> {
    valid_name(new_name)?;
    let u = SftpUrl::parse(url).ok_or_else(|| invalid("not an sftp address"))?;
    if u.path.is_empty() || u.path == "/" {
        return Err(invalid("the server root cannot be renamed"));
    }
    let parent = match u.path.rfind('/') {
        Some(0) => "/".to_string(),
        Some(i) => u.path[..i].to_string(),
        None => String::new(),
    };
    let target = join(&parent, new_name);
    let (from_q, to_q) = (shq(&u.path), shq(&target));
    // never write over another item (a case-only rename may point at the same entry on a server that folds case).
    // The check is a command of its own: a compound shell statement would break under a login shell that is not sh.
    if u.path.to_lowercase() != target.to_lowercase() {
        let check = ssh(&u).arg(format!("command ls -d -- {to_q}")).output()?;
        if check.status.code() == Some(255) || connection_refused(&String::from_utf8_lossy(&check.stderr)) {
            return Err(failure(&u, check.status, &String::from_utf8_lossy(&check.stderr)));
        }
        if check.status.success() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "a file with that name already exists"));
        }
    }
    run(&u, &format!("command mv -- {from_q} {to_q}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_read_with_their_user_and_port() {
        let u = SftpUrl::parse("sftp://ada@nas.local:2222/home/ada/My Files").unwrap();
        assert_eq!((u.host.as_str(), u.port, u.user.as_deref(), u.path.as_str()), ("nas.local", 2222, Some("ada"), "/home/ada/My Files"));
        let plain = SftpUrl::parse("sftp://server/pub").unwrap();
        assert_eq!((plain.host.as_str(), plain.port, plain.user.is_none(), plain.path.as_str()), ("server", 22, true, "/pub"));
        let six = SftpUrl::parse("sftp://[fe80::1]:2200/x").unwrap();
        assert_eq!((six.host.as_str(), six.port), ("fe80::1", 2200));
        assert!(SftpUrl::parse("ftp://server").is_none());
        assert!(SftpUrl::parse("sftp:///nothing").is_none());
    }

    #[test]
    fn a_question_survives_being_written_and_read() {
        for q in [
            Question::UnknownKey { target: "ada@nas:22".into(), algorithm: "ED25519".into(), fingerprint: "SHA256:abc".into() },
            Question::Password { target: "ada@nas:22".into(), wrong: true, keys: false },
        ] {
            assert_eq!(Question::decode(&q.encode()), Some(q));
        }
        assert_eq!(Question::decode("something else"), None);
    }

    #[test]
    fn a_pasted_passwords_line_end_is_not_part_of_it() {
        let target = "test@host:22";
        set_password(target, "secret\r\n".into());
        assert_eq!(password(target).as_deref(), Some("secret"));
        // spaces are part of a password
        set_password(target, " with space ".into());
        assert_eq!(password(target).as_deref(), Some(" with space "));
    }

    #[test]
    fn a_permission_error_asks_for_the_password() {
        let u = SftpUrl { host: "nas".into(), port: 22, user: Some("ada".into()), path: String::new() };
        let e = error_of("ada@nas: Permission denied (publickey,password).", &u);
        assert_eq!(
            Question::decode(&e.to_string()),
            Some(Question::Password { target: "ada@nas:22".into(), wrong: false, keys: true })
        );
    }

    #[test]
    fn a_file_the_server_refuses_is_not_taken_for_a_sign_in_question() {
        use std::os::unix::process::ExitStatusExt as _;
        let u = SftpUrl { host: "nas".into(), port: 22, user: Some("ada".into()), path: String::new() };
        let status = std::process::ExitStatus::from_raw(1 << 8);
        let e = failure(&u, status, "debug1: sending command\ncommand cat: /readonly/a.txt: Permission denied\n");
        assert_eq!(Question::decode(&e.to_string()), None);
        assert!(e.to_string().contains("Permission denied"), "{e}");
        let refused = failure(&u, status, "ada@nas: Permission denied (publickey,password).");
        assert_eq!(
            Question::decode(&refused.to_string()),
            Some(Question::Password { target: "ada@nas:22".into(), wrong: false, keys: true })
        );
    }

    #[test]
    fn the_login_name_is_read_from_the_target() {
        assert_eq!(target_host("ada@nas:2222"), ("nas".to_string(), 2222));
        assert_eq!(target_host("nas"), ("nas".to_string(), 22));
        assert_eq!(known_hosts_name("nas", 22), "nas");
        assert_eq!(known_hosts_name("nas", 2222), "[nas]:2222");
    }

    #[test]
    fn remote_paths_join_at_the_root_and_at_the_login_folder() {
        assert_eq!(join("", "a.txt"), "a.txt");
        assert_eq!(join("/", "a.txt"), "/a.txt");
        assert_eq!(join("/home/ada", "a.txt"), "/home/ada/a.txt");
        assert_eq!(join("/home/ada/", "a.txt"), "/home/ada/a.txt");
        assert!(valid_name("a.txt").is_ok());
        for bad in ["", ".", "..", "a/b", "a\0b"] {
            assert!(valid_name(bad).is_err(), "{bad:?}");
            assert!(safe_leaf(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn stat_lines_become_properties_info() {
        let i = parse_stat_line("drwxr-xr-x|4096|1700000000|1699999000|1700000500|8\n", "photos").unwrap();
        assert!(i.is_dir && i.size == 0 && i.attrs & rf_core::entry::attrs::DIRECTORY != 0);
        assert_eq!((i.modified_ms, i.created_ms, i.accessed_ms), (1_700_000_000_000, 1_699_999_000_000, 1_700_000_500_000));
        let f = parse_stat_line("-r--r--r--|1234|1700000000|0|1700000500|4\n", ".secret").unwrap();
        assert!(!f.is_dir && f.size == 1234 && f.size_on_disk == Some(2048));
        assert!(f.attrs & rf_core::entry::attrs::READONLY != 0 && f.attrs & rf_core::entry::attrs::HIDDEN != 0);
        let l = parse_ls_ld("-rw-r--r-- 1 u g 42 Jan 1 12:00 a.txt\n", "a.txt").unwrap();
        assert!(!l.is_dir && l.size == 42 && l.modified_ms == 0);
    }

    #[test]
    fn find_stat_output_gives_folder_totals_without_links() {
        let text = "drwxr-xr-x|4096\ndrwxr-xr-x|4096\n-rw-r--r--|120\nlrwxrwxrwx|7\n-rw-r--r--|80\n";
        let size = parse_find_stat(text).unwrap();
        assert_eq!((size.bytes, size.files, size.dirs), (200, 2, 2));
        assert_eq!(parse_find_stat("").unwrap().files, 0);
        assert!(parse_find_stat("not a stat line").is_none());
    }

    /// Needs a server: RF_SFTP_TEST=sftp://user@host/path, signed in with the agent or a key in ~/.ssh, its key in known_hosts.
    /// The folder must be writable; a uniquely named folder is made in it and removed again.
    #[test]
    fn live_server_can_be_written() {
        let Ok(base) = std::env::var("RF_SFTP_TEST") else { return };
        let base = base.trim_end_matches('/').to_string();
        let tag = format!("rf-write-{}", std::process::id());
        let url = format!("{base}/{tag}");
        make_dir(&base, &tag).expect("mkdir");
        let tmpdir = std::env::temp_dir().join(format!("rf-sftp-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmpdir);
        std::fs::create_dir_all(tmpdir.join("tree/inner")).unwrap();
        std::fs::write(tmpdir.join("up.txt"), b"hello sftp").unwrap();
        std::fs::write(tmpdir.join("tree/inner/deep.bin"), [0u8, 1, 2, 255]).unwrap();

        upload(&tmpdir.join("up.txt"), &url).expect("upload");
        let got = tmpdir.join("got.txt");
        download(&format!("{url}/up.txt"), &got).expect("download");
        assert_eq!(std::fs::read(&got).unwrap(), b"hello sftp");
        let quoted = tmpdir.join("it's a file.txt");
        std::fs::write(&quoted, b"quoted").unwrap();
        upload(&quoted, &url).expect("upload with an apostrophe");
        rename(&format!("{url}/up.txt"), "renamed.txt").expect("rename");
        make_dir(&url, "tree").unwrap();
        let err = rename(&format!("{url}/renamed.txt"), "tree").expect_err("an existing name is not replaced");
        assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
        let listed = list(&url).expect("list");
        assert!(listed.iter().any(|e| e.name.to_string() == "renamed.txt"));
        assert!(listed.iter().any(|e| e.name.to_string() == "it's a file.txt"));

        upload_tree(&tmpdir.join("tree"), &url).expect("upload tree");
        let out = tmpdir.join("out");
        download_into(&format!("{url}/tree"), true, &out).expect("download tree");
        assert_eq!(std::fs::read(out.join("tree/inner/deep.bin")).unwrap(), [0u8, 1, 2, 255]);

        let file_info = stat(&format!("{url}/renamed.txt")).expect("stat file");
        assert!(!file_info.is_dir && file_info.size == 10 && file_info.modified_ms > 0);
        assert!(stat(&url).expect("stat folder").is_dir);
        let mut progress = 0;
        let size = folder_size(&url, &|| false, &mut |_| progress += 1).expect("folder size");
        assert_eq!((size.bytes, size.files, size.dirs), (20, 3, 2));
        assert!(progress > 0);
        let through_platform = crate::foldersize::folder_size(Path::new(&url), &|| false, &mut |_| {}).expect("platform folder size");
        assert_eq!((through_platform.bytes, through_platform.files, through_platform.dirs), (20, 3, 2));
        let cache = crate::foldersize::FolderSizeCache::new(32);
        let cached = cache.get_or_compute(Path::new(&url), &|| false, &mut |_| {}).expect("cached folder size");
        assert_eq!(cached.bytes, 20);

        // a folder of many files at once: every one is its own ssh run, which is where a whole
        // paste of them can stop half-way
        let many = tmpdir.join("many");
        std::fs::create_dir(&many).unwrap();
        for i in 0..40 {
            std::fs::write(many.join(format!("f{i:02}.txt")), format!("file {i}")).unwrap();
        }
        upload_tree(&many, &url).expect("upload many");
        assert_eq!(list(&format!("{url}/many")).expect("list many").len(), 40);
        delete(&format!("{url}/many"), true).expect("delete many");

        delete(&format!("{url}/renamed.txt"), false).expect("delete file");
        delete(&format!("{url}/tree"), true).expect("delete tree");
        delete(&url, true).expect("delete folder");
        let _ = std::fs::remove_dir_all(&tmpdir);
    }
}
