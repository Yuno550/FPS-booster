//! Backup and Undo.
//!
//! Before any change, the ORIGINAL value goes into a backup list, and the
//! list is saved to disk before the change happens. If a setting is changed
//! twice (say you run the fixes again next week), the first original is
//! kept, so Undo always goes back to how the PC was before TweakHawk.
//!
//! The file layout matches the PowerShell script's backup.json exactly
//! (same names, same `HKCU:\...` paths). So the script's `-Undo` can undo
//! the app's changes, and the app's Undo can undo the script's.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Windows' numbers for registry value types (from winnt.h).
pub const REG_SZ: u32 = 1;
pub const REG_EXPAND_SZ: u32 = 2;
pub const REG_BINARY: u32 = 3;
pub const REG_DWORD: u32 = 4;
pub const REG_MULTI_SZ: u32 = 7;
pub const REG_QWORD: u32 = 11;

/// A registry value with its type. Windows stores the type next to the data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegData {
    /// 32-bit number. Most on/off settings are this.
    Dword(u32),
    /// 64-bit number.
    Qword(u64),
    Str(String),
    /// Text that may hold %VARIABLES%. Saved as-is, not expanded.
    ExpandStr(String),
    Multi(Vec<String>),
    Binary(Vec<u8>),
}

impl RegData {
    /// Turns the raw bytes Windows hands back into a typed value.
    /// `code` is Windows' own type number (REG_SZ = 1, REG_DWORD = 4...).
    /// Text in the registry is UTF-16: two bytes per character.
    /// Returns None for types TweakHawk never needs.
    pub fn from_raw(code: u32, bytes: &[u8]) -> Option<RegData> {
        let units = |b: &[u8]| -> Vec<u16> { b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect() };
        let utf16 = |b: &[u8]| -> String {
            let mut units = units(b);
            // Only the 0s at the very end close the text. Anything before them
            // is kept, even a 0 in the middle, so Undo puts back exactly what
            // was there. (Readers like `as_text` still stop at the first 0.)
            while units.last() == Some(&0) {
                units.pop();
            }
            String::from_utf16_lossy(&units)
        };
        match code {
            REG_SZ => Some(RegData::Str(utf16(bytes))),
            REG_EXPAND_SZ => Some(RegData::ExpandStr(utf16(bytes))),
            REG_BINARY => Some(RegData::Binary(bytes.to_vec())),
            REG_DWORD => Some(RegData::Dword(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))),
            REG_QWORD => Some(RegData::Qword(u64::from_le_bytes(bytes.get(..8)?.try_into().ok()?))),
            REG_MULTI_SZ => {
                // Several texts, each ending in 0, then one more 0 at the end.
                // An empty text in the middle is real and is kept: only that
                // last 0 (and the last text's own 0) end the list. This is how
                // .NET, and so the script's backup, reads it too.
                let mut units = units(bytes);
                if units.last() == Some(&0) {
                    units.pop(); // the 0 that ends the list
                }
                if units.is_empty() {
                    return Some(RegData::Multi(vec![]));
                }
                if units.last() == Some(&0) {
                    units.pop(); // the last text's own 0
                }
                let list = units.split(|u| *u == 0).map(String::from_utf16_lossy).collect();
                Some(RegData::Multi(list))
            }
            _ => None,
        }
    }

    /// The other way: (Windows type number, bytes) ready to write.
    pub fn to_raw(&self) -> (u32, Vec<u8>) {
        let utf16z = |s: &str| -> Vec<u8> { s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() };
        match self {
            RegData::Dword(v) => (REG_DWORD, v.to_le_bytes().to_vec()),
            RegData::Qword(v) => (REG_QWORD, v.to_le_bytes().to_vec()),
            RegData::Str(s) => (REG_SZ, utf16z(s)),
            RegData::ExpandStr(s) => (REG_EXPAND_SZ, utf16z(s)),
            RegData::Binary(b) => (REG_BINARY, b.clone()),
            RegData::Multi(list) => {
                let mut out: Vec<u8> = list.iter().flat_map(|s| utf16z(s)).collect();
                out.extend_from_slice(&[0, 0]);
                (REG_MULTI_SZ, out)
            }
        }
    }

    /// The number, if this is a DWORD. Most settings we read are.
    pub fn as_u32(&self) -> Option<u32> {
        match self {
            RegData::Dword(v) => Some(*v),
            _ => None,
        }
    }

    /// The text, if this is a string. (MinAnimate is stored as text "0".)
    /// Like Windows itself, it stops at the first 0 character.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            RegData::Str(s) | RegData::ExpandStr(s) => Some(s.split('\0').next().unwrap_or("")),
            _ => None,
        }
    }

    /// The type name PowerShell uses, which is also what the backup file stores.
    pub fn kind_name(&self) -> &'static str {
        match self {
            RegData::Dword(_) => "DWord",
            RegData::Qword(_) => "QWord",
            RegData::Str(_) => "String",
            RegData::ExpandStr(_) => "ExpandString",
            RegData::Multi(_) => "MultiString",
            RegData::Binary(_) => "Binary",
        }
    }

    fn to_backup_value(&self) -> BackupValue {
        match self {
            // PowerShell reads DWORDs as signed numbers, so we do the same:
            // 0xFFFFFFFF is saved as -1. from_backup turns it back.
            RegData::Dword(v) => BackupValue::Number(*v as i32 as i64),
            RegData::Qword(v) => BackupValue::Number(*v as i64),
            RegData::Str(s) | RegData::ExpandStr(s) => BackupValue::Text(s.clone()),
            RegData::Multi(list) => BackupValue::Texts(list.clone()),
            RegData::Binary(bytes) => BackupValue::Numbers(bytes.iter().map(|b| *b as i64).collect()),
        }
    }

    /// Rebuilds a value from the backup file. The `kind` decides how to read it.
    pub fn from_backup(kind: &str, value: &BackupValue) -> Result<RegData, String> {
        let bad = || format!("a {kind} value in the backup file doesn't look right");
        Ok(match (kind, value) {
            // Saved signed (-1) by both tools; unsigned (4294967295) is read
            // too. Anything else doesn't fit in 32 bits, so it's never guessed.
            ("DWord", BackupValue::Number(n)) => match i32::try_from(*n) {
                Ok(signed) => RegData::Dword(signed as u32),
                Err(_) => RegData::Dword(u32::try_from(*n).map_err(|_| bad())?),
            },
            ("QWord", BackupValue::Number(n)) => RegData::Qword(*n as u64),
            ("String", BackupValue::Text(s)) => RegData::Str(s.clone()),
            ("ExpandString", BackupValue::Text(s)) => RegData::ExpandStr(s.clone()),
            ("MultiString", BackupValue::Texts(list)) => RegData::Multi(list.clone()),
            // An empty list can't tell numbers from text, so accept both.
            ("MultiString", BackupValue::Numbers(list)) if list.is_empty() => RegData::Multi(vec![]),
            ("MultiString", BackupValue::Text(s)) => RegData::Multi(vec![s.clone()]),
            ("Binary", BackupValue::Numbers(list)) => {
                let bytes: Result<Vec<u8>, _> = list.iter().map(|n| u8::try_from(*n)).collect();
                RegData::Binary(bytes.map_err(|_| bad())?)
            }
            ("Binary", BackupValue::Number(n)) => RegData::Binary(vec![u8::try_from(*n).map_err(|_| bad())?]),
            _ => return Err(bad()),
        })
    }
}

/// How a value looks inside the JSON file: a number, text, or a list.
/// `untagged` = serde tries each shape in order until one fits.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(untagged))]
pub enum BackupValue {
    Number(i64),
    Text(String),
    Numbers(Vec<i64>),
    Texts(Vec<String>),
}

/// One saved original. Registry entries use path/name/existed/kind/value,
/// the power plan entry uses guid/label.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "PascalCase"))]
pub struct Entry {
    pub id: String,
    /// "Registry" or "PowerPlan".
    #[cfg_attr(feature = "serde", serde(rename = "Type"))]
    pub kind_of_entry: String,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub path: Option<String>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub name: Option<String>,
    /// Did the value exist before? If not, Undo deletes it again.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub existed: Option<bool>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub kind: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub value: Option<BackupValue>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub guid: Option<String>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub label: Option<String>,
    /// PowerSetting entries: the setting's group and the setting itself.
    /// `guid` is the power plan, `value` the plugged-in value before.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub subgroup: Option<String>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub setting: Option<String>,
}

/// The whole backup file.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "PascalCase"))]
pub struct Backup {
    #[cfg_attr(feature = "serde", serde(default))]
    pub tool: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub computer: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub saved: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub entries: Vec<Entry>,
}

/// The programs TweakHawk set to run on the graphics card (Settings >
/// Display > Graphics > High performance), by their full path, from the
/// backup. Windows' own global DirectX entry isn't one.
pub fn gpu_choice_paths(backup: &Backup) -> Vec<String> {
    backup
        .entries
        .iter()
        .filter(|e| e.kind_of_entry == "Registry" && e.path.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(crate::paths::DIRECTX_USER)))
        .filter_map(|e| e.name.clone())
        .filter(|n| !n.eq_ignore_ascii_case(crate::paths::DIRECTX_GLOBAL))
        .collect()
}

/// The programs TweakHawk added compatibility flags to (fullscreen
/// optimizations off, high DPI override), by their full path, from the backup.
pub fn compat_choice_paths(backup: &Backup) -> Vec<String> {
    backup
        .entries
        .iter()
        .filter(|e| e.kind_of_entry == "Registry" && e.path.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(crate::paths::APPCOMPAT_LAYERS)))
        .filter_map(|e| e.name.clone())
        .collect()
}

/// The flags TweakHawk added to one program's compatibility line that are
/// on it now (`now` is the line as Windows has it today). Empty when the
/// backup has no readable entry for it.
pub fn compat_flags_added(backup: &Backup, exe_path: &str, now: Option<&str>) -> Vec<String> {
    match backup.undo_step_for(crate::paths::APPCOMPAT_LAYERS, exe_path) {
        Some(UndoStep::SetRegistry { data: RegData::Str(saved), .. }) => crate::parse::layer_flags_added(now, Some(&saved)),
        Some(UndoStep::DeleteRegistry { .. }) => crate::parse::layer_flags_added(now, None),
        _ => vec![],
    }
}

/// One step Undo will take, worked out from the backup.
#[derive(Debug, Clone, PartialEq)]
pub enum UndoStep {
    PowerPlan {
        id: String,
        guid: String,
        label: String,
    },
    /// Put the old value back.
    SetRegistry {
        id: String,
        path: String,
        name: String,
        data: RegData,
    },
    /// The value didn't exist before TweakHawk, so remove it.
    DeleteRegistry {
        id: String,
        path: String,
        name: String,
    },
    /// Put a power plan setting's value back: plugged in, or on battery
    /// when `on_battery` (a "PowerSettingDc" entry).
    PowerSetting {
        id: String,
        scheme: String,
        subgroup: String,
        setting: String,
        value: u32,
        label: String,
        on_battery: bool,
    },
    /// Turn another company's scheduled task back on. The only thing Undo
    /// ever does to a task: never off, never delete or create.
    EnableTask {
        id: String,
        /// Its Task Scheduler folder, ending in "\".
        path: String,
        name: String,
    },
    /// Turn hibernation back on (`powercfg /hibernate on`). The only thing
    /// Undo ever does to it: never off. Windows keeps the hibernation file's
    /// type and size settings while it's off, so on brings back the same file.
    Hibernate {
        id: String,
    },
    /// The Ultimate Performance plan TweakHawk added: switch to `back_to`
    /// if the copy is the active plan, then delete that copy. Only ever a
    /// plan named Ultimate Performance that isn't Windows' own hidden one.
    DeletePlanCopy {
        id: String,
        guid: String,
        back_to: String,
        back_label: String,
    },
    /// Tick a USB hub's "Allow the computer to turn off this device to save
    /// power" box again (MSPower_DeviceEnable.Enable = true). The only thing
    /// Undo ever does to it: never untick. `instance` is WMI's InstanceName.
    UsbHubPower {
        id: String,
        instance: String,
        label: String,
    },
    /// The entry can't be used (a damaged file). Kept, never guessed at.
    Broken {
        id: String,
        reason: String,
    },
}

impl UndoStep {
    pub fn id(&self) -> &str {
        match self {
            UndoStep::PowerPlan { id, .. }
            | UndoStep::SetRegistry { id, .. }
            | UndoStep::DeleteRegistry { id, .. }
            | UndoStep::PowerSetting { id, .. }
            | UndoStep::EnableTask { id, .. }
            | UndoStep::Hibernate { id }
            | UndoStep::DeletePlanCopy { id, .. }
            | UndoStep::UsbHubPower { id, .. }
            | UndoStep::Broken { id, .. } => id,
        }
    }
}

pub const POWER_ID: &str = "powerplan";

/// The hibernation entry's id. There's only ever one: it says hibernation
/// was on before TweakHawk turned it off.
pub const HIBERNATE_ID: &str = "hibernate";

/// The Ultimate Performance copy's entry id. Only ever one.
pub const PLAN_COPY_ID: &str = "ultimate-copy";

/// Exactly a GUID, like 8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c, lower case.
fn exact_guid(text: &str) -> Option<String> {
    let t = text.trim();
    (t.len() == 36 && crate::parse::find_guid(t).as_deref() == Some(t)).then(|| t.to_lowercase())
}

pub fn registry_id(path: &str, name: &str) -> String {
    format!("reg|{path}|{name}")
}

/// A scheduled task's entry: "task|" and its full name (folder + name).
pub fn task_entry_id(path: &str, name: &str) -> String {
    format!("task|{path}{name}")
}

/// A USB hub's power entry: "usbhub|" and WMI's InstanceName.
pub fn usb_hub_id(instance: &str) -> String {
    format!("usbhub|{instance}")
}

pub fn power_setting_id(scheme: &str, setting: &str) -> String {
    format!("power|{}|{}", scheme.to_lowercase(), setting.to_lowercase())
}

/// A power plan setting's on-battery entry. Its own id and kind, so the
/// plugged-in and on-battery originals of one setting never mix, and an
/// older Undo that only knows "PowerSetting" keeps it instead of writing it
/// to the plugged-in value.
pub fn power_setting_dc_id(scheme: &str, setting: &str) -> String {
    format!("powerdc|{}|{}", scheme.to_lowercase(), setting.to_lowercase())
}

/// The power plan settings Undo may put back, with the highest value each
/// takes. backup.json can be edited by any program you run, so a planted
/// entry can't change any other setting.
const UNDO_POWER_SETTINGS: [(&str, &str, u32); 3] = [
    (crate::paths::USB_SUBGROUP, crate::paths::USB_SELECTIVE_SUSPEND, 1),
    (crate::paths::WIFI_SUBGROUP, crate::paths::WIFI_POWER_SAVING, crate::paths::WIFI_POWER_SAVING_MAX),
    (crate::paths::PCIE_SUBGROUP, crate::paths::PCIE_ASPM, crate::paths::PCIE_ASPM_MAX),
];

/// The on-battery power plan settings Undo may put back. Only "Turn off
/// display after" (seconds, 0 = never), which the screen-off-battery fix
/// changes. Never sleep, never a plugged-in value. The highest value is the
/// same as fps-booster.ps1's (it reads a DWORD as signed).
const UNDO_DC_POWER_SETTINGS: [(&str, &str, u32); 1] = [(crate::paths::VIDEO_SUBGROUP, crate::paths::VIDEO_IDLE, i32::MAX as u32)];

impl Backup {
    pub fn new(computer: &str) -> Backup {
        Backup {
            tool: "FpsBooster".into(),
            computer: computer.into(),
            saved: String::new(),
            entries: vec![],
        }
    }

    /// Registry paths and value names ignore case in Windows, so ids do too:
    /// the same value seen as `C:\Games\a.exe` and `c:\games\A.EXE` keeps
    /// its very first original.
    pub fn has(&self, id: &str) -> bool {
        self.entries.iter().any(|e| e.id.eq_ignore_ascii_case(id))
    }

    /// Remembers a registry value before it changes. `current` is what's
    /// there now (None = the value doesn't exist). Returns true if this is
    /// new, meaning the file must be saved before the change.
    pub fn record_registry(&mut self, path: &str, name: &str, current: Option<&RegData>) -> bool {
        let id = registry_id(path, name);
        if self.has(&id) {
            return false; // keep the very first original
        }
        self.entries.push(Entry {
            id,
            kind_of_entry: "Registry".into(),
            path: Some(path.into()),
            name: Some(name.into()),
            existed: Some(current.is_some()),
            kind: current.map(|d| d.kind_name().to_string()),
            value: current.map(RegData::to_backup_value),
            ..Entry::default()
        });
        true
    }

    /// Remembers the power plan before switching it. Same "first one wins" rule.
    pub fn record_power(&mut self, guid: &str, label: &str) -> bool {
        if self.has(POWER_ID) {
            return false;
        }
        self.entries.push(Entry {
            id: POWER_ID.into(),
            kind_of_entry: "PowerPlan".into(),
            guid: Some(guid.into()),
            label: Some(label.into()),
            ..Entry::default()
        });
        true
    }

    /// Remembers a power plan setting's plugged-in value before it changes.
    pub fn record_power_setting(&mut self, scheme: &str, subgroup: &str, setting: &str, label: &str, value: u32) -> bool {
        let id = power_setting_id(scheme, setting);
        if self.has(&id) {
            return false;
        }
        self.entries.push(Entry {
            id,
            kind_of_entry: "PowerSetting".into(),
            guid: Some(scheme.to_lowercase()),
            subgroup: Some(subgroup.to_lowercase()),
            setting: Some(setting.to_lowercase()),
            label: Some(label.into()),
            kind: Some("DWord".into()),
            value: Some(BackupValue::Number(value as i64)),
            ..Entry::default()
        });
        true
    }

    /// Remembers a power plan setting's on-battery value before it changes,
    /// with the plan's GUID, so Undo puts back that exact value on that plan.
    pub fn record_power_setting_dc(&mut self, scheme: &str, subgroup: &str, setting: &str, label: &str, value: u32) -> bool {
        let id = power_setting_dc_id(scheme, setting);
        if self.has(&id) {
            return false;
        }
        self.entries.push(Entry {
            id,
            kind_of_entry: "PowerSettingDc".into(),
            guid: Some(scheme.to_lowercase()),
            subgroup: Some(subgroup.to_lowercase()),
            setting: Some(setting.to_lowercase()),
            label: Some(label.into()),
            kind: Some("DWord".into()),
            value: Some(BackupValue::Number(value as i64)),
            ..Entry::default()
        });
        true
    }

    /// Remembers that another company's scheduled task was on, before
    /// turning it off. Only a task TweakHawk may turn back on is recorded.
    /// Returns true if this is new, meaning the file must be saved first.
    pub fn record_task(&mut self, path: &str, name: &str) -> bool {
        let id = task_entry_id(path, name);
        if self.has(&id) {
            return false;
        }
        self.entries.push(Entry {
            id,
            kind_of_entry: "ScheduledTask".into(),
            path: Some(path.into()),
            name: Some(name.into()),
            existed: Some(true),
            kind: Some("Enabled".into()),
            value: Some(BackupValue::Number(1)),
            ..Entry::default()
        });
        true
    }

    /// Remembers that hibernation was on, before turning it off. Returns true
    /// if this is new, meaning the file must be saved first.
    pub fn record_hibernate(&mut self) -> bool {
        if self.has(HIBERNATE_ID) {
            return false;
        }
        self.entries.push(Entry {
            id: HIBERNATE_ID.into(),
            kind_of_entry: "Hibernation".into(),
            existed: Some(true),
            kind: Some("On".into()),
            value: Some(BackupValue::Number(1)),
            label: Some("Hibernation".into()),
            ..Entry::default()
        });
        true
    }

    /// Remembers that a USB hub's "Allow the computer to turn off this
    /// device" box was ticked, before unticking it. `label` is the hub's name.
    /// Returns true if this is new, meaning the file must be saved first.
    /// Refuses (false, nothing added) a name that isn't a USB hub's shape.
    pub fn record_usb_hub(&mut self, instance: &str, label: &str) -> bool {
        let id = usb_hub_id(instance);
        if !crate::usb::hub_instance_ok(instance) || self.entries.iter().any(|e| e.id.eq_ignore_ascii_case(&id)) {
            return false;
        }
        self.entries.push(Entry {
            id,
            kind_of_entry: "UsbHubPower".into(),
            path: Some(instance.to_string()),
            existed: Some(true),
            kind: Some("Enable".into()),
            value: Some(BackupValue::Number(1)),
            label: Some(label.to_string()),
            ..Entry::default()
        });
        true
    }

    /// Remembers the Ultimate Performance copy TweakHawk made, and the plan
    /// that was on just before, so Undo can switch back and delete the copy.
    pub fn record_plan_copy(&mut self, copy: &str, back_to: &str, back_label: &str) -> bool {
        if self.has(PLAN_COPY_ID) {
            return false;
        }
        self.entries.push(Entry {
            id: PLAN_COPY_ID.into(),
            kind_of_entry: "PowerPlanCopy".into(),
            guid: Some(copy.to_lowercase()),
            value: Some(BackupValue::Text(back_to.to_lowercase())),
            label: Some(back_label.into()),
            ..Entry::default()
        });
        true
    }

    /// Everything Undo should do, in the order the changes were made.
    pub fn undo_steps(&self) -> Vec<UndoStep> {
        self.entries.iter().map(step_for).collect()
    }

    /// The one Undo step for this exact registry value, for putting a single
    /// setting back on its own (Start with Windows, one game's graphics
    /// choice). The backup file can be edited by any program you run, so a
    /// second entry for the same value, an entry aimed at another key, or
    /// one Undo may not write comes back Broken and nothing is written.
    pub fn undo_step_for(&self, path: &str, name: &str) -> Option<UndoStep> {
        let id = registry_id(path, name);
        let mut found = self.entries.iter().filter(|e| e.id.eq_ignore_ascii_case(&id));
        let first = found.next()?;
        let left_alone = |reason: &str| Some(UndoStep::Broken { id: id.clone(), reason: reason.into() });
        if found.next().is_some() {
            return left_alone("the backup holds this setting more than once, so it was left alone");
        }
        let step = step_for(first);
        let same = |p: &str, n: &str| p.eq_ignore_ascii_case(path) && n.eq_ignore_ascii_case(name);
        let ok = match &step {
            UndoStep::SetRegistry { path: p, name: n, data, .. } => same(p, n) && crate::parse::undo_may_write_value(p, n, Some(data)),
            UndoStep::DeleteRegistry { path: p, name: n, .. } => same(p, n) && crate::parse::undo_may_write_value(p, n, None),
            UndoStep::Broken { .. } => true,
            _ => false,
        };
        if ok {
            Some(step)
        } else {
            left_alone("the saved entry isn't the setting TweakHawk changed, so it was left alone")
        }
    }

    /// Drops one entry, once it has been put back on its own.
    pub fn remove(&mut self, id: &str) {
        self.entries.retain(|e| e.id != id);
    }

    /// After Undo: keep only the entries that still need restoring.
    pub fn keep_only(&mut self, ids: &[String]) {
        self.entries.retain(|e| ids.contains(&e.id));
    }
}

fn step_for(e: &Entry) -> UndoStep {
    let id = e.id.clone();
    let broken = |reason: &str| UndoStep::Broken {
        id: e.id.clone(),
        reason: reason.into(),
    };
    match e.kind_of_entry.as_str() {
        "PowerPlan" => match &e.guid {
            Some(guid) if crate::parse::find_guid(guid).is_some() => UndoStep::PowerPlan {
                id,
                guid: guid.clone(),
                label: e.label.clone().unwrap_or_else(|| guid.clone()),
            },
            _ => broken("the saved power plan is missing"),
        },
        "Registry" => {
            let (Some(path), Some(name)) = (&e.path, &e.name) else {
                return broken("the saved registry path is missing");
            };
            // Only the two parts of the registry TweakHawk ever changes.
            if crate::parse::split_reg_path(path).is_none() {
                return broken("the saved registry path isn't one TweakHawk uses");
            }
            // The app and the script both write the id from the path and
            // name. One that doesn't match was edited by something else,
            // which could use it to aim a single-setting Undo elsewhere.
            if !e.id.eq_ignore_ascii_case(&registry_id(path, name)) {
                return broken("the saved entry's name doesn't match its registry path");
            }
            // Only a clear "it wasn't there" may delete a value. A missing
            // answer is a damaged entry: deleting would remove a live value.
            let Some(existed) = e.existed else {
                return broken("the backup doesn't say whether the value was there before");
            };
            if existed {
                match (&e.kind, &e.value) {
                    (Some(kind), Some(value)) => match RegData::from_backup(kind, value) {
                        Ok(data) => UndoStep::SetRegistry {
                            id,
                            path: path.clone(),
                            name: name.clone(),
                            data,
                        },
                        Err(reason) => UndoStep::Broken { id, reason },
                    },
                    _ => broken("the saved value is missing"),
                }
            } else {
                UndoStep::DeleteRegistry {
                    id,
                    path: path.clone(),
                    name: name.clone(),
                }
            }
        }
        kind @ ("PowerSetting" | "PowerSettingDc") => {
            let on_battery = kind == "PowerSettingDc";
            // Exactly one GUID and nothing else.
            let guid_ok = |g: &Option<String>| {
                g.as_deref()
                    .map(str::to_lowercase)
                    .filter(|l| l.len() == 36 && crate::parse::find_guid(l).is_some_and(|f| f.eq_ignore_ascii_case(l)))
            };
            let (Some(scheme), Some(subgroup), Some(setting)) = (guid_ok(&e.guid), guid_ok(&e.subgroup), guid_ok(&e.setting)) else {
                return broken("the saved power setting is missing a part");
            };
            let allowed: &[(&str, &str, u32)] = if on_battery { &UNDO_DC_POWER_SETTINGS } else { &UNDO_POWER_SETTINGS };
            let Some((_, _, max)) = allowed.iter().find(|(g, s, _)| *g == subgroup && *s == setting) else {
                return broken("the saved power setting isn't one TweakHawk changes");
            };
            // The on-battery id is made from the plan and setting. One that
            // doesn't match was edited by something else.
            if on_battery && !e.id.eq_ignore_ascii_case(&power_setting_dc_id(&scheme, &setting)) {
                return broken("the saved entry's name doesn't match its power setting");
            }
            match &e.value {
                Some(BackupValue::Number(n)) if (0..=*max as i64).contains(n) => UndoStep::PowerSetting {
                    id,
                    scheme,
                    subgroup,
                    setting,
                    value: *n as u32,
                    label: e.label.clone().unwrap_or_else(|| "Power setting".into()),
                    on_battery,
                },
                _ => broken("the saved power setting value doesn't look right"),
            }
        }
        "ScheduledTask" => {
            let (Some(path), Some(name)) = (&e.path, &e.name) else {
                return broken("the saved scheduled task is missing its name");
            };
            let full = format!("{path}{name}");
            // Only a task TweakHawk may turn off: never Windows' own, never a
            // name with wildcards. The id must match, like a registry entry.
            if crate::tasks::split_task_id(&full) != Some((path.as_str(), name.as_str())) {
                return broken("the saved scheduled task isn't one TweakHawk turns off");
            }
            if !e.id.eq_ignore_ascii_case(&task_entry_id(path, name)) {
                return broken("the saved entry's name doesn't match its scheduled task");
            }
            if e.kind.as_deref() != Some("Enabled") || e.value != Some(BackupValue::Number(1)) {
                return broken("the saved scheduled task doesn't say it was on");
            }
            UndoStep::EnableTask {
                id,
                path: path.clone(),
                name: name.clone(),
            }
        }
        "Hibernation" => {
            // Only ever "it was on": Undo turns it on and nothing else.
            if e.id != HIBERNATE_ID || e.kind.as_deref() != Some("On") || e.value != Some(BackupValue::Number(1)) {
                return broken("the saved hibernation entry doesn't say it was on");
            }
            UndoStep::Hibernate { id }
        }
        "PowerPlanCopy" => {
            let back = match &e.value {
                Some(BackupValue::Text(t)) => exact_guid(t),
                _ => None,
            };
            match (e.id == PLAN_COPY_ID, e.guid.as_deref().and_then(exact_guid), back) {
                // Never Windows' own hidden Ultimate plan, never "back to itself".
                (true, Some(guid), Some(back_to)) if guid != crate::parse::ULTIMATE_GUID && guid != back_to => UndoStep::DeletePlanCopy {
                    id,
                    guid,
                    back_to,
                    back_label: e.label.clone().unwrap_or_default(),
                },
                _ => broken("the saved power plan copy doesn't look right"),
            }
        }
        "UsbHubPower" => {
            // Only ever "the box was ticked" on a USB hub's own power row:
            // Undo ticks it again and does nothing else. The live device
            // tree is checked again before anything is written (usb::live_hub).
            let Some(instance) = e.path.as_deref() else {
                return broken("the saved USB hub is missing its name");
            };
            if !crate::usb::hub_instance_ok(instance) {
                return broken("the saved entry isn't a USB hub TweakHawk changes");
            }
            if !e.id.eq_ignore_ascii_case(&usb_hub_id(instance)) {
                return broken("the saved entry's name doesn't match its USB hub");
            }
            if e.kind.as_deref() != Some("Enable") || e.value != Some(BackupValue::Number(1)) {
                return broken("the saved USB hub entry doesn't say Windows was allowed to turn it off");
            }
            UndoStep::UsbHubPower {
                id,
                instance: instance.to_string(),
                label: e.label.clone().unwrap_or_else(|| "USB hub".into()),
            }
        }
        _ => broken("unknown kind of entry"),
    }
}

/// Turns a step that would write back a whole DirectX settings text into
/// one that puts back only TweakHawk's entries (see parse::directx_undo).
/// `now` is that value as it is today. Other steps come back as they are.
pub fn merge_directx(step: UndoStep, now: Option<&str>) -> UndoStep {
    let (id, path, name, saved) = match &step {
        UndoStep::SetRegistry { id, path, name, data: RegData::Str(s) } => (id.clone(), path.clone(), name.clone(), Some(s.clone())),
        UndoStep::DeleteRegistry { id, path, name } => (id.clone(), path.clone(), name.clone(), None),
        _ => return step,
    };
    if !path.eq_ignore_ascii_case(crate::paths::DIRECTX_USER) {
        return step;
    }
    match crate::parse::directx_undo(now, saved.as_deref()) {
        Some(text) => UndoStep::SetRegistry { id, path, name, data: RegData::Str(text) },
        None => UndoStep::DeleteRegistry { id, path, name },
    }
}

/// Turns a step that would write back a whole compatibility line into one
/// that takes off only TweakHawk's flags (see parse::layers_undo).
pub fn merge_layers(step: UndoStep, now: Option<&str>) -> UndoStep {
    let (id, path, name, saved) = match &step {
        UndoStep::SetRegistry { id, path, name, data: RegData::Str(s) } => (id.clone(), path.clone(), name.clone(), Some(s.clone())),
        UndoStep::DeleteRegistry { id, path, name } => (id.clone(), path.clone(), name.clone(), None),
        // Not a text: never written back on this key.
        UndoStep::SetRegistry { id, path, .. } if path.eq_ignore_ascii_case(crate::paths::APPCOMPAT_LAYERS) => {
            return UndoStep::Broken { id: id.clone(), reason: "the saved compatibility flags aren't text".into() };
        }
        _ => return step,
    };
    if !path.eq_ignore_ascii_case(crate::paths::APPCOMPAT_LAYERS) {
        return step;
    }
    match crate::parse::layers_undo(now, saved.as_deref()) {
        Some(text) => UndoStep::SetRegistry { id, path, name, data: RegData::Str(text) },
        None => UndoStep::DeleteRegistry { id, path, name },
    }
}

/// The parts Undo all puts back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoPart {
    /// Game mode: background apps, and the power plan from before it.
    GameMode,
    /// Everything in backup.json, the power plan from before any fix too.
    Fixes,
    /// GPU driver settings and the refresh rate.
    GpuPreset,
}

/// Undo all's order. Game mode goes first: it puts back the plan from just
/// before Game mode (which may be a fix's plan), then the fixes put back
/// the plan from before TweakHawk, so that's the one that stays.
pub const UNDO_ALL_ORDER: [UndoPart; 3] = [UndoPart::GameMode, UndoPart::Fixes, UndoPart::GpuPreset];

#[cfg(test)]
mod tests {
    use super::*;

    const GAMEBAR: &str = "HKCU:\\Software\\Microsoft\\GameBar";


    fn reg_entry(id: &str, path: &str, name: &str, value: &str) -> Entry {
        Entry {
            id: id.into(),
            kind_of_entry: "Registry".into(),
            path: Some(path.into()),
            name: Some(name.into()),
            existed: Some(true),
            kind: Some("String".into()),
            value: Some(BackupValue::Text(value.into())),
            ..Default::default()
        }
    }

    const RUN: &str = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const IFEO: &str = "HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\sethc.exe";

    #[test]
    fn directx_undo_step_keeps_other_settings() {
        let dx = crate::paths::DIRECTX_USER.to_string();
        let set = UndoStep::SetRegistry { id: "x".into(), path: dx.clone(), name: "DirectXUserGlobalSettings".into(), data: RegData::Str("SwapEffectUpgradeEnable=0;".into()) };
        match merge_directx(set, Some("SwapEffectUpgradeEnable=1;AutoHDREnable=1;")) {
            UndoStep::SetRegistry { data: RegData::Str(t), .. } => assert_eq!(t, "SwapEffectUpgradeEnable=0;AutoHDREnable=1;"),
            other => panic!("{other:?}"),
        }
        let del = UndoStep::DeleteRegistry { id: "y".into(), path: dx, name: "C:\\g.exe".into() };
        assert!(matches!(merge_directx(del, Some("GpuPreference=2;")), UndoStep::DeleteRegistry { .. }));
        let other = UndoStep::DeleteRegistry { id: "z".into(), path: "HKCU:\\Software\\X".into(), name: "A".into() };
        assert!(matches!(merge_directx(other.clone(), Some("GpuPreference=2;")), UndoStep::DeleteRegistry { ref path, .. } if path == "HKCU:\\Software\\X"));
    }

    #[test]
    fn undo_all_ends_on_the_plan_from_before_frameforge() {
        // Balanced at first, the power fix set High performance, then Game
        // mode switched to Ultimate (and saved High performance).
        let mut plan = "Ultimate";
        for part in UNDO_ALL_ORDER {
            match part {
                UndoPart::GameMode => plan = "High performance",
                UndoPart::Fixes => plan = "Balanced",
                UndoPart::GpuPreset => {}
            }
        }
        assert_eq!(plan, "Balanced");
        assert!(UNDO_ALL_ORDER.contains(&UndoPart::GameMode), "Game mode is part of Undo all");
    }

    #[test]
    fn a_planted_entry_cant_aim_start_with_windows_at_hklm() {
        // The id says the Run key, the path says somewhere else.
        let b = Backup { entries: vec![reg_entry(&registry_id(RUN, "TweakHawk"), IFEO, "Debugger", "cmd.exe")], ..Default::default() };
        assert!(matches!(b.undo_steps()[0], UndoStep::Broken { .. }), "Undo all leaves it alone too");
        assert!(matches!(b.undo_step_for(RUN, "TweakHawk"), Some(UndoStep::Broken { .. })));
    }

    #[test]
    fn a_second_entry_for_the_same_value_is_left_alone() {
        let id = registry_id(RUN, "TweakHawk");
        let b = Backup { entries: vec![reg_entry(&id, RUN, "TweakHawk", "a"), reg_entry(&id, RUN, "TweakHawk", "b")], ..Default::default() };
        assert!(matches!(b.undo_step_for(RUN, "TweakHawk"), Some(UndoStep::Broken { .. })));
    }

    #[test]
    fn a_matching_entry_is_put_back() {
        // TweakHawk's own start-with-Windows entry (the only Run value Undo writes).
        let own = crate::startup::RUN_NAME;
        let b = Backup { entries: vec![reg_entry(&registry_id(RUN, own), RUN, own, "\"C:\\x.exe\"")], ..Default::default() };
        match b.undo_step_for(RUN, own) {
            Some(UndoStep::SetRegistry { path, name, .. }) => assert!(path == RUN && name == own),
            other => panic!("expected a restore, got {other:?}"),
        }
        assert_eq!(b.undo_step_for(RUN, "Other"), None, "nothing saved for another value");
    }

    #[test]
    fn a_matching_hklm_entry_outside_the_allowlist_is_left_alone() {
        let b = Backup { entries: vec![reg_entry(&registry_id(IFEO, "Debugger"), IFEO, "Debugger", "cmd.exe")], ..Default::default() };
        assert!(matches!(b.undo_step_for(IFEO, "Debugger"), Some(UndoStep::Broken { .. })));
    }

    #[test]
    fn raw_bytes_round_trip() {
        let values = [
            RegData::Dword(0xDEAD_BEEF),
            RegData::Qword(7),
            RegData::Str("Hello, wörld".into()),
            RegData::ExpandStr("%TEMP%".into()),
            RegData::Multi(vec!["one".into(), "two".into()]),
            RegData::Binary(vec![3, 0, 0, 0]),
        ];
        for v in values {
            let (code, bytes) = v.to_raw();
            assert_eq!(RegData::from_raw(code, &bytes), Some(v.clone()), "{v:?}");
        }
        // "0" as Windows stores it: '0' then the ending 0, two bytes each.
        assert_eq!(RegData::from_raw(REG_SZ, &[0x30, 0, 0, 0]), Some(RegData::Str("0".into())));
        assert_eq!(RegData::from_raw(REG_DWORD, &[1, 0]), None, "too short");
        assert_eq!(RegData::from_raw(99, &[]), None);
    }

    #[test]
    fn gpu_choices_come_from_the_backup() {
        let mut b = Backup::new("PC");
        b.record_registry(crate::paths::DIRECTX_USER, r"C:\Games\game.exe", None);
        b.record_registry(crate::paths::DIRECTX_USER, crate::paths::DIRECTX_GLOBAL, None);
        b.record_registry(crate::paths::GAMEBAR, "AutoGameModeEnabled", None);
        assert_eq!(gpu_choice_paths(&b), vec![r"C:\Games\game.exe".to_string()]);
        b.remove(&registry_id(crate::paths::DIRECTX_USER, r"C:\Games\game.exe"));
        assert!(gpu_choice_paths(&b).is_empty());
        assert_eq!(b.entries.len(), 2);
    }

    #[test]
    fn power_setting_round_trip_and_limits() {
        use crate::paths::{USB_SELECTIVE_SUSPEND, USB_SUBGROUP};
        let plan = "381B4222-F694-41F0-9685-FF5BB260DF2E";
        let mut b = Backup::new("PC");
        assert!(b.record_power_setting(plan, USB_SUBGROUP, USB_SELECTIVE_SUSPEND, "USB selective suspend", 1));
        assert!(!b.record_power_setting(plan, USB_SUBGROUP, USB_SELECTIVE_SUSPEND, "USB selective suspend", 0), "first original wins");
        match &b.undo_steps()[0] {
            UndoStep::PowerSetting { scheme, value, .. } => {
                assert_eq!(scheme, &plan.to_lowercase());
                assert_eq!(*value, 1);
            }
            other => panic!("{other:?}"),
        }
        // A planted entry for another setting, or a value out of range, is refused.
        let mut bad = b.entries[0].clone();
        bad.setting = Some("0e796bdb-100d-47d6-a2d5-f7d2daa51f51".into());
        assert!(matches!(step_for(&bad), UndoStep::Broken { .. }));
        let mut bad = b.entries[0].clone();
        bad.value = Some(BackupValue::Number(7));
        assert!(matches!(step_for(&bad), UndoStep::Broken { .. }));
        let mut bad = b.entries[0].clone();
        bad.guid = Some("not a guid".into());
        assert!(matches!(step_for(&bad), UndoStep::Broken { .. }));
    }

    // 2c: the on-battery screen timeout keeps its exact old value and plan,
    // apart from the plugged-in entry, and nothing else can be planted in it.
    #[test]
    fn on_battery_screen_off_round_trip_and_limits() {
        use crate::paths::{SLEEP_IDLE, SLEEP_SUBGROUP, VIDEO_IDLE, VIDEO_SUBGROUP};
        let plan = "6AA8193C-CD45-4AE7-9C8F-0B4EB4D50686";
        for old in [900u32, 0, 7200] {
            let mut b = Backup::new("PC");
            assert!(b.record_power_setting_dc(plan, VIDEO_SUBGROUP, VIDEO_IDLE, "Screen off on battery", old));
            assert!(!b.record_power_setting_dc(plan, VIDEO_SUBGROUP, VIDEO_IDLE, "Screen off on battery", 300), "first original wins");
            assert_eq!(b.entries[0].kind_of_entry, "PowerSettingDc");
            assert_eq!(b.entries[0].id, power_setting_dc_id(plan, VIDEO_IDLE));
            match &b.undo_steps()[0] {
                UndoStep::PowerSetting { scheme, subgroup, setting, value, on_battery, .. } => {
                    assert_eq!(scheme, &plan.to_lowercase());
                    assert_eq!((subgroup.as_str(), setting.as_str()), (VIDEO_SUBGROUP, VIDEO_IDLE));
                    assert_eq!(*value, old, "the exact old value");
                    assert!(*on_battery);
                }
                other => panic!("{other:?}"),
            }
        }
        let mut b = Backup::new("PC");
        b.record_power_setting_dc(plan, VIDEO_SUBGROUP, VIDEO_IDLE, "Screen off on battery", 900);
        // The plugged-in entry for the same setting is its own entry, and a
        // plugged-in VIDEOIDLE entry isn't one Undo may write.
        assert!(b.record_power_setting(plan, VIDEO_SUBGROUP, VIDEO_IDLE, "Screen off plugged in", 600));
        assert!(matches!(&b.undo_steps()[1], UndoStep::Broken { .. }));
        // Sleep on battery, a planted id, or a negative value is refused.
        let mut bad = b.entries[0].clone();
        bad.subgroup = Some(SLEEP_SUBGROUP.into());
        bad.setting = Some(SLEEP_IDLE.into());
        bad.id = power_setting_dc_id(plan, SLEEP_IDLE);
        assert!(matches!(step_for(&bad), UndoStep::Broken { .. }));
        let mut bad = b.entries[0].clone();
        bad.id = power_setting_dc_id("381b4222-f694-41f0-9685-ff5bb260df2e", VIDEO_IDLE);
        assert!(matches!(step_for(&bad), UndoStep::Broken { .. }));
        let mut bad = b.entries[0].clone();
        bad.value = Some(BackupValue::Number(-1));
        assert!(matches!(step_for(&bad), UndoStep::Broken { .. }));
        // The highest value matches fps-booster.ps1's: i32::MAX is put back,
        // one more is refused.
        let mut top = b.entries[0].clone();
        top.value = Some(BackupValue::Number(i32::MAX as i64));
        assert!(matches!(step_for(&top), UndoStep::PowerSetting { value, .. } if value == i32::MAX as u32));
        top.value = Some(BackupValue::Number(i32::MAX as i64 + 1));
        assert!(matches!(step_for(&top), UndoStep::Broken { .. }));
    }

    #[test]
    fn first_original_wins() {
        let mut b = Backup::new("PC");
        assert!(b.record_registry(GAMEBAR, "AutoGameModeEnabled", Some(&RegData::Dword(0))));
        // Second run: the value is now 1, but we must keep the 0.
        assert!(!b.record_registry(GAMEBAR, "AutoGameModeEnabled", Some(&RegData::Dword(1))));
        assert_eq!(b.entries.len(), 1);
        assert_eq!(b.entries[0].value, Some(BackupValue::Number(0)));

        assert!(b.record_power("381b4222-f694-41f0-9685-ff5bb260df2e", "Balanced"));
        assert!(!b.record_power("8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", "High performance"));
    }

    #[test]
    fn undo_puts_back_or_deletes() {
        let mut b = Backup::new("PC");
        b.record_registry(GAMEBAR, "AutoGameModeEnabled", Some(&RegData::Dword(0)));
        b.record_registry(GAMEBAR, "AllowAutoGameMode", None);
        b.record_power("381b4222-f694-41f0-9685-ff5bb260df2e", "Balanced");
        let steps = b.undo_steps();
        assert_eq!(
            steps[0],
            UndoStep::SetRegistry {
                id: registry_id(GAMEBAR, "AutoGameModeEnabled"),
                path: GAMEBAR.into(),
                name: "AutoGameModeEnabled".into(),
                data: RegData::Dword(0)
            }
        );
        assert!(matches!(&steps[1], UndoStep::DeleteRegistry { name, .. } if name == "AllowAutoGameMode"));
        assert!(matches!(&steps[2], UndoStep::PowerPlan { label, .. } if label == "Balanced"));
    }

    #[test]
    fn every_type_round_trips() {
        let values = [
            RegData::Dword(0xFFFF_FFFF),
            RegData::Dword(1),
            RegData::Qword(1 << 40),
            RegData::Str("0".into()),
            RegData::ExpandStr("%TEMP%\\x".into()),
            RegData::Multi(vec!["a".into(), "b".into()]),
            RegData::Multi(vec![]),
            RegData::Binary(vec![3, 0, 0, 0, 255]),
        ];
        for v in values {
            let saved = v.to_backup_value();
            assert_eq!(RegData::from_backup(v.kind_name(), &saved), Ok(v.clone()), "{v:?}");
        }
        // PowerShell saves DWORD 0xFFFFFFFF as -1.
        assert_eq!(RegData::Dword(0xFFFF_FFFF).to_backup_value(), BackupValue::Number(-1));
    }

    #[test]
    fn multi_strings_keep_empty_texts() {
        let units = |list: &[&str]| -> Vec<u8> {
            let mut out: Vec<u16> = Vec::new();
            for s in list {
                out.extend(s.encode_utf16());
                out.push(0);
            }
            out.push(0);
            out.into_iter().flat_map(u16::to_le_bytes).collect()
        };
        let multi = |list: &[&str]| RegData::Multi(list.iter().map(|s| s.to_string()).collect());
        // "a", "", "b": the empty one in the middle is real.
        assert_eq!(
            RegData::from_raw(REG_MULTI_SZ, &units(&["a", "", "b"])),
            Some(multi(&["a", "", "b"]))
        );
        assert_eq!(RegData::from_raw(REG_MULTI_SZ, &units(&["a", ""])), Some(multi(&["a", ""])));
        assert_eq!(RegData::from_raw(REG_MULTI_SZ, &units(&[""])), Some(multi(&[""])));
        assert_eq!(RegData::from_raw(REG_MULTI_SZ, &[0, 0]), Some(multi(&[])), "just the list's end");
        assert_eq!(RegData::from_raw(REG_MULTI_SZ, &[]), Some(multi(&[])));
        // Written without the last 0, as some programs do.
        assert_eq!(RegData::from_raw(REG_MULTI_SZ, &[b'a', 0, 0, 0, b'b', 0]), Some(multi(&["a", "b"])));
        for list in [&["a", "", "b"][..], &["", "x"], &[""], &[]] {
            let v = multi(list);
            let (code, bytes) = v.to_raw();
            assert_eq!(RegData::from_raw(code, &bytes), Some(v.clone()), "{v:?}");
            assert_eq!(RegData::from_backup("MultiString", &v.to_backup_value()), Ok(v.clone()));
        }
    }

    #[test]
    fn text_with_a_zero_inside_is_kept_whole() {
        // "a", 0, "b", 0: Windows readers see "a", but Undo must put back all of it.
        let v = RegData::from_raw(REG_SZ, &[b'a', 0, 0, 0, b'b', 0, 0, 0]).unwrap();
        assert_eq!(v, RegData::Str("a\0b".into()));
        assert_eq!(v.as_text(), Some("a"));
        let (_, bytes) = v.to_raw();
        assert_eq!(bytes, [b'a', 0, 0, 0, b'b', 0, 0, 0]);
        // Extra 0s at the end are only the end.
        assert_eq!(RegData::from_raw(REG_SZ, &[0x30, 0, 0, 0, 0, 0]), Some(RegData::Str("0".into())));
        assert_eq!(RegData::from_raw(REG_SZ, &[]), Some(RegData::Str(String::new())));
    }

    #[test]
    fn dwords_that_dont_fit_are_broken() {
        let n = |v: i64| BackupValue::Number(v);
        assert_eq!(RegData::from_backup("DWord", &n(-1)), Ok(RegData::Dword(0xFFFF_FFFF)));
        assert_eq!(RegData::from_backup("DWord", &n(4_294_967_295)), Ok(RegData::Dword(0xFFFF_FFFF)));
        assert_eq!(RegData::from_backup("DWord", &n(i32::MIN as i64)), Ok(RegData::Dword(0x8000_0000)));
        assert!(RegData::from_backup("DWord", &n(4_294_967_296)).is_err(), "would wrap to 0");
        assert!(RegData::from_backup("DWord", &n(i32::MIN as i64 - 1)).is_err());

        let mut b = Backup::new("PC");
        b.entries.push(Entry {
            id: registry_id(GAMEBAR, "AutoGameModeEnabled"),
            kind_of_entry: "Registry".into(),
            path: Some(GAMEBAR.into()),
            name: Some("AutoGameModeEnabled".into()),
            existed: Some(true),
            kind: Some("DWord".into()),
            value: Some(n(1 << 32)),
            ..Entry::default()
        });
        assert!(matches!(&b.undo_steps()[0], UndoStep::Broken { .. }));
    }

    #[test]
    fn missing_existed_is_broken_not_a_delete() {
        let entry = |existed: Option<bool>| Entry {
            id: registry_id(GAMEBAR, "AllowAutoGameMode"),
            kind_of_entry: "Registry".into(),
            path: Some(GAMEBAR.into()),
            name: Some("AllowAutoGameMode".into()),
            existed,
            ..Entry::default()
        };
        let mut b = Backup::new("PC");
        b.entries.push(entry(None));
        b.entries.push(entry(Some(false)));
        let steps = b.undo_steps();
        assert!(matches!(&steps[0], UndoStep::Broken { .. }), "{steps:?}");
        assert!(matches!(&steps[1], UndoStep::DeleteRegistry { .. }), "{steps:?}");
    }

    #[test]
    fn damaged_entries_are_kept_not_guessed() {
        let mut b = Backup::new("PC");
        b.entries.push(Entry {
            id: "reg|HKCU:\\X|Y".into(),
            kind_of_entry: "Registry".into(),
            path: Some("HKCU:\\X".into()),
            name: Some("Y".into()),
            existed: Some(true),
            kind: Some("Binary".into()),
            value: Some(BackupValue::Numbers(vec![999])),
            ..Entry::default()
        });
        b.entries.push(Entry {
            id: "reg|HKCR:\\X|Y".into(),
            kind_of_entry: "Registry".into(),
            path: Some("HKCR:\\X".into()),
            name: Some("Y".into()),
            existed: Some(false),
            ..Entry::default()
        });
        b.entries.push(Entry {
            id: "powerplan".into(),
            kind_of_entry: "PowerPlan".into(),
            ..Entry::default()
        });
        let steps = b.undo_steps();
        assert!(steps.iter().all(|s| matches!(s, UndoStep::Broken { .. })), "{steps:?}");

        b.keep_only(&["powerplan".to_string()]);
        assert_eq!(b.entries.len(), 1);
    }

    #[test]
    fn hibernation_only_ever_comes_back_on() {
        let mut b = Backup::new("PC");
        assert!(b.record_hibernate());
        assert!(!b.record_hibernate(), "the first original wins");
        assert_eq!(b.undo_steps(), vec![UndoStep::Hibernate { id: HIBERNATE_ID.into() }]);
        let planted = |id: &str, kind: &str, value: i64| Entry {
            id: id.into(),
            kind_of_entry: "Hibernation".into(),
            kind: Some(kind.into()),
            value: Some(BackupValue::Number(value)),
            ..Entry::default()
        };
        for e in [planted("hibernate", "Off", 0), planted("hibernate", "On", 0), planted("other", "On", 1)] {
            assert!(matches!(step_for(&e), UndoStep::Broken { .. }), "{e:?}");
        }
    }

    #[test]
    fn scheduled_tasks_only_ever_come_back_on() {
        let mut b = Backup::new("PC");
        assert!(b.record_task(r"\Vendor\", "Helper"));
        assert!(!b.record_task(r"\Vendor\", "Helper"), "the first original wins");
        assert_eq!(
            b.undo_steps(),
            vec![UndoStep::EnableTask {
                id: r"task|\Vendor\Helper".into(),
                path: r"\Vendor\".into(),
                name: "Helper".into()
            }]
        );
        let planted = |path: &str, name: &str, id: &str, value: i64| Entry {
            id: id.into(),
            kind_of_entry: "ScheduledTask".into(),
            path: Some(path.into()),
            name: Some(name.into()),
            existed: Some(true),
            kind: Some("Enabled".into()),
            value: Some(BackupValue::Number(value)),
            ..Entry::default()
        };
        for e in [
            planted(r"\Microsoft\Windows\Defrag\", "ScheduledDefrag", r"task|\Microsoft\Windows\Defrag\ScheduledDefrag", 1),
            planted(r"\Vendor\", "*", r"task|\Vendor\*", 1),
            planted(r"\Vendor\", "Helper", r"task|\Other\Helper", 1),
            planted(r"\Vendor\", "Helper", r"task|\Vendor\Helper", 0),
        ] {
            assert!(matches!(step_for(&e), UndoStep::Broken { .. }), "{e:?}");
        }
    }

    #[test]
    fn the_ultimate_copy_comes_back_only_as_a_checked_delete() {
        let mut b = Backup::new("");
        assert!(b.record_plan_copy("AAAAAAAA-1111-2222-3333-444444444444", crate::parse::BALANCED_GUID, "Balanced"));
        assert!(!b.record_plan_copy("bbbbbbbb-1111-2222-3333-444444444444", crate::parse::BALANCED_GUID, "Balanced"), "first one wins");
        match &b.undo_steps()[0] {
            UndoStep::DeletePlanCopy { guid, back_to, back_label, .. } => {
                assert_eq!(guid, "aaaaaaaa-1111-2222-3333-444444444444");
                assert_eq!(back_to, crate::parse::BALANCED_GUID);
                assert_eq!(back_label, "Balanced");
            }
            other => panic!("{other:?}"),
        }
        // Windows' own hidden plan, a plan that's its own way back, or a
        // planted entry under another id are never deleted.
        for (id, guid, back) in [
            (PLAN_COPY_ID, crate::parse::ULTIMATE_GUID, crate::parse::BALANCED_GUID),
            (PLAN_COPY_ID, crate::parse::BALANCED_GUID, crate::parse::BALANCED_GUID),
            ("other", "aaaaaaaa-1111-2222-3333-444444444444", crate::parse::BALANCED_GUID),
            (PLAN_COPY_ID, "aaaaaaaa-1111-2222-3333-444444444444 extra", crate::parse::BALANCED_GUID),
            (PLAN_COPY_ID, "aaaaaaaa-1111-2222-3333-444444444444", "not a guid"),
        ] {
            let e = Entry {
                id: id.into(),
                kind_of_entry: "PowerPlanCopy".into(),
                guid: Some(guid.into()),
                value: Some(BackupValue::Text(back.into())),
                ..Entry::default()
            };
            assert!(matches!(step_for(&e), UndoStep::Broken { .. }), "{id} {guid} {back}");
        }
    }

    #[test]
    fn compatibility_lines_go_back_flag_by_flag() {
        let layers = crate::paths::APPCOMPAT_LAYERS;
        let mut b = Backup::new("");
        b.record_registry(layers, r"C:\Games\old.exe", Some(&RegData::Str("~ RUNASADMIN".into())));
        b.record_registry(layers, r"C:\Games\new.exe", None);
        assert_eq!(compat_choice_paths(&b), vec![r"C:\Games\old.exe".to_string(), r"C:\Games\new.exe".to_string()]);
        let steps = b.undo_steps();
        match merge_layers(steps[0].clone(), Some("~ RUNASADMIN DISABLEDXMAXIMIZEDWINDOWEDMODE")) {
            UndoStep::SetRegistry { data: RegData::Str(t), .. } => assert_eq!(t, "~ RUNASADMIN"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(merge_layers(steps[1].clone(), Some("~ HIGHDPIAWARE")), UndoStep::DeleteRegistry { .. }));
        // A planted saved text is never written: only ours come off "now".
        let planted = UndoStep::SetRegistry { id: "x".into(), path: layers.into(), name: "a.exe".into(), data: RegData::Str("~ RUNASADMIN".into()) };
        assert!(matches!(merge_layers(planted, Some("~ HIGHDPIAWARE")), UndoStep::DeleteRegistry { .. }));
        let number = UndoStep::SetRegistry { id: "x".into(), path: layers.into(), name: "a.exe".into(), data: RegData::Dword(1) };
        assert!(matches!(merge_layers(number, None), UndoStep::Broken { .. }));
        // Other keys pass through as they are.
        let other = UndoStep::DeleteRegistry { id: "y".into(), path: GAMEBAR.into(), name: "X".into() };
        assert_eq!(merge_layers(other.clone(), None), other);
    }

    #[test]
    fn the_same_value_in_another_case_keeps_its_first_original() {
        let mut b = Backup::new("");
        let first = RegData::Str("GpuPreference=1;".into());
        assert!(b.record_registry(r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences", r"C:\Games\Foo\foo.exe", Some(&first)));
        let later = RegData::Str("GpuPreference=2;".into());
        assert!(!b.record_registry(r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences", r"c:\games\foo\FOO.exe", Some(&later)));
        assert_eq!(b.entries.len(), 1);
    }

    #[test]
    fn usb_hub_entries_round_trip_and_tampered_ones_are_broken() {
        let mut b = Backup::new("PC");
        let root = r"USB\ROOT_HUB30\4&1A2B&0&0_0";
        assert!(b.record_usb_hub(root, "USB Root Hub (USB 3.0) on Controller 1"));
        assert!(!b.record_usb_hub(&root.to_lowercase(), "again"), "one entry per hub");
        // Never a device that isn't shaped like a USB hub.
        assert!(!b.record_usb_hub(r"HID\VID_046D&PID_C08B\7&1_0", "mouse"));
        assert!(!b.record_usb_hub(r"USB\ROOT_HUB30\*_0", "wildcard"));
        assert_eq!(b.entries.len(), 1);
        assert_eq!(
            b.undo_steps(),
            [UndoStep::UsbHubPower { id: usb_hub_id(root), instance: root.into(), label: "USB Root Hub (USB 3.0) on Controller 1".into() }]
        );
        let good = b.entries[0].clone();
        let bad = |f: &dyn Fn(&mut Entry)| {
            let mut e = good.clone();
            f(&mut e);
            matches!(step_for(&e), UndoStep::Broken { .. })
        };
        assert!(bad(&|e| e.path = None));
        assert!(bad(&|e| e.path = Some(r"PCI\VEN_8086&DEV_7AE0\3&1_0".into())));
        assert!(bad(&|e| e.path = Some(r"USB\ROOT_HUB30\9&9_0".into())), "id no longer matches");
        assert!(bad(&|e| e.value = Some(BackupValue::Number(0))), "Undo only ever ticks the box");
        assert!(bad(&|e| e.kind = Some("Disable".into())));
        // An edited file can aim at a mouse with a hub's id shape: the live
        // device tree check (usb::live_hub) refuses it before any write.
        let mouse = r"USB\VID_046D&PID_C08B\0001_0";
        let mut m = Backup::new("PC");
        assert!(m.record_usb_hub(mouse, "mouse"));
        assert!(matches!(m.undo_steps()[0], UndoStep::UsbHubPower { .. }));
    }

    #[test]
    fn pcie_aspm_is_ac_only_and_ssd_trim_round_trips() {
        use crate::paths::{FILE_SYSTEM, PCIE_ASPM, PCIE_SUBGROUP};
        let plan = "381b4222-f694-41f0-9685-ff5bb260df2e";
        let mut b = Backup::new("PC");
        assert!(b.record_power_setting(plan, PCIE_SUBGROUP, PCIE_ASPM, "PCIe Link State Power Management", 2));
        assert!(matches!(
            b.undo_steps()[0],
            UndoStep::PowerSetting { value: 2, on_battery: false, .. }
        ));
        // Battery (DC) PCIe ASPM is never in UNDO_DC_POWER_SETTINGS.
        let mut dc = Backup::new("PC");
        dc.record_power_setting_dc(plan, PCIE_SUBGROUP, PCIE_ASPM, "PCIe DC", 1);
        assert!(matches!(dc.undo_steps()[0], UndoStep::Broken { .. }), "DC PCIe power setting is refused");

        // SSD TRIM registry backup round-trips cleanly and rejects out-of-range values.
        let mut t = Backup::new("PC");
        assert!(t.record_registry(FILE_SYSTEM, "NtfsDisableDeleteNotify", Some(&RegData::Dword(1))));
        assert!(matches!(
            t.undo_step_for(FILE_SYSTEM, "NtfsDisableDeleteNotify"),
            Some(UndoStep::SetRegistry { data: RegData::Dword(1), .. })
        ));
        assert!(!crate::parse::undo_may_write_value(FILE_SYSTEM, "NtfsDisableDeleteNotify", Some(&RegData::Dword(9))));
    }
}
