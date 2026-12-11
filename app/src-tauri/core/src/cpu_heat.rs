//! CPU heat, borrowed from a monitor app you already run.
//!
//! Windows has no safe built-in way to read CPU heat. The apps that show it
//! load a kernel driver, and TweakHawk installs no drivers. So TweakHawk
//! only reads the number when one of these is already open on your PC, and
//! only reads (it never starts, installs or changes them):
//!
//! - HWiNFO, with "Shared Memory Support" on in its settings. It shares its
//!   readings in a block of memory named `Global\HWiNFO_SENS_SM2`.
//! - LibreHardwareMonitor or Open Hardware Monitor, which list their
//!   readings in WMI (`root\LibreHardwareMonitor`, `root\OpenHardwareMonitor`).
//!
//! This file holds the Windows-free parts: reading HWiNFO's memory block
//! and picking the CPU reading from a list, so both are tested anywhere.
//!
//! HWiNFO's layout is from namazso's open description of it (the official
//! header has its own licence, so it isn't copied here):
//! https://gist.github.com/namazso/0c37be5a53863954c8c8279f66cfb1cc
//! Every struct is packed with no padding. All offsets below are bytes.

/// "SiWH" read as a little-endian number, at the start of HWiNFO's block.
pub const HWINFO_MAGIC: u32 = 0x5369_5748;

/// Which app the CPU heat came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    HwInfo,
    LibreHardwareMonitor,
    OpenHardwareMonitor,
}

impl Source {
    /// The app's name, as the Home box shows it.
    pub fn name(self) -> &'static str {
        match self {
            Source::HwInfo => "HWiNFO",
            Source::LibreHardwareMonitor => "LibreHardwareMonitor",
            Source::OpenHardwareMonitor => "Open Hardware Monitor",
        }
    }
}

/// The names monitor apps give the one CPU number worth showing, best
/// first. Intel's is the whole chip ("package"). AMD's Tctl/Tdie is what
/// AMD's own tools show. Hottest core comes after those.
const BEST_NAMES: &[&str] = &[
    "cpu package",
    "core (tctl/tdie)",
    "cpu (tctl/tdie)",
    // Older Ryzen with an offset: LibreHardwareMonitor splits it in two, and
    // Tdie is the true heat (Tctl has the offset added).
    "core (tdie)",
    "tdie",
    "cpu die (average)",
    "core (tctl)",
    "tctl",
    "core max",
    "cpu core max",
    "core average",
];

/// A sane CPU reading in °C. Anything else is a broken or missing sensor.
pub fn plausible(c: f64) -> bool {
    c.is_finite() && (5.0..=125.0).contains(&c)
}

/// Picks the CPU heat from (reading name, °C) pairs that are already known
/// to be CPU temperatures. Goes by BEST_NAMES, ignores case and spaces at
/// the ends, and skips readings that can't be real.
pub fn pick(readings: &[(String, f64)]) -> Option<f64> {
    BEST_NAMES.iter().find_map(|want| {
        readings
            .iter()
            .find(|(name, c)| name.trim().eq_ignore_ascii_case(want) && plausible(*c))
            .map(|(_, c)| (*c * 10.0).round() / 10.0)
    })
}

/// True when a LibreHardwareMonitor or Open Hardware Monitor "Parent" is a
/// CPU, like `/intelcpu/0` or `/amdcpu/0`.
pub fn is_cpu_parent(parent: &str) -> bool {
    let first = parent.trim_start_matches('/').split('/').next().unwrap_or("");
    first.eq_ignore_ascii_case("intelcpu") || first.eq_ignore_ascii_case("amdcpu")
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at.checked_add(4)?).map(|s| u32::from_le_bytes(s.try_into().unwrap()))
}

fn i64_at(b: &[u8], at: usize) -> Option<i64> {
    b.get(at..at.checked_add(8)?).map(|s| i64::from_le_bytes(s.try_into().unwrap()))
}

fn f64_at(b: &[u8], at: usize) -> Option<f64> {
    b.get(at..at.checked_add(8)?).map(|s| f64::from_le_bytes(s.try_into().unwrap()))
}

/// A fixed-size text field, cut at its first zero byte.
fn text_at(b: &[u8], at: usize, len: usize) -> Option<String> {
    let s = b.get(at..at.checked_add(len)?)?;
    let end = s.iter().position(|&c| c == 0).unwrap_or(len);
    Some(String::from_utf8_lossy(&s[..end]).into_owned())
}

/// HWiNFO's reading kinds; 1 is a temperature.
const KIND_TEMPERATURE: u32 = 1;
/// How long since HWiNFO's last update before its numbers count as stale
/// (it updates every 2 seconds by default).
pub const HWINFO_STALE_SECS: i64 = 30;

/// Reads the CPU heat out of HWiNFO's shared memory block. `now` is the
/// current Unix time, to skip a block HWiNFO stopped updating. Returns None
/// for anything that isn't a sound HWiNFO block with a CPU reading.
pub fn from_hwinfo(b: &[u8], now: i64) -> Option<f64> {
    if u32_at(b, 0)? != HWINFO_MAGIC {
        return None;
    }
    let updated = i64_at(b, 0x0C)?;
    // abs_diff: a garbage time can't overflow, it only reads as stale.
    if now.abs_diff(updated) > HWINFO_STALE_SECS as u64 {
        return None;
    }
    let sensors_at = u32_at(b, 0x14)? as usize;
    let sensor_size = u32_at(b, 0x18)? as usize;
    let sensor_count = u32_at(b, 0x1C)? as usize;
    let entries_at = u32_at(b, 0x20)? as usize;
    let entry_size = u32_at(b, 0x24)? as usize;
    let entry_count = u32_at(b, 0x28)? as usize;
    // A sensor is at least its id, instance and name; an entry reaches at
    // least the end of its average value.
    if sensor_size < 0x88 || entry_size < 0x13C || entry_count > 100_000 || sensor_count > 10_000 {
        return None;
    }
    // Both lists must fit inside the block, or it's half written or not HWiNFO's.
    let fits = |at: usize, size: usize, count: usize| size.checked_mul(count).and_then(|n| n.checked_add(at)).is_some_and(|end| end <= b.len());
    if !fits(sensors_at, sensor_size, sensor_count) || !fits(entries_at, entry_size, entry_count) {
        return None;
    }

    let mut cpu = Vec::new();
    for i in 0..entry_count {
        let e = entries_at.checked_add(i.checked_mul(entry_size)?)?;
        if u32_at(b, e)? != KIND_TEMPERATURE {
            continue;
        }
        let unit = text_at(b, e + 0x10C, 16)?;
        if !unit.contains('C') {
            continue; // HWiNFO set to Fahrenheit: skip rather than guess
        }
        let sensor = u32_at(b, e + 0x04)? as usize;
        if sensor >= sensor_count {
            continue;
        }
        let s = sensors_at.checked_add(sensor.checked_mul(sensor_size)?)?;
        let sensor_name = text_at(b, s + 0x08, 128)?;
        if !sensor_name.to_ascii_uppercase().contains("CPU") {
            continue;
        }
        let name = text_at(b, e + 0x0C, 128)?;
        cpu.push((name, f64_at(b, e + 0x11C)?));
    }
    pick(&cpu)
}

/// Builds a HWiNFO block like the real one. Only for tests, here and in
/// the Windows live test.
#[doc(hidden)]
/// Each entry is (sensor index, kind, name, unit, value).
pub fn sample_hwinfo_block(updated: i64, sensors: &[&str], entries: &[(u32, u32, &str, &str, f64)]) -> Vec<u8> {
    const HEADER: usize = 0x2C;
    const SENSOR: usize = 0x108;
    const ENTRY: usize = 0x13C;
    let sensors_at = HEADER;
    let entries_at = sensors_at + SENSOR * sensors.len();
    let mut b = vec![0u8; entries_at + ENTRY * entries.len()];
    let put = |b: &mut Vec<u8>, at: usize, bytes: &[u8]| b[at..at + bytes.len()].copy_from_slice(bytes);
    put(&mut b, 0, &HWINFO_MAGIC.to_le_bytes());
    put(&mut b, 4, &2u32.to_le_bytes());
    put(&mut b, 0x0C, &updated.to_le_bytes());
    for (at, v) in [
        (0x14, sensors_at),
        (0x18, SENSOR),
        (0x1C, sensors.len()),
        (0x20, entries_at),
        (0x24, ENTRY),
        (0x28, entries.len()),
    ] {
        put(&mut b, at, &(v as u32).to_le_bytes());
    }
    for (i, name) in sensors.iter().enumerate() {
        let s = sensors_at + i * SENSOR;
        put(&mut b, s, &(i as u32).to_le_bytes());
        put(&mut b, s + 0x08, name.as_bytes());
        put(&mut b, s + 0x88, name.as_bytes());
    }
    for (i, (sensor, kind, name, unit, value)) in entries.iter().enumerate() {
        let e = entries_at + i * ENTRY;
        put(&mut b, e, &kind.to_le_bytes());
        put(&mut b, e + 0x04, &sensor.to_le_bytes());
        put(&mut b, e + 0x08, &(i as u32).to_le_bytes());
        put(&mut b, e + 0x0C, name.as_bytes());
        put(&mut b, e + 0x8C, name.as_bytes());
        put(&mut b, e + 0x10C, unit.as_bytes());
        put(&mut b, e + 0x11C, &value.to_le_bytes());
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(v: &[(&str, f64)]) -> Vec<(String, f64)> {
        v.iter().map(|(n, c)| (n.to_string(), *c)).collect()
    }

    #[test]
    fn picks_the_package_or_tdie_first() {
        assert_eq!(pick(&pairs(&[("Core #1", 60.0), ("Core Max", 66.0), ("CPU Package", 58.04)])), Some(58.0));
        assert_eq!(pick(&pairs(&[("Core Average", 50.0), ("Core (Tctl/Tdie)", 71.25)])), Some(71.3));
        assert_eq!(pick(&pairs(&[("Core (Tctl)", 72.0), ("Core (Tdie)", 62.0)])), Some(62.0), "offset Ryzen: Tdie, not Tctl");
        assert_eq!(pick(&pairs(&[("Core (Tctl)", 72.0)])), Some(72.0));
        assert_eq!(pick(&pairs(&[("core max ", 64.0)])), Some(64.0), "case and spaces don't matter");
        assert_eq!(pick(&pairs(&[("Core #1", 60.0)])), None, "one core alone isn't the CPU");
        assert_eq!(pick(&pairs(&[("CPU Package", 0.0), ("Core Max", 61.0)])), Some(61.0), "a dead sensor is skipped");
        assert_eq!(pick(&pairs(&[("CPU Package", f64::NAN)])), None);
        assert_eq!(pick(&[]), None);
    }

    #[test]
    fn knows_cpu_parents() {
        assert!(is_cpu_parent("/intelcpu/0"));
        assert!(is_cpu_parent("/amdcpu/0"));
        assert!(is_cpu_parent("/AMDCPU/1/"));
        assert!(!is_cpu_parent("/gpu-nvidia/0"));
        assert!(!is_cpu_parent("/lpc/nct6798d"));
        assert!(!is_cpu_parent(""));
    }

    const NOW: i64 = 1_790_000_000;

    #[test]
    fn reads_hwinfo_cpu_heat() {
        let b = sample_hwinfo_block(
            NOW - 2,
            &["System: ASUS", "CPU [#0]: AMD Ryzen 7 7800X3D: Enhanced", "GPU [#0]: NVIDIA GeForce RTX 4070"],
            &[
                (0, 1, "Motherboard", "°C", 34.0),
                (2, 1, "GPU Temperature", "°C", 55.0),
                (1, 1, "Core Temperatures (avg)", "°C", 60.0),
                (1, 1, "CPU (Tctl/Tdie)", "°C", 68.5),
                (1, 2, "CPU Core Voltage", "V", 1.2),
            ],
        );
        assert_eq!(from_hwinfo(&b, NOW), Some(68.5));
    }

    #[test]
    fn hwinfo_intel_package() {
        let b = sample_hwinfo_block(NOW, &["CPU [#0]: Intel Core i5-12400F: DTS"], &[(0, 1, "Core Max", "°C", 70.0), (0, 1, "CPU Package", "°C", 66.0)]);
        assert_eq!(from_hwinfo(&b, NOW), Some(66.0));
    }

    #[test]
    fn hwinfo_refuses_bad_blocks() {
        let good = sample_hwinfo_block(NOW, &["CPU [#0]: Intel"], &[(0, 1, "CPU Package", "°C", 66.0)]);
        assert_eq!(from_hwinfo(&good, NOW + HWINFO_STALE_SECS + 1), None, "HWiNFO stopped updating");
        let mut wrong = good.clone();
        wrong[0] = 0;
        assert_eq!(from_hwinfo(&wrong, NOW), None, "not HWiNFO's block");
        assert_eq!(from_hwinfo(&good[..good.len() - 1], NOW), None, "cut short");
        assert_eq!(from_hwinfo(&[], NOW), None);
        let f = sample_hwinfo_block(NOW, &["CPU [#0]: Intel"], &[(0, 1, "CPU Package", "°F", 150.0)]);
        assert_eq!(from_hwinfo(&f, NOW), None, "Fahrenheit is skipped, not shown as Celsius");
        let gpu_only = sample_hwinfo_block(NOW, &["GPU [#0]: AMD"], &[(0, 1, "CPU Package", "°C", 50.0)]);
        assert_eq!(from_hwinfo(&gpu_only, NOW), None, "only a CPU sensor's reading counts");
        let bad_index = sample_hwinfo_block(NOW, &["CPU [#0]: Intel"], &[(9, 1, "CPU Package", "°C", 50.0)]);
        assert_eq!(from_hwinfo(&bad_index, NOW), None);
        let mut huge = good.clone();
        huge[0x28..0x2C].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(from_hwinfo(&huge, NOW), None, "a silly count can't run off the end");
        // A garbage update time can't overflow; it only reads as stale.
        let ancient = sample_hwinfo_block(i64::MIN, &["CPU [#0]: Intel"], &[(0, 1, "CPU Package", "°C", 66.0)]);
        assert_eq!(from_hwinfo(&ancient, i64::MAX), None);
        let future = sample_hwinfo_block(i64::MAX, &["CPU [#0]: Intel"], &[(0, 1, "CPU Package", "°C", 66.0)]);
        assert_eq!(from_hwinfo(&future, -1), None);
    }
}
