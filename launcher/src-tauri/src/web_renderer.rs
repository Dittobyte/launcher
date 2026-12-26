// SPDX-License-Identifier: GPL-3.0-or-later
//! How WebKitGTK hands its pictures to the window on Linux. It reads these variables once, so they are set before the first window.
//!
//! Sharing graphics memory (DMA-BUF) leaves the window blank or kills it ("Error 71 (Protocol error)") on some NVIDIA drivers. Switching
//! that renderer off is no way out: WebKitGTK 2.50 then has nothing to draw an accelerated page with and crashes when one opens
//! (issue Dittobyte/Recompia#1563). Copying the pictures through ordinary memory avoids both.

/// Any value but "0" switches the renderer off, for WebKitGTK as well.
const DISABLE: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
/// Ubuntu's WebKitGTK, which the AppImage carries, switches the renderer off by itself on NVIDIA unless this is set.
const FORCE: &str = "WEBKIT_FORCE_DMABUF_RENDERER";
const COPY: &str = "WEBKIT_DMABUF_RENDERER_FORCE_SHM";

#[derive(Debug, PartialEq)]
enum Renderer {
    /// WebKitGTK decides
    Default,
    /// graphics memory is shared, as the player asked with WEBKIT_DISABLE_DMABUF_RENDERER=0
    Shared,
    /// pictures are copied through ordinary memory
    Copied,
}

fn choose(disable: Option<&str>, nvidia: bool) -> Renderer {
    match disable {
        Some("0") => Renderer::Shared,
        Some(_) => Renderer::Copied,
        None if nvidia => Renderer::Copied,
        None => Renderer::Default,
    }
}

pub fn set_up() {
    let disable = std::env::var_os(DISABLE).map(|v| v.to_string_lossy().into_owned());
    let renderer = choose(disable.as_deref(), std::path::Path::new("/sys/module/nvidia").exists());
    if renderer == Renderer::Default {
        return;
    }
    std::env::set_var(FORCE, "1");
    if renderer == Renderer::Copied {
        std::env::remove_var(DISABLE);
        if std::env::var_os(COPY).is_none() {
            std::env::set_var(COPY, "1");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvidia_and_a_switched_off_renderer_copy_the_pictures() {
        assert_eq!(choose(None, true), Renderer::Copied);
        assert_eq!(choose(Some("1"), true), Renderer::Copied);
        assert_eq!(choose(Some("1"), false), Renderer::Copied);
    }

    #[test]
    fn the_players_choice_and_other_drivers_are_kept() {
        assert_eq!(choose(Some("0"), true), Renderer::Shared);
        assert_eq!(choose(None, false), Renderer::Default);
    }
}
