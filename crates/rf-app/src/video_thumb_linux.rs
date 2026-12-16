//! The video thumbnail helper decodes a video's first picture on the GPU with `rustdecoder`:
//! that path is Windows-only. On Linux a video's thumbnail comes from the desktop's own
//! thumbnailers (`rf_linux::thumbnails`), so nothing is registered or decoded here.

use std::path::Path;

/// No helper of our own to register.
pub fn register() {}

/// Whether the file is a video we would decode ourselves: never here.
pub fn is_video_file(_path: &Path) -> bool {
    false
}
