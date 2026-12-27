// SPDX-License-Identifier: GPL-3.0-or-later
//! Where "Report a bug" sends to: a repository and a token given at build time in `RECOMPIA_REPORT_REPO` (`owner/name`) and
//! `RECOMPIA_REPORT_TOKEN`, as the mod ratings get theirs. The token is kept masked (masked.rs) and can still be taken from the binary, so
//! it must be a token for that one repository's issues only (services/report-intake/README.md). A build without both sends nothing: the
//! launcher then saves the logs and opens the issue form, and F1 in the game opens the settings as before.

use crate::masked;

const REPO: Option<&str> = option_env!("RECOMPIA_REPORT_REPO");
const RAW: Option<&str> = option_env!("RECOMPIA_REPORT_TOKEN");
static MASKED: [u8; masked::len(RAW)] = masked::masked(RAW);
const API: &str = "https://api.github.com";

#[derive(Clone)]
pub struct Target {
    pub api: String,
    pub repo: String,
    pub token: String,
}

/// `owner/name`, each of the characters GitHub allows: it becomes part of an address.
fn is_repo(s: &str) -> bool {
    let part = |p: &str| !p.is_empty() && p.len() <= 100 && !p.starts_with('.') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    s.split_once('/').is_some_and(|(owner, name)| part(owner) && part(name))
}

fn target_of(api: &str, repo: Option<&str>, token: Option<String>) -> Option<Target> {
    let repo = repo.map(str::trim).filter(|r| is_repo(r))?;
    let token = token.filter(|t| !t.trim().is_empty())?;
    Some(Target { api: api.to_string(), repo: repo.to_string(), token })
}

/// None: this build sends no reports. A debug build takes another address from the environment, for a server on this PC only.
pub fn target() -> Option<Target> {
    #[cfg(debug_assertions)]
    if let Ok(api) = std::env::var("RECOMPIA_REPORT_TEST_API") {
        return target_of(&api, Some("test/reports"), Some("test-token".into())).filter(|t| t.api.starts_with("http://127.0.0.1:"));
    }
    target_of(API, REPO, masked::unmask(&MASKED))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn needs_a_repository_and_a_token() {
        let t = || Some("t".to_string());
        assert_eq!(target_of(API, Some(" someone/reports\n"), t()).unwrap().repo, "someone/reports");
        for repo in [None, Some(""), Some("reports"), Some("a/b/c"), Some("a/../b"), Some("a/b?x"), Some("a /b")] {
            assert!(target_of(API, repo, t()).is_none(), "{repo:?}");
        }
        assert!(target_of(API, Some("a/b"), None).is_none() && target_of(API, Some("a/b"), Some(" ".into())).is_none());
    }
}
