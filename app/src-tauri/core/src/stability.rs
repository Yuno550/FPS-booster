//! Stability and This PC rows: the page file, graphics driver resets,
//! hardware errors, Secure Boot and the RAM in each slot. All of them only
//! read, and none has a fix: each is set in Windows' own settings or in the
//! PC's firmware (BIOS or UEFI), which TweakHawk never touches. None costs
//! points, because none is a measured fps change.

use crate::model::{Check, RamStick, Status};
use crate::state::Verdict;

pub const PAGE_FILE: &str = "Page file";
pub const DRIVER_RESETS: &str = "Graphics driver resets";
pub const HARDWARE_ERRORS: &str = "Hardware errors";
pub const SECURE_BOOT: &str = "Secure Boot";
pub const RAM_STICKS: &str = "RAM sticks";

/// The steps to let Windows manage the page file again.
pub const PAGE_FILE_STEPS: &str = "Big games can crash or freeze when Windows runs out of memory to hand out. TweakHawk doesn't change this setting. To let Windows manage it: Settings > System > About > Advanced system settings > Performance Settings > Advanced > Virtual memory > Change, then tick Automatically manage paging file size for all drives and restart.";

const GB: f64 = 1_073_741_824.0;

/// How the page file is set up, from Memory Management's PagingFiles.
#[derive(Debug, Clone, PartialEq)]
pub enum PageFile {
    /// No page file on any drive.
    None,
    /// Windows picks the size ("?:\pagefile.sys", or a size of 0 0).
    Managed,
    /// A fixed size; the biggest page file's top size in MB.
    Fixed { max_mb: u64 },
}

/// Reads PagingFiles lines like `C:\pagefile.sys 4096 8192`.
pub fn page_file(lines: &[String]) -> PageFile {
    let mut fixed_total = 0u64;
    let mut any = false;
    for line in lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        any = true;
        let parts: Vec<&str> = line.split_whitespace().collect();
        if line.starts_with("?:") {
            return PageFile::Managed;
        }
        // A path alone, or a size of 0 0, is "System managed size".
        let sizes: Vec<u64> = parts.iter().skip(1).filter_map(|p| p.parse().ok()).collect();
        match sizes.as_slice() {
            [] | [0, 0] => return PageFile::Managed,
            // Saturating: an absurd registry value can't overflow.
            [_, max] => fixed_total = fixed_total.saturating_add(*max),
            [one] => fixed_total = fixed_total.saturating_add(*one),
            _ => return PageFile::Managed,
        }
    }
    if !any {
        PageFile::None
    } else {
        PageFile::Fixed { max_mb: fixed_total }
    }
}

/// The Page file row. `ram` and `commit` are in bytes.
pub fn page_file_check(lines: Option<&[String]>, ram: u64, commit: Option<u64>) -> Check {
    let Some(lines) = lines else {
        return Check::unknown(PAGE_FILE, &Verdict::unknown("Windows didn't say how the page file is set up", "Read from Windows' memory settings"));
    };
    match page_file(lines) {
        PageFile::None => Check::new(PAGE_FILE, Status::Warn, "Turned off on every drive", 0, PAGE_FILE_STEPS),
        PageFile::Managed => Check::new(PAGE_FILE, Status::Good, "Windows manages its size", 0, ""),
        PageFile::Fixed { max_mb } => {
            // Microsoft: the commit limit is RAM plus every page file. Under
            // 1.5 times RAM, a big game can reach it.
            let small = match (commit, ram) {
                (Some(c), r) if r > 0 => (c as f64) < r as f64 * 1.5,
                _ => false,
            };
            let size = format!("{:.1} GB", max_mb as f64 / 1024.0).replace(".0 GB", " GB");
            if small {
                let total = commit.map(|c| format!("{:.0} GB", c as f64 / GB)).unwrap_or_default();
                Check::new(PAGE_FILE, Status::Warn, format!("A fixed size of up to {size}, so Windows can hand out {total} in all"), 0, PAGE_FILE_STEPS)
            } else {
                Check::new(PAGE_FILE, Status::Good, format!("A fixed size of up to {size}"), 0, "")
            }
        }
    }
}

/// Times Windows restarted the graphics driver (Display event 4101) in the
/// last 7 days.
pub fn driver_resets_check(count: Option<u32>) -> Check {
    match count {
        None => Check::unknown(DRIVER_RESETS, &Verdict::unknown("Windows' event log couldn't be read", "Read from Windows' event log")),
        Some(0) => Check::new(DRIVER_RESETS, Status::Good, "None in the last 7 days", 0, ""),
        Some(n) => Check::new(
            DRIVER_RESETS,
            Status::Warn,
            if n == 1 { "Windows restarted the graphics driver once in the last 7 days".into() } else { format!("Windows restarted the graphics driver {n} times in the last 7 days") },
            0,
            "It does this when the graphics card stops answering, and the game may freeze or crash. Common causes: a GPU overclock or undervolt, heat, or an old driver. Try the card at its stock settings and update the driver. TweakHawk never changes overclock settings.",
        ),
    }
}

/// WHEA-Logger events in the last 7 days: serious (event 18) and corrected
/// (17 and 19).
pub fn hardware_errors_check(counts: Option<(u32, u32)>) -> Check {
    const TIP: &str = "Windows logged errors from the CPU, RAM or a PCIe device. They often come from an unstable overclock or memory profile (XMP or EXPO). To test, set those back to their defaults in your BIOS for a while. TweakHawk never touches the BIOS, overclocking, XMP or EXPO.";
    match counts {
        None => Check::unknown(HARDWARE_ERRORS, &Verdict::unknown("Windows' event log couldn't be read", "Read from Windows' event log")),
        Some((0, 0)) => Check::new(HARDWARE_ERRORS, Status::Good, "None in the last 7 days", 0, ""),
        Some((0, fixed)) => Check::new(HARDWARE_ERRORS, Status::Info, format!("{fixed} corrected in the last 7 days"), 0, TIP),
        Some((serious, fixed)) => Check::new(
            HARDWARE_ERRORS,
            Status::Warn,
            if fixed > 0 { format!("{serious} serious and {fixed} corrected in the last 7 days") } else { format!("{serious} serious in the last 7 days") },
            0,
            TIP,
        ),
    }
}

/// Secure Boot, with the firmware type. `secure_boot`: the registry's
/// UEFISecureBootEnabled (1 on). `uefi`: Some(false) for legacy BIOS mode.
pub fn secure_boot_check(secure_boot: Option<u32>, uefi: Option<bool>) -> Check {
    const SOURCE: &str = "Read from Windows' boot settings";
    const OFF: &str = "Some games' anti-cheat needs Secure Boot (Battlefield 6 does). It's turned on in your PC's UEFI settings, so TweakHawk doesn't change it. If a game asks for it, follow your PC or motherboard maker's guide.";
    const LEGACY: &str = "Some games' anti-cheat needs Secure Boot (Battlefield 6 does), and it needs UEFI mode. Moving a PC from legacy mode to UEFI can stop Windows starting unless its disk is converted first, so only do it with your PC or motherboard maker's guide. TweakHawk never changes this.";
    match (secure_boot, uefi) {
        (_, Some(false)) => Check::new(SECURE_BOOT, Status::Info, "Off: this PC starts in legacy BIOS mode", 0, LEGACY).from_source(SOURCE),
        (Some(1), _) => Check::new(SECURE_BOOT, Status::Good, "On (UEFI)", 0, "").from_source(SOURCE),
        (Some(0), _) => Check::new(SECURE_BOOT, Status::Info, if uefi == Some(true) { "Off (UEFI)" } else { "Off" }, 0, OFF).from_source(SOURCE),
        _ => Check::unknown(SECURE_BOOT, &Verdict::unknown("Windows didn't say whether Secure Boot is on", SOURCE)),
    }
}

fn stick_text(s: &RamStick) -> String {
    let size = (s.capacity_bytes as f64 / GB).round() as u64;
    let slot = if s.slot.trim().is_empty() { "A slot".to_string() } else { s.slot.trim().chars().take(24).collect() };
    match s.configured.filter(|v| *v > 0) {
        Some(speed) => format!("{slot}: {size} GB at {speed} MT/s"),
        None => format!("{slot}: {size} GB"),
    }
}

/// Each stick's slot, size and speed, when there are two or more. One stick
/// is already the "RAM channels" row.
pub fn ram_sticks_check(sticks: &[RamStick]) -> Option<Check> {
    if sticks.len() < 2 {
        return None;
    }
    let list: Vec<String> = sticks.iter().take(8).map(stick_text).collect();
    let sizes_differ = sticks.iter().any(|s| s.capacity_bytes != sticks[0].capacity_bytes);
    let speeds: Vec<u32> = sticks.iter().filter_map(|s| s.configured).filter(|v| *v > 0).collect();
    let speeds_differ = speeds.iter().any(|v| *v != speeds[0]);
    let detail = list.join(", ");
    Some(if sizes_differ || speeds_differ {
        Check::new(
            RAM_STICKS,
            Status::Info,
            format!("They don't match: {detail}"),
            0,
            "Sticks of different sizes can run partly in single channel, and the fastest ones slow to the slowest. Two (or four) matching sticks run best.",
        )
    } else {
        Check::new(RAM_STICKS, Status::Good, format!("{} matching sticks: {detail}", sticks.len()), 0, "")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SettingState;

    fn l(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn reads_the_page_file_setting() {
        assert_eq!(page_file(&l(&["?:\\pagefile.sys"])), PageFile::Managed);
        assert_eq!(page_file(&l(&["C:\\pagefile.sys 0 0"])), PageFile::Managed);
        assert_eq!(page_file(&l(&["C:\\pagefile.sys"])), PageFile::Managed);
        assert_eq!(page_file(&l(&["C:\\pagefile.sys 4096 8192"])), PageFile::Fixed { max_mb: 8192 });
        assert_eq!(page_file(&l(&["C:\\pagefile.sys 1024 2048", "D:\\pagefile.sys 1024 1024"])), PageFile::Fixed { max_mb: 3072 });
        assert_eq!(page_file(&l(&[])), PageFile::None);
        assert_eq!(page_file(&l(&["", "  "])), PageFile::None);
        let huge = format!("C:\\pagefile.sys 1 {}", u64::MAX);
        assert_eq!(page_file(&l(&[huge.as_str(), "D:\\pagefile.sys 1 5"])), PageFile::Fixed { max_mb: u64::MAX });
    }

    #[test]
    fn page_file_rows() {
        let gb = 1u64 << 30;
        assert_eq!(page_file_check(Some(&l(&[])), 16 * gb, Some(16 * gb)).status, Status::Warn);
        assert_eq!(page_file_check(Some(&l(&["?:\\pagefile.sys"])), 16 * gb, None).status, Status::Good);
        let small = page_file_check(Some(&l(&["C:\\pagefile.sys 2048 2048"])), 16 * gb, Some(18 * gb));
        assert_eq!(small.status, Status::Warn);
        assert_eq!(small.detail, "A fixed size of up to 2 GB, so Windows can hand out 18 GB in all");
        let big = page_file_check(Some(&l(&["C:\\pagefile.sys 16384 16384"])), 16 * gb, Some(32 * gb));
        assert_eq!(big.status, Status::Good);
        assert_eq!(big.detail, "A fixed size of up to 16 GB");
        let unknown = page_file_check(None, 16 * gb, None);
        assert_eq!(unknown.status, Status::Unknown);
        assert!(matches!(unknown.state, Some(SettingState::Unknown { .. })));
        for c in [small, big, unknown] {
            assert_eq!(c.penalty, 0, "no points: not a measured fps change");
        }
        assert!(PAGE_FILE_STEPS.contains("doesn't change this setting"));
    }

    #[test]
    fn event_rows() {
        assert_eq!(driver_resets_check(Some(0)).status, Status::Good);
        assert_eq!(driver_resets_check(Some(1)).detail, "Windows restarted the graphics driver once in the last 7 days");
        assert_eq!(driver_resets_check(Some(3)).status, Status::Warn);
        assert_eq!(driver_resets_check(None).status, Status::Unknown);
        assert_eq!(hardware_errors_check(Some((0, 0))).status, Status::Good);
        assert_eq!(hardware_errors_check(Some((0, 4))).status, Status::Info);
        assert_eq!(hardware_errors_check(Some((2, 4))).detail, "2 serious and 4 corrected in the last 7 days");
        assert_eq!(hardware_errors_check(Some((1, 0))).status, Status::Warn);
        assert_eq!(hardware_errors_check(None).status, Status::Unknown);
        for c in [driver_resets_check(Some(9)), hardware_errors_check(Some((5, 5)))] {
            assert_eq!(c.penalty, 0);
            let tip = c.tip.unwrap();
            assert!(tip.contains("TweakHawk never"), "{tip}");
        }
    }

    #[test]
    fn secure_boot_rows() {
        assert_eq!(secure_boot_check(Some(1), Some(true)).detail, "On (UEFI)");
        assert_eq!(secure_boot_check(Some(0), Some(true)).detail, "Off (UEFI)");
        assert_eq!(secure_boot_check(Some(0), None).detail, "Off");
        let legacy = secure_boot_check(None, Some(false));
        assert_eq!(legacy.status, Status::Info);
        assert!(legacy.tip.as_deref().unwrap().contains("disk is converted"));
        assert_eq!(secure_boot_check(None, Some(true)).status, Status::Unknown);
        assert_eq!(secure_boot_check(Some(7), None).status, Status::Unknown, "an odd value isn't guessed");
        assert!(secure_boot_check(Some(0), Some(true)).tip.unwrap().contains("doesn't change it"));
    }

    #[test]
    fn ram_stick_rows() {
        let stick = |slot: &str, gb: u64, speed: u32| RamStick { capacity_bytes: gb << 30, speed: Some(speed), configured: Some(speed), smbios_type: 26, slot: slot.into() };
        assert!(ram_sticks_check(&[stick("DIMM1", 8, 3200)]).is_none(), "one stick is the RAM channels row");
        let same = ram_sticks_check(&[stick("DIMM1", 8, 3200), stick("DIMM2", 8, 3200)]).unwrap();
        assert_eq!(same.status, Status::Good);
        assert_eq!(same.detail, "2 matching sticks: DIMM1: 8 GB at 3200 MT/s, DIMM2: 8 GB at 3200 MT/s");
        let mixed = ram_sticks_check(&[stick("DIMM1", 8, 3200), stick("DIMM2", 16, 3200)]).unwrap();
        assert_eq!(mixed.status, Status::Info);
        assert!(mixed.detail.starts_with("They don't match: "));
        let slow = ram_sticks_check(&[stick("A1", 16, 3600), stick("B1", 16, 3200)]).unwrap();
        assert_eq!(slow.status, Status::Info, "different speeds");
        let unnamed = ram_sticks_check(&[stick("", 8, 0), stick(" ", 8, 0)]).unwrap();
        assert_eq!(unnamed.detail, "2 matching sticks: A slot: 8 GB, A slot: 8 GB");
        assert_eq!(mixed.penalty, 0);
    }
}
