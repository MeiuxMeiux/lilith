// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

use super::*;

#[test]
fn only_exact_one_skips_the_dialog() {
    assert_eq!(mode(Some(OsStr::new("1"))), Mode::Exit);
    for v in ["", "0", "true", "yes", " 1", "1 ", "01"] {
        assert_eq!(mode(Some(OsStr::new(v))), Mode::Dialog, "value {v:?}");
    }
    assert_eq!(mode(None), Mode::Dialog);
}
