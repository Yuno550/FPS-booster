//! The network link itself: how fast the cable connection runs, and how
//! strong the Wi-Fi signal is and which band it's on.
//!
//! None of this is ping. A worn cable that drops to 100 Mbps or half duplex,
//! or a weak Wi-Fi signal that has to resend, shows up as lag spikes and
//! packet loss that no Windows setting fixes. So FrameForge only reads and
//! explains: it changes no adapter setting.
//!
//! The Windows side reads the cable's speed and duplex from MSFT_NetAdapter,
//! and Wi-Fi from wlanapi (the signal of the network you're on, its
//! frequency, and whether the same network name is also seen on 5 GHz).

use crate::model::{Check, NetworkKind, Status};

/// Below this the Wi-Fi signal counts as weak, in dBm. -67 dBm is the level
/// Wi-Fi makers plan for steady voice and video calls.
pub const WEAK_DBM: i32 = -67;
/// A cable connection under this speed counts as slow, in bits per second.
pub const SLOW_BPS: u64 = 1_000_000_000;
pub const WEAK_PENALTY: u32 = 3;
pub const BAND_PENALTY: u32 = 2;
pub const SLOW_PENALTY: u32 = 2;
pub const HALF_DUPLEX_PENALTY: u32 = 3;

/// The cable connection, as Windows reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EthernetReading {
    /// Link speed in bits per second.
    pub speed_bps: Option<u64>,
    /// false = half duplex.
    pub full_duplex: Option<bool>,
}

/// The Wi-Fi network this PC is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WifiReading {
    /// Windows' signal quality, 0 to 100.
    pub quality: Option<u32>,
    /// The signal of the access point it's on, in dBm, from the scan list.
    pub rssi_dbm: Option<i32>,
    /// Its centre frequency, in kHz.
    pub freq_khz: Option<u32>,
    /// The same network name was also seen on 5 GHz or 6 GHz.
    pub also_on_5ghz: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    G24,
    G5,
    G6,
}

impl Band {
    pub fn label(self) -> &'static str {
        match self {
            Band::G24 => "2.4 GHz",
            Band::G5 => "5 GHz",
            Band::G6 => "6 GHz",
        }
    }
}

/// The Wi-Fi band for a centre frequency in kHz.
pub fn band(freq_khz: u32) -> Option<Band> {
    match freq_khz {
        2_400_000..=2_500_000 => Some(Band::G24),
        5_150_000..=5_924_999 => Some(Band::G5),
        5_925_000..=7_125_000 => Some(Band::G6),
        _ => None,
    }
}

/// The signal in dBm: the access point's own reading when there is one,
/// otherwise Windows' quality turned into dBm the way Windows does it
/// (0 = -100 dBm, 100 = -50 dBm).
pub fn dbm(w: &WifiReading) -> Option<i32> {
    if let Some(r) = w.rssi_dbm.filter(|r| (-120..=0).contains(r)) {
        return Some(r);
    }
    w.quality.filter(|q| *q <= 100).map(|q| q as i32 / 2 - 100)
}

/// "1 Gbps", "2.5 Gbps", "100 Mbps".
pub fn speed_text(bps: u64) -> String {
    if bps >= 1_000_000_000 {
        let g = bps as f64 / 1e9;
        if (g - g.round()).abs() < 0.05 {
            format!("{} Gbps", g.round() as u64)
        } else {
            format!("{g:.1} Gbps")
        }
    } else {
        format!("{} Mbps", bps / 1_000_000)
    }
}

/// The rows for Cable speed, Wi-Fi signal and Wi-Fi band. Only for the kind
/// of connection in use, and only from numbers Windows gave.
pub fn checks(network: NetworkKind, ethernet: Option<&EthernetReading>, wifi: Option<&WifiReading>) -> Vec<Check> {
    let mut out = Vec::new();
    match network {
        NetworkKind::Wired => {
            let Some(e) = ethernet else { return out };
            // 0 and the "unknown" maximum are what an adapter with no link reports.
            let speed = e.speed_bps.filter(|s| *s > 0 && *s < u64::MAX);
            let half = e.full_duplex == Some(false);
            let slow = speed.is_some_and(|s| s < SLOW_BPS);
            let mut said = speed.map(speed_text).unwrap_or_default();
            if half {
                said = if said.is_empty() {
                    "half duplex".into()
                } else {
                    format!("{said}, half duplex")
                };
            }
            if said.is_empty() {
                return out;
            }
            if half {
                out.push(Check::new(
                    "Cable speed",
                    Status::Warn,
                    format!("The cable connection runs at {said}"),
                    HALF_DUPLEX_PENALTY,
                    "Half duplex means the PC and router take turns, which adds delay and lost packets. Try another cable and router port. In Device Manager, the adapter's Speed & Duplex should be Auto Negotiation",
                ));
            } else if slow {
                out.push(Check::new(
                    "Cable speed",
                    Status::Warn,
                    format!("The cable connection runs at {said}"),
                    SLOW_PENALTY,
                    "Enough for online play, but game downloads take longer, and most PCs and routers do 1 Gbps. A worn or old cable, or a loose plug, often drops it. Try another cable and router port",
                ));
            } else {
                out.push(Check::new(
                    "Cable speed",
                    Status::Good,
                    format!("The cable connection runs at {said}"),
                    0,
                    "",
                ));
            }
        }
        NetworkKind::WiFi => {
            let Some(w) = wifi else { return out };
            if let Some(d) = dbm(w) {
                if d < WEAK_DBM {
                    out.push(Check::new(
                        "Wi-Fi signal",
                        Status::Warn,
                        format!("Weak ({d} dBm)"),
                        WEAK_PENALTY,
                        "A weak signal has to resend, which shows as lag spikes. Move closer to the router, take things out from between them, or use a cable",
                    ));
                } else {
                    out.push(Check::new("Wi-Fi signal", Status::Good, format!("Strong enough ({d} dBm)"), 0, ""));
                }
            }
            match w.freq_khz.and_then(band) {
                Some(Band::G24) if w.also_on_5ghz => out.push(Check::new(
                    "Wi-Fi band",
                    Status::Warn,
                    "On 2.4 GHz, though your network is also on 5 GHz",
                    BAND_PENALTY,
                    "2.4 GHz is shared with more neighbours and devices, so ping jumps more. Pick the 5 GHz network in Windows, or set the adapter's Preferred Band to 5 GHz in Device Manager",
                )),
                Some(Band::G24) => out.push(Check::new("Wi-Fi band", Status::Info, "On 2.4 GHz. FrameForge didn't see your network on 5 GHz", 0, "")),
                Some(b) => out.push(Check::new("Wi-Fi band", Status::Good, format!("On {}", b.label()), 0, "")),
                None => {}
            }
        }
        NetworkKind::Unknown => {}
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_and_signal() {
        assert_eq!(band(2_437_000), Some(Band::G24));
        assert_eq!(band(5_180_000), Some(Band::G5));
        assert_eq!(band(5_955_000), Some(Band::G6));
        assert_eq!(band(0), None);
        assert_eq!(
            dbm(&WifiReading {
                rssi_dbm: Some(-58),
                quality: Some(10),
                ..Default::default()
            }),
            Some(-58),
            "the access point's own reading wins"
        );
        assert_eq!(
            dbm(&WifiReading {
                quality: Some(60),
                ..Default::default()
            }),
            Some(-70)
        );
        assert_eq!(
            dbm(&WifiReading {
                rssi_dbm: Some(12),
                quality: Some(100),
                ..Default::default()
            }),
            Some(-50),
            "a reading above 0 dBm is bad"
        );
        assert_eq!(
            dbm(&WifiReading {
                quality: Some(140),
                ..Default::default()
            }),
            None
        );
        assert_eq!(speed_text(1_000_000_000), "1 Gbps");
        assert_eq!(speed_text(2_500_000_000), "2.5 Gbps");
        assert_eq!(speed_text(100_000_000), "100 Mbps");
    }

    #[test]
    fn a_slow_or_half_duplex_cable_is_a_warning() {
        let c = checks(
            NetworkKind::Wired,
            Some(&EthernetReading {
                speed_bps: Some(100_000_000),
                full_duplex: Some(true),
            }),
            None,
        );
        assert_eq!(
            (c[0].area.as_str(), c[0].status, c[0].penalty),
            ("Cable speed", Status::Warn, SLOW_PENALTY)
        );
        assert_eq!(c[0].detail, "The cable connection runs at 100 Mbps");
        let c = checks(
            NetworkKind::Wired,
            Some(&EthernetReading {
                speed_bps: Some(1_000_000_000),
                full_duplex: Some(false),
            }),
            None,
        );
        assert_eq!((c[0].status, c[0].penalty), (Status::Warn, HALF_DUPLEX_PENALTY));
        assert!(c[0].detail.ends_with("1 Gbps, half duplex"));
        let c = checks(
            NetworkKind::Wired,
            Some(&EthernetReading {
                speed_bps: Some(2_500_000_000),
                full_duplex: Some(true),
            }),
            None,
        );
        assert_eq!(
            (c[0].status, c[0].detail.as_str()),
            (Status::Good, "The cable connection runs at 2.5 Gbps")
        );
    }

    #[test]
    fn no_numbers_no_rows() {
        assert!(checks(NetworkKind::Wired, None, None).is_empty());
        assert!(checks(
            NetworkKind::Wired,
            Some(&EthernetReading {
                speed_bps: Some(0),
                full_duplex: None
            }),
            None
        )
        .is_empty());
        assert!(checks(
            NetworkKind::Wired,
            Some(&EthernetReading {
                speed_bps: Some(u64::MAX),
                full_duplex: None
            }),
            None
        )
        .is_empty());
        assert!(checks(
            NetworkKind::Unknown,
            Some(&EthernetReading {
                speed_bps: Some(100_000_000),
                full_duplex: Some(false)
            }),
            None
        )
        .is_empty());
        assert!(checks(NetworkKind::WiFi, None, None).is_empty());
        assert!(checks(NetworkKind::WiFi, None, Some(&WifiReading::default())).is_empty());
        // Wi-Fi numbers don't count on a cable, and the other way round.
        let w = WifiReading {
            quality: Some(10),
            freq_khz: Some(2_412_000),
            also_on_5ghz: true,
            ..Default::default()
        };
        assert!(checks(NetworkKind::Wired, None, Some(&w)).is_empty());
    }

    #[test]
    fn weak_wifi_and_the_wrong_band_are_warnings() {
        let w = WifiReading {
            rssi_dbm: Some(-74),
            freq_khz: Some(2_412_000),
            also_on_5ghz: true,
            ..Default::default()
        };
        let c = checks(NetworkKind::WiFi, None, Some(&w));
        assert_eq!(c.len(), 2);
        assert_eq!(
            (c[0].area.as_str(), c[0].status, c[0].detail.as_str()),
            ("Wi-Fi signal", Status::Warn, "Weak (-74 dBm)")
        );
        assert_eq!(
            (c[1].area.as_str(), c[1].status, c[1].penalty),
            ("Wi-Fi band", Status::Warn, BAND_PENALTY)
        );
        let alone = WifiReading { also_on_5ghz: false, ..w };
        assert_eq!(
            checks(NetworkKind::WiFi, None, Some(&alone))[1].status,
            Status::Info,
            "no 5 GHz seen: not judged"
        );
        let good = WifiReading {
            rssi_dbm: Some(-52),
            freq_khz: Some(5_500_000),
            also_on_5ghz: true,
            ..Default::default()
        };
        let c = checks(NetworkKind::WiFi, None, Some(&good));
        assert!(c.iter().all(|x| x.status == Status::Good && x.penalty == 0));
        assert_eq!(c[1].detail, "On 5 GHz");
        let edge = WifiReading {
            rssi_dbm: Some(WEAK_DBM),
            ..Default::default()
        };
        assert_eq!(
            checks(NetworkKind::WiFi, None, Some(&edge))[0].status,
            Status::Good,
            "-67 dBm itself is fine"
        );
    }
}
