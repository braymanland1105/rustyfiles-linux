//! Remote folders that can be written: FTP everywhere, and SFTP on Linux (the Linux platform layer
//! talks to the server through the system's OpenSSH). Windows' SFTP stays browse-only.

use std::path::{Path, PathBuf};

/// Whether this platform can change files on an SFTP server.
pub(crate) fn sftp_writable() -> bool {
    cfg!(target_os = "linux")
}

/// A remote location the file operations here can write to.
pub(crate) fn is_writable_remote(p: &Path) -> bool {
    rf_win::ftp::is_ftp(p) || (rf_win::sftp::is_sftp(p) && sftp_writable())
}

/// Whether a folder can take items copied or moved into it (a plain folder, or a writable remote one).
pub(crate) fn accepts_upload(dest: &Path) -> bool {
    !rf_win::ftp::is_remote(dest) || is_writable_remote(dest)
}

pub(crate) fn download(url: &str, dest: &Path) -> anyhow::Result<()> {
    if rf_win::ftp::is_ftp(Path::new(url)) {
        return rf_win::ftp::download(url, dest).map_err(anyhow::Error::from);
    }
    #[cfg(target_os = "linux")]
    if rf_win::sftp::is_sftp(Path::new(url)) {
        return rf_win::sftp::download(url, dest).map_err(anyhow::Error::from);
    }
    let _ = (url, dest);
    anyhow::bail!("this remote folder cannot be read here")
}

pub(crate) fn download_into(url: &str, is_dir: bool, dest_dir: &Path) -> anyhow::Result<PathBuf> {
    if rf_win::ftp::is_ftp(Path::new(url)) {
        return rf_win::ftp::download_into(url, is_dir, dest_dir).map_err(anyhow::Error::from);
    }
    #[cfg(target_os = "linux")]
    if rf_win::sftp::is_sftp(Path::new(url)) {
        return rf_win::sftp::download_into(url, is_dir, dest_dir).map_err(anyhow::Error::from);
    }
    let _ = (url, is_dir, dest_dir);
    anyhow::bail!("this remote folder cannot be read here")
}

pub(crate) fn upload(local: &Path, dir_url: &str) -> anyhow::Result<()> {
    if rf_win::ftp::is_ftp(Path::new(dir_url)) {
        return rf_win::ftp::upload(local, dir_url).map_err(anyhow::Error::from);
    }
    #[cfg(target_os = "linux")]
    if rf_win::sftp::is_sftp(Path::new(dir_url)) {
        return rf_win::sftp::upload(local, dir_url).map_err(anyhow::Error::from);
    }
    let _ = (local, dir_url);
    anyhow::bail!("this remote folder cannot be written here")
}

pub(crate) fn upload_tree(local: &Path, dir_url: &str) -> anyhow::Result<()> {
    if rf_win::ftp::is_ftp(Path::new(dir_url)) {
        return rf_win::ftp::upload_tree(local, dir_url).map_err(anyhow::Error::from);
    }
    #[cfg(target_os = "linux")]
    if rf_win::sftp::is_sftp(Path::new(dir_url)) {
        return rf_win::sftp::upload_tree(local, dir_url).map_err(anyhow::Error::from);
    }
    let _ = (local, dir_url);
    anyhow::bail!("this remote folder cannot be written here")
}

pub(crate) fn delete(url: &str, is_dir: bool) -> anyhow::Result<()> {
    if rf_win::ftp::is_ftp(Path::new(url)) {
        return rf_win::ftp::delete(url, is_dir).map_err(anyhow::Error::from);
    }
    #[cfg(target_os = "linux")]
    if rf_win::sftp::is_sftp(Path::new(url)) {
        return rf_win::sftp::delete(url, is_dir).map_err(anyhow::Error::from);
    }
    let _ = (url, is_dir);
    anyhow::bail!("this remote folder cannot be changed here")
}

pub(crate) fn make_dir(dir_url: &str, name: &str) -> anyhow::Result<()> {
    if rf_win::ftp::is_ftp(Path::new(dir_url)) {
        return rf_win::ftp::make_dir(dir_url, name).map_err(anyhow::Error::from);
    }
    #[cfg(target_os = "linux")]
    if rf_win::sftp::is_sftp(Path::new(dir_url)) {
        return rf_win::sftp::make_dir(dir_url, name).map_err(anyhow::Error::from);
    }
    let _ = (dir_url, name);
    anyhow::bail!("this remote folder cannot be written here")
}

pub(crate) fn rename(url: &str, new_name: &str) -> anyhow::Result<()> {
    if rf_win::ftp::is_ftp(Path::new(url)) {
        return rf_win::ftp::rename(url, new_name).map_err(anyhow::Error::from);
    }
    #[cfg(target_os = "linux")]
    if rf_win::sftp::is_sftp(Path::new(url)) {
        return rf_win::sftp::rename(url, new_name).map_err(anyhow::Error::from);
    }
    let _ = (url, new_name);
    anyhow::bail!("this remote folder cannot be changed here")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sftp_is_writable_on_linux_and_every_plain_folder_accepts_uploads() {
        assert_eq!(sftp_writable(), cfg!(target_os = "linux"));
        assert!(is_writable_remote(Path::new("ftp://host/dir")));
        assert_eq!(is_writable_remote(Path::new("sftp://user@host/dir")), cfg!(target_os = "linux"));
        assert!(!is_writable_remote(Path::new("/tmp")));
        assert!(accepts_upload(Path::new("/tmp")));
        assert!(accepts_upload(Path::new("ftp://host/dir")));
    }
}
