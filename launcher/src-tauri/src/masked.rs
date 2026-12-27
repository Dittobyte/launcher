// SPDX-License-Identifier: GPL-3.0-or-later
//! Values given at build time that are kept in the binary only masked (ratings_token.rs, report_config.rs), so they are not plain strings
//! anyone finds by searching the file. That is a hurdle, not a secret: anyone can take them from the binary, so they may only ever be
//! tokens whose worst use is acceptable. They are never logged or shown.

const KEY: [u8; 16] = [0x5a, 0xc3, 0x17, 0x9e, 0x2b, 0x64, 0xf1, 0x08, 0xb7, 0x4d, 0x93, 0x3e, 0xe2, 0x76, 0x0c, 0xa9];

/// One byte of the mask: the key, stirred by the place, so a run of equal characters does not show.
const fn mask(b: u8, i: usize) -> u8 {
    b ^ KEY[i % KEY.len()] ^ (i as u8).wrapping_mul(0x3b)
}

pub const fn len(raw: Option<&str>) -> usize {
    match raw {
        Some(s) => s.len(),
        None => 0,
    }
}

/// The masked bytes of `raw`; N is `len(raw)`. Call it in a const or static only, so the plain text never reaches the binary.
pub const fn masked<const N: usize>(raw: Option<&str>) -> [u8; N] {
    let mut out = [0u8; N];
    if let Some(s) = raw {
        let b = s.as_bytes();
        let mut i = 0;
        while i < b.len() {
            out[i] = mask(b[i], i);
            i += 1;
        }
    }
    out
}

/// The value from its masked bytes; None for none (a build without it) or one that is not plain text.
pub fn unmask(m: &[u8]) -> Option<String> {
    let plain: Vec<u8> = m.iter().enumerate().map(|(i, b)| mask(*b, i)).collect();
    String::from_utf8(plain).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.is_ascii())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_masked_value_comes_back_and_none_is_none() {
        const TOKEN: Option<&str> = Some("github_pat_0123456789abcdefABCDEF_zz");
        let m: [u8; len(TOKEN)] = masked(TOKEN);
        assert_ne!(&m[..], TOKEN.unwrap().as_bytes(), "masked bytes are not the token");
        assert!(!m.windows(6).any(|w| w == b"github"), "nor hold a piece of it");
        assert_eq!(unmask(&m).as_deref(), TOKEN);
        assert_eq!(unmask(&[]), None, "a build without a value has none");
    }
}
