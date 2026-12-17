//! SFTP folders, browsed through the system's OpenSSH (`ssh`): a listing is `ls -lA` on the server.
//!
//! The app is read-only on these folders (transfers are a later issue), so listing is all that is
//! asked of the platform. Keys and the ssh-agent work as they do in a terminal; a password the
//! user types is handed to ssh through an askpass helper (never on a command line), and a server
//! whose key is not known yet is asked about, then trusted by writing it into `known_hosts`.

use std::path::Path;
use std::process::Command;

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
    c.args(["-o", "ConnectTimeout=10", "-o", "StrictHostKeyChecking=yes", "-o", "BatchMode=yes"]);
    // Only what the address says: ssh's own config (~/.ssh/config) knows the rest - a host alias's
    // User and Port, a jump host, an identity file - and forcing them here would break it.
    if u.port != 22 {
        c.args(["-p", &u.port.to_string()]);
    }
    if let Some(pw) = password(&u.target())
        && let Some(script) = askpass()
    {
        // the shape only, never the password: its length and kinds, and any character outside ASCII as a
        // code point (a composed letter and its base + accent look the same but are different bytes)
        let (mut letters, mut digits, mut other) = (0, 0, 0);
        for c in pw.chars() {
            if c.is_alphabetic() {
                letters += 1;
            } else if c.is_numeric() {
                digits += 1;
            } else {
                other += 1;
            }
        }
        let non_ascii: Vec<String> = pw.chars().filter(|c| !c.is_ascii()).map(|c| format!("U+{:04X}", c as u32)).collect();
        // a letter as a, a digit as 9, a space as _, any other character as #
        let pattern: String = pw
            .chars()
            .map(|c| if c.is_alphabetic() { 'a' } else if c.is_numeric() { '9' } else if c == ' ' { '_' } else { '#' })
            .collect();
        log::warn!(
            "sftp {}: asking with the saved password ({} characters: {letters} letters, {digits} digits, {other} other; non-ASCII: {}) through {}",
            u.target(),
            pw.chars().count(),
            if non_ascii.is_empty() { "none".to_string() } else { non_ascii.join(" ") },
            script.display()
        );
        log::warn!("sftp {}: password classes: {pattern} (a letter, 9 digit, # symbol, _ space)", u.target());
        // a hash to compare with: sha256("rustyfiles-sftp:" + the password), the same command run in a terminal says
        // whether the string here is the one the user means, without either of them being written down
        use sha2::Digest as _;
        let hex: String = sha2::Sha256::digest(format!("rustyfiles-sftp:{pw}").as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
        log::warn!("sftp {}: password check: sha256(\"rustyfiles-sftp:\" + password) = {hex}", u.target());
        c.env("SSH_ASKPASS", &script)
            .env("SSH_ASKPASS_REQUIRE", "force")
            .env("RF_SFTP_PASSWORD", pw)
            // the password is what the user gave us: keys are not tried until the attempts run out
            .args(["-o", "BatchMode=no", "-o", "NumberOfPasswordPrompts=1", "-o", "PreferredAuthentications=password,keyboard-interactive"]);
        // askpass is only used without a terminal; a GUI process has none, but DISPLAY is what ssh looks for
        if let Some(display) = std::env::var_os("DISPLAY") {
            c.env("DISPLAY", display);
        }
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

// ---------------------------------------------------------------------------------------------------------------------
// Listing
// ---------------------------------------------------------------------------------------------------------------------

pub fn list(url: &str) -> std::io::Result<Vec<Entry>> {
    let u = SftpUrl::parse(url).ok_or_else(|| invalid("not an sftp address"))?;
    let path = if u.path.is_empty() { ".".to_string() } else { u.path.clone() };
    let out = ssh(&u).arg("ls").arg("-lA").arg("--").arg(shq(&path)).output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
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
        log::warn!("sftp {}: ssh trace: {}", u.target(), trace.join(" | "));
        log::warn!("sftp {}: ssh said {}", u.target(), stderr.lines().last().unwrap_or("").trim());
        return Err(error_of(&stderr, &u));
    }
    Ok(crate::ftp::parse_list(&String::from_utf8_lossy(&out.stdout)))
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
    fn the_login_name_is_read_from_the_target() {
        assert_eq!(target_host("ada@nas:2222"), ("nas".to_string(), 2222));
        assert_eq!(target_host("nas"), ("nas".to_string(), 22));
        assert_eq!(known_hosts_name("nas", 22), "nas");
        assert_eq!(known_hosts_name("nas", 2222), "[nas]:2222");
    }
}
