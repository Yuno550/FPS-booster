//! Reads a screen's EDID: the block of facts every monitor sends over its
//! cable (its modes, its refresh range, FreeSync or HDMI VRR support).
//! Windows keeps a copy in the registry, which is all FrameForge reads.
//!
//! Windows' own "highest rate" is what it offers over this cable and port.
//! EDID says what the screen itself can do. When EDID is higher, the cable,
//! the port or the driver is holding the screen back.

/// What one EDID says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Edid {
    /// Width, height and refresh rate (Hz, rounded) of each detailed mode.
    pub modes: Vec<(u32, u32, u32)>,
    /// The vertical refresh range the screen accepts, like (48, 144).
    pub range: Option<(u32, u32)>,
    /// Some(true) when the EDID lists FreeSync or HDMI VRR. None when it
    /// doesn't say: plenty of G-SYNC and DisplayPort Adaptive-Sync screens
    /// only say so in places this reader skips.
    pub vrr: Option<bool>,
    /// The range variable refresh works in. HDMI VRR gives its own range,
    /// which can differ from the screen's general limits. FreeSync screens
    /// use the range-limits descriptor. None when neither says.
    pub vrr_range: Option<(u32, u32)>,
}

impl Edid {
    /// The screen's preferred mode is the first one listed, usually its
    /// native resolution.
    pub fn native(&self) -> Option<(u32, u32)> {
        self.modes.first().map(|&(w, h, _)| (w, h))
    }

    /// The fastest refresh rate the EDID lists at this resolution.
    pub fn top_rate_at(&self, width: u32, height: u32) -> Option<u32> {
        self.modes.iter().filter(|&&(w, h, _)| w == width && h == height).map(|&(_, _, hz)| hz).max()
    }
}

/// One 18-byte detailed timing. None for other descriptors.
/// A detailed timing descriptor. None when `d` isn't one (a pixel clock of 0
/// means a text or range descriptor). Some(None) for a timing that isn't a
/// usable mode: an interlaced one (its numbers are per half-frame, so
/// 1920x1080i would read as 1920x540) or one with zero sizes.
fn timing(d: &[u8]) -> Option<Option<(u32, u32, u32)>> {
    let clock = u16::from_le_bytes([d[0], d[1]]) as u64 * 10_000;
    if clock == 0 {
        return None;
    }
    if d[17] & 0x80 != 0 {
        return Some(None);
    }
    let h_active = d[2] as u32 | ((d[4] as u32 >> 4) << 8);
    let h_blank = d[3] as u32 | ((d[4] as u32 & 0xF) << 8);
    let v_active = d[5] as u32 | ((d[7] as u32 >> 4) << 8);
    let v_blank = d[6] as u32 | ((d[7] as u32 & 0xF) << 8);
    let total = (h_active + h_blank) as u64 * (v_active + v_blank) as u64;
    if total == 0 || h_active == 0 || v_active == 0 {
        return Some(None);
    }
    let hz = ((clock as f64) / total as f64).round() as u32;
    Some(Some((h_active, v_active, hz)))
}

/// The range-limits descriptor (tag 0xFD).
fn range(d: &[u8]) -> Option<(u32, u32)> {
    if d[0] != 0 || d[1] != 0 || d[2] != 0 || d[3] != 0xFD {
        return None;
    }
    let min = d[5] as u32 + if d[4] & 1 != 0 { 255 } else { 0 };
    let max = d[6] as u32 + if d[4] & 2 != 0 { 255 } else { 0 };
    (min > 0 && max >= min).then_some((min, max))
}

/// What a CTA-861 extension's vendor blocks say about VRR.
#[derive(Default)]
struct VendorVrr {
    found: bool,
    /// HDMI VRR's own min, and its max when the block gives one (0 = not given).
    hdmi: Option<(u32, u32)>,
}

fn vendor_vrr(block: &[u8]) -> VendorVrr {
    let mut out = VendorVrr::default();
    // The first data block starts at 4 and they end where timings start.
    let end = (block[2] as usize).min(127);
    let mut i = 4;
    while i < end {
        let tag = block[i] >> 5;
        let len = (block[i] & 0x1F) as usize;
        if i + len >= block.len() {
            break;
        }
        if tag == 3 && len >= 3 {
            let oui = [block[i + 1], block[i + 2], block[i + 3]];
            // AMD's FreeSync block.
            if oui == [0x1A, 0x00, 0x00] {
                out.found = true;
            }
            // HDMI Forum block: a minimum VRR rate means HDMI VRR. The max
            // is 10 bits: the top 2 bits of that byte, then the next byte.
            if oui == [0xD8, 0x5D, 0xC4] && len >= 9 && block[i + 9] & 0x3F > 0 {
                out.found = true;
                let min = (block[i + 9] & 0x3F) as u32;
                let max = if len >= 10 { (((block[i + 9] >> 6) as u32) << 8) | block[i + 10] as u32 } else { 0 };
                out.hdmi = Some((min, max));
            }
        }
        i += len + 1;
    }
    out
}

/// Reads EDID bytes. None when they aren't an EDID.
pub fn parse(bytes: &[u8]) -> Option<Edid> {
    const HEADER: [u8; 8] = [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];
    if bytes.len() < 128 || bytes[..8] != HEADER {
        return None;
    }
    let mut out = Edid::default();
    let mut hdmi: Option<(u32, u32)> = None;
    for start in [54, 72, 90, 108] {
        let d = &bytes[start..start + 18];
        if let Some(t) = timing(d) {
            out.modes.extend(t);
        } else if let Some(r) = range(d) {
            out.range = Some(r);
        }
    }
    let extensions = bytes[126] as usize;
    for n in 1..=extensions {
        let Some(block) = bytes.get(n * 128..(n + 1) * 128) else {
            break;
        };
        // CTA-861: more detailed timings after its data blocks.
        if block[0] == 0x02 {
            let v = vendor_vrr(block);
            if v.found {
                out.vrr = Some(true);
            }
            if v.hdmi.is_some() {
                hdmi = v.hdmi;
            }
            let mut i = block[2] as usize;
            if i >= 4 {
                while i + 18 <= 127 {
                    match timing(&block[i..i + 18]) {
                        Some(t) => out.modes.extend(t),
                        None => break,
                    }
                    i += 18;
                }
            }
        }
    }
    out.vrr_range = match hdmi {
        // HDMI VRR's max of 0 means "up to the screen's top rate".
        Some((min, 0)) => out.range.map(|(_, max)| (min, max)).or_else(|| out.modes.iter().map(|m| m.2).max().map(|max| (min, max))),
        Some(r) => Some(r),
        None if out.vrr == Some(true) => out.range,
        None => None,
    }
    .filter(|(lo, hi)| hi > lo);
    Some(out)
}

/// Turns the monitor path Windows gives (`\\?\DISPLAY#GSM5B7F#5&2a1b&0&UID4353#{...}`)
/// into the registry key holding its EDID. None for anything else, so a
/// strange path never reaches the registry.
pub fn registry_key(interface: &str) -> Option<String> {
    let rest = interface.strip_prefix(r"\\?\")?;
    let mut parts = rest.split('#');
    let bus = parts.next()?;
    let model = parts.next()?;
    let instance = parts.next()?;
    if !bus.eq_ignore_ascii_case("DISPLAY") {
        return None;
    }
    let ok_model = !model.is_empty() && model.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    let ok_instance = !instance.is_empty() && instance.chars().all(|c| c.is_ascii_alphanumeric() || c == '&' || c == '_');
    if !ok_model || !ok_instance {
        return None;
    }
    Some(format!(r"HKLM:\SYSTEM\CurrentControlSet\Enum\DISPLAY\{model}\{instance}\Device Parameters"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One detailed timing: width x height, blanking and a pixel clock in 10 kHz.
    fn dtd(w: u32, h: u32, hb: u32, vb: u32, clock_10khz: u16) -> [u8; 18] {
        let mut d = [0u8; 18];
        d[0..2].copy_from_slice(&clock_10khz.to_le_bytes());
        d[2] = (w & 0xFF) as u8;
        d[3] = (hb & 0xFF) as u8;
        d[4] = (((w >> 8) << 4) | (hb >> 8)) as u8;
        d[5] = (h & 0xFF) as u8;
        d[6] = (vb & 0xFF) as u8;
        d[7] = (((h >> 8) << 4) | (vb >> 8)) as u8;
        d
    }

    fn base(descriptors: [[u8; 18]; 4], extensions: u8) -> Vec<u8> {
        let mut e = vec![0u8; 128];
        e[..8].copy_from_slice(&[0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00]);
        for (i, d) in descriptors.iter().enumerate() {
            e[54 + i * 18..72 + i * 18].copy_from_slice(d);
        }
        e[126] = extensions;
        e
    }

    fn range_desc(min: u8, max: u8) -> [u8; 18] {
        let mut d = [0u8; 18];
        d[3] = 0xFD;
        d[5] = min;
        d[6] = max;
        d
    }

    // 2560x1440 at 60 Hz (CVT reduced blanking): 241.50 MHz, 160 / 41 blanking.
    const QHD60: (u32, u32, u32, u32, u16) = (2560, 1440, 160, 41, 24150);
    // 2560x1440 at 144 Hz: 592.25 MHz with 160 / 41 blanking.
    const QHD144: (u32, u32, u32, u32, u16) = (2560, 1440, 160, 41, 58025);

    fn t(m: (u32, u32, u32, u32, u16)) -> [u8; 18] {
        dtd(m.0, m.1, m.2, m.3, m.4)
    }

    #[test]
    fn base_block_modes_and_range() {
        let e = parse(&base([t(QHD144), range_desc(48, 144), [0; 18], [0; 18]], 0)).expect("edid");
        assert_eq!(e.native(), Some((2560, 1440)));
        assert_eq!(e.top_rate_at(2560, 1440), Some(144));
        assert_eq!(e.top_rate_at(1920, 1080), None);
        assert_eq!(e.range, Some((48, 144)));
        assert_eq!(e.vrr, None);
    }

    /// Regression: an interlaced mode (1080i) was read as 1920x540.
    #[test]
    fn interlaced_modes_are_left_out() {
        let mut i1080 = dtd(1920, 540, 280, 22, 7425);
        i1080[17] |= 0x80;
        let e = parse(&base([t(QHD60), i1080, t(QHD144), [0; 18]], 0)).unwrap();
        assert!(e.modes.iter().all(|m| m.1 != 540), "{:?}", e.modes);
        assert_eq!(e.top_rate_at(2560, 1440), Some(144), "modes after it are still read");
        // In a CTA block too, without stopping the list.
        let mut cta = vec![0u8; 128];
        cta[0] = 0x02;
        cta[2] = 4;
        cta[4..22].copy_from_slice(&i1080);
        cta[22..40].copy_from_slice(&t(QHD144));
        let mut bytes = base([t(QHD60), [0; 18], [0; 18], [0; 18]], 1);
        bytes.extend(cta);
        let e = parse(&bytes).unwrap();
        assert!(e.modes.iter().all(|m| m.1 != 540));
        assert_eq!(e.top_rate_at(2560, 1440), Some(144));
    }

    #[test]
    fn high_range_uses_offset_bits() {
        let mut r = range_desc(48, 5);
        r[4] = 2; // max + 255
        let e = parse(&base([t(QHD60), r, [0; 18], [0; 18]], 0)).unwrap();
        assert_eq!(e.range, Some((48, 260)));
    }

    #[test]
    fn cta_extension_adds_modes_and_freesync() {
        let mut e = base([t(QHD60), [0; 18], [0; 18], [0; 18]], 1);
        let mut cta = vec![0u8; 128];
        cta[0] = 0x02;
        cta[1] = 0x03;
        // One AMD vendor block (tag 3, 8 bytes) at 4, timings from 13.
        cta[4] = (3 << 5) | 8;
        cta[5..8].copy_from_slice(&[0x1A, 0x00, 0x00]);
        cta[2] = 13;
        cta[13..31].copy_from_slice(&t(QHD144));
        e.extend_from_slice(&cta);
        let p = parse(&e).unwrap();
        assert_eq!(p.top_rate_at(2560, 1440), Some(144));
        assert_eq!(p.native(), Some((2560, 1440)));
        assert_eq!(p.vrr, Some(true));
        // No range descriptor: no VRR range to show.
        assert_eq!(p.vrr_range, None);
    }

    #[test]
    fn freesync_uses_the_range_descriptor() {
        let mut e = base([t(QHD144), range_desc(48, 144), [0; 18], [0; 18]], 1);
        let mut cta = vec![0u8; 128];
        cta[0] = 0x02;
        cta[4] = (3 << 5) | 8;
        cta[5..8].copy_from_slice(&[0x1A, 0x00, 0x00]);
        cta[2] = 13;
        e.extend_from_slice(&cta);
        assert_eq!(parse(&e).unwrap().vrr_range, Some((48, 144)));
        // Without VRR, the general limits aren't a VRR range.
        assert_eq!(parse(&base([t(QHD144), range_desc(48, 144), [0; 18], [0; 18]], 0)).unwrap().vrr_range, None);
    }

    #[test]
    fn hdmi_vrr_range_differs_from_general_limits() {
        let mut e = base([t(QHD144), range_desc(24, 120), [0; 18], [0; 18]], 1);
        let mut cta = vec![0u8; 128];
        cta[0] = 0x02;
        cta[4] = (3 << 5) | 10;
        cta[5..8].copy_from_slice(&[0xD8, 0x5D, 0xC4]);
        cta[13] = 40; // VRR from 40 Hz, max top bits 0
        cta[14] = 120; // to 120 Hz
        cta[2] = 15;
        e.extend_from_slice(&cta);
        let p = parse(&e).unwrap();
        assert_eq!(p.range, Some((24, 120)));
        assert_eq!(p.vrr_range, Some((40, 120)));
        // A max over 255 uses the top 2 bits.
        let n = e.len();
        e[n - 128 + 13] = 40 | (1 << 6);
        e[n - 128 + 14] = 32;
        assert_eq!(parse(&e).unwrap().vrr_range, Some((40, 288)));
        // Max not given: up to the general top.
        e[n - 128 + 13] = 40;
        e[n - 128 + 14] = 0;
        assert_eq!(parse(&e).unwrap().vrr_range, Some((40, 120)));
    }

    #[test]
    fn hdmi_forum_vrr() {
        let mut e = base([t(QHD60), [0; 18], [0; 18], [0; 18]], 1);
        let mut cta = vec![0u8; 128];
        cta[0] = 0x02;
        cta[4] = (3 << 5) | 10;
        cta[5..8].copy_from_slice(&[0xD8, 0x5D, 0xC4]);
        cta[13] = 40; // VRR from 40 Hz
        cta[2] = 15;
        e.extend_from_slice(&cta);
        assert_eq!(parse(&e).unwrap().vrr, Some(true));
        // No minimum rate: no VRR.
        let n = e.len();
        e[n - 128 + 13] = 0;
        assert_eq!(parse(&e).unwrap().vrr, None);
    }

    #[test]
    fn rejects_junk_and_short_extensions() {
        assert_eq!(parse(&[0u8; 128]), None);
        assert_eq!(parse(&[0xFF; 10]), None);
        // Says one extension but has none: just the base block.
        let e = parse(&base([t(QHD60), [0; 18], [0; 18], [0; 18]], 1)).unwrap();
        assert_eq!(e.top_rate_at(2560, 1440), Some(60));
        // A bad block length never reads past the end.
        let mut bad = base([t(QHD60), [0; 18], [0; 18], [0; 18]], 1);
        let mut cta = vec![0u8; 128];
        cta[0] = 0x02;
        cta[2] = 127;
        cta[120] = (3 << 5) | 31;
        bad.extend_from_slice(&cta);
        assert!(parse(&bad).is_some());
    }

    #[test]
    fn registry_key_only_for_display_paths() {
        assert_eq!(
            registry_key(r"\\?\DISPLAY#GSM5B7F#5&2a1b3c&0&UID4353#{e6f07b5f-ee97-4a90-b076-33f57bf4eaa7}").as_deref(),
            Some(r"HKLM:\SYSTEM\CurrentControlSet\Enum\DISPLAY\GSM5B7F\5&2a1b3c&0&UID4353\Device Parameters")
        );
        assert_eq!(registry_key(r"\\?\DISPLAY#GSM5B7F#..\..\x#{guid}"), None);
        assert_eq!(registry_key(r"\\?\USB#VID_046D#123#{guid}"), None);
        assert_eq!(registry_key("DISPLAY#GSM#1"), None);
        assert_eq!(registry_key(r"\\?\DISPLAY#GSM5B7F"), None);
    }
}
