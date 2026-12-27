// SPDX-License-Identifier: GPL-3.0-or-later
// Standalone setup examples always use the install passed on their command line.
pub fn root(_: &str) -> Option<std::path::PathBuf> { None }
pub fn has(_: &str, _: &str) -> bool { false }
