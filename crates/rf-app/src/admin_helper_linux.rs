//! The administrator helper is a Windows program (`rf-elevate`): on Linux there is nothing to set up, so the switch is off and
//! every job that would ask it says that it cannot. The same names as `admin_helper.rs`, so no caller has to know.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;

use gpui_kit::{App, SharedString};

use rf_win::diskusage::{DiskTree, Progress};

/// The switch is not offered: no feature here needs administrator rights through a helper.
pub const OFFERED: bool = false;
pub static ON: AtomicBool = AtomicBool::new(false);
pub static WOULD_HELP: AtomicBool = AtomicBool::new(false);
pub static OUTDATED: AtomicBool = AtomicBool::new(false);

pub fn check_version() {}
pub fn refresh_state() {}
pub fn note() -> Option<SharedString> {
    None
}
pub fn busy() -> bool {
    false
}
pub fn toggle(_on: bool, _cx: &mut App) {}

/// The file table of a volume through the helper: not here, so disk usage walks the folders.
pub fn fast_tree(_root: &Path, _cancel: &AtomicBool, _progress: &Progress) -> Option<DiskTree> {
    None
}

pub fn save_shortcut(_path: &Path, _d: &rf_win::shortcut::Details) -> Result<(), String> {
    Err("an all-users shortcut is a Windows thing".into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SharedDelete {
    Done,
    Declined,
    Failed,
    Unavailable,
}

/// There is no shared desktop to delete from on Linux.
pub fn delete_shared(_paths: &[PathBuf]) -> SharedDelete {
    SharedDelete::Unavailable
}

pub(crate) fn eject_fake() -> bool {
    std::env::var_os("RUSTYFILES_EJECT_FAKE").is_some()
}

/// Force-stops the drive's device: here that is the ordinary unmount-and-power-off of the drive layer.
pub fn usb_stop(letter: char) -> Result<String, String> {
    rf_win::volume::eject(letter).map_err(|e| format!("{e:#}"))?;
    Ok(String::new())
}

/// After a power-off on Linux the device is gone until it is plugged in again: nothing to resume.
pub fn usb_resume(_device_id: &str) -> Result<(), String> {
    Ok(())
}
