//! Change history: every change TweakHawk (or fps-booster.ps1) applied or
//! put back, with the time, what it was and what it became. Kept in
//! `%LOCALAPPDATA%\FpsBooster\history.json`, only ever added to, and only
//! the newest `MAX_ENTRIES` are kept. Settings shows it as a timeline, with
//! Put back on the newest change of each setting that Undo can still undo.
//!
//! The file holds no PC name and no user name: a value that holds a folder
//! in your profile is written as `%USERPROFILE%\...`, and anything the PC's
//! name shows up in is written as "this PC". Every text is cut to a short
//! length and has its control characters taken out, because any program you
//! run can edit the file.
//!
//! Put back never reads this file to decide what to write. It only names
//! the fix, preset or driver setting, and the same verified Undo as
//! everywhere else puts back the original from backup.json or gpu-backup.json.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::backup::{Backup, UndoStep};

/// The newest entries kept. Older ones are dropped as new ones come in.
pub const MAX_ENTRIES: usize = 500;
/// Longest a name, a before or an after may be, in characters.
pub const MAX_TEXT: usize = 160;
/// The file's own version, for a later change of shape.
pub const VERSION: u32 = 1;

/// What changed: one of the fixes, a GPU preset, or one driver panel setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "kebab-case"))]
pub enum Kind {
    Fix,
    Preset,
    Driver,
}

/// What happened to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "kebab-case"))]
pub enum Status {
    /// Changed, and Windows (or the driver) read back the new value.
    Applied,
    /// Put back to how it was before TweakHawk.
    PutBack,
    /// Tried and didn't work, or only partly. Nothing to put back for it.
    Failed,
}

/// One line of the history.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "PascalCase"))]
pub struct HistoryEntry {
    /// When, as `2026-11-30T10:05:00Z` (UTC).
    pub at: String,
    pub kind: Kind,
    /// The fix id ("gamemode"), preset id ("maxfps") or driver setting key.
    /// "all" for Undo all.
    pub key: String,
    /// In words, like "Game Mode".
    pub name: String,
    pub before: String,
    pub after: String,
    pub status: Status,
    /// "app" or "script".
    #[cfg_attr(feature = "serde", serde(default))]
    pub source: String,
}

/// The whole file.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "PascalCase"))]
pub struct History {
    #[cfg_attr(feature = "serde", serde(default))]
    pub tool: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub version: u32,
    #[cfg_attr(feature = "serde", serde(default))]
    pub entries: Vec<HistoryEntry>,
}

/// One timeline row for Settings: the entry, and whether Put back is offered.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct HistoryRow {
    pub at: String,
    pub kind: Kind,
    pub key: String,
    pub name: String,
    pub before: String,
    pub after: String,
    pub status: Status,
    pub source: String,
    pub can_put_back: bool,
}

/// What a name or value may hold: no PC name, no user name, no control
/// characters, and not too long.
pub struct Scrub<'a> {
    /// The PC's name, like "SAM-PC". Left alone when it's under 3 characters,
    /// so a short name doesn't take letters out of every word.
    pub computer: &'a str,
}

impl Scrub<'_> {
    pub fn text(&self, s: &str) -> String {
        let mut out = profile_folders(s);
        let pc = self.computer.trim();
        if pc.chars().count() >= 3 {
            out = replace_ignoring_case(&out, pc, "this PC");
        }
        clean(&out)
    }
}

/// Control characters out (a new line turns into a space), spaces trimmed,
/// and cut to `MAX_TEXT` characters with "..." at the end.
pub fn clean(s: &str) -> String {
    let flat: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let flat = flat.trim();
    if flat.chars().count() <= MAX_TEXT {
        return flat.to_string();
    }
    let cut: String = flat.chars().take(MAX_TEXT - 3).collect();
    format!("{}...", cut.trim_end())
}

/// `C:\Users\Sam\AppData` -> `%USERPROFILE%\AppData`: the folder name after
/// `\Users\` is the user's name, so it never goes in the file.
pub fn profile_folders(s: &str) -> String {
    // Byte positions in `lower` and `s` match only for ASCII. Equal lengths
    // aren't enough (one letter can grow and another shrink when lowercased,
    // like "ẞ" and "İ"), so any non-ASCII text goes character by character.
    if !s.is_ascii() {
        return profile_folders_slow(s);
    }
    let lower = s.to_ascii_lowercase();
    let mut out = String::new();
    let mut i = 0;
    while let Some(found) = lower[i..].find(r"\users\") {
        let at = i + found;
        // The drive before it ("C:"), if it's right there.
        let mut start = at;
        // Only if the drive letter is after where the last match ended.
        if at >= i + 2 && s.as_bytes()[at - 1] == b':' && s.as_bytes()[at - 2].is_ascii_alphabetic() {
            start = at - 2;
        }
        out.push_str(&s[i..start]);
        let name_start = at + r"\users\".len();
        let name_end = s[name_start..].find(['\\', '"', ';', ',']).map_or(s.len(), |n| name_start + n);
        out.push_str("%USERPROFILE%");
        i = name_end;
    }
    out.push_str(&s[i..]);
    out
}

fn profile_folders_slow(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let needle: Vec<char> = r"\users\".chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let here = chars.len() - i >= needle.len() && chars[i..i + needle.len()].iter().zip(&needle).all(|(a, b)| a.to_lowercase().eq(b.to_lowercase()));
        if !here {
            out.push(chars[i]);
            i += 1;
            continue;
        }
        if out.len() >= 2 && out.ends_with(':') {
            let drive = out.chars().rev().nth(1);
            if drive.is_some_and(|d| d.is_ascii_alphabetic()) {
                out.pop();
                out.pop();
            }
        }
        out.push_str("%USERPROFILE%");
        i += needle.len();
        while i < chars.len() && !matches!(chars[i], '\\' | '"' | ';' | ',') {
            i += 1;
        }
    }
    out
}

fn replace_ignoring_case(s: &str, find: &str, with: &str) -> String {
    if find.is_empty() {
        return s.to_string();
    }
    if !s.is_ascii() || !find.is_ascii() {
        return replace_ignoring_case_slow(s, find, with);
    }
    let lower = s.to_ascii_lowercase();
    let needle = find.to_ascii_lowercase();
    let mut out = String::new();
    let mut i = 0;
    while let Some(n) = lower[i..].find(&needle) {
        out.push_str(&s[i..i + n]);
        out.push_str(with);
        i += n + needle.len();
    }
    out.push_str(&s[i..]);
    out
}

/// Character by character, for text that isn't plain ASCII. Each character
/// is compared by its lowercase form, so positions can't drift apart.
fn replace_ignoring_case_slow(s: &str, find: &str, with: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let needle: Vec<char> = find.chars().collect();
    let same = |a: char, b: char| a == b || a.to_lowercase().eq(b.to_lowercase());
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars.len() - i >= needle.len() && chars[i..i + needle.len()].iter().zip(&needle).all(|(a, b)| same(*a, *b)) {
            out.push_str(with);
            i += needle.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// A key may only be a fix id, preset id or setting key: lower-case
/// letters, digits and dashes, short.
pub fn key_ok(key: &str) -> bool {
    !key.is_empty() && key.len() <= 40 && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `2026-11-30T10:05:00Z`, or the backup file's form without the Z.
pub fn time_ok(at: &str) -> bool {
    let b = at.as_bytes();
    let core = b.len() >= 19
        && b[..19].iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            _ => c.is_ascii_digit(),
        });
    core && (b.len() == 19 || (b.len() == 20 && b[19] == b'Z'))
}

impl HistoryEntry {
    /// A new entry, with every text scrubbed.
    #[allow(clippy::too_many_arguments)]
    pub fn new(at: &str, kind: Kind, key: &str, name: &str, before: &str, after: &str, status: Status, source: &str, scrub: &Scrub) -> HistoryEntry {
        HistoryEntry {
            at: at.to_string(),
            kind,
            key: key.to_string(),
            name: scrub.text(name),
            before: scrub.text(before),
            after: scrub.text(after),
            status,
            source: if source == "script" { "script".into() } else { "app".into() },
        }
    }

    /// Fit to keep: a known key and time. Its texts are cleaned again.
    fn checked(mut self) -> Option<HistoryEntry> {
        if !key_ok(&self.key) || !time_ok(&self.at) {
            return None;
        }
        self.name = clean(&self.name);
        self.before = clean(&self.before);
        self.after = clean(&self.after);
        if self.source != "script" {
            self.source = "app".into();
        }
        Some(self)
    }
}

impl History {
    pub fn new() -> History {
        History {
            tool: "TweakHawk".into(),
            version: VERSION,
            entries: vec![],
        }
    }

    /// Adds entries at the end and drops the oldest past `MAX_ENTRIES`.
    pub fn push(&mut self, new: Vec<HistoryEntry>) {
        self.entries.extend(new.into_iter().filter_map(HistoryEntry::checked));
        if self.entries.len() > MAX_ENTRIES {
            let extra = self.entries.len() - MAX_ENTRIES;
            self.entries.drain(..extra);
        }
        self.tool = "TweakHawk".into();
        self.version = VERSION;
    }

    /// The file as read: entries that fail a check are dropped, never fixed
    /// up, and the rest are cleaned and cut to `MAX_ENTRIES`.
    pub fn checked(self) -> History {
        let mut h = History::new();
        h.push(self.entries);
        h
    }

    /// Newest first, each with whether Put back is offered: only on the
    /// newest entry for its setting, only when that entry is an Applied one,
    /// and only while `still_saved` says the original is still in the
    /// backup. Undo all ("all") never gets one: Undo all is in Settings.
    pub fn rows(&self, still_saved: impl Fn(Kind, &str) -> bool) -> Vec<HistoryRow> {
        let mut seen: Vec<(Kind, &str)> = Vec::new();
        let mut rows = Vec::new();
        for e in self.entries.iter().rev() {
            let newest = !seen.iter().any(|(k, key)| *k == e.kind && *key == e.key);
            if newest {
                seen.push((e.kind, &e.key));
            }
            let can = newest && e.status == Status::Applied && e.key != "all" && still_saved(e.kind, &e.key);
            rows.push(HistoryRow {
                at: e.at.clone(),
                kind: e.kind,
                key: e.key.clone(),
                name: e.name.clone(),
                before: e.before.clone(),
                after: e.after.clone(),
                status: e.status,
                source: e.source.clone(),
                can_put_back: can,
            });
        }
        rows
    }
}

/// The saved original of one backup entry, in words, for "Before".
pub fn saved_text(step: &UndoStep) -> String {
    match step {
        UndoStep::SetRegistry { data, .. } => crate::preview::value_text(Some(data)),
        UndoStep::DeleteRegistry { .. } => crate::preview::value_text(None),
        UndoStep::PowerPlan { label, .. } => label.clone(),
        UndoStep::PowerSetting { label, value, .. } => format!("{label}: {value}"),
        UndoStep::EnableTask { .. } | UndoStep::Hibernate { .. } => "On".into(),
        UndoStep::UsbHubPower { .. } => "Ticked (Windows may turn it off)".into(),
        UndoStep::DeletePlanCopy { back_label, .. } if !back_label.is_empty() => format!("{back_label} (the added plan is removed)"),
        UndoStep::DeletePlanCopy { .. } => "Your plan from before (the added plan is removed)".into(),
        UndoStep::Broken { .. } => "Saved in the backup".into(),
    }
}

/// The ids of the backup entries in `after` that weren't in `before`: the
/// originals the last Apply saved.
pub fn new_entries(before: &Backup, after: &Backup) -> Vec<String> {
    after.entries.iter().filter(|e| !before.has(&e.id)).map(|e| e.id.clone()).collect()
}

/// "Before" and "After" for one fix just applied: each new original it
/// saved, and what Windows reads now (from `now`, which takes an entry id
/// and gives the value in words). Joined with "; " when there's more than
/// one. None when the fix saved nothing new (it had been applied before).
pub fn fix_texts(fix: &str, before: &Backup, after: &Backup, now: impl Fn(&UndoStep) -> String) -> Option<(String, String)> {
    let fresh = new_entries(before, after);
    let mine = crate::runs::fix_entries(after)
        .into_iter()
        .find(|(id, _)| id == fix)
        .map(|(_, ids)| ids)
        .unwrap_or_default();
    let steps: Vec<UndoStep> = after.undo_steps().into_iter().filter(|s| mine.iter().any(|m| m == s.id()) && fresh.iter().any(|f| f == s.id())).collect();
    if steps.is_empty() {
        return None;
    }
    let mut b = Vec::new();
    let mut a = Vec::new();
    for s in &steps {
        b.push(saved_text(s));
        a.push(now(s));
    }
    Some((b.join("; "), a.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::RegData;

    const AT: &str = "2026-11-30T10:05:00Z";

    fn scrub() -> Scrub<'static> {
        Scrub { computer: "SAM-GAMING" }
    }

    fn entry(key: &str, status: Status) -> HistoryEntry {
        HistoryEntry::new(AT, Kind::Fix, key, "Game Mode", "0", "1", status, "app", &scrub())
    }

    #[test]
    fn no_user_name_or_pc_name_is_kept() {
        let s = scrub();
        assert_eq!(s.text(r"C:\Users\Sam\AppData\Local\Game.exe"), r"%USERPROFILE%\AppData\Local\Game.exe");
        assert_eq!(s.text(r#""c:\users\sam o'neil\x""#), r#""%USERPROFILE%\x""#, "a name with a space");
        assert_eq!(s.text("Saved on sam-gaming today"), "Saved on this PC today");
        assert_eq!(s.text(r"D:\Users\Zoë\Games"), r"%USERPROFILE%\Games");
        assert_eq!(Scrub { computer: "PC" }.text("PCI Express"), "PCI Express", "a short PC name is left alone");
        assert!(!s.text(r"C:\Users\Sam").contains("Sam"));
    }

    #[test]
    fn texts_are_cleaned_and_cut() {
        assert_eq!(clean("a\nb\t c\u{7}"), "a b  c");
        let long = "x".repeat(400);
        let c = clean(&long);
        assert_eq!(c.chars().count(), MAX_TEXT);
        assert!(c.ends_with("..."));
    }

    #[test]
    fn keys_and_times_are_checked() {
        assert!(key_ok("gamemode") && key_ok("low-latency") && key_ok("maxfps") && key_ok("all"));
        assert!(!key_ok("") && !key_ok("Game Mode") && !key_ok("a\\b") && !key_ok(&"a".repeat(41)));
        assert!(time_ok("2026-11-30T10:05:00Z") && time_ok("2026-11-30T10:05:00"));
        assert!(!time_ok("yesterday") && !time_ok("2026-11-30 10:05:00") && !time_ok("2026-11-30T10:05:00+01"));
    }

    #[test]
    fn only_the_newest_entries_are_kept() {
        let mut h = History::new();
        for i in 0..(MAX_ENTRIES + 20) {
            let mut e = entry("gamemode", Status::Applied);
            e.name = format!("n{i}");
            h.push(vec![e]);
        }
        assert_eq!(h.entries.len(), MAX_ENTRIES);
        assert_eq!(h.entries[0].name, "n20");
        assert_eq!(h.entries.last().unwrap().name, format!("n{}", MAX_ENTRIES + 19));
    }

    #[test]
    fn a_bad_entry_is_dropped_not_fixed() {
        let mut bad = entry("gamemode", Status::Applied);
        bad.key = "..\\evil".into();
        let mut late = entry("dvr", Status::Applied);
        late.at = "soon".into();
        let mut edited = entry("tips", Status::Applied);
        edited.before = "line\nbreak".into();
        edited.source = "someone".into();
        let h = History { tool: "x".into(), version: 9, entries: vec![bad, late, edited] }.checked();
        assert_eq!(h.entries.len(), 1);
        assert_eq!(h.entries[0].key, "tips");
        assert_eq!(h.entries[0].before, "line break");
        assert_eq!(h.entries[0].source, "app");
        assert_eq!(h.version, VERSION);
    }

    #[test]
    fn put_back_shows_only_on_the_newest_applied_change_still_saved() {
        let mut h = History::new();
        h.push(vec![
            entry("gamemode", Status::Applied),
            entry("dvr", Status::Applied),
            entry("dvr", Status::PutBack),
            entry("tips", Status::Failed),
            entry("vfx", Status::Applied),
            entry("all", Status::Applied),
            entry("hags", Status::Applied),
        ]);
        let rows = h.rows(|_, key| key != "hags");
        let by = |key: &str| rows.iter().filter(|r| r.key == key).map(|r| r.can_put_back).collect::<Vec<_>>();
        assert_eq!(rows[0].key, "hags", "newest first");
        assert_eq!(by("gamemode"), vec![true]);
        assert_eq!(by("dvr"), vec![false, false], "already put back");
        assert_eq!(by("tips"), vec![false], "failed");
        assert_eq!(by("vfx"), vec![true]);
        assert_eq!(by("all"), vec![false], "Undo all has its own button");
        assert_eq!(by("hags"), vec![false], "no longer in the backup");
        // A preset and a fix with the same key are different settings.
        let mut p = entry("gamemode", Status::PutBack);
        p.kind = Kind::Preset;
        h.push(vec![p]);
        assert!(h.rows(|_, _| true).iter().any(|r| r.kind == Kind::Fix && r.key == "gamemode" && r.can_put_back));
    }

    #[test]
    fn before_and_after_come_from_the_new_originals() {
        let gb = r"HKCU:\Software\Microsoft\GameBar";
        let mut before = Backup::new("");
        let mut after = before.clone();
        after.record_registry(gb, "AutoGameModeEnabled", Some(&RegData::Dword(0)));
        after.record_registry(gb, "AllowAutoGameMode", None);
        let (b, a) = fix_texts("gamemode", &before, &after, |_| "1".into()).unwrap();
        assert_eq!(b, "0; Not set (Windows default)");
        assert_eq!(a, "1; 1");
        // Applied again: nothing new saved, so no texts.
        before = after.clone();
        assert!(fix_texts("gamemode", &before, &after, |_| "1".into()).is_none());
        assert!(fix_texts("dvr", &Backup::new(""), &after, |_| "1".into()).is_none(), "another fix's entries aren't this one's");
    }

    #[test]
    fn user_names_with_letters_that_change_size_when_lowercased_never_panic() {
        // "ẞ" gets shorter and "İ" longer when lowercased, so equal lengths
        // alone used to let byte positions drift apart.
        assert_eq!(profile_folders("ẞ\\Users\\İsmail\\x"), "ẞ%USERPROFILE%\\x");
        assert_eq!(profile_folders(r"C:\Users\İsmail\AppData"), r"%USERPROFILE%\AppData");
        assert_eq!(replace_ignoring_case("ẞ on Müller-PC", "MÜLLER-PC", "this PC"), "ẞ on this PC");
        assert_eq!(replace_ignoring_case("abc", "", "x"), "abc");
    }

    #[test]
    fn profile_folders_dont_panic_on_a_drive_before_the_last_match() {
        let out = profile_folders(r"\Users\Z:\Users\b");
        assert!(out.contains("%USERPROFILE%"), "{out}");
    }
}
