//! The Wake-cause explainer on This PC: what last woke the PC from sleep
//! (`powercfg /lastwake`) and which devices are currently allowed to wake it
//! (`powercfg /devicequery wake_armed`).
//!
//! Only rules and text parsing: the Windows runner in `src-tauri/src` calls
//! `powercfg` (both commands work without administrator rights and change
//! nothing) and passes the text in here.
//! - https://learn.microsoft.com/en-us/windows-hardware/design/device-experiences/powercfg-command-line-options

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Largest powercfg output accepted; anything larger is rejected rather than
/// parsed without bound.
pub const MAX_OUTPUT_BYTES: usize = 128 * 1024;
/// Maximum wake sources kept from one `/lastwake` reading.
pub const MAX_WAKE_SOURCES: usize = 16;
/// Maximum wake-armed devices kept from `/devicequery wake_armed`.
pub const MAX_ARMED_DEVICES: usize = 32;
/// Maximum characters kept for a device or source label.
const MAX_LABEL_CHARS: usize = 200;
/// Maximum characters kept for a detail/reason line.
const MAX_DETAIL_CHARS: usize = 300;

pub const SOURCE: &str = "Read from Windows (powercfg /lastwake and wake_armed)";
pub const READ_ONLY_NOTE: &str = "Read only. TweakHawk never turns off wake devices or changes sleep settings here.";

/// Overall state of the last-wake reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum WakeStatus {
    /// Windows reported one or more wake sources.
    Found,
    /// The PC hasn't woken from sleep since it started (Wake History Count - 0).
    NoHistory,
    /// Windows logged a wake, but recorded 0 sources (common on Modern Standby).
    NoSource,
    /// Windows didn't answer or the output couldn't be recognized.
    Unknown,
}

/// Kind of wake source reported by `powercfg /lastwake`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum WakeKind {
    PowerButton,
    Device,
    Timer,
    Other,
}

/// One parsed wake source with a plain-word explanation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct WakeSource {
    pub kind: WakeKind,
    pub label: String,
    pub detail: Option<String>,
    pub explain: String,
}

/// The Wake-cause explainer card on This PC.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct WakeCard {
    pub status: WakeStatus,
    pub sources: Vec<WakeSource>,
    pub armed: Vec<String>,
    pub armed_error: Option<String>,
    pub error: Option<String>,
    pub source: String,
}

/// Strips control characters and caps length cleanly at a char boundary.
fn clean_text(raw: &str, max_chars: usize) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    let trimmed = cleaned.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars.saturating_sub(3)).collect();
    out.push_str("...");
    out
}

/// Extracts the value after `:` on a `Key: Value` line (ASCII case-insensitive key).
fn field_after<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let (lhs, rhs) = line.split_once(':')?;
    lhs.trim().eq_ignore_ascii_case(key).then(|| rhs.trim())
}

/// Parses an unsigned integer after `-` or `:` on a count line, e.g.
/// `Wake History Count - 1` or `Wake Source Count - 0`.
fn parse_count(line: &str, prefix: &str) -> Option<u32> {
    let trimmed = line.trim();
    if !trimmed.get(..prefix.len()).is_some_and(|s| s.eq_ignore_ascii_case(prefix)) {
        return None;
    }
    let rest = trimmed.get(prefix.len()..)?.trim();
    let num_str = rest.trim_start_matches(['-', ':']).trim();
    num_str.parse::<u32>().ok()
}

/// Plain-English explanation for a wake source, with no em dashes.
fn explain_source(kind: WakeKind, label: &str, detail: Option<&str>) -> String {
    let lower = format!("{} {}", label, detail.unwrap_or("")).to_ascii_lowercase();
    match kind {
        WakeKind::PowerButton => {
            if lower.contains("lid") {
                "Opening the laptop lid woke your PC from sleep.".into()
            } else {
                "Pressing the power button woke your PC from sleep.".into()
            }
        }
        WakeKind::Timer => {
            "A scheduled task or app timer woke your PC from sleep. If it wakes up on its own overnight or in a bag, check Allow wake timers in Windows Power Options.".into()
        }
        WakeKind::Device => {
            if lower.contains("wi-fi")
                || lower.contains("wifi")
                || lower.contains("wireless")
                || lower.contains("ethernet")
                || lower.contains("network")
                || lower.contains("lan")
                || lower.contains("realtek pcie")
            {
                "A network adapter woke your PC (often Wake-on-LAN or network activity). If you didn't expect it, turn off 'Allow this device to wake the computer' under its Power Management tab in Device Manager.".into()
            } else if lower.contains("mouse")
                || lower.contains("keyboard")
                || lower.contains("hid")
                || lower.contains("usb")
                || lower.contains("bluetooth")
            {
                "A mouse, keyboard, or USB device woke your PC. A bumped mouse or dock can do this; you can turn off 'Allow this device to wake the computer' in Device Manager.".into()
            } else {
                "A hardware device woke your PC from sleep. If it wakes up when you don't expect it, check its Power Management tab in Device Manager.".into()
            }
        }
        WakeKind::Other => {
            "Windows recorded this as the last wake source. If your PC wakes unexpectedly, check the list of devices allowed to wake it below.".into()
        }
    }
}

/// Pulls a readable label from a `Wake Timer` block's Owner / Reason lines.
fn timer_label(owner: Option<&str>, reason: Option<&str>) -> String {
    if let Some(r) = reason {
        // Look for 'NT TASK\...\TaskName' inside single quotes.
        if let Some(start) = r.find('\'') {
            let after = &r[start + 1..];
            if let Some(end) = after.find('\'') {
                let inside = &after[..end];
                let short = inside.rsplit('\\').next().unwrap_or(inside).trim();
                if !short.is_empty() {
                    return clean_text(&format!("Scheduled task: {short}"), MAX_LABEL_CHARS);
                }
            }
        }
    }
    if let Some(o) = owner {
        // e.g. "[SERVICE] \Device\...\svchost.exe (SystemEventsBroker)" -> "SystemEventsBroker"
        if let (Some(open), Some(close)) = (o.rfind('('), o.rfind(')')) {
            if close > open + 1 {
                let svc = o[open + 1..close].trim();
                if !svc.is_empty() {
                    return clean_text(&format!("Wake timer ({svc})"), MAX_LABEL_CHARS);
                }
            }
        }
        let cleaned = clean_text(o, MAX_LABEL_CHARS);
        if !cleaned.is_empty() {
            return cleaned;
        }
    }
    "Windows wake timer".into()
}

struct RawBlock {
    source_type: Option<String>,
    friendly_name: Option<String>,
    description: Option<String>,
    instance_path: Option<String>,
    manufacturer: Option<String>,
    owner: Option<String>,
    reason: Option<String>,
    extra_lines: Vec<String>,
}

impl RawBlock {
    fn new() -> Self {
        Self {
            source_type: None,
            friendly_name: None,
            description: None,
            instance_path: None,
            manufacturer: None,
            owner: None,
            reason: None,
            extra_lines: Vec::new(),
        }
    }

    fn into_source(self) -> Option<WakeSource> {
        let kind_str = self.source_type.as_deref().unwrap_or("").trim();
        if kind_str.is_empty() && self.friendly_name.is_none() && self.description.is_none() && self.extra_lines.is_empty() {
            return None;
        }
        let kind_lower = kind_str.to_ascii_lowercase();
        let kind = if kind_lower.contains("fixed feature") {
            WakeKind::PowerButton
        } else if kind_lower.contains("wake timer") || kind_lower == "timer" {
            WakeKind::Timer
        } else if kind_lower.contains("device") {
            WakeKind::Device
        } else {
            WakeKind::Other
        };

        let (label, detail) = match kind {
            WakeKind::PowerButton => {
                let lbl = self
                    .extra_lines
                    .first()
                    .map(|s| clean_text(s, MAX_LABEL_CHARS))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| "Power Button".into());
                (lbl, None)
            }
            WakeKind::Timer => {
                let lbl = timer_label(self.owner.as_deref(), self.reason.as_deref());
                let det = self
                    .reason
                    .as_deref()
                    .or(self.owner.as_deref())
                    .map(|s| clean_text(s, MAX_DETAIL_CHARS))
                    .filter(|s| !s.is_empty() && *s != lbl);
                (lbl, det)
            }
            WakeKind::Device => {
                let lbl = self
                    .friendly_name
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .or_else(|| self.description.as_deref().filter(|s| !s.is_empty()))
                    .or_else(|| self.instance_path.as_deref().filter(|s| !s.is_empty()))
                    .map(|s| clean_text(s, MAX_LABEL_CHARS))
                    .unwrap_or_else(|| "Hardware device".into());
                let det = self
                    .manufacturer
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .map(|s| clean_text(s, MAX_DETAIL_CHARS))
                    .filter(|m| !lbl.to_ascii_lowercase().contains(&m.to_ascii_lowercase()));
                (lbl, det)
            }
            WakeKind::Other => {
                let lbl = self
                    .friendly_name
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .or_else(|| self.description.as_deref().filter(|s| !s.is_empty()))
                    .or_else(|| self.extra_lines.iter().map(String::as_str).find(|s| !s.is_empty()))
                    .or((!kind_str.is_empty()).then_some(kind_str))
                    .map(|s| clean_text(s, MAX_LABEL_CHARS))
                    .unwrap_or_else(|| "Unknown wake source".into());
                let det = self
                    .reason
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .or_else(|| self.manufacturer.as_deref().filter(|s| !s.is_empty()))
                    .map(|s| clean_text(s, MAX_DETAIL_CHARS))
                    .filter(|s| !s.is_empty() && *s != lbl);
                (lbl, det)
            }
        };

        let explain = explain_source(kind, &label, detail.as_deref());
        Some(WakeSource { kind, label, detail, explain })
    }
}

/// Parses `powercfg /lastwake` stdout.
pub fn parse_last_wake(raw: &str) -> Result<(WakeStatus, Vec<WakeSource>), String> {
    if raw.len() > MAX_OUTPUT_BYTES {
        return Err("Windows' wake report was too large to read".into());
    }
    let mut history_count: Option<u32> = None;
    let mut source_count: Option<u32> = None;
    let mut sources: Vec<WakeSource> = Vec::new();
    let mut current: Option<RawBlock> = None;

    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(n) = parse_count(trimmed, "Wake History Count") {
            history_count = Some(n);
            continue;
        }
        if let Some(n) = parse_count(trimmed, "Wake Source Count") {
            source_count = Some(n);
            continue;
        }
        if trimmed.get(..12).is_some_and(|s| s.eq_ignore_ascii_case("Wake History")) && trimmed.contains('[') {
            continue;
        }
        if trimmed.get(..11).is_some_and(|s| s.eq_ignore_ascii_case("Wake Source")) && trimmed.contains('[') {
            if let Some(block) = current.take() {
                if let Some(src) = block.into_source() {
                    if sources.len() < MAX_WAKE_SOURCES {
                        sources.push(src);
                    }
                }
            }
            current = Some(RawBlock::new());
            continue;
        }

        if let Some(block) = current.as_mut() {
            if let Some(v) = field_after(trimmed, "Type") {
                block.source_type = Some(v.to_string());
            } else if let Some(v) = field_after(trimmed, "Friendly Name") {
                block.friendly_name = Some(v.to_string());
            } else if let Some(v) = field_after(trimmed, "Description") {
                block.description = Some(v.to_string());
            } else if let Some(v) = field_after(trimmed, "Instance Path") {
                block.instance_path = Some(v.to_string());
            } else if let Some(v) = field_after(trimmed, "Manufacturer") {
                block.manufacturer = Some(v.to_string());
            } else if let Some(v) = field_after(trimmed, "Owner") {
                block.owner = Some(v.to_string());
            } else if let Some(v) = field_after(trimmed, "Owner Supplied Reason") {
                block.reason = Some(v.to_string());
            } else if !trimmed.contains(':') {
                block.extra_lines.push(trimmed.to_string());
            }
        }
    }

    if let Some(block) = current.take() {
        if let Some(src) = block.into_source() {
            if sources.len() < MAX_WAKE_SOURCES {
                sources.push(src);
            }
        }
    }

    if !sources.is_empty() {
        return Ok((WakeStatus::Found, sources));
    }
    if history_count == Some(0) {
        return Ok((WakeStatus::NoHistory, Vec::new()));
    }
    if source_count == Some(0) || history_count.is_some_and(|n| n > 0) {
        return Ok((WakeStatus::NoSource, Vec::new()));
    }
    Err("Windows' last-wake output wasn't in a format TweakHawk recognizes".into())
}

/// Parses `powercfg /devicequery wake_armed` stdout into a clean, deduplicated list.
pub fn parse_wake_armed(raw: &str) -> Result<Vec<String>, String> {
    if raw.len() > MAX_OUTPUT_BYTES {
        return Err("Windows' wake-device list was too large to read".into());
    }
    let mut out: Vec<String> = Vec::new();
    for line in raw.lines() {
        let name = clean_text(line, 160);
        if name.is_empty() || name.eq_ignore_ascii_case("NONE") {
            continue;
        }
        if out.iter().any(|existing| existing.eq_ignore_ascii_case(&name)) {
            continue;
        }
        out.push(name);
        if out.len() >= MAX_ARMED_DEVICES {
            break;
        }
    }
    Ok(out)
}

/// Builds the full `WakeCard` from the two read-only `powercfg` calls.
pub fn card(last_wake: Result<String, String>, wake_armed: Result<String, String>) -> WakeCard {
    let (status, sources, error) = match last_wake.and_then(|raw| parse_last_wake(&raw)) {
        Ok((st, srcs)) => (st, srcs, None),
        Err(e) => (WakeStatus::Unknown, Vec::new(), Some(e)),
    };
    let (armed, armed_error) = match wake_armed.and_then(|raw| parse_wake_armed(&raw)) {
        Ok(list) => (list, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    WakeCard {
        status,
        sources,
        armed,
        armed_error,
        error,
        source: SOURCE.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_zero_wake_history() {
        let c = card(Ok("Wake History Count - 0\r\n".into()), Ok("NONE\r\n".into()));
        assert_eq!(c.status, WakeStatus::NoHistory);
        assert!(c.sources.is_empty());
        assert!(c.armed.is_empty());
        assert!(c.error.is_none());
        assert!(c.armed_error.is_none());
    }

    #[test]
    fn parses_modern_standby_wake_with_zero_sources() {
        let raw = "Wake History Count - 1\nWake History [0]\n  Wake Source Count - 0\n";
        let c = card(Ok(raw.into()), Ok("Intel(R) Wi-Fi 7 BE211 320MHz\nUSB4 Root Router (1.0)\n".into()));
        assert_eq!(c.status, WakeStatus::NoSource);
        assert!(c.sources.is_empty());
        assert_eq!(c.armed, vec!["Intel(R) Wi-Fi 7 BE211 320MHz", "USB4 Root Router (1.0)"]);
    }

    #[test]
    fn parses_device_wake_with_friendly_name_and_network_explanation() {
        let raw = "\
Wake History Count - 1
Wake History [0]
  Wake Source Count - 1
  Wake Source [0]
    Type: Device
    Instance Path: PCI\\VEN_8086&DEV_15F3&SUBSYS_00008086&REV_03\\4&1234
    Friendly Name: Intel(R) Ethernet Controller (3) I225-V
    Description: Intel(R) Ethernet Controller (3) I225-V
    Manufacturer: Intel
";
        let c = card(Ok(raw.into()), Ok("Intel(R) Ethernet Controller (3) I225-V\n".into()));
        assert_eq!(c.status, WakeStatus::Found);
        assert_eq!(c.sources.len(), 1);
        let src = &c.sources[0];
        assert_eq!(src.kind, WakeKind::Device);
        assert_eq!(src.label, "Intel(R) Ethernet Controller (3) I225-V");
        assert!(src.detail.is_none(), "manufacturer already in label");
        assert!(src.explain.contains("network adapter"), "{}", src.explain);
        assert!(!src.explain.contains('\u{2014}'), "no em dash");
    }

    #[test]
    fn parses_fixed_feature_power_button() {
        let raw = "\
Wake History Count - 1
Wake History [0]
  Wake Source Count - 1
  Wake Source [0]
    Type: Fixed Feature
    Power Button
";
        let (st, srcs) = parse_last_wake(raw).unwrap();
        assert_eq!(st, WakeStatus::Found);
        assert_eq!(srcs.len(), 1);
        assert_eq!(srcs[0].kind, WakeKind::PowerButton);
        assert_eq!(srcs[0].label, "Power Button");
        assert!(srcs[0].explain.contains("power button"));
    }

    #[test]
    fn parses_wake_timer_with_task_name() {
        let raw = "\
Wake History Count - 1
Wake History [0]
  Wake Source Count - 1
  Wake Source [0]
    Type: Wake Timer
    Owner: [SERVICE] \\Device\\HarddiskVolume3\\Windows\\System32\\svchost.exe (SystemEventsBroker)
    Owner Supplied Reason: Windows will execute 'NT TASK\\Microsoft\\Windows\\UpdateOrchestrator\\Universal Orchestrator Start' scheduled task that requested waking the computer.
";
        let (st, srcs) = parse_last_wake(raw).unwrap();
        assert_eq!(st, WakeStatus::Found);
        assert_eq!(srcs[0].kind, WakeKind::Timer);
        assert_eq!(srcs[0].label, "Scheduled task: Universal Orchestrator Start");
        assert!(srcs[0].detail.as_deref().is_some_and(|d| d.contains("UpdateOrchestrator")));
        assert!(srcs[0].explain.contains("scheduled task"));
    }

    #[test]
    fn parses_multiple_sources_and_deduplicates_armed_devices() {
        let raw = "\
Wake History Count - 1
Wake History [0]
  Wake Source Count - 2
  Wake Source [0]
    Type: Device
    Friendly Name: HID-compliant mouse
    Manufacturer: Microsoft
  Wake Source [1]
    Type: Fixed Feature
    Power Button
";
        let armed = "HID-compliant mouse\nhid-compliant mouse\n\nHID Keyboard Device\nNONE\n";
        let c = card(Ok(raw.into()), Ok(armed.into()));
        assert_eq!(c.status, WakeStatus::Found);
        assert_eq!(c.sources.len(), 2);
        assert_eq!(c.sources[0].label, "HID-compliant mouse");
        assert_eq!(c.sources[0].detail.as_deref(), Some("Microsoft"));
        assert!(c.sources[0].explain.contains("mouse, keyboard, or USB"));
        assert_eq!(c.sources[1].label, "Power Button");
        assert_eq!(c.armed, vec!["HID-compliant mouse", "HID Keyboard Device"]);
    }

    #[test]
    fn handles_errors_unrecognized_output_and_size_caps() {
        let c = card(Err("powercfg failed".into()), Err("powercfg failed".into()));
        assert_eq!(c.status, WakeStatus::Unknown);
        assert_eq!(c.error.as_deref(), Some("powercfg failed"));
        assert_eq!(c.armed_error.as_deref(), Some("powercfg failed"));

        let weird = parse_last_wake("something completely unexpected");
        assert!(weird.is_err());

        let huge = "x".repeat(MAX_OUTPUT_BYTES + 1);
        assert!(parse_last_wake(&huge).is_err());
        assert!(parse_wake_armed(&huge).is_err());
    }

    #[test]
    fn strips_control_chars_and_caps_armed_count() {
        let mut lines = String::new();
        for i in 0..50 {
            lines.push_str(&format!("Device\x07 #{i}\n"));
        }
        let armed = parse_wake_armed(&lines).unwrap();
        assert_eq!(armed.len(), MAX_ARMED_DEVICES);
        assert_eq!(armed[0], "Device #0");
    }

    #[test]
    fn handles_multibyte_utf8_without_panicking() {
        // Multi-byte UTF-8 characters crossing byte indices 11, 12, 17, and 18
        // (e.g. non-English Windows output or device names with ® / ™ / CJK).
        let localized = "\
Aktivierungsverlaufsanzahl - 1
Reaktivierungsverlauf [0]
  Reaktivierungsquellenanzahl - 1
  日本語テスト文字の行 [0]
  1234567890®12345™678
";
        assert!(parse_last_wake(localized).is_err());

        let english_with_unicode = "\
Wake History Count - 1
Wake History [0]
  Wake Source Count - 1
  Wake Source [0]
    Type: Device
    Friendly Name: Intel® Wi-Fi™ Réseau 日本語
    Manufacturer: Intel® Corporation™
";
        let (st, srcs) = parse_last_wake(english_with_unicode).unwrap();
        assert_eq!(st, WakeStatus::Found);
        assert_eq!(srcs.len(), 1);
        assert_eq!(srcs[0].label, "Intel® Wi-Fi™ Réseau 日本語");
    }

    #[test]
    fn other_kind_falls_back_when_friendly_name_is_empty() {
        let raw = "\
Wake History Count - 1
Wake History [0]
  Wake Source Count - 1
  Wake Source [0]
    Type: ACPI
    Friendly Name:
    Description: ACPI Wake Alarm
    Manufacturer:
";
        let (st, srcs) = parse_last_wake(raw).unwrap();
        assert_eq!(st, WakeStatus::Found);
        assert_eq!(srcs.len(), 1);
        assert_eq!(srcs[0].kind, WakeKind::Other);
        assert_eq!(srcs[0].label, "ACPI Wake Alarm");
        assert!(srcs[0].detail.is_none());
    }

    #[test]
    fn no_em_dashes_in_constants_or_explanations() {
        assert!(!SOURCE.contains('\u{2014}'));
        assert!(!READ_ONLY_NOTE.contains('\u{2014}'));
        for (k, lbl) in [
            (WakeKind::PowerButton, "Power Button"),
            (WakeKind::PowerButton, "Lid"),
            (WakeKind::Timer, "Wake timer"),
            (WakeKind::Device, "Wi-Fi"),
            (WakeKind::Device, "USB mouse"),
            (WakeKind::Device, "PCI bridge"),
            (WakeKind::Other, "ACPI"),
        ] {
            assert!(!explain_source(k, lbl, None).contains('\u{2014}'));
        }
    }
}
