//! Crash explainer: turns recent Windows Event Log crash entries
//! (Application Error, Application Hang, Windows Error Reporting, Display TDR
//! resets, unexpected Kernel-Power restarts, and BugCheck stop codes) into
//! plain-word explanations of the likely cause and safe next steps.
//!
//! Strictly read-only: never changes drivers, overclocks, Windows settings,
//! or event logs. None of this calls Windows; `platform/windows/crashes.rs`
//! reads the event log XML and passes it here.

use std::collections::HashMap;

/// How many days back the explainer looks.
pub const WINDOW_DAYS: u32 = 14;
/// Maximum number of grouped crash cards returned to the UI.
pub const MAX_SHOWN: usize = 12;

/// One raw crash-related event parsed from Windows Event Log XML.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RawCrashEvent {
    pub channel: String,
    pub provider: String,
    pub event_id: u32,
    /// ISO-8601 UTC timestamp from `<TimeCreated SystemTime='...'/>`.
    pub time_created: String,
    /// Faulting application or game executable, when present.
    pub app_name: String,
    /// Faulting DLL, driver, or component, when present.
    pub module_name: String,
    /// Exception code (e.g. `0xc0000005`), DXGI code, or BSOD/LKE code.
    pub exception_code: String,
    /// WER event bucket type (e.g. `APPCRASH`, `LiveKernelEvent`, `BlueScreen`).
    pub bucket_type: String,
}

/// One grouped, plain-word crash explanation for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct ExplainedCrash {
    pub id: String,
    pub time: String,
    pub app: String,
    pub module: String,
    pub code: String,
    /// `"gpuDriver"`, `"antiCheat"`, `"memory"`, `"runtime"`, `"appHang"`,
    /// `"powerLoss"`, `"blueScreen"`, `"hardware"`, or `"appCrash"`.
    pub kind: String,
    /// `"warn"` or `"info"`.
    pub severity: String,
    pub title: String,
    pub cause: String,
    pub tip: String,
    pub count: u32,
}

/// Everything the Crash explainer card needs.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct CrashReport {
    pub window_days: u32,
    pub total_events: u32,
    pub crashes: Vec<ExplainedCrash>,
    pub log_error: Option<String>,
}

impl Default for CrashReport {
    fn default() -> Self {
        Self {
            window_days: WINDOW_DAYS,
            total_events: 0,
            crashes: Vec::new(),
            log_error: None,
        }
    }
}

/// Strips control characters and trims to at most `max_chars`.
fn clean(text: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for ch in text.trim().chars() {
        if ch.is_control() {
            continue;
        }
        out.push(ch);
        if out.chars().count() >= max_chars {
            break;
        }
    }
    out.trim().to_string()
}

/// Unescapes the five standard XML character entities.
fn unescape_xml(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
}

/// Extracts an attribute value (`attr='...'` or `attr="..."`) inside a tag slice.
fn attr_value<'a>(tag: &'a str, attr: &str) -> Option<&'a str> {
    for quote in ['\'', '"'] {
        let needle = format!("{attr}={quote}");
        if let Some(start) = tag.find(&needle) {
            let rest = &tag[start + needle.len()..];
            if let Some(end) = rest.find(quote) {
                return Some(&rest[..end]);
            }
        }
    }
    None
}

/// Extracts the text between `<tag ...>` and `</tag>`.
fn tag_text<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let after = &xml[start + open.len()..];
    // Ensure tag boundary (space, '>', or '/')
    let first = after.as_bytes().first().copied()?;
    if first != b'>' && first != b' ' && first != b'\t' && first != b'/' {
        return None;
    }
    let gt = after.find('>')?;
    if gt > 0 && after.as_bytes()[gt - 1] == b'/' {
        return Some("");
    }
    let body = &after[gt + 1..];
    let close = format!("</{tag}>");
    let end = body.find(&close)?;
    Some(&body[..end])
}

/// Extracts the opening tag `<tag ...>` itself so attributes can be read.
fn opening_tag<'a>(xml: &'a str, tag: &str) -> Option<&'a str> {
    let open = format!("<{tag}");
    let start = xml.find(&open)?;
    let rest = &xml[start..];
    let end = rest.find('>')?;
    Some(&rest[..=end])
}

/// Parses all `<Data ...>value</Data>` entries inside `<EventData>...</EventData>`.
/// Returns `(optional Name attribute, unescaped value)` in document order.
fn parse_event_data(xml: &str) -> Vec<(Option<String>, String)> {
    let Some(ed_start) = xml.find("<EventData") else {
        return Vec::new();
    };
    let rest = &xml[ed_start..];
    let ed_end = rest.find("</EventData>").unwrap_or(rest.len());
    let section = &rest[..ed_end];

    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(rel) = section[pos..].find("<Data") {
        let start = pos + rel;
        let tail = &section[start..];
        let Some(gt) = tail.find('>') else { break };
        let tag = &tail[..=gt];
        let name = attr_value(tag, "Name").map(unescape_xml);
        if gt > 0 && tail.as_bytes()[gt - 1] == b'/' {
            out.push((name, String::new()));
            pos = start + gt + 1;
            continue;
        }
        let body = &tail[gt + 1..];
        if let Some(close) = body.find("</Data>") {
            let val = unescape_xml(&body[..close]);
            out.push((name, val));
            pos = start + gt + 1 + close + "</Data>".len();
        } else {
            break;
        }
    }
    out
}

fn data_by_name<'a>(items: &'a [(Option<String>, String)], names: &[&str]) -> Option<&'a str> {
    for want in names {
        if let Some((_, v)) = items.iter().find(|(n, _)| n.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(want))) {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

fn data_at(items: &[(Option<String>, String)], idx: usize) -> &str {
    items.get(idx).map(|(_, v)| v.trim()).unwrap_or("")
}

/// Takes just the filename from a Windows path like `C:\Windows\System32\nvwgf2umx.dll`.
fn basename(raw: &str) -> String {
    let trimmed = raw.trim().trim_matches('"');
    let file = trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed);
    clean(file, 80)
}

/// Normalizes a hex exception or stop code to lowercase `0x...` when possible.
fn normalize_code(raw: &str) -> String {
    let s = clean(raw, 32);
    if s.is_empty() {
        return String::new();
    }
    // Extract first 0x... token if surrounded by text (e.g. BugCheck string "0x00000116 (0x..., ...)")
    if let Some(tok) = s.split_whitespace().next() {
        let lower = tok.to_ascii_lowercase();
        if lower.starts_with("0x") && lower.len() > 2 && lower[2..].chars().all(|c| c.is_ascii_hexdigit()) {
            return lower;
        }
        if tok.len() >= 3 && tok.len() <= 8 && tok.chars().all(|c| c.is_ascii_hexdigit()) {
            // Plain hex like "c0000005" or LiveKernelEvent code "141"
            if tok.len() == 8 {
                return format!("0x{}", lower);
            }
            return lower;
        }
    }
    s
}

/// True if a WER Event 1001 `EventName` is an actual crash, hang, GPU reset, or BSOD.
fn is_crash_wer_bucket(bucket: &str) -> bool {
    let b = bucket.trim().to_ascii_lowercase();
    if b.is_empty() {
        return false;
    }
    matches!(
        b.as_str(),
        "appcrash"
            | "moappcrash"
            | "bex"
            | "bex64"
            | "apphangb1"
            | "apphangxprocb1"
            | "moapphang"
            | "livekernelevent"
            | "bluescreen"
            | "clr20r3"
            | "inpagecoherenceerror"
            | "stowed_exception"
    ) || b.contains("crash")
        || b.contains("hang")
        || b.contains("bluescreen")
}

/// Parses one Windows Event Log XML string into a `RawCrashEvent`.
/// Returns `None` for non-crash or malformed events.
pub fn parse_event_xml(channel: &str, xml: &str) -> Option<RawCrashEvent> {
    let provider_tag = opening_tag(xml, "Provider")?;
    let provider = clean(&unescape_xml(attr_value(provider_tag, "Name")?), 96);
    let event_id: u32 = tag_text(xml, "EventID")?.trim().parse().ok()?;
    let time_tag = opening_tag(xml, "TimeCreated")?;
    let time_created = clean(attr_value(time_tag, "SystemTime")?, 40);
    let data = parse_event_data(xml);

    let mut raw = RawCrashEvent {
        channel: clean(channel, 32),
        provider: provider.clone(),
        event_id,
        time_created,
        ..RawCrashEvent::default()
    };

    match (provider.as_str(), event_id) {
        ("Application Error", 1000) => {
            let app = data_by_name(&data, &["AppName", "ApplicationName"]).unwrap_or_else(|| data_at(&data, 0));
            let module = data_by_name(&data, &["ModuleName"]).unwrap_or_else(|| data_at(&data, 3));
            let code = data_by_name(&data, &["ExceptionCode"]).unwrap_or_else(|| data_at(&data, 6));
            raw.app_name = basename(app);
            raw.module_name = basename(module);
            raw.exception_code = normalize_code(code);
            if raw.app_name.is_empty() {
                return None;
            }
            Some(raw)
        }
        ("Application Hang", 1002) => {
            let app = data_by_name(&data, &["AppName", "ApplicationName"]).unwrap_or_else(|| data_at(&data, 0));
            raw.app_name = basename(app);
            if raw.app_name.is_empty() {
                return None;
            }
            Some(raw)
        }
        ("Windows Error Reporting", 1001) => {
            let bucket = data_by_name(&data, &["EventName"]).unwrap_or_else(|| data_at(&data, 2));
            if !is_crash_wer_bucket(bucket) {
                return None;
            }
            raw.bucket_type = clean(bucket, 48);
            let p1 = data_by_name(&data, &["P1"]).unwrap_or_else(|| data_at(&data, 5));
            let p4 = data_by_name(&data, &["P4"]).unwrap_or_else(|| data_at(&data, 8));
            let p7 = data_by_name(&data, &["P7"]).unwrap_or_else(|| data_at(&data, 11));
            let lower_bucket = raw.bucket_type.to_ascii_lowercase();
            if lower_bucket == "livekernelevent" || lower_bucket == "bluescreen" {
                raw.exception_code = normalize_code(p1);
            } else {
                raw.app_name = basename(p1);
                raw.module_name = basename(p4);
                raw.exception_code = normalize_code(p7);
            }
            Some(raw)
        }
        ("Display", 4101) => {
            let driver = data_at(&data, 0);
            raw.module_name = basename(driver);
            Some(raw)
        }
        ("Microsoft-Windows-Kernel-Power", 41) => {
            let bugcheck = data_by_name(&data, &["BugcheckCode"]).unwrap_or("");
            if !bugcheck.is_empty() && bugcheck != "0" {
                if let Ok(n) = bugcheck.parse::<u32>() {
                    raw.exception_code = format!("0x{n:08x}");
                }
            }
            Some(raw)
        }
        ("BugCheck", 1001) | ("Microsoft-Windows-WER-SystemErrorReporting", 1001) => {
            let param = data_by_name(&data, &["param1", "BugcheckCode"]).unwrap_or_else(|| data_at(&data, 0));
            raw.exception_code = normalize_code(param);
            Some(raw)
        }
        _ => None,
    }
}

fn is_gpu_driver_module(module_lower: &str) -> bool {
    const GPU_PREFIXES: &[&str] = &[
        "nvlddmkm", "nvwgf2um", "nvd3dum", "nvoglv", "nvgpucomp", "nvapi", "nvcuda",
        "amdkmdag", "amdwddmg", "amdxc", "atidxx", "aticfx", "atio6axx",
        "igdkmd", "igd10", "igd12", "igc64", "igdumdim",
        "d3d11", "d3d12", "dxgi", "vulkan-1", "opengl32",
    ];
    GPU_PREFIXES.iter().any(|p| module_lower.starts_with(p))
}

fn is_anticheat_module(module_lower: &str, app_lower: &str) -> bool {
    const AC_TOKENS: &[&str] = &[
        "vgk", "vgc", "easyanticheat", "bedaisy", "beservice", "faceit",
        "ricochet", "randgrid", "mhyprot", "xhunter", "equ8", "nprotect",
    ];
    AC_TOKENS.iter().any(|t| module_lower.contains(t) || app_lower.contains(t))
}

fn is_runtime_module(module_lower: &str) -> bool {
    const RT_PREFIXES: &[&str] = &[
        "vcruntime", "msvcp", "msvcr", "ucrtbase", "clr", "coreclr", "mscor",
    ];
    RT_PREFIXES.iter().any(|p| module_lower.starts_with(p))
}

fn is_dxgi_code(code_lower: &str) -> bool {
    matches!(code_lower, "0x887a0005" | "0x887a0006" | "0x887a0007" | "0x887a0020")
}

/// Short, normalized hex stop code without leading zeros (e.g. `0x00000116` -> `116`).
fn short_hex(code: &str) -> String {
    let trimmed = code.trim().to_ascii_lowercase();
    let hex = trimmed.strip_prefix("0x").unwrap_or(&trimmed);
    let stripped = hex.trim_start_matches('0');
    if stripped.is_empty() {
        "0".to_string()
    } else {
        stripped.to_string()
    }
}

struct Classification {
    app: String,
    kind: &'static str,
    severity: &'static str,
    title: String,
    cause: String,
    tip: String,
}

fn classify(ev: &RawCrashEvent) -> Classification {
    let app_display = if ev.app_name.is_empty() { String::new() } else { ev.app_name.clone() };
    let app_lower = ev.app_name.to_ascii_lowercase();
    let mod_lower = ev.module_name.to_ascii_lowercase();
    let code_lower = ev.exception_code.to_ascii_lowercase();
    let bucket_lower = ev.bucket_type.to_ascii_lowercase();

    // 1. Display Event 4101 — Windows restarted the graphics driver (TDR)
    if ev.provider == "Display" && ev.event_id == 4101 {
        let drv = if ev.module_name.is_empty() { "the graphics driver".to_string() } else { ev.module_name.clone() };
        return Classification {
            app: "Graphics driver".into(),
            kind: "gpuDriver",
            severity: "warn",
            title: "Graphics driver reset".into(),
            cause: format!("Windows restarted {drv} because the graphics card stopped answering for more than two seconds. Games usually freeze or close when this happens."),
            tip: "Try stock GPU clocks (turn off any overclock or undervolt), check GPU temperatures, and update your graphics driver. TweakHawk never changes drivers or overclocks.".into(),
        };
    }

    // 2. WER LiveKernelEvent (141 / 117 / 193 / 1b8 = GPU timeout; 144 = USB)
    if bucket_lower == "livekernelevent" {
        let short = short_hex(&code_lower);
        if matches!(short.as_str(), "141" | "117" | "193" | "1b8") {
            return Classification {
                app: "Graphics driver".into(),
                kind: "gpuDriver",
                severity: "warn",
                title: format!("Graphics hardware timeout (code {short})"),
                cause: "Windows recorded a graphics driver or hardware timeout. Common causes are an unstable GPU overclock or undervolt, overheating, power delivery limits, or a driver bug.".into(),
                tip: "Test at stock GPU settings, check temperatures and power cables, and install a clean graphics driver update. TweakHawk never changes drivers or overclocks.".into(),
            };
        }
        if short == "144" {
            return Classification {
                app: "USB device".into(),
                kind: "hardware",
                severity: "info",
                title: "USB device stopped responding (code 144)".into(),
                cause: "A USB hub or plugged-in device failed to answer Windows in time, which can cause brief freezes or disconnects.".into(),
                tip: "Try plugging your mouse, headset, or hub into a different USB port on the back of the PC.".into(),
            };
        }
        return Classification {
            app: "Windows kernel".into(),
            kind: "hardware",
            severity: "info",
            title: if short.is_empty() { "Windows hardware or driver hiccup".into() } else { format!("Windows hardware or driver hiccup (code {short})") },
            cause: "Windows recovered from a low-level driver or hardware error without a full restart.".into(),
            tip: "If this repeats while gaming, update your graphics and chipset drivers and test with stock clocks.".into(),
        };
    }

    // 3. BugCheck / BSOD
    if ev.provider == "BugCheck"
        || ev.provider == "Microsoft-Windows-WER-SystemErrorReporting"
        || bucket_lower == "bluescreen"
    {
        let short = short_hex(&code_lower);
        let (title, cause, tip) = match short.as_str() {
            "116" | "119" => (
                format!("Blue screen: graphics driver froze (0x{short})"),
                "Windows restarted because the graphics driver failed to reset in time.",
                "Remove any GPU overclock or undervolt, check GPU cooling, and do a clean graphics driver reinstall. TweakHawk never changes drivers or overclocks.",
            ),
            "124" => (
                "Blue screen: CPU or hardware error (0x124)".into(),
                "The CPU, RAM, or a PCIe device reported a serious hardware error. Unstable CPU undervolts, overclocks, or overheating are common triggers.",
                "Reset any CPU overclock, undervolt, or BIOS memory profile (XMP/EXPO) back to defaults to test stability. TweakHawk never touches BIOS settings.",
            ),
            "1a" | "50" | "3b" | "d1" => (
                format!("Blue screen: memory or driver error (0x{short})"),
                "Windows hit an invalid memory read or a driver bug. Unstable RAM settings (XMP/EXPO) or an outdated driver are the usual culprits.",
                "Update graphics, network, and anti-cheat drivers. If it keeps happening, run Windows Memory Diagnostic or test with RAM at stock speed.",
            ),
            "101" => (
                "Blue screen: CPU core stopped answering (0x101)".into(),
                "One of the CPU cores stopped responding in time, most often from an unstable CPU overclock, undervolt, or motherboard BIOS bug.",
                "Test with stock CPU voltage and clocks, and check if your motherboard has a newer BIOS update. TweakHawk never touches BIOS settings.",
            ),
            _ => (
                if code_lower.is_empty() {
                    "Blue screen restart".into()
                } else {
                    format!("Blue screen restart ({code_lower})")
                },
                "Windows hit a critical system or driver error and restarted to protect your data.",
                "Check for recent driver updates (graphics, chipset, anti-cheat) and undo any recent overclock or undervolt.",
            ),
        };
        return Classification {
            app: "Windows".into(),
            kind: "blueScreen",
            severity: "warn",
            title,
            cause: cause.into(),
            tip: tip.into(),
        };
    }

    // 4. Kernel-Power Event 41 — unexpected shutdown / hard freeze
    if ev.provider == "Microsoft-Windows-Kernel-Power" && ev.event_id == 41 {
        return Classification {
            app: "Windows".into(),
            kind: "powerLoss",
            severity: "warn",
            title: "PC restarted unexpectedly".into(),
            cause: "Windows booted after losing power or being forced off without a clean shutdown (such as a hard freeze, power cut, or holding the power button).".into(),
            tip: "If the PC shut off by itself under load, check CPU/GPU temperatures and power supply cables. Occasional entries after a manual force-restart are normal.".into(),
        };
    }

    // 5. Application Hang (1002 or WER AppHang)
    if (ev.provider == "Application Hang" && ev.event_id == 1002) || bucket_lower.contains("hang") {
        let who = if app_display.is_empty() { "An app".into() } else { app_display.clone() };
        return Classification {
            app: who.clone(),
            kind: "appHang",
            severity: "info",
            title: format!("{who} stopped responding"),
            cause: format!("{who} froze and stopped answering Windows, so it had to be closed. Heavy shader loading, a stalled disk, or an overlay conflict can cause this."),
            tip: "Try closing extra overlays (Discord, GeForce, RivaTuner) while playing and make sure your game drive has free space.".into(),
        };
    }

    // 6. Application Error (1000) or WER APPCRASH/BEX
    let who = if app_display.is_empty() { "An app".into() } else { app_display.clone() };

    if is_gpu_driver_module(&mod_lower) || is_dxgi_code(&code_lower) {
        let detail = if !ev.module_name.is_empty() {
            format!("inside graphics component {}", ev.module_name)
        } else {
            format!("with graphics error {code_lower}")
        };
        return Classification {
            app: who.clone(),
            kind: "gpuDriver",
            severity: "warn",
            title: format!("{who} crashed in the graphics driver"),
            cause: format!("{who} closed unexpectedly {detail}. This usually points to a graphics driver bug, an unstable GPU overclock/undervolt, or an overlay hooking the game."),
            tip: "Update your graphics driver, turn off any GPU overclock or undervolt, and try disabling extra overlays for this game. TweakHawk never changes drivers or overclocks.".into(),
        };
    }

    if is_anticheat_module(&mod_lower, &app_lower) {
        return Classification {
            app: who.clone(),
            kind: "antiCheat",
            severity: "warn",
            title: format!("{who} crashed with anti-cheat"),
            cause: "The crash points to an anti-cheat driver or service. Outdated anti-cheat files, another overlay, or a conflicting background tool can trigger this.".into(),
            tip: "Verify the game's files in its launcher, restart Windows so the anti-cheat driver reloads cleanly, and close extra overlays.".into(),
        };
    }

    if is_runtime_module(&mod_lower) || code_lower == "0xc0000135" || code_lower == "0xe0434352" {
        return Classification {
            app: who.clone(),
            kind: "runtime",
            severity: "info",
            title: format!("{who} hit a missing or broken runtime"),
            cause: "The crash happened inside a shared Windows or C++/.NET library that the game relies on, or a required file was missing.".into(),
            tip: "Verify the game's files in Steam or its launcher, and repair the Microsoft Visual C++ Redistributable if it keeps happening.".into(),
        };
    }

    if matches!(code_lower.as_str(), "0xc0000005" | "0xc0000409" | "0xc00000fd") {
        let reason = match code_lower.as_str() {
            "0xc0000005" => "tried to read or write memory it wasn't allowed to touch (access violation)",
            "0xc0000409" => "stopped after a memory safety check failed",
            _ => "ran out of stack memory",
        };
        return Classification {
            app: who.clone(),
            kind: "memory",
            severity: "warn",
            title: format!("{who} crashed with a memory error"),
            cause: format!("{who} {reason}. This is often a game bug, a corrupt game file, an overlay hook, or unstable RAM settings (XMP/EXPO)."),
            tip: "Verify the game's files in its launcher first. If several different games crash the same way, test with RAM at stock speed.".into(),
        };
    }

    Classification {
        app: who.clone(),
        kind: "appCrash",
        severity: "info",
        title: format!("{who} crashed"),
        cause: if !ev.module_name.is_empty() && !ev.module_name.eq_ignore_ascii_case(&who) {
            format!("{who} closed unexpectedly inside {}. A game bug, corrupt game file, or conflicting overlay is the usual cause.", ev.module_name)
        } else {
            format!("{who} closed unexpectedly. A game bug, corrupt game file, or conflicting overlay is the usual cause.")
        },
        tip: "Verify the game's files in its launcher and try running without extra overlays if it repeats.".into(),
    }
}

/// Turns raw Windows Event Log crash entries into a grouped, newest-first
/// plain-word `CrashReport`.
pub fn explain_crashes(events: &[RawCrashEvent]) -> CrashReport {
    let mut grouped: HashMap<String, ExplainedCrash> = HashMap::new();
    let mut total_events = 0u32;

    for ev in events {
        let c = classify(ev);
        total_events = total_events.saturating_add(1);
        let key = format!(
            "{}|{}|{}|{}",
            c.app.to_ascii_lowercase(),
            c.kind,
            ev.module_name.to_ascii_lowercase(),
            ev.exception_code.to_ascii_lowercase()
        );
        match grouped.get_mut(&key) {
            Some(existing) => {
                existing.count = existing.count.saturating_add(1);
                if ev.time_created > existing.time {
                    existing.time = ev.time_created.clone();
                }
            }
            None => {
                grouped.insert(
                    key.clone(),
                    ExplainedCrash {
                        id: key,
                        time: ev.time_created.clone(),
                        app: c.app,
                        module: ev.module_name.clone(),
                        code: ev.exception_code.clone(),
                        kind: c.kind.into(),
                        severity: c.severity.into(),
                        title: c.title,
                        cause: c.cause,
                        tip: c.tip,
                        count: 1,
                    },
                );
            }
        }
    }

    let mut crashes: Vec<ExplainedCrash> = grouped.into_values().collect();
    // Newest first, then higher count, then alphabetical for deterministic order.
    crashes.sort_by(|a, b| {
        b.time
            .cmp(&a.time)
            .then_with(|| b.count.cmp(&a.count))
            .then_with(|| a.title.cmp(&b.title))
    });
    crashes.truncate(MAX_SHOWN);

    CrashReport {
        window_days: WINDOW_DAYS,
        total_events,
        crashes,
        log_error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const APP_ERROR_GPU_XML: &str = r#"<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='Application Error'/>
    <EventID>1000</EventID>
    <TimeCreated SystemTime='2026-12-12T20:15:00.000Z'/>
  </System>
  <EventData>
    <Data Name='AppName'>cs2.exe</Data>
    <Data Name='AppVersion'>0.0.0.0</Data>
    <Data Name='AppTimeStamp'>65000000</Data>
    <Data Name='ModuleName'>nvwgf2umx.dll</Data>
    <Data Name='ModuleVersion'>32.0.15.6636</Data>
    <Data Name='ModuleTimeStamp'>65000001</Data>
    <Data Name='ExceptionCode'>c0000005</Data>
  </EventData>
</Event>"#;

    const DISPLAY_TDR_XML: &str = r#"<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='Display'/>
    <EventID>4101</EventID>
    <TimeCreated SystemTime='2026-12-13T10:00:00.000Z'/>
  </System>
  <EventData>
    <Data>nvlddmkm</Data>
    <Data></Data>
  </EventData>
</Event>"#;

    const KERNEL_POWER_XML: &str = r#"<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='Microsoft-Windows-Kernel-Power'/>
    <EventID>41</EventID>
    <TimeCreated SystemTime='2026-12-11T09:00:00.000Z'/>
  </System>
  <EventData>
    <Data Name='BugcheckCode'>0</Data>
  </EventData>
</Event>"#;

    const WER_NOISE_XML: &str = r#"<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='Windows Error Reporting'/>
    <EventID>1001</EventID>
    <TimeCreated SystemTime='2026-12-13T11:00:00.000Z'/>
  </System>
  <EventData>
    <Data>12345</Data>
    <Data>5</Data>
    <Data>RADAR_PRE_LEAK_64</Data>
    <Data>Not available</Data>
    <Data>0</Data>
    <Data>chrome.exe</Data>
  </EventData>
</Event>"#;

    const WER_LKE_141_XML: &str = r#"<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='Windows Error Reporting'/>
    <EventID>1001</EventID>
    <TimeCreated SystemTime='2026-12-13T12:00:00.000Z'/>
  </System>
  <EventData>
    <Data>12345</Data>
    <Data>0</Data>
    <Data>LiveKernelEvent</Data>
    <Data>Not available</Data>
    <Data>0</Data>
    <Data>141</Data>
  </EventData>
</Event>"#;

    const BUGCHECK_116_XML: &str = r#"<Event xmlns='http://schemas.microsoft.com/win/2004/08/events/event'>
  <System>
    <Provider Name='BugCheck'/>
    <EventID>1001</EventID>
    <TimeCreated SystemTime='2026-12-10T18:30:00.000Z'/>
  </System>
  <EventData>
    <Data Name='param1'>0x00000116 (0xfffffa800, 0xfffff8800, 0x0, 0x2)</Data>
  </EventData>
</Event>"#;

    #[test]
    fn parses_application_error_and_explains_gpu_driver_crash() {
        let ev = parse_event_xml("Application", APP_ERROR_GPU_XML).expect("should parse");
        assert_eq!(ev.app_name, "cs2.exe");
        assert_eq!(ev.module_name, "nvwgf2umx.dll");
        assert_eq!(ev.exception_code, "0xc0000005");

        let report = explain_crashes(&[ev]);
        assert_eq!(report.total_events, 1);
        assert_eq!(report.crashes.len(), 1);
        let c = &report.crashes[0];
        assert_eq!(c.kind, "gpuDriver");
        assert_eq!(c.severity, "warn");
        assert!(c.title.contains("cs2.exe"));
        assert!(c.cause.contains("nvwgf2umx.dll"));
        assert!(c.tip.contains("never changes drivers or overclocks"));
    }

    #[test]
    fn parses_display_tdr_and_kernel_power_and_bugcheck() {
        let tdr = parse_event_xml("System", DISPLAY_TDR_XML).expect("tdr");
        let kp = parse_event_xml("System", KERNEL_POWER_XML).expect("kp");
        let bsod = parse_event_xml("System", BUGCHECK_116_XML).expect("bsod");
        let lke = parse_event_xml("Application", WER_LKE_141_XML).expect("lke");

        assert!(parse_event_xml("Application", WER_NOISE_XML).is_none(), "non-crash WER noise must be ignored");

        let report = explain_crashes(&[kp, bsod, tdr, lke]);
        assert_eq!(report.total_events, 4);
        assert_eq!(report.crashes.len(), 4);
        // Sorted newest first: lke (Dec 13 12:00), tdr (Dec 13 10:00), kp (Dec 11), bsod (Dec 10)
        assert_eq!(report.crashes[0].kind, "gpuDriver");
        assert!(report.crashes[0].title.contains("141"));
        assert_eq!(report.crashes[1].title, "Graphics driver reset");
        assert_eq!(report.crashes[2].kind, "powerLoss");
        assert_eq!(report.crashes[3].kind, "blueScreen");
        assert!(report.crashes[3].title.contains("0x116"));
    }

    #[test]
    fn groups_duplicate_crashes_and_keeps_latest_time() {
        let e1 = RawCrashEvent {
            channel: "Application".into(),
            provider: "Application Error".into(),
            event_id: 1000,
            time_created: "2026-12-10T10:00:00Z".into(),
            app_name: "Valorant.exe".into(),
            module_name: "Valorant.exe".into(),
            exception_code: "0xc0000005".into(),
            bucket_type: String::new(),
        };
        let mut e2 = e1.clone();
        e2.time_created = "2026-12-13T15:00:00Z".into();

        let report = explain_crashes(&[e1, e2]);
        assert_eq!(report.total_events, 2);
        assert_eq!(report.crashes.len(), 1);
        assert_eq!(report.crashes[0].count, 2);
        assert_eq!(report.crashes[0].time, "2026-12-13T15:00:00Z");
        assert_eq!(report.crashes[0].kind, "memory");
    }

    #[test]
    fn classifies_anticheat_runtime_and_hang() {
        let ac = RawCrashEvent {
            provider: "Application Error".into(),
            event_id: 1000,
            time_created: "2026-12-13T01:00:00Z".into(),
            app_name: "FortniteClient.exe".into(),
            module_name: "EasyAntiCheat_EOS.dll".into(),
            exception_code: "0xc0000005".into(),
            ..RawCrashEvent::default()
        };
        let rt = RawCrashEvent {
            provider: "Application Error".into(),
            event_id: 1000,
            time_created: "2026-12-13T02:00:00Z".into(),
            app_name: "Starfield.exe".into(),
            module_name: "vcruntime140.dll".into(),
            exception_code: "0xc0000005".into(),
            ..RawCrashEvent::default()
        };
        let hang = RawCrashEvent {
            provider: "Application Hang".into(),
            event_id: 1002,
            time_created: "2026-12-13T03:00:00Z".into(),
            app_name: "eldenring.exe".into(),
            ..RawCrashEvent::default()
        };
        let report = explain_crashes(&[ac, rt, hang]);
        assert_eq!(report.crashes[0].kind, "appHang");
        assert_eq!(report.crashes[1].kind, "runtime");
        assert_eq!(report.crashes[2].kind, "antiCheat");
    }

    #[test]
    fn caps_output_at_max_shown() {
        let events: Vec<RawCrashEvent> = (0..20)
            .map(|i| RawCrashEvent {
                provider: "Application Error".into(),
                event_id: 1000,
                time_created: format!("2026-12-13T00:{i:02}:00Z"),
                app_name: format!("game{i}.exe"),
                ..RawCrashEvent::default()
            })
            .collect();
        let report = explain_crashes(&events);
        assert_eq!(report.total_events, 20);
        assert_eq!(report.crashes.len(), MAX_SHOWN);
    }
}
