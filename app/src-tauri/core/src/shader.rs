//! Shader stutter: what TweakHawk says about GPU shader caches.
//!
//! Games build shaders for your graphics card the first time they need them
//! and keep them in a shader cache, so they don't build them again mid-match.
//! A full cache is what lets a game run without hitching, so it isn't junk:
//! it's not on the Clean up card. Resetting it is an Advanced fix behind a
//! second confirm, for the rare cache that went bad.
//!
//! A new graphics driver starts the cache over, and the first runs of each
//! game hitch while it fills. The scan rows and the fps test results say so.
//! Nothing here changes a setting: the tips point to NVIDIA's and AMD's own
//! fixes, and to the driver panel's Shader Cache Size, which has its own
//! backup and Put back.

use crate::gpu::Vendor;

/// The "Shader caches" scan row's tip, before the vendor's own tip.
pub const ROW_TIP: &str = "Games keep the shaders they build here, so they don't build them again mid-match. It isn't junk, so TweakHawk doesn't offer it as a cleanup. If one game stutters every time, even after a few runs, Advanced fixes can reset it.";

/// Added to the "GPU driver" row when it asks for an update.
pub const AFTER_UPDATE: &str = "After an update, each game's first runs rebuild shaders and can hitch.";

/// Where each vendor's own shader help is. Steps only, no links.
pub fn vendor_tip(v: Vendor) -> Option<&'static str> {
    match v {
        Vendor::Nvidia => Some("On NVIDIA, Shader Cache Size in Graphics mode > Driver settings keeps more of them. The NVIDIA App can also rebuild them after a driver update before you play: Global Settings > Shader Cache > Auto Shader Compilation (beta)."),
        Vendor::Amd => Some("On AMD, the driver builds shaders in the background. Games from the Xbox app can get them ready-made with Advanced Shader Delivery."),
        Vendor::Intel | Vendor::Other => None,
    }
}

/// The row's whole tip for this graphics card.
pub fn row_tip(v: Vendor) -> String {
    match vendor_tip(v) {
        Some(t) => format!("{ROW_TIP} {t}"),
        None => ROW_TIP.to_string(),
    }
}

/// The Advanced fix's title. It deletes files, so it says how much.
pub fn reset_title(size: &str) -> String {
    format!("Reset GPU shader caches ({size})")
}

/// The Advanced fix's why: when it helps and what it costs.
pub const RESET_WHY: &str = "Only if one game stutters every time, even after a few runs. Every game rebuilds its shaders afterwards and stutters for a while. Deletes files older than 1 day in DirectX's, NVIDIA's and AMD's cache folders. Close your games first. Can't be undone.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tips_name_each_vendors_own_fix() {
        let nv = row_tip(Vendor::Nvidia);
        assert!(nv.starts_with(ROW_TIP));
        assert!(nv.contains("Shader Cache Size") && nv.contains("Auto Shader Compilation (beta)"));
        let amd = row_tip(Vendor::Amd);
        assert!(amd.contains("Advanced Shader Delivery") && !amd.contains("NVIDIA"));
        assert_eq!(row_tip(Vendor::Intel), ROW_TIP);
        assert_eq!(row_tip(Vendor::Other), ROW_TIP);
    }

    #[test]
    fn the_cache_is_never_called_junk_or_a_fix_for_fps() {
        for text in [ROW_TIP, RESET_WHY, AFTER_UPDATE] {
            let t = text.to_lowercase();
            assert!(!t.contains("fps"), "no fps promise: {text}");
            assert!(!t.contains("old shader cache"), "not old junk: {text}");
        }
        assert!(ROW_TIP.contains("isn't junk"));
        assert!(RESET_WHY.contains("Can't be undone"));
        assert!(reset_title("900 MB").starts_with("Reset GPU shader caches"));
    }
}
