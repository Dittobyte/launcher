// SPDX-License-Identifier: GPL-3.0-or-later
//! The token the launcher rates mods with (ratings.rs): given at build time in `RECOMPIA_RATINGS_TOKEN` (the release workflow passes
//! the repository secret), kept in the binary only masked (masked.rs). Anyone can still take it from the binary, so it must be a token
//! limited to the hub repository's issues, whose worst use is junk issues there. A build without it has no ratings (`get` is None; the
//! page says so). It is never logged or shown.

use crate::masked;

/// The token as the build got it. Read only in the statics below, so the plain text never reaches the binary.
const RAW: Option<&str> = option_env!("RECOMPIA_RATINGS_TOKEN");
static MASKED: [u8; masked::len(RAW)] = masked::masked(RAW);

/// The token this build has, None when it was built without one.
pub fn get() -> Option<String> {
    masked::unmask(&MASKED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_has_ratings_when_it_was_given_a_token() {
        assert_eq!(get().is_some(), !MASKED.is_empty());
    }
}
