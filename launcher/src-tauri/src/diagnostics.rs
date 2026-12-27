// SPDX-License-Identifier: GPL-3.0-or-later
//! A console or pipe can close while the launcher is running. A failed diagnostic must never abort it. A window start keeps them in
//! launcher.log too: launcher_log.rs sets `LOG`.

pub static LOG: std::sync::OnceLock<fn(&str)> = std::sync::OnceLock::new();

macro_rules! diagnostic {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        let text = format!($($arg)*);
        let _ = writeln!(std::io::stderr().lock(), "{text}");
        if let Some(log) = $crate::diagnostics::LOG.get() {
            log(&text);
        }
    }};
}
