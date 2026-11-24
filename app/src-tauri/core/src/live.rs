//! Graphics card use for Home, from Windows' own "GPU Engine" counters.
//!
//! Those counters are the same ones Task Manager reads, so they work for
//! NVIDIA, AMD and Intel alike, with no maker tool. Windows gives one number
//! per program per engine, with instance names like
//! `pid_1234_luid_0x00000000_0x0000C3B5_phys_0_eng_3_engtype_3D`.
//! Task Manager's GPU number is the busiest engine type on one card, with
//! every program's share of it added up. This file does that sum.

/// The card and engine type in an instance name, without the program id and
/// engine number: `luid_0x00000000_0x0000C3B5_phys_0` and `3D`.
fn card_and_engine(instance: &str) -> Option<(&str, &str)> {
    let start = instance.find("luid_")?;
    let eng = instance.find("_eng_")?;
    let kind = instance.rsplit_once("_engtype_")?.1;
    (eng > start).then(|| (&instance[start..eng], kind))
}

/// Percent of the graphics card in use, from (instance name, percent) pairs.
/// None when Windows gave no engine readings at all.
pub fn gpu_busy(items: &[(String, f64)]) -> Option<f64> {
    let mut groups: Vec<((&str, &str), f64)> = Vec::new();
    for (name, value) in items {
        let Some(key) = card_and_engine(name) else { continue };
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

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, v: f64) -> (String, f64) {
        (name.to_string(), v)
    }

    #[test]
    fn busiest_engine_type_with_programs_added() {
        let items = vec![
            item("pid_100_luid_0x00000000_0x0000C3B5_phys_0_eng_0_engtype_3D", 40.0),
            item("pid_200_luid_0x00000000_0x0000C3B5_phys_0_eng_0_engtype_3D", 25.5),
            item("pid_100_luid_0x00000000_0x0000C3B5_phys_0_eng_3_engtype_VideoDecode", 50.0),
            item("pid_300_luid_0x00000000_0x0000C3B5_phys_0_eng_1_engtype_Copy", 2.0),
        ];
        assert_eq!(gpu_busy(&items), Some(65.5));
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
