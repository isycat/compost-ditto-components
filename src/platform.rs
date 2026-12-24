//! What differs between the systems a program runs on.

/// Whether the program runs on a Mac, whose keys are others.
#[cfg(not(target_family = "wasm"))]
pub(crate) fn on_mac() -> bool {
    cfg!(target_os = "macos")
}

/// Whether the browser runs on a Mac, whose keys are others.
#[cfg(target_family = "wasm")]
pub(crate) fn on_mac() -> bool {
    web_sys::window()
        .and_then(|window| window.navigator().platform().ok())
        .is_some_and(|platform| platform.starts_with("Mac"))
}
