//! The Battery health card and the four screen and sleep timeouts on This
//! PC, and when the "Turn off the screen after 5 minutes on battery" fix is
//! offered. Only rules: the app reads Windows and passes the numbers in.
//!
//! Battery health is the capacity the battery holds when full now
//! (FullChargedCapacity) against what it held new (DesignedCapacity), both in
//! mWh, plus the charge cycles when the battery reports them. Microsoft's
//! documentation for those values:
//! - BATTERY_WMI_STATIC_DATA (DesignedCapacity):
//!   https://learn.microsoft.com/en-us/windows/win32/api/batclass/ns-batclass-battery_wmi_static_data
//! - BATTERY_WMI_FULL_CHARGED_CAPACITY (FullChargedCapacity):
//!   https://learn.microsoft.com/en-us/windows/win32/api/batclass/ns-batclass-battery_wmi_full_charged_capacity
//! - BATTERY_WMI_CYCLE_COUNT (CycleCount):
//!   https://learn.microsoft.com/en-us/windows/win32/api/batclass/ns-batclass-battery_wmi_cycle_count
//!
//! The timeouts are the active power plan's "Turn off display after"
//! (VIDEOIDLE) and "Sleep after" (STANDBYIDLE), on battery and plugged in,
//! in seconds, where 0 means never:
//! - https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/display-settings-display-idle-timeout
//! - https://learn.microsoft.com/en-us/windows-hardware/customize/power-settings/sleep-settings-sleep-idle-timeout
//! - https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/powercfg-command-line-options
//!
//! A value Windows doesn't give, or gives as 0, is "Couldn't verify", never
//! a guess, and never a divide by zero.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::model::{Check, Status};

/// The fix sets the screen to turn off after this many seconds on battery.
pub const SCREEN_OFF_TARGET: u32 = 300;

pub const AREA: &str = "Screen off on battery";
pub const SOURCE: &str = "Read from your active power plan: Display > Turn off display after, on battery";

/// The battery as Windows gave it. None = Windows had no value.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct BatteryReading {
    /// Windows lists a battery. False on a desktop.
    pub present: bool,
    /// What the battery held new, in mWh.
    pub design_mwh: Option<u32>,
    /// What the battery holds when full now, in mWh.
    pub full_mwh: Option<u32>,
    /// Charge cycles, when the battery counts them.
    pub cycles: Option<u32>,
}

/// The active plan's four timeouts, in seconds (0 = never). None = Windows
/// wouldn't say.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Timeouts {
    pub screen_on_battery: Option<u32>,
    pub screen_plugged_in: Option<u32>,
    pub sleep_on_battery: Option<u32>,
    pub sleep_plugged_in: Option<u32>,
}

/// What the screen-off-on-battery row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum ScreenOff {
    /// 5 minutes or less: nothing to do.
    Good,
    /// Never, or more than 5 minutes: the fix is offered.
    Offer,
    /// Windows didn't say.
    Unknown,
    /// No battery, so there's no on-battery value to judge.
    NoBattery,
}

/// The card on This PC.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct BatteryCard {
    pub present: bool,
    /// Only when it's a real, non-zero value.
    pub design_mwh: Option<u32>,
    pub full_mwh: Option<u32>,
    /// Full now against new, rounded. Can be over 100: shown as it is.
    pub health_percent: Option<u32>,
    pub cycles: Option<u32>,
    pub timeouts: Timeouts,
    pub screen_off: ScreenOff,
    /// Why the battery couldn't be read, when it couldn't.
    pub error: Option<String>,
}

/// A real capacity or count: 0 means "not reported".
fn real(v: Option<u32>) -> Option<u32> {
    v.filter(|v| *v > 0)
}

/// Full now against new, in percent, rounded. None when either is missing
/// or 0. Over 100 stays as it is: some batteries report more than their
/// rating when new.
pub fn health_percent(design_mwh: Option<u32>, full_mwh: Option<u32>) -> Option<u32> {
    let (design, full) = (real(design_mwh)? as u64, real(full_mwh)? as u64);
    u32::try_from((full * 100 + design / 2) / design).ok()
}

/// Whether the fix is offered for this on-battery screen timeout.
pub fn screen_off(present: bool, on_battery: Option<u32>) -> ScreenOff {
    if !present {
        return ScreenOff::NoBattery;
    }
    match on_battery {
        None => ScreenOff::Unknown,
        Some(s) if s == 0 || s > SCREEN_OFF_TARGET => ScreenOff::Offer,
        Some(_) => ScreenOff::Good,
    }
}

/// The card from what Windows gave. `reading` is Err when the battery
/// couldn't be read at all.
pub fn card(reading: Result<BatteryReading, String>, timeouts: Timeouts) -> BatteryCard {
    let (r, error) = match reading {
        Ok(r) => (r, None),
        // Couldn't read: treat it as a battery whose values are all unknown,
        // so a laptop shows Couldn't verify instead of "no battery".
        Err(e) => (BatteryReading { present: true, ..Default::default() }, Some(e)),
    };
    let present = r.present;
    BatteryCard {
        present,
        design_mwh: real(r.design_mwh).filter(|_| present),
        full_mwh: real(r.full_mwh).filter(|_| present),
        health_percent: health_percent(r.design_mwh, r.full_mwh).filter(|_| present),
        cycles: real(r.cycles).filter(|_| present),
        timeouts,
        screen_off: screen_off(present, timeouts.screen_on_battery),
        error,
    }
}

/// "Never", "45 seconds", "5 minutes", "2 hours", "1 hour 30 minutes".
pub fn timeout_text(seconds: u32) -> String {
    fn unit(n: u32, one: &str) -> String {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{n} {one}s")
        }
    }
    if seconds == 0 {
        return "Never".into();
    }
    if !seconds.is_multiple_of(60) {
        return unit(seconds, "second");
    }
    let minutes = seconds / 60;
    match (minutes / 60, minutes % 60) {
        (0, m) => unit(m, "minute"),
        (h, 0) => unit(h, "hour"),
        (h, m) => format!("{} {}", unit(h, "hour"), unit(m, "minute")),
    }
}

/// The Check my PC row, only on a PC with a battery whose plan answered.
/// It costs no points: it saves battery, it doesn't change fps.
pub fn row(has_battery: bool, on_battery: Option<u32>) -> Option<Check> {
    let now = on_battery?;
    match screen_off(has_battery, Some(now)) {
        ScreenOff::Offer => Some(
            Check::new(
                AREA,
                Status::Info,
                if now == 0 {
                    "The screen never turns off on its own on battery".to_string()
                } else {
                    format!("The screen turns off after {} on battery", timeout_text(now))
                },
                0,
                "A lit screen is one of the biggest drains on a laptop battery. Turning it off after 5 minutes of no use on battery makes a charge last longer. Plugged in and sleep stay as they are (fix available, optional).",
            )
            .from_source(SOURCE),
        ),
        ScreenOff::Good => Some(
            Check::new(AREA, Status::Good, format!("Turns off after {} on battery", timeout_text(now)), 0, "").from_source(SOURCE),
        ),
        ScreenOff::Unknown | ScreenOff::NoBattery => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(design: Option<u32>, full: Option<u32>, cycles: Option<u32>) -> BatteryReading {
        BatteryReading { present: true, design_mwh: design, full_mwh: full, cycles }
    }

    // 1a: Design 50000, Full 40000, Cycles 120.
    #[test]
    fn health_is_full_against_new_with_cycles() {
        let c = card(Ok(reading(Some(50_000), Some(40_000), Some(120))), Timeouts::default());
        assert_eq!(c.design_mwh, Some(50_000));
        assert_eq!(c.full_mwh, Some(40_000));
        assert_eq!(c.health_percent, Some(80));
        assert_eq!(c.cycles, Some(120));
        assert!(c.present && c.error.is_none());
    }

    // 1b: missing or 0 cycles still shows the percent.
    #[test]
    fn missing_or_zero_cycles_still_show_health() {
        for cycles in [None, Some(0)] {
            let c = card(Ok(reading(Some(50_000), Some(40_000), cycles)), Timeouts::default());
            assert_eq!(c.health_percent, Some(80));
            assert_eq!(c.cycles, None, "{cycles:?} is Couldn't verify");
        }
    }

    // 1c: missing or 0 capacity, or a read error: Couldn't verify, no divide by zero.
    #[test]
    fn missing_or_zero_capacity_is_couldnt_verify() {
        for (design, full) in [(None, Some(40_000)), (Some(0), Some(40_000)), (Some(50_000), None), (Some(50_000), Some(0)), (Some(0), Some(0))] {
            assert_eq!(health_percent(design, full), None, "{design:?} {full:?}");
            let c = card(Ok(reading(design, full, Some(5))), Timeouts::default());
            assert_eq!(c.health_percent, None);
        }
        let c = card(Err("Windows didn't answer".into()), Timeouts::default());
        assert!(c.present, "a read error is Couldn't verify, not 'no battery'");
        assert_eq!((c.design_mwh, c.full_mwh, c.health_percent, c.cycles), (None, None, None, None));
        assert_eq!(c.error.as_deref(), Some("Windows didn't answer"));
    }

    #[test]
    fn over_100_percent_shows_as_it_is() {
        assert_eq!(health_percent(Some(50_000), Some(52_000)), Some(104));
        assert_eq!(health_percent(Some(71_031), Some(71_031)), Some(100));
        assert_eq!(health_percent(Some(3), Some(2)), Some(67), "rounded");
        assert_eq!(health_percent(Some(1), Some(u32::MAX)), None, "a nonsense value is dropped, never an overflow");
    }

    #[test]
    fn a_desktop_shows_no_battery_not_errors() {
        let c = card(Ok(BatteryReading { present: false, full_mwh: Some(1), ..Default::default() }), Timeouts::default());
        assert!(!c.present);
        assert_eq!(c.health_percent, None);
        assert_eq!(c.full_mwh, None);
        assert_eq!(c.screen_off, ScreenOff::NoBattery);
        assert!(row(false, Some(0)).is_none(), "no screen-off row on a desktop");
    }

    // 2a: all four read, 0 shows as Never.
    #[test]
    fn four_timeouts_with_zero_as_never() {
        let t = Timeouts { screen_on_battery: Some(0), screen_plugged_in: Some(600), sleep_on_battery: Some(900), sleep_plugged_in: Some(0) };
        let c = card(Ok(reading(Some(1), Some(1), None)), t);
        assert_eq!(c.timeouts, t);
        assert_eq!(timeout_text(0), "Never");
        assert_eq!(timeout_text(600), "10 minutes");
        assert_eq!(timeout_text(60), "1 minute");
        assert_eq!(timeout_text(7200), "2 hours");
        assert_eq!(timeout_text(3600), "1 hour");
        assert_eq!(timeout_text(5400), "1 hour 30 minutes");
        assert_eq!(timeout_text(45), "45 seconds");
    }

    // 2b: offered only when more than 300 or 0; 180 and 300 are good.
    #[test]
    fn screen_off_offered_only_over_five_minutes_or_never() {
        assert_eq!(screen_off(true, Some(0)), ScreenOff::Offer);
        assert_eq!(screen_off(true, Some(301)), ScreenOff::Offer);
        assert_eq!(screen_off(true, Some(900)), ScreenOff::Offer);
        assert_eq!(screen_off(true, Some(300)), ScreenOff::Good);
        assert_eq!(screen_off(true, Some(180)), ScreenOff::Good);
        assert_eq!(screen_off(true, None), ScreenOff::Unknown);
        assert_eq!(screen_off(false, Some(900)), ScreenOff::NoBattery);

        let offer = row(true, Some(900)).expect("a row");
        assert_eq!((offer.status, offer.penalty), (Status::Info, 0));
        assert!(offer.detail.contains("15 minutes") && offer.tip.as_deref().is_some_and(|t| t.contains("fix available")));
        assert!(row(true, Some(0)).is_some_and(|c| c.detail.contains("never")));
        for good in [180, 300] {
            let c = row(true, Some(good)).expect("a row");
            assert_eq!(c.status, Status::Good);
            assert!(c.tip.is_none(), "no fix offered at {good}");
        }
        assert!(row(true, None).is_none());
    }
}
