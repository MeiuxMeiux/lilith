// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Off-screen test mode on Windows (card b-offscreen-noshow): the main window is shown WITHOUT
//! activation. A never-shown window rendered fine but hung exit: tao waits for an Idle that needs
//! a paint cycle a hidden window never gets (observed on Windows). Tauri's show()
//! activates (focus steal); so raw user32, no new deps: WS_EX_NOACTIVATE (never foreground) +
//! WS_EX_TOOLWINDOW (no taskbar button, no Alt-Tab), then ShowWindow(SW_SHOWNA) at OFFSCREEN_AT.
#![cfg_attr(not(windows), allow(dead_code))] // exstyle: Windows show() + unit tests

pub const WS_EX_TOOLWINDOW: isize = 0x0000_0080;
pub const WS_EX_APPWINDOW: isize = 0x0004_0000;
pub const WS_EX_NOACTIVATE: isize = 0x0800_0000;

/// Extended style for the off-screen window: never activated, never on the taskbar.
pub fn exstyle(old: isize) -> isize {
    (old | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW
}

#[cfg(windows)]
mod user32 {
    use std::ffi::c_void;
    pub const GWL_EXSTYLE: i32 = -20;
    pub const SW_SHOWNA: i32 = 8;
    pub const SWP_NOSIZE_NOZORDER_NOACTIVATE: u32 = 0x0001 | 0x0004 | 0x0010;
    #[link(name = "user32")]
    extern "system" {
        pub fn GetWindowLongPtrW(h: *mut c_void, i: i32) -> isize;
        pub fn SetWindowLongPtrW(h: *mut c_void, i: i32, v: isize) -> isize;
        pub fn ShowWindow(h: *mut c_void, cmd: i32) -> i32;
        pub fn SetWindowPos(
            h: *mut c_void,
            a: *mut c_void,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            f: u32,
        ) -> i32;
    }
}

/// Applies `exstyle`, moves to `at` (the builder's position was not applied: 626478cb launches
/// showed it at the default cascade spot, on screen) and shows without activating.
#[cfg(windows)]
pub fn show(window: &tauri::WebviewWindow, at: (i32, i32)) -> tauri::Result<isize> {
    let h: *mut std::ffi::c_void = window.hwnd()?.0; // HWND.0 is already this type
                                                     // SAFETY: h is this live window's HWND, used on the main thread (on_page_load).
    unsafe {
        let style = exstyle(user32::GetWindowLongPtrW(h, user32::GWL_EXSTYLE));
        user32::SetWindowLongPtrW(h, user32::GWL_EXSTYLE, style);
        let null = std::ptr::null_mut();
        user32::SetWindowPos(h, null, at.0, at.1, 0, 0, user32::SWP_NOSIZE_NOZORDER_NOACTIVATE);
        user32::ShowWindow(h, user32::SW_SHOWNA);
        Ok(style)
    }
}
