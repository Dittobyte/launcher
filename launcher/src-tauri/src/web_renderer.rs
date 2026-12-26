// SPDX-License-Identifier: GPL-3.0-or-later
//! How WebKitGTK hands its pictures to the window on Linux. It reads these variables once, so they are set before the first window.
//!
//! Sharing graphics memory (DMA-BUF) leaves the window blank or kills it ("Error 71 (Protocol error)") on some NVIDIA drivers. Switching
//! that renderer off is no way out: WebKitGTK 2.50 then has nothing to draw an accelerated page with and crashes when one opens
//! (issue Dittobyte/Recompia#1563). Keep the renderer, but use shared memory. In WebKitGTK 2.50.4 only EGLImage buffers
//! trigger ensureGLContext() during painting, the mid-frame GL switch behind WebKit bug 324551.

/// Any value but "0" switches the renderer off, for WebKitGTK as well.
const DISABLE: &str = "WEBKIT_DISABLE_DMABUF_RENDERER";
/// Ubuntu's WebKitGTK, which the AppImage carries, switches the renderer off by itself on NVIDIA unless this is set.
const FORCE: &str = "WEBKIT_FORCE_DMABUF_RENDERER";
const COPY: &str = "WEBKIT_DMABUF_RENDERER_FORCE_SHM";

#[derive(Debug, PartialEq)]
enum Renderer {
    /// WebKitGTK decides
    Default,
    /// enable the renderer without changing the transport preference
    Shared,
    /// pictures are copied through ordinary memory
    Copied,
}

fn choose(disable: Option<&str>, nvidia: bool) -> Renderer {
    // Old Steam launch options and the NixOS wrapper set DISABLE=0. On NVIDIA that still needs SHM.
    if nvidia {
        return Renderer::Copied;
    }
    match disable {
        Some("0") => Renderer::Shared,
        Some(_) => Renderer::Copied,
        None => Renderer::Default,
    }
}

// A game, tool or browser launched via host::command should see the player's original WebKit settings.
type OriginalEnv = [(&'static str, Option<std::ffi::OsString>); 3];
static ORIGINAL: std::sync::OnceLock<OriginalEnv> = std::sync::OnceLock::new();

pub fn restore_for_child(cmd: &mut std::process::Command) {
    if let Some(vars) = ORIGINAL.get() {
        for (key, value) in vars {
            match value {
                Some(v) => cmd.env(key, v),
                None => cmd.env_remove(key),
            };
        }
    }
}

pub fn set_up() {
    let disable = std::env::var_os(DISABLE).map(|v| v.to_string_lossy().into_owned());
    let nvidia = std::path::Path::new("/sys/module/nvidia").exists();
    let renderer = choose(disable.as_deref(), nvidia);
    if renderer == Renderer::Default {
        return;
    }
    ORIGINAL.get_or_init(|| [DISABLE, FORCE, COPY].map(|key| (key, std::env::var_os(key))));
    std::env::set_var(FORCE, "1");
    if renderer == Renderer::Copied {
        std::env::remove_var(DISABLE);
        if nvidia || std::env::var_os(COPY).is_none() {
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
    fn old_steam_options_and_nixos_still_copy_on_nvidia() {
        assert_eq!(choose(Some("0"), true), Renderer::Copied);
    }

    #[test]
    fn other_drivers_keep_their_transport_preference() {
        assert_eq!(choose(Some("0"), false), Renderer::Shared);
        assert_eq!(choose(None, false), Renderer::Default);
    }
}
