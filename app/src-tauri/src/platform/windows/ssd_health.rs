//! SSD health: heat, wear and uncorrected errors, from the same disk
//! health counters PowerShell's Get-StorageReliabilityCounter reads
//! (MSFT_StorageReliabilityCounter, in Windows' own Storage WMI). No
//! driver and no vendor tool: only what the drive already tells Windows.
//! Only reads. Windows shares these counters only with administrator
//! rights. What the numbers mean is decided in core/src/ssd_health.rs.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use frameforge_core::ssd_health::{self, SsdHealth, SsdReading};
use serde::Deserialize;

use super::wmi_reads::{self, flex_text, flex_u64};

const STORAGE: &str = "ROOT\\Microsoft\\Windows\\Storage";
/// MSFT_PhysicalDisk: 4 = SSD. BusType 17 = NVMe (always flash).
const MEDIA_SSD: u64 = 4;
const BUS_NVME: u64 = 17;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Disk {
    #[serde(default, deserialize_with = "flex_text")]
    device_id: Option<String>,
    #[serde(default, deserialize_with = "flex_text")]
    friendly_name: Option<String>,
    #[serde(default, deserialize_with = "flex_u64")]
    media_type: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    bus_type: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Counter {
    #[serde(default, deserialize_with = "flex_text")]
    device_id: Option<String>,
    #[serde(default, deserialize_with = "flex_u64")]
    temperature: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    wear: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    read_errors_uncorrected: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    write_errors_uncorrected: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Partition {
    #[serde(default, deserialize_with = "flex_u64")]
    disk_number: Option<u64>,
    /// A single letter, which WMI may hand over as a character code (67 = C).
    #[serde(default, deserialize_with = "flex_text")]
    drive_letter: Option<String>,
}

/// The letter as "C:", from text ("C") or a character code ("67").
fn letter(text: &str) -> Option<String> {
    let t = text.trim();
    let c = match t.parse::<u32>() {
        Ok(code) => char::from_u32(code)?,
        Err(_) => t.chars().next()?,
    };
    c.is_ascii_alphabetic().then(|| format!("{}:", c.to_ascii_uppercase()))
}

/// Every SSD's readings. Err when Windows won't share them (no
/// administrator rights, or the Storage WMI isn't there). An empty list
/// when the PC has no SSD.
pub fn read(admin: bool) -> Result<Vec<SsdReading>, String> {
    if !admin {
        return Err("Windows only shares disk health with administrator rights".into());
    }
    let conn = wmi_reads::connect(Some(STORAGE))?;
    let disks: Vec<Disk> = wmi_reads::query(&conn, "SELECT DeviceId, FriendlyName, MediaType, BusType FROM MSFT_PhysicalDisk")?;
    let ssds: Vec<&Disk> = disks
        .iter()
        .filter(|d| d.media_type == Some(MEDIA_SSD) || d.bus_type == Some(BUS_NVME))
        .collect();
    if ssds.is_empty() {
        return Ok(Vec::new());
    }
    let counters: Vec<Counter> = wmi_reads::query(
        &conn,
        "SELECT DeviceId, Temperature, Wear, ReadErrorsUncorrected, WriteErrorsUncorrected FROM MSFT_StorageReliabilityCounter",
    )
    .map_err(|_| "Windows didn't share the disk health counters".to_string())?;
    let parts: Vec<Partition> = wmi_reads::query(&conn, "SELECT DiskNumber, DriveLetter FROM MSFT_Partition").unwrap_or_default();
    Ok(ssds
        .into_iter()
        .map(|d| {
            let id = d.device_id.clone().unwrap_or_default();
            let c = counters.iter().find(|c| c.device_id.as_deref() == Some(id.as_str()));
            let mut drives: Vec<String> = parts
                .iter()
                .filter(|p| p.disk_number.map(|n| n.to_string()).as_deref() == Some(id.as_str()))
                .filter_map(|p| p.drive_letter.as_deref().and_then(letter))
                .collect();
            drives.sort();
            drives.dedup();
            SsdReading {
                name: d.friendly_name.clone().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| format!("Disk {id}")),
                drives,
                nvme: d.bus_type == Some(BUS_NVME),
                temperature: c.and_then(|c| c.temperature).and_then(|t| u32::try_from(t).ok()),
                wear: c.and_then(|c| c.wear).and_then(|w| u32::try_from(w).ok()),
                read_errors_uncorrected: c.and_then(|c| c.read_errors_uncorrected),
                write_errors_uncorrected: c.and_then(|c| c.write_errors_uncorrected),
            }
        })
        .collect())
}

/// The Storage Map's and System Status' health badges. Read again at most
/// once a minute: WMI takes a moment and the counters change slowly.
type Reading = Result<Vec<SsdHealth>, String>;
static CACHE: Mutex<Option<(Instant, Reading)>> = Mutex::new(None);
const EVERY: Duration = Duration::from_secs(60);

pub fn health() -> Result<Vec<SsdHealth>, String> {
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, r)) = cache.as_ref() {
        if at.elapsed() < EVERY {
            return r.clone();
        }
    }
    let r = read(super::scan::is_admin()).map(|list| list.iter().map(ssd_health::judge).collect::<Vec<_>>());
    *cache = Some((Instant::now(), r.clone()));
    r
}
