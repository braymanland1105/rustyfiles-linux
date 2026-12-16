//! The API of GPUI's Windows layer, for the shared code that speaks to it.
//!
//! On Windows that layer is `gpui-pre-windows` (our fork: the hybrid GPU/CPU renderer, drag-and-drop
//! hints, the frame's dark mode). On Linux GPUI's own window does what it did there, so every item
//! here changes nothing; it keeps the app's Windows code compiling unchanged.

use std::sync::atomic::AtomicBool;

/// Whether a pop-up menu keeps the window looking active while it is open.
pub static KEEP_ACTIVE_LOOK: AtomicBool = AtomicBool::new(false);
/// Whether the wheel scrolls smoothly (animated) rather than a line at a time.
pub static SMOOTH_SCROLL: AtomicBool = AtomicBool::new(true);

/// The frame's dark or light edge, for the system to draw.
pub fn set_frame_dark(_dark: Option<bool>) {}

pub mod hybrid {
    //! The renderer that moves a window between the graphics card and software drawing.

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum RendererMode {
        /// Decide by itself (a display change, a busy card).
        #[default]
        Auto,
        /// Stay on the graphics card.
        Gpu,
        /// Draw in software.
        Cpu,
    }

    /// What the renderer is doing now, for the badge in Settings.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct LoadSnapshot {
        pub gpu_percent: Option<f32>,
        pub cpu_percent: Option<f32>,
        pub last_frame_ms: f32,
    }

    pub fn set_mode(_mode: RendererMode) {}
    pub fn mode() -> RendererMode {
        RendererMode::Auto
    }
    /// How many times the window moved between the two.
    pub fn switch_count() -> u64 {
        0
    }
    /// How long the graphics device took to make, when it was made.
    pub fn gpu_device_ms() -> Option<u32> {
        None
    }
    pub fn set_fast_start(_on: bool) {}
    pub fn current_backend_label() -> &'static str {
        "CPU"
    }
    pub fn load_snapshot() -> LoadSnapshot {
        LoadSnapshot::default()
    }
}

pub mod dnd_hint {
    //! What the pointer says while something is dragged over a window.

    pub const NONE: u32 = 0;
    pub const COPY: u32 = 1;
    pub const MOVE: u32 = 2;
    pub const LINK: u32 = 4;

    pub fn set(_effect: u32) {}
    /// What the drag's source allows (a mask of the constants above): our file drags can be
    /// copied, moved, or made into shortcuts.
    pub fn allowed() -> u32 {
        COPY | MOVE | LINK
    }
    pub fn right_button() -> bool {
        false
    }
    /// Reads the dragged paths from the system's drop data.
    pub fn set_virtual_reader(_f: fn(*mut std::ffi::c_void, bool) -> Option<Vec<std::path::PathBuf>>) {}
    /// Keeps the paths of a drop that another program would read after the drag ends.
    pub fn set_drop_keeper(_f: fn(Vec<std::path::PathBuf>) -> Vec<std::path::PathBuf>) {}
}
