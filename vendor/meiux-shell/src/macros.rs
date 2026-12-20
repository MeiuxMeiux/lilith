// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The one command list: a single invoke_handler for shell and app commands.

/// The shell's commands followed by `$app`, handed to the macro in braces:
/// `__shell_commands!({tauri::generate_handler} [app::cmd])`. Order and names
/// equal `build::SHELL_COMMANDS` (crate test).
#[doc(hidden)]
#[macro_export]
macro_rules! __shell_commands {
    ({$($then:tt)*} [$($app:path),* $(,)?]) => {
        $($then)*![
            $crate::commands::core_info,
            $crate::commands::dialog_open,
            $crate::commands::dialog_save,
            $crate::commands::secret_set,
            $crate::commands::secret_has,
            $crate::commands::secret_delete,
            $crate::commands::window_minimize,
            $crate::commands::window_toggle_maximize,
            $crate::commands::window_is_maximized,
            $crate::commands::window_close,
            $crate::commands::open_external,
            $crate::commands::update_status,
            $crate::gesture::os::core_gesture,
            $($app),*
        ]
    };
}

/// The `invoke_handler` for [`crate::run`]: every shell command plus the app's.
#[macro_export]
macro_rules! handlers {
    ($($app:path),* $(,)?) => {
        $crate::__shell_commands!({::tauri::generate_handler} [$($app),*])
    };
}

#[cfg(test)]
mod tests {
    macro_rules! names {
        ($($p:path),* $(,)?) => { [$(stringify!($p)),*] };
    }

    #[test]
    fn the_handler_list_is_the_build_list() {
        let listed: Vec<&str> =
            crate::__shell_commands!({names} []).iter().map(|p| crate::build::leaf(p)).collect();
        assert_eq!(listed, crate::build::SHELL_COMMANDS);
    }

    #[test]
    fn a_grant_outside_the_list_is_named() {
        let grants = crate::build::grants(
            r#"["core:event:allow-listen", "allow-window-close", "allow-nope"]"#,
        );
        assert_eq!(grants, ["window-close", "nope"]);
    }
}
