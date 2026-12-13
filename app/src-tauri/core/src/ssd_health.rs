//! SSD health: heat, wear and errors for each SSD, from the health counters
//! Windows keeps for every disk (MSFT_StorageReliabilityCounter, the same
//! numbers `Get-StorageReliabilityCounter` shows). Read-only, no driver.
//!
//! Windows only gives these counters to an app running as administrator, and
//! many drives leave some of them blank. A blank or unreadable value is
//! "Couldn't verify", never a guess. The row on Check my PC costs no points:
//! it's a heads-up, and TweakHawk can't fix a worn or hot drive.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::model::{Check, Status};

/// Heat at or over this many degrees Celsius gets a heads-up. Most SSDs
/// start slowing themselves down to cool off somewhere in the 70s.
pub const TEMP_WARN_C: u32 = 70;

/// Wear at or over this percent of the drive's rated life used gets a
/// heads-up. Windows' Wear counter is the percent used, not left.
pub const WEAR_WARN: u32 = 85;

pub const AREA: &str = "SSD health";
pub const SOURCE: &str = "Read from Windows' disk health counters (Get-StorageReliabilityCounter)";

/// One SSD's counters as Windows gave them. None = Windows had no value.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct SsdReading {
    /// The drive's name, like "Samsung SSD 980 PRO 1TB".
    pub name: String,
    /// Drive letters on it, like ["C:", "D:"]. May be empty.
    pub drives: Vec<String>,
    /// Connected over NVMe.
    pub nvme: bool,
    /// Degrees Celsius. Windows reports 0 when the drive doesn't say.
    pub temperature: Option<u32>,
    /// Percent of rated life used, as Windows reports it.
    pub wear: Option<u32>,
    pub read_errors_uncorrected: Option<u64>,
    pub write_errors_uncorrected: Option<u64>,
}

/// One SSD as the UI shows it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct SsdHealth {
    pub name: String,
    pub drives: Vec<String>,
    pub temperature: Option<u32>,
    /// Percent of rated life used, 0 to 100.
    pub wear_used: Option<u32>,
    /// Percent of rated life left, 0 to 100.
    pub life_left: Option<u32>,
    /// Errors the drive couldn't correct, reads and writes added.
    pub media_errors: Option<u64>,
    /// Good, Warn, or Unknown when nothing could be read.
    pub status: Status,
    /// What's wrong, in a few words each. Empty when nothing is.
    pub problems: Vec<String>,
}

/// A real heat reading: 1 to 150 C. 0 means "not reported".
fn heat(c: Option<u32>) -> Option<u32> {
    c.filter(|c| (1..=150).contains(c))
}

/// Wear as Windows gives it. NVMe drives report "percentage used" and can
/// go past 100 when they outlive their rating, so it's held at 100. Many
/// SATA SSDs leave the counter at 0 even when they don't report it, so a
/// 0 from a SATA drive can't be told from "not reported" and reads as
/// Couldn't verify.
fn wear(r: &SsdReading) -> Option<u32> {
    match r.wear {
        Some(0) if !r.nvme => None,
        Some(w) => Some(w.min(100)),
        None => None,
    }
}

fn errors(r: &SsdReading) -> Option<u64> {
    match (r.read_errors_uncorrected, r.write_errors_uncorrected) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0).saturating_add(b.unwrap_or(0))),
    }
}

/// Judges one SSD.
pub fn judge(r: &SsdReading) -> SsdHealth {
    let temperature = heat(r.temperature);
    let wear_used = wear(r);
    let media_errors = errors(r);
    let mut problems = Vec::new();
    if let Some(t) = temperature.filter(|t| *t >= TEMP_WARN_C) {
        problems.push(format!("running hot at {t} °C"));
    }
    if let Some(w) = wear_used.filter(|w| *w >= WEAR_WARN) {
        problems.push(format!("{w}% of its rated life used"));
    }
    if let Some(e) = media_errors.filter(|e| *e > 0) {
        problems.push(format!("{e} error{} it couldn't correct", if e == 1 { "" } else { "s" }));
    }
    let read_any = temperature.is_some() || wear_used.is_some() || media_errors.is_some();
    let status = if !problems.is_empty() {
        Status::Warn
    } else if read_any {
        Status::Good
    } else {
        Status::Unknown
    };
    SsdHealth {
        name: r.name.trim().to_string(),
        drives: r.drives.clone(),
        temperature,
        wear_used,
        life_left: wear_used.map(|w| 100 - w),
        media_errors,
        status,
        problems,
    }
}

/// "Samsung SSD 980 PRO (C:, D:)", or the name alone.
fn label(h: &SsdHealth) -> String {
    let name = if h.name.is_empty() { "An SSD" } else { h.name.as_str() };
    if h.drives.is_empty() {
        name.to_string()
    } else {
        format!("{name} ({})", h.drives.join(", "))
    }
}

/// The Check my PC row. None when the PC has no SSD (no row at all).
/// `Err` is why the counters couldn't be read, like "needs administrator".
/// Never costs points.
pub fn row(readings: &Result<Vec<SsdReading>, String>) -> Option<Check> {
    let list = match readings {
        Ok(list) if list.is_empty() => return None,
        Ok(list) => list,
        Err(e) => {
            return Some(
                Check::new(AREA, Status::Unknown, format!("Couldn't verify: {e}"), 0, "TweakHawk only reads these counters. It never changes a drive.")
                    .from_source(SOURCE),
            )
        }
    };
    let judged: Vec<SsdHealth> = list.iter().map(judge).collect();
    let warned: Vec<&SsdHealth> = judged.iter().filter(|h| h.status == Status::Warn).collect();
    let check = if !warned.is_empty() {
        let detail = warned.iter().map(|h| format!("{}: {}", label(h), h.problems.join(", "))).collect::<Vec<_>>().join(". ");
        Check::new(
            AREA,
            Status::Warn,
            detail,
            0,
            "Back up what matters on it. A hot SSD often needs more airflow or a heatsink; a worn one or one with errors is worth replacing before it fails.",
        )
    } else if judged.iter().all(|h| h.status == Status::Unknown) {
        Check::new(AREA, Status::Unknown, "Couldn't verify: your SSDs didn't report heat, wear or errors to Windows", 0, "")
    } else {
        let n = judged.len();
        let partly = judged.iter().any(|h| h.status == Status::Unknown || h.temperature.is_none() || h.wear_used.is_none() || h.media_errors.is_none());
        let mut detail = if n == 1 {
            "Your SSD's heat, wear and errors look fine".to_string()
        } else {
            format!("Your {n} SSDs' heat, wear and errors look fine")
        };
        if partly {
            detail.push_str(" (some values couldn't be verified)");
        }
        Check::new(AREA, Status::Good, detail, 0, "")
    };
    Some(check.from_source(SOURCE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ssd(temp: Option<u32>, wear: Option<u32>, r: Option<u64>, w: Option<u64>) -> SsdReading {
        SsdReading {
            name: "Fast SSD 1TB ".into(),
            drives: vec!["C:".into()],
            nvme: true,
            temperature: temp,
            wear,
            read_errors_uncorrected: r,
            write_errors_uncorrected: w,
        }
    }

    #[test]
    fn a_healthy_drive() {
        let h = judge(&ssd(Some(45), Some(3), Some(0), Some(0)));
        assert_eq!(h.status, Status::Good);
        assert_eq!((h.temperature, h.wear_used, h.life_left, h.media_errors), (Some(45), Some(3), Some(97), Some(0)));
        assert_eq!(h.name, "Fast SSD 1TB");
    }

    #[test]
    fn each_threshold_warns() {
        assert_eq!(judge(&ssd(Some(70), None, None, None)).status, Status::Warn);
        assert_eq!(judge(&ssd(Some(69), None, None, None)).status, Status::Good);
        assert_eq!(judge(&ssd(None, Some(85), None, None)).status, Status::Warn);
        assert_eq!(judge(&ssd(None, Some(84), None, None)).status, Status::Good);
        let e = judge(&ssd(None, None, Some(1), None));
        assert_eq!(e.status, Status::Warn);
        assert_eq!(e.problems, vec!["1 error it couldn't correct".to_string()]);
        let all = judge(&ssd(Some(80), Some(120), Some(2), Some(3)));
        assert_eq!(all.wear_used, Some(100), "NVMe can pass 100; held at 100");
        assert_eq!(all.life_left, Some(0));
        assert_eq!(all.problems.len(), 3);
    }

    #[test]
    fn blanks_are_never_guessed() {
        let h = judge(&ssd(Some(0), None, None, None));
        assert_eq!(h.status, Status::Unknown);
        assert_eq!(h.temperature, None, "0 C means not reported");
        assert_eq!(judge(&ssd(Some(200), None, None, None)).temperature, None);
        let mut sata = ssd(Some(40), Some(0), None, None);
        sata.nvme = false;
        assert_eq!(judge(&sata).wear_used, None, "SATA 0 can't be told from not reported");
        sata.wear = Some(12);
        assert_eq!(judge(&sata).wear_used, Some(12));
    }

    #[test]
    fn the_row() {
        assert!(row(&Ok(vec![])).is_none(), "no SSD, no row");
        let good = row(&Ok(vec![ssd(Some(40), Some(5), Some(0), Some(0))])).unwrap();
        assert_eq!((good.status, good.penalty, good.area.as_str()), (Status::Good, 0, AREA));
        assert_eq!(good.detail, "Your SSD's heat, wear and errors look fine");
        assert_eq!(good.source.as_deref(), Some(SOURCE));
        let warn = row(&Ok(vec![ssd(Some(40), Some(5), Some(0), Some(0)), ssd(Some(75), Some(90), None, None)])).unwrap();
        assert_eq!((warn.status, warn.penalty), (Status::Warn, 0));
        assert!(warn.detail.contains("Fast SSD 1TB (C:): running hot at 75 °C, 90% of its rated life used"), "{}", warn.detail);
        let unknown = row(&Ok(vec![ssd(None, None, None, None)])).unwrap();
        assert_eq!(unknown.status, Status::Unknown);
        let partly = row(&Ok(vec![ssd(Some(40), None, None, None), ssd(Some(41), Some(1), Some(0), Some(0))])).unwrap();
        assert!(partly.detail.contains("Your 2 SSDs") && partly.detail.contains("couldn't be verified"));
        let err = row(&Err("needs administrator".into())).unwrap();
        assert_eq!((err.status, err.penalty), (Status::Unknown, 0));
        assert!(err.detail.starts_with("Couldn't verify"));
    }
}
