//! Platform integration. Windows carries the native frame; other targets get a
//! no-op so the crate still builds for parity checks.

#[cfg(target_os = "windows")]
pub mod chrome;

#[cfg(not(target_os = "windows"))]
pub mod chrome {
    pub fn install(_ui: slint::Weak<crate::AppWindow>) {}
    pub fn minimize() {}
    pub fn toggle_maximize() {}
    pub fn close() {}
    pub fn hwnd() -> isize {
        0
    }
}
