//! Which Windows a test ran on, so a slowdown after a Windows update can be
//! seen. Only reads: TweakHawk never pauses, blocks, removes or installs
//! Windows updates.
//!
//! A test saves the build with its update number ("26100.7623", from
//! CurrentBuildNumber and UBR) and, best effort, the newest update Windows
//! lists (Win32_QuickFixEngineering). The build is what tells two tests
//! apart. The update id is only named, since that list can also hold .NET
//! and other updates.

use crate::parse::days_from_civil;

/// "26100.7623", or "26100" without the update number. None when the build
/// couldn't be read.
pub fn version_text(build: u32, ubr: Option<u32>) -> Option<String> {
    if build == 0 {
        return None;
    }
    Some(match ubr {
        Some(u) => format!("{build}.{u}"),
        None => build.to_string(),
    })
}

/// "KB5074109": KB and 6 to 8 digits. Anything else isn't kept.
pub fn valid_kb(id: &str) -> bool {
    let b = id.trim().as_bytes();
    (8..=10).contains(&b.len()) && b[..2].eq_ignore_ascii_case(b"kb") && b[2..].iter().all(u8::is_ascii_digit)
}

/// One row of Windows' installed updates list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HotFix {
    pub id: String,
    /// As WMI gives it: usually "12/9/2026" (month first), sometimes
    /// "20261209", sometimes a hex number or empty.
    pub installed_on: Option<String>,
}

/// Days since 1970 for InstalledOn, or None when it isn't a date we can
/// read for sure.
pub fn installed_days(s: &str) -> Option<i64> {
    let s = s.trim();
    let ok = |y: i32, m: u32, d: u32| ((2000..=2100).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then(|| days_from_civil(y, m, d));
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        return ok(s[..4].parse().ok()?, s[4..6].parse().ok()?, s[6..].parse().ok()?);
    }
    let parts: Vec<&str> = s.split('/').collect();
    if parts.len() != 3 {
        return None;
    }
    ok(parts[2].trim().parse().ok()?, parts[0].trim().parse().ok()?, parts[1].trim().parse().ok()?)
}

/// The newest update by install date, upper case. Rows without a date we
/// can read are left out, and so are ids that aren't "KB" and digits. On a
/// tie, the higher number (Microsoft numbers newer updates higher).
pub fn newest_kb(rows: &[HotFix]) -> Option<String> {
    rows.iter()
        .filter(|r| valid_kb(&r.id))
        .filter_map(|r| Some((installed_days(r.installed_on.as_deref()?)?, r.id.trim()[2..].parse::<u64>().ok()?, r)))
        .max_by_key(|(day, n, _)| (*day, *n))
        .map(|(_, _, r)| r.id.trim().to_uppercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(id: &str, on: &str) -> HotFix {
        HotFix { id: id.into(), installed_on: Some(on.into()) }
    }

    #[test]
    fn version_text_has_the_update_number() {
        assert_eq!(version_text(26100, Some(7623)).as_deref(), Some("26100.7623"));
        assert_eq!(version_text(19045, None).as_deref(), Some("19045"));
        assert_eq!(version_text(0, Some(1)), None);
    }

    #[test]
    fn only_kb_ids_are_kept() {
        assert!(valid_kb("KB5074109"));
        assert!(valid_kb("kb890830"));
        assert!(!valid_kb("KB12"));
        assert!(!valid_kb("KB5074109x"));
        assert!(!valid_kb("Update for Windows"));
        assert!(!valid_kb(""));
        assert!(!valid_kb("KB\u{e9}0741"));
        assert!(!valid_kb("a\u{e9}234567"), "no panic on other letters");
    }

    #[test]
    fn reads_install_dates() {
        assert_eq!(installed_days("12/9/2026"), Some(days_from_civil(2026, 12, 9)));
        assert_eq!(installed_days(" 1/13/2026 "), Some(days_from_civil(2026, 1, 13)));
        assert_eq!(installed_days("20261209"), Some(days_from_civil(2026, 12, 9)));
        assert_eq!(installed_days("01d4a6f2c3b4e000"), None, "hex dates are skipped");
        assert_eq!(installed_days("13/1/2026"), None, "day first isn't guessed");
        assert_eq!(installed_days(""), None);
        assert_eq!(installed_days("1/1/1601"), None);
    }

    #[test]
    fn picks_the_newest_update() {
        let rows = vec![
            fix("KB5066835", "10/14/2025"),
            fix("KB5074109", "1/13/2026"),
            fix("KB5049624", "1/13/2026"),
            HotFix { id: "KB9999999".into(), installed_on: None },
            fix("Update", "12/1/2026"),
        ];
        assert_eq!(newest_kb(&rows).as_deref(), Some("KB5074109"), "same day: the higher number");
        assert_eq!(newest_kb(&[fix("kb5077181", "2/10/2026")]).as_deref(), Some("KB5077181"));
        assert_eq!(newest_kb(&[]), None);
        assert_eq!(newest_kb(&[HotFix { id: "KB5077181".into(), installed_on: Some("x".into()) }]), None);
    }
}
