//! Platform integration. Windows carries the native frame; other targets get a
//! no-op so the crate still builds for parity checks.

#[cfg(target_os = "windows")]
pub mod chrome;

#[cfg(not(target_os = "windows"))]
pub mod chrome {
    pub fn install(
        _hwnd: isize,
        _ui: crate::Weak<crate::AppWindow>,
        _frame: crate::core::palette::Palette,
    ) {
    }
    pub fn reveal_maximized() {}
    pub fn set_splash_active(_active: bool) {}
    pub fn minimize() {}
    pub fn toggle_maximize() {}
    pub fn close() {}
    pub fn hwnd() -> isize {
        0
    }
}
