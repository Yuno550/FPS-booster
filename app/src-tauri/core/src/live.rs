//! Graphics card use and heat for Home, from what Windows itself reports.
//!
//! Use comes from the "GPU Engine" counters, the same ones Task Manager reads, so it works for
//! NVIDIA, AMD and Intel alike, with no maker tool. Windows gives one number
//! per program per engine, with instance names like
//! `pid_1234_luid_0x00000000_0x0000C3B5_phys_0_eng_3_engtype_3D`.
//! Task Manager's GPU number is the busiest single engine, with every
//! program's share of that engine added up (Microsoft:
//! https://devblogs.microsoft.com/directx/gpus-in-the-task-manager/).
//! This file does that sum.

/// One engine in an instance name, without the program id:
/// `luid_0x00000000_0x0000C3B5_phys_0_eng_3`. Two engines of the same type
/// stay apart, so their use is never added together.
pub(crate) fn engine(instance: &str) -> Option<&str> {
    let start = instance.find("luid_")?;
    let eng = instance.find("_eng_")?;
    let end = instance.rfind("_engtype_")?;
    (start < eng && eng < end).then(|| &instance[start..end])
}

/// Percent of the graphics card in use, from (instance name, percent) pairs.
/// None when Windows gave no engine readings at all.
pub fn gpu_busy(items: &[(String, f64)]) -> Option<f64> {
    let mut groups: Vec<(&str, f64)> = Vec::new();
    for (name, value) in items {
        let Some(key) = engine(name) else { continue };
        if !value.is_finite() || *value < 0.0 {
            continue;
        }
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, sum)) => *sum += value,
            None => groups.push((key, *value)),
        }
    }
    groups.iter().map(|(_, v)| *v).reduce(f64::max).map(|v| v.clamp(0.0, 100.0))
}

/// Graphics card heat from Windows' adapter performance data, which the
/// driver fills in tenths of a degree Celsius (Microsoft: "1 = 0.1C").
/// Task Manager shows the same number. Zero means the driver doesn't report
/// it, and anything past 150 C is a bad reading, so both give None.
pub fn gpu_celsius(tenths: u32) -> Option<f64> {
    let c = f64::from(tenths) / 10.0;
    (1.0..=150.0).contains(&c).then_some(c)
}

/// A reading asked for sooner than this after the last one gets that same
/// number again. Home and the game strip both read once a second, and two
/// reads a few ms apart would measure almost nothing (often 0%).
pub const CPU_REUSE_MS: u64 = 900;

/// CPU use from Windows' running totals of busy and idle time: the share of
/// the time since the last measurement the CPU wasn't idle.
#[derive(Debug, Default, Clone)]
pub struct CpuMeter {
    /// (when, busy+idle total, idle) at the last measurement.
    last: Option<(u64, u64, u64)>,
    percent: f64,
}

impl CpuMeter {
    pub const fn new() -> Self {
        Self { last: None, percent: 0.0 }
    }

    /// `now_ms` is any clock that only goes up; `total` and `idle` are the
    /// running totals. The first call has nothing to compare with: 0%.
    pub fn read(&mut self, now_ms: u64, total: u64, idle: u64) -> f64 {
        if let Some((at, last_total, last_idle)) = self.last {
            // Too soon (or the clock went back): give the last number again
            // and keep measuring from the same start.
            if now_ms >= at && now_ms - at < CPU_REUSE_MS {
                return self.percent;
            }
            self.percent = if total > last_total {
                let span = (total - last_total) as f64;
                let idle = idle.saturating_sub(last_idle) as f64;
                ((span - idle) / span * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            };
        }
        self.last = Some((now_ms, total, idle));
        self.percent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_first_read_is_zero_then_measures() {
        let mut m = CpuMeter::new();
        assert_eq!(m.read(0, 1000, 500), 0.0);
        // 1000 more ticks, 250 of them idle: 75% busy.
        assert_eq!(m.read(1000, 2000, 750), 75.0);
    }

    #[test]
    fn cpu_two_readers_close_together_share_one_number() {
        let mut m = CpuMeter::new();
        m.read(0, 1000, 500);
        assert_eq!(m.read(1000, 2000, 750), 75.0, "Home");
        // The strip asks 16 ms later, with almost no new time: same 75%, not 0%.
        assert_eq!(m.read(1016, 2001, 751), 75.0, "strip");
        // The next real read still measures from Home's read at 1000.
        assert_eq!(m.read(2000, 3000, 1250), 50.0);
    }

    #[test]
    fn cpu_odd_totals_and_clocks_stay_in_range() {
        let mut m = CpuMeter::new();
        m.read(5000, 1000, 500);
        assert_eq!(m.read(6000, 1000, 500), 0.0, "no new time");
        assert_eq!(m.read(7000, 2000, 5000), 0.0, "idle above total clamps");
        // The clock went back: measure again rather than reuse forever.
        assert_eq!(m.read(100, 3000, 5000), 100.0);
    }

    #[test]
    fn gpu_heat_in_tenths() {
        assert_eq!(gpu_celsius(653), Some(65.3));
        assert_eq!(gpu_celsius(0), None, "not reported");
        assert_eq!(gpu_celsius(1501), None, "not a real reading");
        assert_eq!(gpu_celsius(u32::MAX), None);
    }

    fn item(name: &str, v: f64) -> (String, f64) {
        (name.to_string(), v)
    }

    #[test]
    fn busiest_engine_with_programs_added() {
        let items = vec![
            item("pid_100_luid_0x00000000_0x0000C3B5_phys_0_eng_0_engtype_3D", 40.0),
            item("pid_200_luid_0x00000000_0x0000C3B5_phys_0_eng_0_engtype_3D", 25.5),
            item("pid_100_luid_0x00000000_0x0000C3B5_phys_0_eng_3_engtype_VideoDecode", 50.0),
            item("pid_300_luid_0x00000000_0x0000C3B5_phys_0_eng_1_engtype_Copy", 2.0),
        ];
        assert_eq!(gpu_busy(&items), Some(65.5));
    }

    #[test]
    fn engines_of_one_type_count_apart() {
        let items = vec![
            item("pid_1_luid_0x00000000_0x0000C3B5_phys_0_eng_0_engtype_3D", 40.0),
            item("pid_2_luid_0x00000000_0x0000C3B5_phys_0_eng_1_engtype_3D", 35.0),
            item("pid_3_luid_0x00000000_0x0000C3B5_phys_0_eng_1_engtype_3D", 3.0),
        ];
        assert_eq!(gpu_busy(&items), Some(40.0));
    }

    #[test]
    fn two_cards_count_apart() {
        let items = vec![
            item("pid_1_luid_0x00000000_0x0000AAAA_phys_0_eng_0_engtype_3D", 30.0),
            item("pid_2_luid_0x00000000_0x0000BBBB_phys_0_eng_0_engtype_3D", 70.0),
        ];
        assert_eq!(gpu_busy(&items), Some(70.0));
    }

    #[test]
    fn odd_readings() {
        assert_eq!(gpu_busy(&[]), None);
        assert_eq!(gpu_busy(&[item("not an engine", 50.0)]), None);
        assert_eq!(gpu_busy(&[item("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", f64::NAN)]), None);
        let over = vec![
            item("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 80.0),
            item("pid_2_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 40.0),
        ];
        assert_eq!(gpu_busy(&over), Some(100.0), "rounding can add past 100");
        assert_eq!(gpu_busy(&[item("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 0.0)]), Some(0.0));
    }
}
