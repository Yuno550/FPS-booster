//! Hardware facts from WMI, the same place the script's Get-CimInstance
//! reads them. The `wmi` crate turns each row into a Rust struct.
//!
//! WMI quirk: big numbers (uint64, like RAM size) come back as TEXT, and
//! small ones as numbers. The `flex_*` helpers accept either, so one odd
//! value can't break the whole scan.

use std::fmt;

use frameforge_core::model::{DeviceGuardReading, DiskReading, GpuReading, MediaType, NetworkKind, ProcessSample, RamReading, RamStick, TpmReading};
use frameforge_core::link::EthernetReading;
use frameforge_core::parse;
use serde::de::{self, Deserializer, Visitor};
use serde::Deserialize;
use wmi::{COMLibrary, WMIConnection};

/// Opens a WMI connection. COM is Windows' old plug-in system that WMI runs
/// on; it has to be started on each thread before use.
pub fn connect(namespace: Option<&str>) -> Result<WMIConnection, String> {
    let com = COMLibrary::new().map_err(|e| format!("WMI isn't available: {e}"))?;
    let conn = match namespace {
        Some(ns) => WMIConnection::with_namespace_path(ns, com),
        None => WMIConnection::new(com),
    };
    conn.map_err(|e| format!("WMI isn't available: {e}"))
}

// --- the "accept text or number" helpers -------------------------------------

struct FlexU64;

impl<'de> Visitor<'de> for FlexU64 {
    type Value = Option<u64>;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("a number, or a number written as text")
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(Some(v))
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
        Ok(u64::try_from(v).ok())
    }
    fn visit_f64<E: de::Error>(self, v: f64) -> Result<Self::Value, E> {
        Ok((v >= 0.0).then_some(v as u64))
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(v.trim().parse().ok())
    }
    fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }
    fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }
    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        d.deserialize_any(FlexU64)
    }
}

pub(super) fn flex_u64<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    d.deserialize_any(FlexU64)
}

struct FlexText;

impl<'de> Visitor<'de> for FlexText {
    type Value = Option<String>;
    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("text or a number")
    }
    fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
        Ok(Some(v.to_string()))
    }
    fn visit_u64<E: de::Error>(self, v: u64) -> Result<Self::Value, E> {
        Ok(Some(v.to_string()))
    }
    fn visit_i64<E: de::Error>(self, v: i64) -> Result<Self::Value, E> {
        Ok(Some(v.to_string()))
    }
    fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }
    fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
        Ok(None)
    }
    fn visit_some<D: Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        d.deserialize_any(FlexText)
    }
}

pub(super) fn flex_text<'de, D: Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    d.deserialize_any(FlexText)
}

// --- the rows we ask for -----------------------------------------------------
// Field names must match WMI's property names, so serde renames them.

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Battery {
    #[serde(default, deserialize_with = "flex_text")]
    #[allow(dead_code)] // we only count the rows
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct VideoController {
    #[serde(default, deserialize_with = "flex_text")]
    name: Option<String>,
    #[serde(default, deserialize_with = "flex_text")]
    driver_version: Option<String>,
    #[serde(default, deserialize_with = "flex_text")]
    driver_date: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PhysicalMemory {
    #[serde(default, deserialize_with = "flex_u64")]
    capacity: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    speed: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    configured_clock_speed: Option<u64>,
    #[serde(default, rename = "SMBIOSMemoryType", deserialize_with = "flex_u64")]
    smbios_memory_type: Option<u64>,
    #[serde(default, deserialize_with = "flex_text")]
    device_locator: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Enclosure {
    #[serde(default)]
    chassis_types: Option<Vec<u32>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct ComputerSystem {
    #[serde(default, deserialize_with = "flex_u64")]
    total_physical_memory: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Processor {
    #[serde(default, deserialize_with = "flex_text")]
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct LogicalDisk {
    #[serde(default, deserialize_with = "flex_u64")]
    free_space: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    size: Option<u64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Process {
    #[serde(default, deserialize_with = "flex_u64")]
    process_id: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    parent_process_id: Option<u64>,
    #[serde(default, deserialize_with = "flex_text")]
    name: Option<String>,
    /// CPU time in 100-nanosecond steps.
    #[serde(default, deserialize_with = "flex_u64")]
    kernel_mode_time: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    user_mode_time: Option<u64>,
    #[serde(default, deserialize_with = "flex_u64")]
    working_set_size: Option<u64>,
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

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PhysicalDisk {
    #[serde(default, deserialize_with = "flex_text")]
    device_id: Option<String>,
    /// 3 = HDD, 4 = SSD.
    #[serde(default, deserialize_with = "flex_u64")]
    media_type: Option<u64>,
    /// How the drive is connected. 17 = NVMe, 0 = Windows doesn't know.
    #[serde(default, deserialize_with = "flex_u64")]
    bus_type: Option<u64>,
}

/// MSFT_PhysicalDisk's BusType for NVMe.
const BUS_NVME: u64 = 17;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DeviceGuard {
    /// 0 = off, 1 = on but not running, 2 = running.
    #[serde(default, deserialize_with = "flex_u64")]
    virtualization_based_security_status: Option<u64>,
    /// 2 = Memory Integrity (HVCI) is running.
    #[serde(default)]
    security_services_running: Option<Vec<u32>>,
    /// 3 = DMA protection (IOMMU) is available.
    #[serde(default)]
    available_security_properties: Option<Vec<u32>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct QuickFix {
    #[serde(default, rename = "HotFixID", deserialize_with = "flex_text")]
    hot_fix_id: Option<String>,
    #[serde(default, deserialize_with = "flex_text")]
    installed_on: Option<String>,
}

#[derive(Deserialize)]
struct Tpm {
    /// Like "2.0, 0, 1.59".
    #[serde(default, rename = "SpecVersion", deserialize_with = "flex_text")]
    spec_version: Option<String>,
    #[serde(default, rename = "IsEnabled_InitialValue")]
    enabled: Option<bool>,
    #[serde(default, rename = "IsActivated_InitialValue")]
    activated: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct NetAdapter {
    /// 14 = Ethernet (802.3), 9 = Wi-Fi (802.11).
    #[serde(default, deserialize_with = "flex_u64")]
    ndis_physical_medium: Option<u64>,
    /// 1 = connected.
    #[serde(default, deserialize_with = "flex_u64")]
    media_connect_state: Option<u64>,
    /// "Virtual" is a reserved word in Rust, hence the rename.
    #[serde(default, rename = "Virtual")]
    virtual_: Option<bool>,
    /// Link speed in bits per second.
    #[serde(default, deserialize_with = "flex_u64")]
    speed: Option<u64>,
    #[serde(default)]
    full_duplex: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OptionalFeature {
    /// 1 = enabled, 2 = disabled, 3 = absent.
    #[serde(default, deserialize_with = "flex_u64")]
    install_state: Option<u64>,
}

/// One row of root\wmi MSPower_DeviceEnable: a device's "Allow the
/// computer to turn off this device to save power" box.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct DeviceEnable {
    #[serde(default, deserialize_with = "flex_text")]
    instance_name: Option<String>,
    #[serde(default)]
    enable: Option<bool>,
}

pub(super) fn query<T: serde::de::DeserializeOwned>(conn: &WMIConnection, wql: &str) -> Result<Vec<T>, String> {
    conn.raw_query(wql).map_err(|e| e.to_string())
}

// --- the readings ------------------------------------------------------------

pub fn has_battery(conn: &WMIConnection) -> bool {
    query::<Battery>(conn, "SELECT Name FROM Win32_Battery")
        .map(|rows| !rows.is_empty())
        .unwrap_or(false)
}

/// SMBIOS case types, like 3 (desktop) or 10 (notebook). Empty if unknown.
pub fn chassis_types(conn: &WMIConnection) -> Vec<u32> {
    query::<Enclosure>(conn, "SELECT ChassisTypes FROM Win32_SystemEnclosure")
        .map(|rows| rows.into_iter().flat_map(|e| e.chassis_types.unwrap_or_default()).collect())
        .unwrap_or_default()
}

pub fn gpus(conn: &WMIConnection) -> Result<Vec<GpuReading>, String> {
    let rows: Vec<VideoController> = query(conn, "SELECT Name, DriverVersion, DriverDate FROM Win32_VideoController")?;
    Ok(rows
        .into_iter()
        .map(|g| GpuReading {
            name: g.name.unwrap_or_else(|| "Unknown graphics".into()).trim().to_string(),
            driver_version: g.driver_version.unwrap_or_default(),
            driver_date: g.driver_date.as_deref().and_then(parse::parse_cim_date),
        })
        .collect())
}

pub fn ram(conn: &WMIConnection) -> Result<RamReading, String> {
    let rows: Vec<PhysicalMemory> = query(
        conn,
        "SELECT Capacity, Speed, ConfiguredClockSpeed, SMBIOSMemoryType, DeviceLocator FROM Win32_PhysicalMemory",
    )?;
    let sticks = rows
        .into_iter()
        .map(|m| RamStick {
            capacity_bytes: m.capacity.unwrap_or(0),
            speed: m.speed.map(|v| v as u32),
            configured: m.configured_clock_speed.map(|v| v as u32),
            smbios_type: m.smbios_memory_type.unwrap_or(0) as u32,
            slot: m.device_locator.unwrap_or_default().trim().chars().take(40).collect(),
        })
        .collect();
    let total = query::<ComputerSystem>(conn, "SELECT TotalPhysicalMemory FROM Win32_ComputerSystem")
        .ok()
        .and_then(|rows| rows.into_iter().next())
        .and_then(|c| c.total_physical_memory)
        .unwrap_or(0);
    Ok(RamReading {
        sticks,
        total_bytes_fallback: total,
    })
}

pub fn cpu_name(conn: &WMIConnection) -> String {
    query::<Processor>(conn, "SELECT Name FROM Win32_Processor")
        .ok()
        .and_then(|rows| rows.into_iter().next())
        .and_then(|p| p.name)
        .map(|n| n.trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".into())
}

/// Free space on the Windows drive, like "C:".
pub fn disk(conn: &WMIConnection, drive: &str) -> Result<DiskReading, String> {
    // The drive comes from the SystemDrive setting, but we still only allow
    // a plain "X:" so nothing odd can end up inside the query.
    let ok = drive.len() == 2 && drive.as_bytes()[0].is_ascii_alphabetic() && drive.ends_with(':');
    if !ok {
        return Err(format!("unexpected system drive {drive}"));
    }
    let rows: Vec<LogicalDisk> = query(
        conn,
        &format!("SELECT FreeSpace, Size FROM Win32_LogicalDisk WHERE DeviceID='{drive}'"),
    )?;
    let d = rows.into_iter().next().ok_or("drive not found")?;
    Ok(DiskReading {
        drive: drive.into(),
        free_bytes: d.free_space.unwrap_or(0),
        size_bytes: d.size.unwrap_or(0),
    })
}

/// HDD or SSD. A bonus check, so any problem just gives Unknown.
pub fn drive_media(drive: &str) -> MediaType {
    drive_kind(drive).0
}

/// HDD or SSD, and whether the drive is connected over NVMe (None when
/// Windows didn't say). Read only. A bonus check, so any problem just gives
/// Unknown and None.
pub fn drive_kind(drive: &str) -> (MediaType, Option<bool>) {
    let Ok(conn) = connect(Some("ROOT\\Microsoft\\Windows\\Storage")) else {
        return (MediaType::Unknown, None);
    };
    let letter = drive.chars().next().unwrap_or('C').to_ascii_uppercase();
    let parts: Vec<Partition> = query(&conn, "SELECT DiskNumber, DriveLetter FROM MSFT_Partition").unwrap_or_default();
    let matches_letter = |text: &str| text.eq_ignore_ascii_case(&letter.to_string()) || text.parse::<u32>().ok() == Some(letter as u32);
    let Some(disk_number) = parts
        .iter()
        .find(|p| p.drive_letter.as_deref().is_some_and(matches_letter))
        .and_then(|p| p.disk_number)
    else {
        return (MediaType::Unknown, None);
    };
    let disks: Vec<PhysicalDisk> = query(&conn, "SELECT DeviceId, MediaType, BusType FROM MSFT_PhysicalDisk").unwrap_or_default();
    let Some(disk) = disks.iter().find(|d| d.device_id.as_deref() == Some(&disk_number.to_string())) else {
        return (MediaType::Unknown, None);
    };
    let media = match disk.media_type {
        Some(3) => MediaType::Hdd,
        Some(4) => MediaType::Ssd,
        _ => MediaType::Unknown,
    };
    // 0 means Windows doesn't know the bus, so we don't say either way.
    let nvme = disk.bus_type.filter(|b| *b != 0).map(|b| b == BUS_NVME);
    (media, nvme)
}

/// The programs TweakHawk itself starts: its WebView2 window and the Windows
/// tools the scan and fixes run (and the console host Windows gives them).
const OWN_CHILDREN: [&str; 5] = ["msedgewebview2.exe", "powershell.exe", "powercfg.exe", "fsutil.exe", "conhost.exe"];

/// TweakHawk's own id, then every process on `OWN_CHILDREN` started from it
/// at any depth, like core's footprint::family. Only those names count: a
/// process id can be reused, so a stranger whose old parent had TweakHawk's
/// id must not be hidden from the background list.
fn own_family(me: u64, rows: &[&Process]) -> Vec<u64> {
    let max = frameforge_core::footprint::MAX_FAMILY;
    let mut out = vec![me];
    let mut i = 0;
    while i < out.len() && out.len() < max {
        let parent = out[i];
        for p in rows {
            let (Some(pid), Some(ppid)) = (p.process_id, p.parent_process_id) else { continue };
            let name = p.name.as_deref().unwrap_or("");
            if ppid == parent
                && pid != parent
                && pid != 0
                && !out.contains(&pid)
                && OWN_CHILDREN.iter().any(|n| name.eq_ignore_ascii_case(n))
                && out.len() < max
            {
                out.push(pid);
            }
        }
        i += 1;
    }
    out
}

/// CPU use per program, measured over 2 seconds like the script, plus RAM.
/// TweakHawk and the programs it started itself are left out: they're not
/// background noise to close.
pub fn processes(conn: &WMIConnection, cores: u32) -> Result<Vec<ProcessSample>, String> {
    let wql = "SELECT ProcessId, ParentProcessId, Name, KernelModeTime, UserModeTime, WorkingSetSize FROM Win32_Process";
    let first: Vec<Process> = query(conn, wql)?;
    let started = std::time::Instant::now();
    std::thread::sleep(std::time::Duration::from_secs(2));
    let second: Vec<Process> = query(conn, wql)?;
    // The second query can take a while on a busy PC, so divide by the time
    // that really passed between the two readings, not a flat 2 seconds.
    let secs = started.elapsed().as_secs_f64().max(2.0);

    let me = std::process::id() as u64;
    // From both readings, so a tool that ended in between still links its own children.
    let own = own_family(me, &first.iter().chain(second.iter()).collect::<Vec<_>>());
    let busy = |p: &Process| p.kernel_mode_time.unwrap_or(0) + p.user_mode_time.unwrap_or(0);
    // Each second is 10,000,000 steps of 100 ns, on every core.
    let window = secs * 10_000_000.0 * cores.max(1) as f64;
    Ok(second
        .iter()
        .filter(|p| p.process_id.is_some_and(|id| id != 0 && !own.contains(&id)))
        .map(|p| {
            let before = first.iter().find(|f| f.process_id == p.process_id).map(busy);
            let cpu = before.map(|b| busy(p).saturating_sub(b) as f64 / window * 100.0).unwrap_or(0.0);
            ProcessSample {
                name: p.name.clone().unwrap_or_default(),
                cpu,
                ram_mb: p.working_set_size.unwrap_or(0) as f64 / 1_048_576.0,
            }
        })
        .collect())
}

/// Cable or Wi-Fi. A bonus check, so any problem just gives Unknown.
/// When both are connected, Windows prefers the cable, so we say Wired.
/// For a cable, also its speed and duplex, as the adapter reports them.
pub fn network() -> (NetworkKind, Option<EthernetReading>) {
    let Ok(conn) = connect(Some("ROOT\\StandardCimv2")) else {
        return (NetworkKind::Unknown, None);
    };
    let rows: Vec<NetAdapter> =
        query(&conn, "SELECT NdisPhysicalMedium, MediaConnectState, Virtual, Speed, FullDuplex FROM MSFT_NetAdapter").unwrap_or_default();
    let up = |medium: u64| {
        rows.iter().find(|a| {
            a.media_connect_state == Some(1) && a.ndis_physical_medium == Some(medium) && a.virtual_ != Some(true)
        })
    };
    if let Some(cable) = up(14) {
        (NetworkKind::Wired, Some(EthernetReading { speed_bps: cable.speed, full_duplex: cable.full_duplex }))
    } else if up(9).is_some() {
        (NetworkKind::WiFi, None)
    } else {
        (NetworkKind::Unknown, None)
    }
}

/// Virtualization-based security and Memory Integrity, as Windows Security
/// reports them. Read only. None when the class can't be read (Windows 10
/// Home before 1903, or WMI trouble): the scan then uses the registry.
pub fn device_guard() -> Option<DeviceGuardReading> {
    let conn = connect(Some("ROOT\\Microsoft\\Windows\\DeviceGuard")).ok()?;
    let rows: Vec<DeviceGuard> =
        query(&conn, "SELECT VirtualizationBasedSecurityStatus, SecurityServicesRunning, AvailableSecurityProperties FROM Win32_DeviceGuard").ok()?;
    let row = rows.into_iter().next()?;
    Some(DeviceGuardReading {
        vbs_running: row.virtualization_based_security_status == Some(2),
        hvci_running: row.security_services_running.unwrap_or_default().contains(&2),
        // An empty list says nothing either way.
        dma_protection: row.available_security_properties.filter(|v| !v.is_empty()).map(|v| v.contains(&3)),
    })
}

/// Windows' installed updates list (what Get-HotFix shows). Read only.
/// Errors give an empty list: the update id is only a bonus on a test.
pub fn hotfixes() -> Vec<frameforge_core::winver::HotFix> {
    let Ok(conn) = connect(None) else { return Vec::new() };
    let rows: Vec<QuickFix> = query(&conn, "SELECT HotFixID, InstalledOn FROM Win32_QuickFixEngineering").unwrap_or_default();
    rows.into_iter()
        .filter_map(|r| Some(frameforge_core::winver::HotFix { id: r.hot_fix_id?, installed_on: r.installed_on }))
        .collect()
}

/// The TPM, as Windows Security reports it. Read only. Windows lets only
/// admins read Win32_Tpm, so without admin (or on any WMI trouble) this is
/// None, shown as "Couldn't verify". An empty list means no TPM only when
/// read as admin.
pub fn tpm(admin: bool) -> Option<TpmReading> {
    let conn = connect(Some("ROOT\\CIMV2\\Security\\MicrosoftTpm")).ok()?;
    let rows: Vec<Tpm> = query(&conn, "SELECT SpecVersion, IsEnabled_InitialValue, IsActivated_InitialValue FROM Win32_Tpm").ok()?;
    match rows.into_iter().next() {
        None => admin.then_some(TpmReading::default()),
        Some(t) => Some(TpmReading {
            present: true,
            major: t.spec_version.as_deref().and_then(frameforge_core::anticheat::tpm_major),
            enabled: t.enabled,
            activated: t.activated,
        }),
    }
}

/// Recall's optional Windows feature, InstallState: 1 = enabled, 2 =
/// disabled, 3 = absent. Ok(None) = Windows has no such feature here. Read
/// only; TweakHawk never turns features on or off.
pub fn recall_feature(conn: &WMIConnection) -> Result<Option<u32>, String> {
    let rows: Vec<OptionalFeature> = query(conn, "SELECT InstallState FROM Win32_OptionalFeature WHERE Name='Recall'")?;
    Ok(rows.into_iter().next().and_then(|r| r.install_state).and_then(|v| u32::try_from(v).ok()))
}

/// Device Manager's "Allow the computer to turn off this device to save
/// power" box for every device that has one (root\wmi MSPower_DeviceEnable).
/// Read only: the USB hub fix changes it with its own read-back.
pub fn device_power_rows() -> Result<Vec<frameforge_core::usb::PowerRow>, String> {
    let conn = connect(Some("ROOT\\WMI"))?;
    let rows: Vec<DeviceEnable> = query(&conn, "SELECT InstanceName, Enable FROM MSPower_DeviceEnable")?;
    Ok(rows
        .into_iter()
        .filter_map(|r| Some(frameforge_core::usb::PowerRow { instance: r.instance_name?, enable: r.enable }))
        .collect())
}
