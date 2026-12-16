//! The video thumbnail helper's process: the Windows one decodes on the GPU with `rustdecoder`.
//! On Linux it is never started (see `video_thumb_linux`).

/// The argument that makes a process the helper: none here.
pub fn is_arg(_first: Option<&str>) -> bool {
    false
}

/// Runs the helper; the exit code of the process.
pub fn run() -> i32 {
    0
}
