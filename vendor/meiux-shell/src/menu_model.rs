// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The application menu as data (child of `menu`): Electron's role menus
//! (`appMenu` .. `windowMenu`) expanded item by item, with Electron's own labels
//! and accelerators (Electron `menu-item-roles.ts`), so the per-OS shape an app
//! builds is testable on any host. The ids below are the items the shell itself
//! runs (`menu::on_event`); an app adds its own and dispatches them first.

/// The three platforms the Electron template distinguishes (`process.platform`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

impl Os {
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Os::Mac
        } else if cfg!(target_os = "windows") {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

/// An item the OS menu implements itself (`PredefinedMenuItem`); its
/// accelerator is the OS default (muda), not ours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Native {
    About,
    Services,
    Hide,
    HideOthers,
    ShowAll,
    Quit,
    CloseWindow,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    Zoom,
    BringAllToFront,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Separator,
    Native(Native),
    /// A Tauri `MenuItem`: id (menu.rs dispatches on it), label, accelerator.
    Custom {
        id: &'static str,
        label: &'static str,
        accel: Option<&'static str>,
    },
    Submenu {
        label: &'static str,
        role: SubRole,
        items: Vec<Entry>,
    },
}

/// macOS gives the Window and Help menus special NSApp behaviour (Electron's
/// `window` / `help` roles).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubRole {
    Plain,
    Window,
    Help,
}

/// Shell-run custom items (menu::on_event).
pub const RELOAD: &str = "view.reload";
pub const DEVTOOLS: &str = "view.toggle-devtools";
pub const ZOOM_RESET: &str = "view.reset-zoom";
pub const ZOOM_IN: &str = "view.zoom-in";
pub const ZOOM_OUT: &str = "view.zoom-out";
pub const FULLSCREEN: &str = "view.toggle-fullscreen";
pub const MINIMIZE: &str = "window.minimize";
pub const ZOOM: &str = "window.zoom";
pub const CLOSE: &str = "window.close";
pub const QUIT: &str = "app.quit";
