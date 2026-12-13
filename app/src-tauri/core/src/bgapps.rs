//! The Background apps tab: Chrome, Edge, Discord and Wallpaper Engine while
//! you play. This file holds the parts that need no Windows: which values
//! each card may set, what a card shows, the careful edit of Discord's
//! settings file, the app families for the cost meter, and the Wallpaper
//! Engine names. The Windows side (src/platform/windows/bgapps.rs) reads the
//! PC, backs up first, makes the change and reads it back.
//!
//! The rules:
//! - Chrome and Edge are changed only through their own policies, the way
//!   the "browser-bg" fix does it. A value is only written when it isn't set
//!   yet, or when TweakHawk set it itself (its original is in backup.json).
//!   A value a policy set is left alone, and the card says so.
//! - Discord has no policies. The one setting it keeps in a file on the PC,
//!   hardware acceleration in %APPDATA%\discord\settings.json, is changed
//!   only while Discord is closed (it writes the file back when it quits),
//!   and only that one key. Everything else in Discord lives in the app or
//!   on your account, so the tab lists it as steps you do in Discord.
//! - Wallpaper Engine has its own command line ("-control stop" and
//!   "-control play"). Game mode can stop it while you play and start it
//!   again after, only when TweakHawk stopped it.
//!
//! Sources (Dec 12, 2026):
//! - https://chromium.googlesource.com/chromium/src/+/main/components/policy/resources/templates/policy_definitions/Miscellaneous/HighEfficiencyModeEnabled.yaml
//! - https://chromium.googlesource.com/chromium/src/+/main/components/policy/resources/templates/policy_definitions/Miscellaneous/MemorySaverModeSavings.yaml
//! - https://learn.microsoft.com/en-us/deployedge/microsoft-edge-browser-policies/hardwareaccelerationmodeenabled
//! - https://learn.microsoft.com/en-us/deployedge/microsoft-edge-browser-policies/sleepingtabsenabled
//! - https://learn.microsoft.com/en-us/deployedge/microsoft-edge-browser-policies/sleepingtabstimeout
//! - https://help.wallpaperengine.io/en/functionality/cli.html

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::backup::RegData;
use crate::paths::{CHROME_POLICY, EDGE_POLICY};
use crate::preview::RegTarget;

/// Chrome's Memory Saver: 1 on, 0 off. Chrome 108 and newer.
pub const MEMORY_SAVER: &str = "HighEfficiencyModeEnabled";
/// How hard Memory Saver works: 0 moderate, 1 balanced, 2 maximum. Chrome 126 and newer.
pub const MEMORY_SAVER_LEVEL: &str = "MemorySaverModeSavings";
/// Chrome's and Edge's "Use graphics acceleration when available": 1 on, 0 off.
pub const HW_ACCEL: &str = "HardwareAccelerationModeEnabled";
/// Edge's sleeping tabs: 1 on, 0 off. On by default.
pub const SLEEPING_TABS: &str = "SleepingTabsEnabled";
/// Seconds before an idle Edge tab goes to sleep. Edge takes only its own list.
pub const SLEEPING_TABS_TIMEOUT: &str = "SleepingTabsTimeout";
/// The timeouts Edge accepts, in seconds. Its default is 7200 (2 hours).
pub const SLEEP_TIMEOUTS: [u32; 9] = [30, 300, 900, 1800, 3600, 7200, 10800, 21600, 43200];
/// What TweakHawk sets: 5 minutes.
pub const SLEEP_AFTER: u32 = 300;

/// The cards that change something, by id.
pub const CARD_IDS: [&str; 6] = ["chrome-memsaver", "chrome-hwaccel", "edge-sleeping-tabs", "edge-hwaccel", "discord-hwaccel", "wallpaper-stop"];

/// The policy cards' names, the same as History shows.
pub fn card_name(id: &str) -> &'static str {
    match id {
        "chrome-memsaver" => "Chrome Memory Saver",
        "chrome-hwaccel" => "Chrome graphics acceleration",
        "edge-sleeping-tabs" => "Edge sleeping tabs",
        "edge-hwaccel" => "Edge graphics acceleration",
        "discord-hwaccel" => "Discord hardware acceleration",
        "wallpaper-stop" => "Stop Wallpaper Engine while you play",
        _ => "Background app",
    }
}

/// Every registry value the policy cards may set: (card, path, name).
pub const POLICY_PLACES: [(&str, &str, &str); 6] = [
    ("chrome-memsaver", CHROME_POLICY, MEMORY_SAVER),
    ("chrome-memsaver", CHROME_POLICY, MEMORY_SAVER_LEVEL),
    ("chrome-hwaccel", CHROME_POLICY, HW_ACCEL),
    ("edge-sleeping-tabs", EDGE_POLICY, SLEEPING_TABS),
    ("edge-sleeping-tabs", EDGE_POLICY, SLEEPING_TABS_TIMEOUT),
    ("edge-hwaccel", EDGE_POLICY, HW_ACCEL),
];

/// The registry places of one policy card.
pub fn card_places(card: &str) -> Vec<(&'static str, &'static str)> {
    POLICY_PLACES.iter().filter(|(c, _, _)| *c == card).map(|(_, p, n)| (*p, *n)).collect()
}

/// The backup entry ids of one policy card, for its own Undo.
pub fn card_entry_ids(card: &str) -> Vec<String> {
    card_places(card).iter().map(|(p, n)| crate::backup::registry_id(p, n)).collect()
}

pub fn is_policy_card(card: &str) -> bool {
    POLICY_PLACES.iter().any(|(c, _, _)| *c == card)
}

/// What the Windows side read for the policy cards.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PolicyReads {
    /// Installed (listed under App Paths). None = not read.
    pub chrome: Option<bool>,
    pub edge: Option<bool>,
    /// Each value of `POLICY_PLACES` now, in the same order. None = not set.
    pub values: Vec<Option<u32>>,
    /// Each value's original is in backup.json, so TweakHawk set it.
    pub ours: Vec<bool>,
    /// Windows wouldn't let TweakHawk read one of them, or one holds
    /// something other than a number: why.
    pub problem: Option<String>,
}

impl PolicyReads {
    fn index(&self, card: &str) -> Vec<usize> {
        POLICY_PLACES.iter().enumerate().filter(|(_, (c, _, _))| *c == card).map(|(i, _)| i).collect()
    }
    fn value(&self, i: usize) -> Option<u32> {
        self.values.get(i).copied().flatten()
    }
    fn is_ours(&self, i: usize) -> bool {
        self.ours.get(i).copied().unwrap_or(false)
    }
    /// A value of this card that a policy (not TweakHawk) set.
    fn managed(&self, card: &str) -> bool {
        self.index(card).into_iter().any(|i| self.value(i).is_some() && !self.is_ours(i))
    }
    fn installed(&self, card: &str) -> Option<bool> {
        if card.starts_with("chrome") {
            self.chrome
        } else {
            self.edge
        }
    }
}

/// One card as the tab shows it.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Card {
    pub id: String,
    /// "default" (the app's own setting, TweakHawk set nothing), "on",
    /// "max", "off", "managed" (a policy someone else set), "missing" (the
    /// app isn't installed), "closed" (Discord: close it first) or "unknown".
    pub state: String,
    /// One line: what's set now, in words.
    pub detail: String,
    /// TweakHawk set it, so the card's Undo has something to put back.
    pub ours: bool,
}

fn card(id: &str, state: &str, detail: impl Into<String>, ours: bool) -> Card {
    Card { id: id.into(), state: state.into(), detail: detail.into(), ours }
}

fn app_of(card: &str) -> &'static str {
    if card.starts_with("chrome") {
        "Chrome"
    } else if card.starts_with("edge") {
        "Edge"
    } else if card.starts_with("discord") {
        "Discord"
    } else {
        "Wallpaper Engine"
    }
}

/// What one policy card shows.
pub fn policy_card(id: &str, r: &PolicyReads) -> Card {
    let app = app_of(id);
    if let Some(why) = &r.problem {
        return card(id, "unknown", format!("Couldn't read {app}'s policies: {why}"), false);
    }
    match r.installed(id) {
        Some(true) => {}
        Some(false) => return card(id, "missing", format!("{app} isn't installed on this PC."), false),
        None => return card(id, "unknown", format!("Couldn't tell whether {app} is installed."), false),
    }
    if r.managed(id) {
        return card(id, "managed", format!("A policy on this PC already sets this for {app}, so TweakHawk leaves it alone."), false);
    }
    let idx = r.index(id);
    let ours = idx.iter().any(|&i| r.is_ours(i) && r.value(i).is_some());
    let v = |n: usize| idx.get(n).and_then(|&i| r.value(i));
    match id {
        "chrome-memsaver" => match (v(0), v(1)) {
            (Some(1), Some(2)) => card(id, "max", "On, maximum: idle tabs go to sleep soonest.", ours),
            (Some(1), _) => card(id, "on", "On, balanced: idle tabs go to sleep.", ours),
            (Some(0), _) => card(id, "off", "Off.", ours),
            _ => card(id, "default", "Chrome's own setting (Settings > Performance).", ours),
        },
        "chrome-hwaccel" | "edge-hwaccel" => match v(0) {
            Some(0) => card(id, "off", format!("Off: {app} draws pages and video on the CPU. Takes effect after {app} restarts."), ours),
            Some(_) => card(id, "on", "On.", ours),
            None => card(id, "default", format!("{app}'s own setting (on unless you changed it)."), ours),
        },
        "edge-sleeping-tabs" => match (v(0), v(1)) {
            (Some(1), Some(t)) => card(id, "on", format!("On: idle tabs sleep after {}.", timeout_text(t)), ours),
            (Some(1), None) => card(id, "on", "On.", ours),
            (Some(_), _) => card(id, "off", "Off.", ours),
            (None, _) => card(id, "default", "Edge's own setting (on, tabs sleep after 2 hours unless you changed it).", ours),
        },
        _ => card(id, "unknown", "", false),
    }
}

/// "5 minutes", "2 hours", "30 seconds".
pub fn timeout_text(secs: u32) -> String {
    let plural = |n: u32, one: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") };
    if secs >= 3600 && secs.is_multiple_of(3600) {
        plural(secs / 3600, "hour")
    } else if secs >= 60 && secs.is_multiple_of(60) {
        plural(secs / 60, "minute")
    } else {
        plural(secs, "second")
    }
}

/// The choices each policy card takes.
pub fn choices(card: &str) -> &'static [&'static str] {
    match card {
        "chrome-memsaver" => &["on", "max"],
        "chrome-hwaccel" | "edge-hwaccel" => &["off"],
        "edge-sleeping-tabs" => &["on"],
        "discord-hwaccel" => &["off"],
        _ => &[],
    }
}

/// The values to write for a policy card and choice. Only values that aren't
/// set, or that TweakHawk set itself, are written; a value already at the
/// new number is left out. An error says why nothing may change.
pub fn policy_targets(id: &str, choice: &str, r: &PolicyReads) -> Result<Vec<RegTarget>, String> {
    if !is_policy_card(id) {
        return Err(format!("{} isn't a browser policy", card_name(id)));
    }
    if !choices(id).contains(&choice) {
        return Err(format!("\"{choice}\" isn't a choice for {}", card_name(id)));
    }
    let app = app_of(id);
    if let Some(why) = &r.problem {
        return Err(format!("Windows wouldn't let TweakHawk read {app}'s policies ({why}), so nothing changed"));
    }
    if r.installed(id) != Some(true) {
        return Err(format!("{app} isn't installed, so nothing changed"));
    }
    if r.managed(id) {
        return Err(format!("a policy on this PC already sets this for {app}, so TweakHawk left it alone"));
    }
    let wanted: Vec<(&'static str, &'static str, u32)> = match (id, choice) {
        ("chrome-memsaver", "on") => vec![(CHROME_POLICY, MEMORY_SAVER, 1), (CHROME_POLICY, MEMORY_SAVER_LEVEL, 1)],
        ("chrome-memsaver", "max") => vec![(CHROME_POLICY, MEMORY_SAVER, 1), (CHROME_POLICY, MEMORY_SAVER_LEVEL, 2)],
        ("chrome-hwaccel", "off") => vec![(CHROME_POLICY, HW_ACCEL, 0)],
        ("edge-hwaccel", "off") => vec![(EDGE_POLICY, HW_ACCEL, 0)],
        ("edge-sleeping-tabs", "on") => vec![(EDGE_POLICY, SLEEPING_TABS, 1), (EDGE_POLICY, SLEEPING_TABS_TIMEOUT, SLEEP_AFTER)],
        _ => unreachable!("checked against choices()"),
    };
    let idx = r.index(id);
    Ok(wanted
        .into_iter()
        .enumerate()
        .filter(|(n, (_, _, new))| idx.get(*n).and_then(|&i| r.value(i)) != Some(*new))
        .map(|(_, (path, name, new))| RegTarget { setting: setting_text(name), path, name, new: RegData::Dword(new), only_if_set: false })
        .collect())
}

fn setting_text(name: &str) -> &'static str {
    match name {
        MEMORY_SAVER => "Memory Saver (policy, as administrator)",
        MEMORY_SAVER_LEVEL => "Memory Saver level (policy, as administrator)",
        HW_ACCEL => "Graphics acceleration (policy, as administrator)",
        SLEEPING_TABS => "Sleeping tabs (policy, as administrator)",
        SLEEPING_TABS_TIMEOUT => "Sleeping tabs timeout (policy, as administrator)",
        _ => "Browser policy",
    }
}

// ---------------------------------------------------------------------------
// Discord
// ---------------------------------------------------------------------------

/// The key Discord keeps hardware acceleration under. Missing = on.
pub const DISCORD_KEY: &str = "enableHardwareAcceleration";
/// Bigger than this isn't a settings file TweakHawk will edit.
pub const DISCORD_MAX_BYTES: usize = 256 * 1024;

/// The Discord builds TweakHawk looks for: (folder in %APPDATA%, program, name).
pub const DISCORD_BUILDS: [(&str, &str, &str); 3] = [
    ("discord", "Discord.exe", "Discord"),
    ("discordptb", "DiscordPTB.exe", "Discord PTB"),
    ("discordcanary", "DiscordCanary.exe", "Discord Canary"),
];

/// The build's program and name, only for a folder on the list.
pub fn discord_build(folder: &str) -> Option<(&'static str, &'static str, &'static str)> {
    DISCORD_BUILDS.iter().copied().find(|(f, _, _)| f.eq_ignore_ascii_case(folder))
}

/// One Discord build on this PC, for the card.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct DiscordInstall {
    pub folder: String,
    pub name: String,
    pub running: bool,
    /// Hardware acceleration from the file: true or false, None = the key
    /// isn't there (Discord's default, on).
    pub hw_accel: Option<bool>,
    /// TweakHawk changed it, so Undo has something to put back.
    pub ours: bool,
    /// Why the file couldn't be read or won't be edited, if so.
    pub problem: Option<String>,
}

/// What Discord's card shows, from every build found.
pub fn discord_card(builds: &[DiscordInstall]) -> Card {
    let id = "discord-hwaccel";
    if builds.is_empty() {
        return card(id, "missing", "Discord isn't installed for this Windows account.", false);
    }
    let ours = builds.iter().any(|b| b.ours);
    if let Some(b) = builds.iter().find(|b| b.problem.is_some()) {
        return card(id, "unknown", format!("{}: {}", b.name, b.problem.clone().unwrap_or_default()), ours);
    }
    let names = |list: Vec<&DiscordInstall>| list.iter().map(|b| b.name.clone()).collect::<Vec<_>>().join(", ");
    let off: Vec<&DiscordInstall> = builds.iter().filter(|b| b.hw_accel == Some(false)).collect();
    let running: Vec<&DiscordInstall> = builds.iter().filter(|b| b.running).collect();
    let state = if off.len() == builds.len() { "off" } else if off.is_empty() { "on" } else { "mixed" };
    let mut detail = match state {
        "off" => "Off: Discord draws on the CPU.".to_string(),
        "on" => "On (Discord's default).".to_string(),
        _ => format!("Off in {} only.", names(off)),
    };
    if !running.is_empty() {
        detail.push_str(&format!(" {} is open: quit it from the tray first, then press Refresh.", names(running)));
        return card(id, "closed", detail, ours);
    }
    card(id, state, detail, ours)
}

/// Discord's settings file in a few words, from its text: hardware
/// acceleration on or off (None = the key isn't there, so on).
pub fn discord_hw_accel(text: &str) -> Result<Option<bool>, String> {
    let doc = JsonDoc::parse(text)?;
    doc.bool_value(text, DISCORD_KEY)
}

/// Discord's settings text with hardware acceleration set to `on`, every
/// other key and the layout left as they were.
pub fn discord_set(text: &str, on: bool) -> Result<String, String> {
    set_json_bool(text, DISCORD_KEY, on)
}

/// Discord's settings text with the hardware acceleration key taken out,
/// for Undo when it wasn't there before.
pub fn discord_remove(text: &str) -> Result<String, String> {
    remove_json_key(text, DISCORD_KEY)
}

/// TweakHawk's backup of Discord's one setting (apps-backup.json), kept
/// apart from backup.json because the script reads that file too.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct AppsBackup {
    #[cfg_attr(feature = "serde", serde(default))]
    pub tool: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub discord: Vec<DiscordSaved>,
}

/// One Discord build's value before TweakHawk changed it.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct DiscordSaved {
    pub folder: String,
    /// The value before: None = the key wasn't there.
    pub before: Option<bool>,
    /// What TweakHawk set.
    pub set: bool,
}

impl AppsBackup {
    pub fn has(&self, folder: &str) -> bool {
        self.discord.iter().any(|d| d.folder.eq_ignore_ascii_case(folder))
    }
    /// Remembers the first original only, like backup.json. False for a
    /// folder that isn't a Discord build.
    pub fn record(&mut self, folder: &str, before: Option<bool>, set: bool) -> bool {
        if discord_build(folder).is_none() {
            return false;
        }
        if let Some(d) = self.discord.iter_mut().find(|d| d.folder.eq_ignore_ascii_case(folder)) {
            d.set = set;
            return true;
        }
        self.discord.push(DiscordSaved { folder: folder.to_ascii_lowercase(), before, set });
        true
    }
    pub fn remove(&mut self, folder: &str) {
        self.discord.retain(|d| !d.folder.eq_ignore_ascii_case(folder));
    }
    pub fn is_empty(&self) -> bool {
        self.discord.is_empty()
    }
}

/// What Undo does for one saved Discord build, given the value in the file
/// now. Someone who changed it in Discord since keeps their choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscordUndo {
    /// Put back this value.
    Set(bool),
    /// Take the key out (it wasn't there before).
    Remove,
    /// Already as it was, or changed in Discord since: nothing to write.
    Leave,
}

pub fn discord_undo(saved: &DiscordSaved, now: Option<bool>) -> DiscordUndo {
    if now == saved.before {
        return DiscordUndo::Leave;
    }
    if now != Some(saved.set) {
        return DiscordUndo::Leave;
    }
    match saved.before {
        Some(b) => DiscordUndo::Set(b),
        None => DiscordUndo::Remove,
    }
}

// A small, strict JSON reader: enough to find one top-level key in a
// settings file and change only its value. It refuses anything that isn't a
// well-formed object, so a damaged file is never made worse.

struct Member {
    key: String,
    key_start: usize,
    value_start: usize,
    value_end: usize,
}

struct JsonDoc {
    open: usize,
    close: usize,
    members: Vec<Member>,
}

const MAX_DEPTH: usize = 64;

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Reader<'a> {
    fn ws(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }
    fn peek(&self) -> Option<u8> {
        self.b.get(self.i).copied()
    }
    fn eat(&mut self, c: u8) -> Result<(), String> {
        if self.peek() == Some(c) {
            self.i += 1;
            Ok(())
        } else {
            Err(BAD_JSON.into())
        }
    }
    fn string(&mut self) -> Result<String, String> {
        self.eat(b'"')?;
        let start = self.i;
        loop {
            match self.peek() {
                None => return Err(BAD_JSON.into()),
                Some(b'"') => break,
                Some(b'\\') => {
                    self.i += 1;
                    match self.peek() {
                        Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => self.i += 1,
                        Some(b'u') => {
                            let hex = self.b.get(self.i + 1..self.i + 5).ok_or(BAD_JSON)?;
                            if !hex.iter().all(u8::is_ascii_hexdigit) {
                                return Err(BAD_JSON.into());
                            }
                            self.i += 5;
                        }
                        _ => return Err(BAD_JSON.into()),
                    }
                }
                Some(c) if c < 0x20 => return Err(BAD_JSON.into()),
                Some(_) => self.i += 1,
            }
        }
        let raw = std::str::from_utf8(&self.b[start..self.i]).map_err(|_| BAD_JSON)?.to_string();
        self.i += 1;
        Ok(raw)
    }
    fn number(&mut self) -> Result<(), String> {
        let digits = |r: &mut Reader| {
            let s = r.i;
            while r.peek().is_some_and(|c| c.is_ascii_digit()) {
                r.i += 1;
            }
            r.i > s
        };
        if self.peek() == Some(b'-') {
            self.i += 1;
        }
        if self.peek() == Some(b'0') {
            self.i += 1;
        } else if !digits(self) {
            return Err(BAD_JSON.into());
        }
        if self.peek() == Some(b'.') {
            self.i += 1;
            if !digits(self) {
                return Err(BAD_JSON.into());
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.i += 1;
            }
            if !digits(self) {
                return Err(BAD_JSON.into());
            }
        }
        Ok(())
    }
    fn word(&mut self, w: &[u8]) -> Result<(), String> {
        if self.b.get(self.i..self.i + w.len()) == Some(w) {
            self.i += w.len();
            Ok(())
        } else {
            Err(BAD_JSON.into())
        }
    }
    fn value(&mut self, depth: usize) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err(BAD_JSON.into());
        }
        match self.peek() {
            Some(b'{') => {
                self.object(depth + 1)?;
                Ok(())
            }
            Some(b'[') => {
                self.i += 1;
                self.ws();
                if self.peek() == Some(b']') {
                    self.i += 1;
                    return Ok(());
                }
                loop {
                    self.ws();
                    self.value(depth + 1)?;
                    self.ws();
                    match self.peek() {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(());
                        }
                        _ => return Err(BAD_JSON.into()),
                    }
                }
            }
            Some(b'"') => self.string().map(|_| ()),
            Some(b't') => self.word(b"true"),
            Some(b'f') => self.word(b"false"),
            Some(b'n') => self.word(b"null"),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => Err(BAD_JSON.into()),
        }
    }
    /// Reads an object and gives its members (only kept at the top).
    fn object(&mut self, depth: usize) -> Result<Vec<Member>, String> {
        self.eat(b'{')?;
        let mut members = Vec::new();
        self.ws();
        if self.peek() == Some(b'}') {
            self.i += 1;
            return Ok(members);
        }
        loop {
            self.ws();
            let key_start = self.i;
            let key = self.string()?;
            self.ws();
            self.eat(b':')?;
            self.ws();
            let value_start = self.i;
            self.value(depth)?;
            let value_end = self.i;
            if depth == 1 {
                members.push(Member { key, key_start, value_start, value_end });
            }
            self.ws();
            match self.peek() {
                Some(b',') => self.i += 1,
                Some(b'}') => {
                    self.i += 1;
                    return Ok(members);
                }
                _ => return Err(BAD_JSON.into()),
            }
        }
    }
}

const BAD_JSON: &str = "the settings file isn't the shape TweakHawk expects, so it was left alone";

impl JsonDoc {
    fn parse(text: &str) -> Result<JsonDoc, String> {
        if text.len() > DISCORD_MAX_BYTES {
            return Err("the settings file is bigger than a settings file should be, so it was left alone".into());
        }
        let b = text.as_bytes();
        let mut r = Reader { b, i: 0 };
        // A byte order mark at the very start is allowed and kept.
        if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
            r.i = 3;
        }
        r.ws();
        if r.peek() != Some(b'{') {
            return Err(BAD_JSON.into());
        }
        let open = r.i;
        let members = r.object(1)?;
        let close = r.i - 1;
        r.ws();
        if r.i != b.len() {
            return Err(BAD_JSON.into());
        }
        // The same key twice: which one Discord reads isn't certain.
        for (n, m) in members.iter().enumerate() {
            if members[..n].iter().any(|o| o.key == m.key) {
                return Err(format!("the settings file has \"{}\" twice, so it was left alone", m.key));
            }
        }
        Ok(JsonDoc { open, close, members })
    }
    fn find(&self, key: &str) -> Option<usize> {
        self.members.iter().position(|m| m.key == key)
    }
    fn bool_value(&self, text: &str, key: &str) -> Result<Option<bool>, String> {
        let Some(n) = self.find(key) else { return Ok(None) };
        let m = &self.members[n];
        match &text[m.value_start..m.value_end] {
            "true" => Ok(Some(true)),
            "false" => Ok(Some(false)),
            _ => Err(format!("\"{key}\" in the settings file isn't true or false, so it was left alone")),
        }
    }
}

/// `text` with the top-level `key` set to true or false. Every other byte
/// stays the same, except the new member when the key wasn't there.
pub fn set_json_bool(text: &str, key: &str, value: bool) -> Result<String, String> {
    let doc = JsonDoc::parse(text)?;
    let word = if value { "true" } else { "false" };
    doc.bool_value(text, key)?;
    if let Some(n) = doc.find(key) {
        let m = &doc.members[n];
        return Ok(format!("{}{}{}", &text[..m.value_start], word, &text[m.value_end..]));
    }
    let member = format!("\"{key}\": {word}");
    Ok(match doc.members.first() {
        // Before the first member, with the same indent as it.
        Some(first) => {
            let gap = &text[doc.open + 1..first.key_start];
            format!("{}{}{member},{gap}{}", &text[..doc.open + 1], gap, &text[first.key_start..])
        }
        None => format!("{}{member}{}", &text[..doc.open + 1], &text[doc.close..]),
    })
}

/// `text` without the top-level `key` (and the comma that went with it).
pub fn remove_json_key(text: &str, key: &str) -> Result<String, String> {
    let doc = JsonDoc::parse(text)?;
    let Some(n) = doc.find(key) else { return Ok(text.to_string()) };
    let m = &doc.members[n];
    let (from, to) = if n + 1 < doc.members.len() {
        (m.key_start, doc.members[n + 1].key_start)
    } else if n > 0 {
        (doc.members[n - 1].value_end, m.value_end)
    } else {
        (doc.open + 1, doc.close)
    };
    Ok(format!("{}{}", &text[..from], &text[to..]))
}

// ---------------------------------------------------------------------------
// Wallpaper Engine
// ---------------------------------------------------------------------------

/// Wallpaper Engine's own programs. Only these are ever run, from the
/// folder of the copy that's running.
pub const WALLPAPER_EXES: [&str; 2] = ["wallpaper64.exe", "wallpaper32.exe"];

pub fn is_wallpaper_exe(name: &str) -> bool {
    WALLPAPER_EXES.iter().any(|w| w.eq_ignore_ascii_case(name))
}

/// The file name at the end of a Windows path.
pub fn file_name(path: &str) -> &str {
    path.rsplit(['\\', '/']).next().unwrap_or(path)
}

/// Whether the running Wallpaper Engine at `path` may be started with
/// "-control stop" or "play". The name alone isn't enough: any program you
/// run can copy a file to %TEMP%\wallpaper64.exe and start it, and an
/// elevated TweakHawk would then run it as administrator.
///
/// So the file must sit inside a Program Files folder, or inside a Steam
/// library's steamapps\common folder. Elevated, Steam libraries don't count:
/// their list and folders are your own account's to change, so only Program
/// Files, which only administrators can write to, is trusted then.
pub fn wallpaper_path_allowed(path: &str, program_files: &[String], steam_libraries: &[String], elevated: bool) -> bool {
    let path = path.replace('/', "\\");
    // Plain drive paths only: no network share, no \\?\ form, no "." or "..".
    if path.starts_with('\\') || !is_wallpaper_exe(file_name(&path)) {
        return false;
    }
    if path.split('\\').any(|part| part == "." || part == ".." || part.is_empty()) {
        return false;
    }
    let lower = path.to_ascii_lowercase();
    let inside = |root: &str, below: &str| {
        let root = root.replace('/', "\\");
        let root = root.trim_end_matches('\\');
        // A root of just "C:" or less would trust a whole drive.
        if root.len() < 4 || root.starts_with('\\') {
            return false;
        }
        lower.starts_with(&format!("{}\\{below}", root.to_ascii_lowercase()))
    };
    if program_files.iter().any(|r| inside(r, "")) {
        return true;
    }
    !elevated && steam_libraries.iter().any(|r| inside(r, "steamapps\\common\\"))
}

/// Wallpaper Engine for the card.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct WallpaperState {
    pub running: bool,
    /// Game mode stopped it and will start it again.
    pub stopped_by_us: bool,
}

/// Game mode's note for Wallpaper Engine.
pub fn wallpaper_note(stopped: bool, played: bool) -> &'static str {
    match (stopped, played) {
        (true, _) => "Wallpaper Engine is stopped while you play.",
        (_, true) => "Wallpaper Engine is back on.",
        _ => "",
    }
}

// ---------------------------------------------------------------------------
// The cost meter
// ---------------------------------------------------------------------------

/// The app families the cost meter adds up, by program name.
pub const FAMILIES: [(&str, &[&str]); 7] = [
    ("Chrome", &["chrome.exe"]),
    ("Edge", &["msedge.exe"]),
    ("Discord", &["discord.exe", "discordptb.exe", "discordcanary.exe"]),
    ("Steam (web pages)", &["steamwebhelper.exe"]),
    ("Spotify", &["spotify.exe"]),
    ("Wallpaper Engine", &["wallpaper64.exe", "wallpaper32.exe", "webwallpaper32.exe", "webwallpaper64.exe"]),
    ("Epic Games Launcher", &["epicgameslauncher.exe", "epicwebhelper.exe"]),
];

pub fn family_of(name: &str) -> Option<&'static str> {
    FAMILIES.iter().find(|(_, exes)| exes.iter().any(|e| e.eq_ignore_ascii_case(name))).map(|(f, _)| *f)
}

/// One app family's use right now.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct CostRow {
    pub family: String,
    /// How many processes.
    pub count: u32,
    /// Private memory, bytes.
    pub ram: u64,
    /// Percent of the whole CPU. None on the first reading.
    pub cpu: Option<f32>,
    /// Percent of the graphics card. None when Windows has no GPU counters.
    pub gpu: Option<f32>,
}

/// The process id in a GPU Engine counter's name, like
/// "pid_1234_luid_0x00000000_0x0000C2A5_phys_0_eng_0_engtype_3D", and its engine type.
pub fn gpu_instance(name: &str) -> Option<(u32, &str)> {
    let rest = name.strip_prefix("pid_")?;
    let pid: u32 = rest.split('_').next()?.parse().ok()?;
    let engine = name.rsplit_once("engtype_").map_or("", |(_, e)| e);
    Some((pid, engine))
}

/// GPU percent for a set of processes, the way Task Manager adds it up: each
/// engine type summed over the processes, then the busiest type, at most 100.
pub fn gpu_for(readings: &[(String, f64)], pids: &[u32]) -> f32 {
    let mut by_type: Vec<(&str, f64)> = Vec::new();
    for (name, value) in readings {
        let Some((pid, engine)) = gpu_instance(name) else { continue };
        if !pids.contains(&pid) || !value.is_finite() || *value <= 0.0 {
            continue;
        }
        match by_type.iter_mut().find(|(e, _)| *e == engine) {
            Some((_, v)) => *v += value,
            None => by_type.push((engine, *value)),
        }
    }
    let top = by_type.iter().map(|(_, v)| *v).fold(0.0, f64::max).min(100.0);
    ((top * 10.0).round() / 10.0) as f32
}

/// The report the tab reads.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct BgAppsReport {
    /// Running as administrator: the Chrome and Edge cards need it.
    pub admin: bool,
    pub cards: Vec<Card>,
    pub discord: Vec<DiscordInstall>,
    pub wallpaper: WallpaperState,
}

/// What a change on the tab did.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct BgAppsResult {
    /// True when something changed (or was put back).
    pub changed: bool,
    pub note: String,
    pub report: BgAppsReport,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reads(values: [Option<u32>; 6], ours: [bool; 6]) -> PolicyReads {
        PolicyReads { chrome: Some(true), edge: Some(true), values: values.to_vec(), ours: ours.to_vec(), problem: None }
    }

    const NONE6: [Option<u32>; 6] = [None; 6];
    const NO6: [bool; 6] = [false; 6];

    #[test]
    fn places_line_up_with_cards() {
        for (c, _, _) in POLICY_PLACES {
            assert!(CARD_IDS.contains(&c));
            assert!(is_policy_card(c));
            assert!(!choices(c).is_empty());
        }
        assert!(!is_policy_card("discord-hwaccel"));
        assert_eq!(card_entry_ids("chrome-memsaver").len(), 2);
        assert_eq!(card_entry_ids("edge-hwaccel"), [crate::backup::registry_id(EDGE_POLICY, HW_ACCEL)]);
    }

    #[test]
    fn memory_saver_writes_only_what_is_not_set() {
        let r = reads(NONE6, NO6);
        let t = policy_targets("chrome-memsaver", "max", &r).unwrap();
        assert_eq!(t.iter().map(|x| (x.name, x.new.clone())).collect::<Vec<_>>(), [(MEMORY_SAVER, RegData::Dword(1)), (MEMORY_SAVER_LEVEL, RegData::Dword(2))]);
        assert!(t.iter().all(|x| x.path == CHROME_POLICY));
        let on = policy_targets("chrome-memsaver", "on", &r).unwrap();
        assert_eq!(on[1].new, RegData::Dword(1));
        assert_eq!(policy_card("chrome-memsaver", &r).state, "default");

        // TweakHawk set it to on; maximum only changes the level.
        let mine = reads([Some(1), Some(1), None, None, None, None], [true, true, false, false, false, false]);
        assert_eq!(policy_card("chrome-memsaver", &mine).state, "on");
        assert!(policy_card("chrome-memsaver", &mine).ours);
        let t = policy_targets("chrome-memsaver", "max", &mine).unwrap();
        assert_eq!(t.len(), 1);
        assert_eq!((t[0].name, &t[0].new), (MEMORY_SAVER_LEVEL, &RegData::Dword(2)));
        assert!(policy_targets("chrome-memsaver", "on", &mine).unwrap().is_empty(), "already on");
    }

    #[test]
    fn a_policy_someone_else_set_is_left_alone() {
        let theirs = reads([Some(0), None, None, None, None, None], NO6);
        assert_eq!(policy_card("chrome-memsaver", &theirs).state, "managed");
        assert!(policy_targets("chrome-memsaver", "on", &theirs).unwrap_err().contains("left it alone"));
        // Only that card: the others still work.
        assert_eq!(policy_card("chrome-hwaccel", &theirs).state, "default");
        assert_eq!(policy_targets("chrome-hwaccel", "off", &theirs).unwrap().len(), 1);
        // Half theirs, half ours is still theirs.
        let half = reads([Some(1), Some(2), None, None, None, None], [true, false, false, false, false, false]);
        assert_eq!(policy_card("chrome-memsaver", &half).state, "managed");
    }

    #[test]
    fn missing_or_unread_apps_change_nothing() {
        let mut r = reads(NONE6, NO6);
        r.chrome = Some(false);
        assert_eq!(policy_card("chrome-memsaver", &r).state, "missing");
        assert!(policy_targets("chrome-hwaccel", "off", &r).is_err());
        assert_eq!(policy_card("edge-hwaccel", &r).state, "default", "Edge is still there");
        r.edge = None;
        assert_eq!(policy_card("edge-hwaccel", &r).state, "unknown");
        let mut blocked = reads(NONE6, NO6);
        blocked.problem = Some("access denied".into());
        assert_eq!(policy_card("edge-sleeping-tabs", &blocked).state, "unknown");
        assert!(policy_targets("edge-sleeping-tabs", "on", &blocked).is_err());
    }

    #[test]
    fn choices_are_checked() {
        let r = reads(NONE6, NO6);
        assert!(policy_targets("chrome-hwaccel", "on", &r).is_err(), "TweakHawk only turns it off");
        assert!(policy_targets("chrome-memsaver", "off", &r).is_err(), "Off is Undo");
        assert!(policy_targets("discord-hwaccel", "off", &r).is_err(), "not a policy card");
        assert!(policy_targets("nope", "on", &r).is_err());
    }

    #[test]
    fn edge_sleeping_tabs_and_graphics() {
        let r = reads(NONE6, NO6);
        let t = policy_targets("edge-sleeping-tabs", "on", &r).unwrap();
        assert_eq!(t.iter().map(|x| (x.name, x.new.clone())).collect::<Vec<_>>(), [(SLEEPING_TABS, RegData::Dword(1)), (SLEEPING_TABS_TIMEOUT, RegData::Dword(300))]);
        assert!(SLEEP_TIMEOUTS.contains(&SLEEP_AFTER));
        let set = reads([None, None, None, Some(1), Some(300), Some(0)], [false, false, false, true, true, true]);
        let c = policy_card("edge-sleeping-tabs", &set);
        assert_eq!((c.state.as_str(), c.detail.as_str()), ("on", "On: idle tabs sleep after 5 minutes."));
        assert_eq!(policy_card("edge-hwaccel", &set).state, "off");
        assert!(policy_card("edge-hwaccel", &set).detail.contains("restarts"));
        assert_eq!(timeout_text(7200), "2 hours");
        assert_eq!(timeout_text(30), "30 seconds");
        assert_eq!(timeout_text(60), "1 minute");
    }

    #[test]
    fn undo_only_puts_back_numbers_these_policies_take() {
        use crate::parse::undo_may_write_value as ok;
        let d = |n| Some(RegData::Dword(n));
        assert!(ok(CHROME_POLICY, MEMORY_SAVER, d(1).as_ref()));
        assert!(ok(CHROME_POLICY, MEMORY_SAVER_LEVEL, d(2).as_ref()));
        assert!(!ok(CHROME_POLICY, MEMORY_SAVER_LEVEL, d(3).as_ref()));
        assert!(ok(EDGE_POLICY, HW_ACCEL, d(0).as_ref()));
        assert!(!ok(EDGE_POLICY, HW_ACCEL, d(5).as_ref()));
        assert!(ok(EDGE_POLICY, SLEEPING_TABS_TIMEOUT, d(7200).as_ref()));
        assert!(!ok(EDGE_POLICY, SLEEPING_TABS_TIMEOUT, d(301).as_ref()));
        assert!(!ok(CHROME_POLICY, SLEEPING_TABS, d(1).as_ref()), "Edge's name, not Chrome's");
        assert!(!ok(CHROME_POLICY, MEMORY_SAVER, Some(&RegData::Str("1".into()))));
        // Every value a card writes can be put back or deleted, and the
        // recovery kit keeps it.
        let r = PolicyReads { chrome: Some(true), edge: Some(true), values: vec![None; 6], ours: vec![false; 6], problem: None };
        for (c, path, name) in POLICY_PLACES {
            assert!(ok(path, name, None), "{name}");
            for choice in choices(c) {
                for t in policy_targets(c, choice, &r).unwrap() {
                    assert!(ok(t.path, t.name, Some(&t.new)), "{} {}", t.path, t.name);
                    let mut b = crate::backup::Backup::new("PC");
                    assert!(b.record_registry(t.path, t.name, None));
                    let (checked, skipped) = crate::recovery::checked_backup(&b);
                    assert_eq!((checked.entries.len(), skipped), (1, 0), "the recovery kit keeps {}", t.name);
                }
            }
        }
    }

    const DISCORD: &str = "{\n  \"IS_MAXIMIZED\": false,\n  \"WINDOW_BOUNDS\": {\n    \"x\": 10,\n    \"y\": -4.5e2\n  },\n  \"chromiumSwitches\": {},\n  \"enableHardwareAcceleration\": true\n}";

    #[test]
    fn discord_file_changes_only_its_key() {
        assert_eq!(discord_hw_accel(DISCORD), Ok(Some(true)));
        let off = discord_set(DISCORD, false).unwrap();
        assert_eq!(off, DISCORD.replace("\"enableHardwareAcceleration\": true", "\"enableHardwareAcceleration\": false"));
        assert_eq!(discord_hw_accel(&off), Ok(Some(false)));
        // Taken out again: the file reads as Discord's default.
        let removed = discord_remove(&off).unwrap();
        assert_eq!(discord_hw_accel(&removed), Ok(None));
        assert!(removed.ends_with("\"chromiumSwitches\": {}\n}"), "{removed}");
    }

    #[test]
    fn discord_key_is_added_and_removed_cleanly() {
        let plain = "{\n  \"IS_MAXIMIZED\": true\n}";
        let added = discord_set(plain, false).unwrap();
        assert_eq!(added, "{\n  \"enableHardwareAcceleration\": false,\n  \"IS_MAXIMIZED\": true\n}");
        assert_eq!(discord_remove(&added).unwrap(), plain, "Undo gives the same file back");
        assert_eq!(discord_set("{}", false).unwrap(), "{\"enableHardwareAcceleration\": false}");
        assert_eq!(discord_remove("{\"enableHardwareAcceleration\": false}").unwrap(), "{}");
        let bom = "\u{feff}{\"a\": 1}";
        assert_eq!(discord_set(bom, false).unwrap(), "\u{feff}{\"enableHardwareAcceleration\": false,\"a\": 1}");
        // Removing a key that isn't there changes nothing.
        assert_eq!(discord_remove(plain).unwrap(), plain);
    }

    #[test]
    fn a_damaged_or_odd_discord_file_is_left_alone() {
        for bad in ["", "[]", "{", "{\"a\": }", "{\"a\": 1,}", "{\"a\" 1}", "{\"a\": tru}", "{\"a\": 01}", "{\"a\": \"x\n\"}", "{} {}", "{\"a\": \"\\q\"}", "null"] {
            assert!(discord_set(bad, false).is_err(), "{bad:?}");
        }
        assert!(discord_set("{\"enableHardwareAcceleration\": \"yes\"}", false).is_err());
        assert!(discord_hw_accel("{\"enableHardwareAcceleration\": 1}").is_err());
        assert!(discord_set("{\"enableHardwareAcceleration\": true, \"enableHardwareAcceleration\": false}", false).unwrap_err().contains("twice"));
        let deep = format!("{{\"a\": {}{}}}", "[".repeat(100), "]".repeat(100));
        assert!(discord_set(&deep, false).is_err());
        let big = format!("{{\"a\": \"{}\"}}", "x".repeat(DISCORD_MAX_BYTES));
        assert!(discord_set(&big, false).is_err());
        // Nested keys with the same name don't count.
        let nested = "{\"x\": {\"enableHardwareAcceleration\": true}}";
        assert_eq!(discord_hw_accel(nested), Ok(None));
        assert_eq!(discord_set(nested, false).unwrap(), "{\"enableHardwareAcceleration\": false,\"x\": {\"enableHardwareAcceleration\": true}}");
        // Escapes and unicode in other values are fine.
        assert_eq!(discord_hw_accel("{\"n\": \"caf\\u00e9 \\\"q\\\" é\", \"enableHardwareAcceleration\": false}"), Ok(Some(false)));
    }

    #[test]
    fn discord_backup_and_undo() {
        let mut b = AppsBackup::default();
        assert!(!b.record(r"..\evil", Some(true), false), "only Discord's own folders");
        assert!(b.record("Discord", None, false));
        assert!(b.record("discord", Some(true), false), "the first original is kept");
        assert_eq!(b.discord, [DiscordSaved { folder: "discord".into(), before: None, set: false }]);
        let saved = &b.discord[0];
        assert_eq!(discord_undo(saved, Some(false)), DiscordUndo::Remove);
        assert_eq!(discord_undo(saved, None), DiscordUndo::Leave, "already back");
        assert_eq!(discord_undo(saved, Some(true)), DiscordUndo::Leave, "changed in Discord since");
        let was_on = DiscordSaved { folder: "discordptb".into(), before: Some(true), set: false };
        assert_eq!(discord_undo(&was_on, Some(false)), DiscordUndo::Set(true));
        b.remove("DISCORD");
        assert!(b.is_empty());
    }

    #[test]
    fn discord_card_says_close_it_first() {
        assert_eq!(discord_card(&[]).state, "missing");
        let mut d = DiscordInstall { folder: "discord".into(), name: "Discord".into(), running: false, hw_accel: None, ours: false, problem: None };
        assert_eq!(discord_card(std::slice::from_ref(&d)).state, "on");
        d.hw_accel = Some(false);
        d.ours = true;
        let c = discord_card(std::slice::from_ref(&d));
        assert_eq!((c.state.as_str(), c.ours), ("off", true));
        d.running = true;
        let c = discord_card(std::slice::from_ref(&d));
        assert_eq!(c.state, "closed");
        assert!(c.detail.contains("quit it"));
        let ptb = DiscordInstall { folder: "discordptb".into(), name: "Discord PTB".into(), ..Default::default() };
        d.running = false;
        let c = discord_card(&[d.clone(), ptb]);
        assert_eq!((c.state.as_str(), c.detail.as_str()), ("mixed", "Off in Discord only."));
        d.problem = Some("odd file".into());
        assert_eq!(discord_card(&[d]).state, "unknown");
        assert_eq!(discord_build("DiscordCanary").map(|b| b.1), Some("DiscordCanary.exe"));
        assert_eq!(discord_build("discord2"), None);
    }

    #[test]
    fn wallpaper_engine_names() {
        assert!(is_wallpaper_exe("Wallpaper64.exe"));
        assert!(!is_wallpaper_exe("wallpaper64.exe.bat"));
        assert_eq!(file_name(r"C:\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe"), "wallpaper64.exe");
        assert_eq!(wallpaper_note(true, false), "Wallpaper Engine is stopped while you play.");
        assert_eq!(wallpaper_note(false, false), "");
    }

    #[test]
    fn wallpaper_engine_runs_only_from_trusted_folders() {
        let pf = vec![r"C:\Program Files".to_string(), r"C:\Program Files (x86)\".to_string()];
        let steam = vec![r"D:\SteamLibrary".to_string(), "C:/Program Files (x86)/Steam".to_string()];
        let ok = |p: &str, admin: bool| wallpaper_path_allowed(p, &pf, &steam, admin);
        // The usual Steam installs.
        assert!(ok(r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe", false));
        assert!(ok(r"C:\Program Files (x86)\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe", true));
        assert!(ok(r"d:\steamlibrary\steamapps\common\wallpaper_engine\Wallpaper32.exe", false));
        // A Steam library outside Program Files is yours to write, so not when elevated.
        assert!(!ok(r"D:\SteamLibrary\steamapps\common\wallpaper_engine\wallpaper64.exe", true));
        // A planted copy, or a look-alike folder.
        assert!(!ok(r"C:\Users\Sam\AppData\Local\Temp\wallpaper64.exe", false));
        assert!(!ok(r"C:\Program Files Evil\wallpaper64.exe", false));
        assert!(!ok(r"D:\SteamLibrary\wallpaper64.exe", false));
        assert!(!ok(r"D:\SteamLibraryX\steamapps\common\w\wallpaper64.exe", false));
        // Climbing out with "..", a share, the \\?\ form, the wrong file.
        assert!(!ok(r"C:\Program Files\..\Users\Sam\wallpaper64.exe", false));
        assert!(!ok(r"\\server\share\Program Files\wallpaper64.exe", false));
        assert!(!ok(r"\\?\C:\Program Files\wallpaper_engine\wallpaper64.exe", false));
        assert!(!ok(r"C:\Program Files\wallpaper_engine\evil.exe", false));
        // A root that's a whole drive trusts nothing.
        assert!(!wallpaper_path_allowed(r"D:\wallpaper64.exe", &[r"D:\".to_string()], &[], false));
        assert!(!wallpaper_path_allowed(r"C:\Program Files\w\wallpaper64.exe", &[], &[], false));
    }

    #[test]
    fn cost_meter_math() {
        assert_eq!(family_of("Chrome.exe"), Some("Chrome"));
        assert_eq!(family_of("DiscordPTB.exe"), Some("Discord"));
        assert_eq!(family_of("game.exe"), None);
        assert_eq!(gpu_instance("pid_1234_luid_0x00000000_0x0000C2A5_phys_0_eng_0_engtype_3D"), Some((1234, "3D")));
        assert_eq!(gpu_instance("_Total"), None);
        let r = vec![
            ("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 5.0),
            ("pid_2_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 7.25),
            ("pid_2_luid_0x0_0x1_phys_0_eng_3_engtype_VideoDecode".to_string(), 20.0),
            ("pid_3_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 50.0),
            ("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), f64::NAN),
        ];
        assert_eq!(gpu_for(&r, &[1, 2]), 20.0, "video decode is the busiest engine");
        assert_eq!(gpu_for(&r, &[1]), 5.0);
        assert_eq!(gpu_for(&r, &[9]), 0.0);
        let full = vec![("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 80.0), ("pid_2_luid_0x0_0x1_phys_0_eng_0_engtype_3D".to_string(), 80.0)];
        assert_eq!(gpu_for(&full, &[1, 2]), 100.0);
    }
}
