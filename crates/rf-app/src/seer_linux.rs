//! Seer (1218.io) is a Windows previewer reached over `WM_COPYDATA`: on Linux there is no Seer
//! window to send to, and the app's own preview pane does the work. Same names as `seer.rs`.

use std::path::{Path, PathBuf};

/// Hands a file to Seer (open, switch or toggle). Nothing to hand it to here.
pub fn space(_path: PathBuf) {}

/// Tells Seer that the focused item moved while its preview is open.
pub fn selection_is(_path: &Path) {}
