//! FTP folders, browsed over a plain TCP connection (no crate): the commands of RFC 959 that the
//! file manager needs - listing, reading and writing files, folders, renames and deletes.
//!
//! Only `ftp://` is spoken: `ftps://` would need TLS, which this does not do.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rf_core::{Entry, EntryKind};

pub fn is_ftp(p: &Path) -> bool {
    let s = p.to_string_lossy().to_ascii_lowercase();
    s.starts_with("ftp://")
}

pub fn is_remote(p: &Path) -> bool {
    is_ftp(p) || crate::sftp::is_sftp(p)
}

const TIMEOUT: Duration = Duration::from_secs(30);

/// The parts of an FTP address: `ftp://user:password@host:port/path` (no user: anonymous).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    pub user: String,
    pub password: String,
    pub host: String,
    pub port: u16,
    /// The path, percent-decoded, without its leading slash (empty: the login folder).
    pub path: String,
}

pub(crate) fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(hi), Some(lo)) = ((b[i + 1] as char).to_digit(16), (b[i + 2] as char).to_digit(16)) {
                out.push((hi << 4 | lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The inverse of [`percent_decode`]: every byte that is not unreserved (or `/`) as `%XX`.
pub fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn invalid(what: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, what.to_string())
}

impl Url {
    pub fn parse(url: &str) -> std::io::Result<Url> {
        if !url.get(..6).is_some_and(|s| s.eq_ignore_ascii_case("ftp://")) {
            return Err(invalid("not an ftp address"));
        }
        let rest = &url[6..];
        let (authority, path) = match rest.split_once('/') {
            Some((a, p)) => (a, p),
            None => (rest, ""),
        };
        let (userinfo, hostport) = match authority.rsplit_once('@') {
            Some((u, h)) => (Some(u), h),
            None => (None, authority),
        };
        let (user, password) = match userinfo {
            Some(u) => match u.split_once(':') {
                Some((n, p)) => (percent_decode(n), percent_decode(p)),
                None => (percent_decode(u), String::new()),
            },
            None => ("anonymous".to_string(), "anonymous@".to_string()),
        };
        let (host, port) = if let Some(rest) = hostport.strip_prefix('[') {
            let (h, after) = rest.split_once(']').ok_or_else(|| invalid("bad host"))?;
            (h.to_string(), after.strip_prefix(':').and_then(|p| p.parse().ok()).unwrap_or(21))
        } else {
            match hostport.rsplit_once(':') {
                Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (h.to_string(), p.parse().unwrap_or(21)),
                _ => (hostport.to_string(), 21),
            }
        };
        if host.is_empty() {
            return Err(invalid("the ftp address names no host"));
        }
        Ok(Url { user, password, host, port, path: percent_decode(path).trim_start_matches('/').to_string() })
    }
}

/// A command's text may not carry a line break (it would be another command).
fn checked(text: &str) -> std::io::Result<()> {
    if text.contains(['\r', '\n']) {
        return Err(invalid("a name with a line break cannot be sent to an FTP server"));
    }
    Ok(())
}

struct Session {
    ctl: BufReader<TcpStream>,
}

impl Session {
    fn open(u: &Url) -> std::io::Result<Session> {
        let addr = (u.host.as_str(), u.port).to_socket_addrs()?.next().ok_or_else(|| invalid("no address"))?;
        let stream = TcpStream::connect_timeout(&addr, TIMEOUT)?;
        stream.set_read_timeout(Some(TIMEOUT))?;
        stream.set_write_timeout(Some(TIMEOUT))?;
        let mut me = Session { ctl: BufReader::new(stream) };
        me.expect(&[220])?;
        let (code, _) = me.cmd_code(&format!("USER {}", u.user), &[230, 331])?;
        if code == 331 {
            me.cmd(&format!("PASS {}", u.password), &[230])?;
        }
        me.cmd("TYPE I", &[200])?;
        Ok(me)
    }

    /// One reply: its code and whole text (a multi-line reply is read to its end).
    fn reply(&mut self) -> std::io::Result<(u16, String)> {
        let mut text = String::new();
        let mut code = 0u16;
        loop {
            let mut line = String::new();
            if self.ctl.read_line(&mut line)? == 0 {
                return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "the FTP server closed the connection"));
            }
            text.push_str(line.trim_end());
            text.push('\n');
            let c: u16 = line.get(..3).and_then(|c| c.parse().ok()).ok_or_else(|| invalid(&format!("FTP answer: {}", line.trim_end())))?;
            if code == 0 {
                code = c;
            }
            // "123-" goes on, "123 " is the last line
            if line.as_bytes().get(3) != Some(&b'-') {
                break;
            }
        }
        Ok((code, text.trim_end().to_string()))
    }

    fn expect(&mut self, ok: &[u16]) -> std::io::Result<String> {
        let (code, text) = self.reply()?;
        if !ok.contains(&code) {
            return Err(std::io::Error::other(text));
        }
        Ok(text)
    }

    fn cmd_code(&mut self, text: &str, ok: &[u16]) -> std::io::Result<(u16, String)> {
        checked(text)?;
        self.ctl.get_mut().write_all(format!("{text}\r\n").as_bytes())?;
        let (code, line) = self.reply()?;
        if !ok.contains(&code) {
            return Err(std::io::Error::other(line));
        }
        Ok((code, line))
    }

    fn cmd(&mut self, text: &str, ok: &[u16]) -> std::io::Result<String> {
        self.cmd_code(text, ok).map(|(_, text)| text)
    }

    /// The data connection, from `PASV`. The address a server gives is often its own, not seen from
    /// here: the address of the control connection is used, with the port it gives.
    fn data(&mut self) -> std::io::Result<TcpStream> {
        let text = self.cmd("PASV", &[227])?;
        let open = text
            .find('(')
            .and_then(|i| text[i..].find(')').map(|j| &text[i + 1..i + j]))
            .ok_or_else(|| invalid("PASV answer"))?;
        let n: Vec<u16> = open.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        if n.len() < 6 {
            return Err(invalid("PASV answer"));
        }
        let port = n[4] * 256 + n[5];
        let peer = self.ctl.get_ref().peer_addr()?.ip();
        TcpStream::connect_timeout(&(peer, port).into(), TIMEOUT)
    }
}

// ---------------------------------------------------------------------------------------------------------------------
// Listing
// ---------------------------------------------------------------------------------------------------------------------

/// One `ls -l` style line (what `LIST` sends on a Unix server): permissions, links, owner, group, size,
/// month, day, time or year, name.
pub fn parse_list(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            continue;
        }
        let mut f = line.split_whitespace();
        let Some(perms) = f.next() else { continue };
        let first = perms.chars().next().unwrap_or(' ');
        if perms.len() < 10 || !matches!(first, 'd' | '-' | 'l') {
            continue;
        }
        let (_links, _owner, _group, size, _month, _day, _time) = (f.next(), f.next(), f.next(), f.next(), f.next(), f.next(), f.next());
        let name = f.collect::<Vec<_>>().join(" ");
        if name.is_empty() {
            continue;
        }
        let is_link = first == 'l';
        let name = if is_link { name.split(" -> ").next().unwrap_or(&name).to_string() } else { name };
        if name == "." || name == ".." {
            continue;
        }
        let is_dir = first == 'd';
        let size: u64 = size.and_then(|s| s.parse().ok()).unwrap_or(0);
        let attrs = if is_dir { rf_core::entry::attrs::DIRECTORY } else { 0 };
        let mut e = Entry::new(&name, if is_dir { EntryKind::Dir } else { EntryKind::File }, if is_dir { 0 } else { size }, 0, 0, attrs);
        e.link = is_link;
        out.push(e);
    }
    out.sort_by(|a, b| rf_core::sort::natural_cmp(&a.name, &b.name));
    out
}

/// `MLSD`'s lines: `type=file;size=12;modify=20261216123456; name`.
pub fn parse_mlsd(text: &str) -> Vec<Entry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        let Some((facts, name)) = line.split_once(' ') else { continue };
        let name = name.trim();
        if name.is_empty() || name == "." || name == ".." {
            continue;
        }
        let (mut is_dir, mut size, mut modified) = (false, 0u64, 0i64);
        let mut keep = true;
        for fact in facts.split(';') {
            let Some((k, v)) = fact.split_once('=') else { continue };
            match k.to_ascii_lowercase().as_str() {
                "type" => match v.to_ascii_lowercase().as_str() {
                    "dir" => is_dir = true,
                    "cdir" | "pdir" => keep = false,
                    _ => {}
                },
                "size" => size = v.parse().unwrap_or(0),
                "modify" => {
                    modified = chrono::NaiveDateTime::parse_from_str(v, "%Y%m%d%H%M%S")
                        .map(|d| d.and_utc().timestamp_millis())
                        .unwrap_or(0)
                }
                _ => {}
            }
        }
        if !keep {
            continue;
        }
        let attrs = if is_dir { rf_core::entry::attrs::DIRECTORY } else { 0 };
        out.push(Entry::new(name, if is_dir { EntryKind::Dir } else { EntryKind::File }, if is_dir { 0 } else { size }, modified, 0, attrs));
    }
    out.sort_by(|a, b| rf_core::sort::natural_cmp(&a.name, &b.name));
    out
}

fn listing(s: &mut Session, path: &str, mlsd: bool) -> std::io::Result<Option<Vec<Entry>>> {
    let data = s.data()?;
    let cmd = if mlsd { format!("MLSD {path}") } else { format!("LIST -a {path}") };
    if let Err(e) = s.cmd(cmd.trim_end(), &[125, 150]) {
        drop(data);
        // an old server has no MLSD (its one answer was the refusal): the caller tries LIST
        if mlsd {
            return Ok(None);
        }
        return Err(e);
    }
    let mut text = String::new();
    BufReader::new(data).read_to_string(&mut text)?;
    s.expect(&[226, 250])?;
    Ok(Some(if mlsd { parse_mlsd(&text) } else { parse_list(&text) }))
}

pub fn list(url: &str) -> anyhow::Result<Vec<Entry>> {
    let u = Url::parse(url)?;
    let mut s = Session::open(&u)?;
    // MLSD gives exact types and times; an old server has only LIST
    if let Some(v) = listing(&mut s, &u.path, true)? {
        return Ok(v);
    }
    Ok(listing(&mut s, &u.path, false)?.unwrap_or_default())
}

// ---------------------------------------------------------------------------------------------------------------------
// Transfers
// ---------------------------------------------------------------------------------------------------------------------

fn file_name_of(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| "ftp".into())
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() { name.to_string() } else { format!("{}/{}", dir.trim_end_matches('/'), name) }
}

pub fn download(url: &str, dest: &Path) -> anyhow::Result<()> {
    let u = Url::parse(url)?;
    let mut s = Session::open(&u)?;
    let mut data = s.data()?;
    s.cmd(&format!("RETR {}", u.path), &[125, 150])?;
    let mut file = std::fs::File::create(dest)?;
    std::io::copy(&mut data, &mut file)?;
    drop(data);
    s.expect(&[226, 250])?;
    Ok(())
}

pub fn download_into(url: &str, is_dir: bool, dest_dir: &Path) -> std::io::Result<PathBuf> {
    let u = Url::parse(url)?;
    let target = dest_dir.join(file_name_of(&u.path));
    if is_dir {
        std::fs::create_dir_all(&target)?;
        for e in list(url).map_err(|e| std::io::Error::other(format!("{e:#}")))? {
            let child = format!("{}/{}", url.trim_end_matches('/'), percent_encode(&e.name));
            download_into(&child, e.is_dir(), &target)?;
        }
    } else {
        std::fs::create_dir_all(dest_dir)?;
        download(url, &target).map_err(|e| std::io::Error::other(format!("{e:#}")))?;
    }
    Ok(target)
}

pub fn upload(local: &Path, dir_url: &str) -> anyhow::Result<()> {
    let u = Url::parse(dir_url)?;
    let name = local.file_name().ok_or_else(|| anyhow::anyhow!("{} has no name", local.display()))?;
    let mut s = Session::open(&u)?;
    let mut data = s.data()?;
    s.cmd(&format!("STOR {}", join(&u.path, &name.to_string_lossy())), &[125, 150])?;
    let mut file = std::fs::File::open(local)?;
    std::io::copy(&mut file, &mut data)?;
    drop(data);
    s.expect(&[226, 250])?;
    Ok(())
}

pub fn upload_tree(local: &Path, dir_url: &str) -> anyhow::Result<()> {
    if local.is_dir() {
        let name = local.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let u = Url::parse(dir_url)?;
        let here = join(&u.path, &name);
        let base = format!("ftp://{}:{}/{}", u.host, u.port, percent_encode(&here));
        if let Err(e) = make_dir(dir_url, &name) {
            // an existing folder is fine
            log::debug!("ftp: mkdir {here}: {e}");
        }
        for child in std::fs::read_dir(local)?.flatten() {
            upload_tree(&child.path(), &base)?;
        }
    } else {
        upload(local, dir_url)?;
    }
    Ok(())
}

pub fn delete(url: &str, is_dir: bool) -> anyhow::Result<()> {
    let u = Url::parse(url)?;
    let mut s = Session::open(&u)?;
    s.cmd(&format!("{} {}", if is_dir { "RMD" } else { "DELE" }, u.path), &[250, 200])?;
    Ok(())
}

pub fn make_dir(dir_url: &str, name: &str) -> anyhow::Result<()> {
    let u = Url::parse(dir_url)?;
    let mut s = Session::open(&u)?;
    s.cmd(&format!("MKD {}", join(&u.path, name)), &[257, 250])?;
    Ok(())
}

pub fn rename(url: &str, new_name: &str) -> anyhow::Result<()> {
    let u = Url::parse(url)?;
    let parent = Path::new(&u.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut s = Session::open(&u)?;
    s.cmd(&format!("RNFR {}", u.path), &[350])?;
    s.cmd(&format!("RNTO {}", join(&parent, new_name)), &[250])?;
    Ok(())
}

pub fn wininet_message(e: &anyhow::Error) -> String {
    e.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::net::TcpListener;
    use std::sync::{Arc, Mutex};

    /// A small FTP server: every control connection is served, with PASV data connections, and
    /// the commands are recorded (a STOR file is kept).
    fn server() -> (String, Arc<Mutex<Vec<String>>>, Arc<Mutex<HashMap<String, Vec<u8>>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let log = Arc::new(Mutex::new(Vec::new()));
        let files = Arc::new(Mutex::new(HashMap::new()));
        let (l, f) = (log.clone(), files.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (l, f) = (l.clone(), f.clone());
                std::thread::spawn(move || serve(stream, l, f));
            }
        });
        (format!("ftp://user:pass@127.0.0.1:{port}"), log, files)
    }

    fn serve(stream: TcpStream, log: Arc<Mutex<Vec<String>>>, files: Arc<Mutex<HashMap<String, Vec<u8>>>>) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        let _ = write!(writer, "220 fake ready\r\n");
        let mut data: Option<TcpListener> = None;
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            let line = line.trim_end().to_string();
            log.lock().unwrap().push(line.clone());
            let (cmd, arg) = line.split_once(' ').unwrap_or((line.as_str(), ""));
            match cmd.to_ascii_uppercase().as_str() {
                "USER" => { let _ = write!(writer, "331 password please\r\n"); }
                "PASS" => { let _ = write!(writer, "230 logged in\r\n"); }
                "TYPE" => { let _ = write!(writer, "200 binary\r\n"); }
                "PASV" => {
                    let dl = TcpListener::bind("127.0.0.1:0").unwrap();
                    let p = dl.local_addr().unwrap().port();
                    data = Some(dl);
                    let _ = write!(writer, "227 Entering Passive Mode (127,0,0,1,{},{}).\r\n", p / 256, p % 256);
                }
                "LIST" => {
                    let _ = write!(writer, "150 here it comes\r\n");
                    if let Some(dl) = data.take() {
                        let (mut d, _) = dl.accept().unwrap();
                        let _ = write!(d, "-rw-r--r-- 1 u g 5 Jan  1 00:00 hello.txt\r\ndrwxr-xr-x 2 u g 4096 Jan  1 00:00 sub\r\nlrwxrwxrwx 1 u g    3 Jan  1 00:00 link -> hello.txt\r\n");
                    }
                    let _ = write!(writer, "226 done\r\n");
                }
                "MLSD" => { let _ = write!(writer, "500 no MLSD here\r\n"); }
                "RETR" => {
                    let _ = write!(writer, "150 here it comes\r\n");
                    if let Some(dl) = data.take() {
                        let (mut d, _) = dl.accept().unwrap();
                        let _ = d.write_all(b"saved bytes");
                    }
                    let _ = write!(writer, "226 done\r\n");
                }
                "STOR" => {
                    let _ = write!(writer, "150 go ahead\r\n");
                    if let Some(dl) = data.take() {
                        let (mut d, _) = dl.accept().unwrap();
                        let mut bytes = Vec::new();
                        let _ = d.read_to_end(&mut bytes);
                        files.lock().unwrap().insert(arg.to_string(), bytes);
                    }
                    let _ = write!(writer, "226 done\r\n");
                }
                "RNFR" => { let _ = write!(writer, "350 name it\r\n"); }
                "RNTO" => { let _ = write!(writer, "250 renamed\r\n"); }
                "MKD" => { let _ = write!(writer, "257 made\r\n"); }
                "DELE" | "RMD" => { let _ = write!(writer, "250 gone\r\n"); }
                "QUIT" => { let _ = write!(writer, "221 bye\r\n"); return; }
                _ => { let _ = write!(writer, "502 what\r\n"); }
            }
        }
    }

    #[test]
    fn addresses_are_read_and_names_escaped() {
        let u = Url::parse("ftp://ada:s3cret@example.com:2121/pub/my%20file.txt").unwrap();
        assert_eq!((u.user.as_str(), u.password.as_str(), u.host.as_str(), u.port, u.path.as_str()), ("ada", "s3cret", "example.com", 2121, "pub/my file.txt"));
        let anon = Url::parse("ftp://example.com/").unwrap();
        assert_eq!((anon.user.as_str(), anon.port, anon.path.as_str()), ("anonymous", 21, ""));
        assert!(Url::parse("https://example.com").is_err());
        assert_eq!(percent_encode("a b/ç"), "a%20b/%C3%A7");
        assert_eq!(percent_decode("a%20b/%C3%A7"), "a b/ç");
    }

    #[test]
    fn listings_of_both_kinds_become_entries() {
        let unix = "-rw-r--r-- 1 u g 5 Jan  1 00:00 hello.txt\r\ndrwxr-xr-x 2 u g 4096 Jan  1 00:00 sub\r\nlrwxrwxrwx 1 u g    3 Jan  1 00:00 link -> hello.txt\r\ntotal 4\r\n";
        let v = parse_list(unix);
        assert_eq!(v.iter().map(|e| e.name.to_string()).collect::<Vec<_>>(), ["hello.txt", "link", "sub"]);
        assert!(v[2].is_dir() && v[1].link && v[0].size == 5);
        let mlsd = "type=file;size=12;modify=20261216123045; a.txt\r\ntype=dir; b\r\ntype=cdir; cdir\r\n";
        let v = parse_mlsd(mlsd);
        assert_eq!(v.iter().map(|e| e.name.to_string()).collect::<Vec<_>>(), ["a.txt", "b"]);
        assert!(v[1].is_dir());
        assert!(v[0].modified_ms > 0);
    }

    #[test]
    fn browsing_downloading_uploading_making_renaming_and_deleting_go_over_the_wire() {
        let (url, log, files) = server();
        let list = super::list(&format!("{url}/pub")).unwrap();
        assert_eq!(list.iter().map(|e| e.name.to_string()).collect::<Vec<_>>(), ["hello.txt", "link", "sub"]);

        let d = std::env::temp_dir().join(format!("rf-linux-ftp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let got = download_into(&format!("{url}/pub/hello.txt"), false, &d).unwrap();
        assert_eq!(std::fs::read(&got).unwrap(), b"saved bytes");

        let src = d.join("up.bin");
        std::fs::write(&src, b"to the server").unwrap();
        upload(&src, &format!("{url}/pub")).unwrap();
        assert_eq!(files.lock().unwrap().get("pub/up.bin").map(Vec::as_slice), Some(&b"to the server"[..]));

        make_dir(&format!("{url}/pub"), "new").unwrap();
        rename(&format!("{url}/pub/hello.txt"), "renamed.txt").unwrap();
        delete(&format!("{url}/pub/hello.txt"), false).unwrap();
        delete(&format!("{url}/pub/sub"), true).unwrap();
        let sent = log.lock().unwrap().clone();
        for want in ["PASV", "LIST -a pub", "RETR pub/hello.txt", "STOR pub/up.bin", "MKD pub/new", "RNFR pub/hello.txt", "RNTO pub/renamed.txt", "DELE pub/hello.txt", "RMD pub/sub"] {
            assert!(sent.iter().any(|l| l == want), "{want} not in {sent:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}