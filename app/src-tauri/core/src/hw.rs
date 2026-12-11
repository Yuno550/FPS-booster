//! Hardware facts the scan only reads: the graphics card's PCIe link,
//! Resizable BAR, and the Ryzen X3D chips that need Windows' Balanced plan.
//!
//! The Windows side measures (see `platform/windows/pcie.rs`); these rules
//! say what the numbers mean. None of it is ever changed by TweakHawk:
//! lanes, BAR and the BIOS are explained only.

/// The graphics card's PCIe link, as Windows' device properties report it.
/// Each part is None when Windows doesn't say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PcieLink {
    /// Lanes in use now: 1, 2, 4, 8 or 16.
    pub width: Option<u32>,
    /// Lanes the card (or its slot) can use.
    pub max_width: Option<u32>,
    /// PCIe generation in use now: 1 to 6. Cards drop to a lower one at idle.
    pub generation: Option<u32>,
    pub max_generation: Option<u32>,
}

/// Everything read about the main graphics card's bus.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct GpuBusReading {
    /// The card's name, as in the GPU list.
    pub gpu: String,
    pub link: PcieLink,
    /// The biggest memory window Windows gave the card, in bytes. Without
    /// Resizable BAR that window is 256 MB; with it, about the card's VRAM.
    pub largest_bar: Option<u64>,
    /// The card's MSISupported value under its device key's Interrupt
    /// Management settings: 1 MSI on, 0 off, None not set.
    pub msi: Option<u32>,
    /// Why that value couldn't be read, when Windows said no.
    pub msi_failed: Option<String>,
    /// What the card says it can do (DEVPKEY_PciDevice_InterruptSupport):
    /// 1 line-based, 2 MSI, 4 MSI-X, added together. None when not known.
    pub interrupt_support: Option<u32>,
}

/// MSI or MSI-X in the card's own list of interrupt kinds.
pub const INTERRUPT_MSI_BITS: u32 = 0x2 | 0x4;

/// "PCIe 4.0" for generation 4. Generations 1 and 2 have a ".0" too.
pub fn generation_label(generation: u32) -> String {
    format!("PCIe {generation}.0")
}

/// What the link check found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkVerdict {
    /// Fewer lanes than the card can use, like x16 running at x8.
    Narrow { width: u32, max_width: u32 },
    /// All lanes in use.
    Full { width: u32 },
    /// Windows didn't give both widths.
    Unknown,
}

/// Lanes decide the verdict. The generation is never judged: cards switch
/// to a slower generation on purpose when idle, so a scan (which runs at
/// idle) would flag nearly every healthy card.
pub fn link_verdict(link: &PcieLink) -> LinkVerdict {
    match (link.width, link.max_width) {
        (Some(w), Some(max)) if w > 0 && max > 0 && w < max => LinkVerdict::Narrow { width: w, max_width: max },
        (Some(w), Some(_)) if w > 0 => LinkVerdict::Full { width: w },
        _ => LinkVerdict::Unknown,
    }
}

/// One line about the link: "x16, PCIe 4.0 now (up to 4.0)".
pub fn link_text(link: &PcieLink) -> String {
    let mut text = match link.width {
        Some(w) if w > 0 => format!("x{w}"),
        _ => "Lanes unknown".to_string(),
    };
    if let Some(g) = link.generation.filter(|g| *g > 0) {
        text.push_str(&format!(", {} now", generation_label(g)));
        if let Some(max) = link.max_generation.filter(|m| *m > g) {
            text.push_str(&format!(" (up to {max}.0, it slows down when idle)"));
        }
    }
    text
}

/// Resizable BAR (AMD calls it Smart Access Memory).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebarState {
    On,
    Off,
    Unknown,
}

/// A card without Resizable BAR gets a 256 MB window for its memory. Some
/// add a few small windows beside it, so anything above 300 MB counts as on.
pub fn rebar_state(largest_bar: Option<u64>) -> RebarState {
    const OFF_MAX: u64 = 300 << 20;
    match largest_bar {
        Some(b) if b > OFF_MAX => RebarState::On,
        Some(b) if b >= 128 << 20 => RebarState::Off,
        // Tiny or no windows: probably a read that missed the main one.
        _ => RebarState::Unknown,
    }
}

/// Who made the card, for the Resizable BAR advice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebarCard {
    /// Intel Arc: Intel says it needs Resizable BAR to run well.
    Arc,
    /// NVIDIA RTX 30 and newer, AMD RX 6000 and newer: supported, optional.
    Supported,
    /// Older cards: no Resizable BAR support, so nothing to say.
    Older,
}

/// Which advice fits the card's name.
pub fn rebar_card(name: &str) -> RebarCard {
    let n = name.to_ascii_uppercase();
    // Only Arc cards: Arc built into a laptop's CPU gets no Arc advice.
    if n.contains("INTEL") && crate::gpu::intel_arc_card(&n) {
        return RebarCard::Arc;
    }
    // Workstation cards. "Quadro RTX 4000" is a 2018 card (Turing), so the
    // number rule below would get it wrong. "RTX A4000", "RTX 2000 Ada" and
    // "RTX PRO 6000 Blackwell" are newer and have ReBAR.
    if n.contains("QUADRO") {
        return RebarCard::Older;
    }
    if n.contains("RTX PRO")
        || n.contains(" ADA")
        || n.contains("BLACKWELL")
        || n.find("RTX A").is_some_and(|i| n[i + 5..].starts_with(|c: char| c.is_ascii_digit()))
    {
        return RebarCard::Supported;
    }
    // "RTX 3060", "RTX 4090 Laptop GPU", "RTX 5070 Ti".
    if let Some(i) = n.find("RTX ") {
        let digits: String = n[i + 4..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.len() == 4 && digits.as_bytes()[0] >= b'3' {
            return RebarCard::Supported;
        }
    }
    // "RX 6700 XT", "RX 7900 XTX", "RX 9070". Not "Vega" or "RX 580".
    if n.contains("RADEON") {
        if let Some(i) = n.find("RX ") {
            let digits: String = n[i + 3..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if digits.len() == 4 && digits.as_bytes()[0] >= b'6' {
                return RebarCard::Supported;
            }
        }
    }
    RebarCard::Older
}

/// Ryzen chips with 3D V-Cache on only one of their two core groups (CCDs).
/// AMD's driver parks the other group in games, but only with Windows'
/// Balanced plan and Game Bar knowing a game is running. High performance
/// stops the parking, so TweakHawk doesn't push it on these.
const DUAL_CCD_X3D: [&str; 6] = ["7900X3D", "7950X3D", "9900X3D", "9950X3D", "7945HX3D", "9955HX3D"];

pub fn is_dual_ccd_x3d(cpu_name: &str) -> bool {
    // Whole words only, so "17950X3D" or "7950X3DX" never match.
    cpu_name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| DUAL_CCD_X3D.iter().any(|model| word.eq_ignore_ascii_case(model)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(w: u32, max: u32, g: u32, max_g: u32) -> PcieLink {
        PcieLink {
            width: Some(w),
            max_width: Some(max),
            generation: Some(g),
            max_generation: Some(max_g),
        }
    }

    #[test]
    fn narrow_links_are_flagged_by_lanes_only() {
        assert_eq!(link_verdict(&link(8, 16, 4, 4)), LinkVerdict::Narrow { width: 8, max_width: 16 });
        assert_eq!(link_verdict(&link(4, 16, 3, 4)), LinkVerdict::Narrow { width: 4, max_width: 16 });
        // A slower generation at idle is normal.
        assert_eq!(link_verdict(&link(16, 16, 1, 4)), LinkVerdict::Full { width: 16 });
        // An x8 card (like an RTX 4060) at x8 is fine.
        assert_eq!(link_verdict(&link(8, 8, 4, 4)), LinkVerdict::Full { width: 8 });
        assert_eq!(link_verdict(&PcieLink::default()), LinkVerdict::Unknown);
        let half = PcieLink {
            width: Some(16),
            ..PcieLink::default()
        };
        assert_eq!(link_verdict(&half), LinkVerdict::Unknown);
        assert_eq!(link_verdict(&link(0, 16, 0, 4)), LinkVerdict::Unknown);
    }

    #[test]
    fn link_text_explains_idle_slowdown() {
        assert_eq!(link_text(&link(16, 16, 1, 4)), "x16, PCIe 1.0 now (up to 4.0, it slows down when idle)");
        assert_eq!(link_text(&link(16, 16, 4, 4)), "x16, PCIe 4.0 now");
        assert_eq!(link_text(&PcieLink::default()), "Lanes unknown");
    }

    #[test]
    fn rebar_from_window_size() {
        assert_eq!(rebar_state(Some(256 << 20)), RebarState::Off);
        assert_eq!(rebar_state(Some(8 << 30)), RebarState::On);
        assert_eq!(rebar_state(Some(16 << 30)), RebarState::On);
        assert_eq!(rebar_state(Some(32 << 20)), RebarState::Unknown);
        assert_eq!(rebar_state(None), RebarState::Unknown);
    }

    #[test]
    fn rebar_cards() {
        assert_eq!(rebar_card("Intel(R) Arc(TM) A770 Graphics"), RebarCard::Arc);
        assert_eq!(rebar_card("Intel(R) Arc(TM) B580 Graphics"), RebarCard::Arc);
        assert_eq!(rebar_card("NVIDIA GeForce RTX 3060"), RebarCard::Supported);
        assert_eq!(rebar_card("NVIDIA GeForce RTX 4090 Laptop GPU"), RebarCard::Supported);
        assert_eq!(rebar_card("NVIDIA GeForce RTX 5070 Ti"), RebarCard::Supported);
        assert_eq!(rebar_card("NVIDIA GeForce RTX 2080 SUPER"), RebarCard::Older);
        assert_eq!(rebar_card("NVIDIA GeForce GTX 1660"), RebarCard::Older);
        assert_eq!(rebar_card("AMD Radeon RX 6700 XT"), RebarCard::Supported);
        assert_eq!(rebar_card("AMD Radeon RX 7900 XTX"), RebarCard::Supported);
        assert_eq!(rebar_card("AMD Radeon RX 9070 XT"), RebarCard::Supported);
        assert_eq!(rebar_card("AMD Radeon RX 580 Series"), RebarCard::Older);
        assert_eq!(rebar_card("AMD Radeon RX 5700 XT"), RebarCard::Older);
        assert_eq!(rebar_card("Intel(R) UHD Graphics 770"), RebarCard::Older);
        assert_eq!(rebar_card("NVIDIA Quadro RTX 4000"), RebarCard::Older);
        assert_eq!(rebar_card("NVIDIA RTX A4000"), RebarCard::Supported);
        assert_eq!(rebar_card("NVIDIA RTX 2000 Ada Generation"), RebarCard::Supported);
        assert_eq!(rebar_card("NVIDIA RTX PRO 6000 Blackwell Workstation Edition"), RebarCard::Supported);
    }

    #[test]
    fn built_in_arc_gets_no_arc_card_advice() {
        for name in [
            "Intel(R) Arc(TM) Graphics",
            "Intel(R) Arc(TM) 130V GPU (8GB)",
            "Intel(R) Arc(TM) 140V GPU (16GB)",
            "Intel(R) Arc(TM) 140T GPU (16GB)",
            "Intel(R) Arc(TM) B370 Graphics",
            "Intel(R) Arc(TM) B390 Graphics",
        ] {
            assert_eq!(rebar_card(name), RebarCard::Older, "{name}");
        }
        for name in [
            "Intel(R) Arc(TM) A380 Graphics",
            "Intel(R) Arc(TM) A370M Graphics",
            "Intel(R) Arc(TM) B570 Graphics",
            "Intel(R) Arc(TM) Pro A60 Graphics",
            "Intel(R) Arc(TM) Pro B50 Graphics",
        ] {
            assert_eq!(rebar_card(name), RebarCard::Arc, "{name}");
        }
    }

    #[test]
    fn dual_ccd_x3d_chips() {
        assert!(is_dual_ccd_x3d("AMD Ryzen 9 7950X3D 16-Core Processor"));
        assert!(is_dual_ccd_x3d("AMD Ryzen 9 7900X3D 12-Core Processor"));
        assert!(is_dual_ccd_x3d("AMD Ryzen 9 9950X3D 16-Core Processor"));
        assert!(is_dual_ccd_x3d("AMD Ryzen 9 9900X3D 12-Core Processor"));
        assert!(is_dual_ccd_x3d("AMD Ryzen 9 7945HX3D with Radeon Graphics"));
        assert!(is_dual_ccd_x3d("AMD Ryzen 9 9955HX3D"));
        // One CCD: all cores have the cache, High performance is fine.
        assert!(!is_dual_ccd_x3d("AMD Ryzen 7 7800X3D 8-Core Processor"));
        assert!(!is_dual_ccd_x3d("AMD Ryzen 7 9800X3D 8-Core Processor"));
        assert!(!is_dual_ccd_x3d("AMD Ryzen 7 5800X3D 8-Core Processor"));
        assert!(!is_dual_ccd_x3d("AMD Ryzen 9 7950X 16-Core Processor"));
        assert!(!is_dual_ccd_x3d("Intel(R) Core(TM) i7-14700K"));
        assert!(!is_dual_ccd_x3d("Fake 17950X3D"));
    }
}
