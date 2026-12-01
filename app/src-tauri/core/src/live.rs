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

#[cfg(test)]
mod tests {
    use super::*;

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
