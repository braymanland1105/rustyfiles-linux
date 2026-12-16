//! The desktop view on Linux: not built. It shows Windows shell items (This PC, the Recycle Bin, the
//! user's folders) through Windows' shell, which Linux does not have. What other modules read from
//! it is here: the pure icon choices of the Settings page and the sidebar's type-to-select.

#[path = "desktop/choices.rs"]
pub mod choices;
#[path = "desktop/typeahead.rs"]
pub mod typeahead;

/// Whether our desktop window is open: never here.
pub fn window_open(_cx: &gpui_kit::App) -> bool {
    false
}

pub mod open {
    /// A start-up timing mark: the desktop's opening is not here, so there is nothing to mark.
    pub fn mark(_step: &str) {}
}
