//! The Old installers list on the Clean up card: setup files and disk
//! images you downloaded weeks ago and probably already ran. Only the top
//! level of your Downloads folder is read, and only `.exe`, `.msi` and
//! `.iso` files older than 14 days are listed.
//!
//! Nothing is ticked for you. A ticked file goes to the Recycle Bin, never
//! a permanent delete, so it can always be put back. Right before it's
//! moved, the file is checked again: still in Downloads, still the same
//! size and date, still not a link. If anything changed it's left alone.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// Files at least this many days old are listed.
pub const MAX_AGE_DAYS: u64 = 14;

/// The file types listed.
pub const EXTENSIONS: [&str; 3] = ["exe", "msi", "iso"];

/// At most this many files are listed, biggest first.
pub const MAX_LISTED: usize = 50;

const DIRECTORY: u32 = 0x10;
const SYSTEM: u32 = 0x4;
const REPARSE_POINT: u32 = 0x400;
const OFFLINE: u32 = 0x1000;
const RECALL_ON_OPEN: u32 = 0x4_0000;
const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;

/// What the Windows side read about one entry in Downloads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFacts {
    /// The name only, like "SteamSetup.exe".
    pub name: String,
    pub bytes: u64,
    /// Last written, in seconds since 1970.
    pub modified_secs: u64,
    /// Windows' file attributes.
    pub attributes: u32,
}

/// One file on the list.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct OldInstaller {
    pub name: String,
    pub bytes: u64,
    pub age_days: u64,
    pub modified_secs: u64,
}

/// What Move to Recycle Bin did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct SweepReport {
    /// Names now in the Recycle Bin.
    pub moved: Vec<String>,
    pub moved_bytes: u64,
    /// Why each file that stayed was left alone.
    pub skipped: Vec<String>,
    /// A problem saving the History line, if any.
    pub note: Option<String>,
}

/// The History line for a sweep: how many files, how big, never the names
/// (they can say what you installed).
pub fn history_text(report: &SweepReport) -> String {
    let n = report.moved.len();
    let files = if n == 1 { "1 old installer".to_string() } else { format!("{n} old installers") };
    format!("Moved {files} ({}) to the Recycle Bin", crate::cleanup::size_words(report.moved_bytes))
}

/// A plain file name: no folder parts, no drive, no stream name, not "."
/// or "..", and nothing Windows would trim or treat specially.
pub fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && name != "."
        && name != ".."
        && !name.ends_with(['.', ' '])
        && !name.starts_with(' ')
        && !name.chars().any(|c| matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control())
}

/// True for `.exe`, `.msi` and `.iso`, any case.
pub fn is_installer(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => EXTENSIONS.iter().any(|e| e.eq_ignore_ascii_case(ext)),
        _ => false,
    }
}

/// A real file on this PC: not a folder, a link, a system file or a cloud
/// placeholder that would have to download to be moved.
fn real_file(attributes: u32) -> bool {
    attributes & (DIRECTORY | SYSTEM | REPARSE_POINT | OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) == 0
}

/// Whole days between `modified_secs` and `now_secs`. 0 for a date in the
/// future.
pub fn age_days(modified_secs: u64, now_secs: u64) -> u64 {
    now_secs.saturating_sub(modified_secs) / 86_400
}

/// The files to list, biggest first, at most `MAX_LISTED`.
pub fn pick(files: &[FileFacts], now_secs: u64) -> Vec<OldInstaller> {
    let mut out: Vec<OldInstaller> = files
        .iter()
        .filter(|f| plain_name(&f.name) && is_installer(&f.name) && real_file(f.attributes))
        .filter(|f| age_days(f.modified_secs, now_secs) >= MAX_AGE_DAYS)
        .map(|f| OldInstaller { name: f.name.clone(), bytes: f.bytes, age_days: age_days(f.modified_secs, now_secs), modified_secs: f.modified_secs })
        .collect();
    out.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
    out.truncate(MAX_LISTED);
    out
}

/// Checks a file again right before it goes to the Recycle Bin. `seen` is
/// what the list showed; `now` is a fresh read of the same name (None when
/// it's gone). Err says why it was left alone.
pub fn still_same(seen: &OldInstaller, now: Option<&FileFacts>, now_secs: u64) -> Result<(), String> {
    let name = &seen.name;
    if !plain_name(name) || !is_installer(name) {
        return Err(format!("{name} isn't a setup file name, so it was left alone"));
    }
    let Some(f) = now else {
        return Err(format!("{name} isn't in Downloads anymore"));
    };
    if f.name != *name {
        return Err(format!("{name} changed, so it was left alone"));
    }
    if !real_file(f.attributes) {
        return Err(format!("{name} is now a link or a cloud file, so it was left alone"));
    }
    if f.bytes != seen.bytes || f.modified_secs != seen.modified_secs {
        return Err(format!("{name} changed since the list was made, so it was left alone"));
    }
    if age_days(f.modified_secs, now_secs) < MAX_AGE_DAYS {
        return Err(format!("{name} is newer than {MAX_AGE_DAYS} days, so it was left alone"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_text_counts_without_names() {
        let r = SweepReport { moved: vec!["SteamSetup.exe".into()], moved_bytes: 3 * 1024 * 1024, skipped: vec![], note: None };
        let t = history_text(&r);
        assert!(t.starts_with("Moved 1 old installer ("), "{t}");
        assert!(!t.contains("Steam"));
        let r2 = SweepReport { moved: vec!["a.exe".into(), "b.iso".into()], moved_bytes: 0, skipped: vec![], note: None };
        assert!(history_text(&r2).starts_with("Moved 2 old installers"));
    }

    const DAY: u64 = 86_400;
    const NOW: u64 = 1_800_000_000;

    fn f(name: &str, bytes: u64, days_old: u64, attributes: u32) -> FileFacts {
        FileFacts { name: name.into(), bytes, modified_secs: NOW - days_old * DAY, attributes }
    }

    #[test]
    fn names() {
        assert!(is_installer("SteamSetup.exe"));
        assert!(is_installer("Win11.ISO"));
        assert!(is_installer("python-3.13.msi"));
        assert!(!is_installer("notes.txt"));
        assert!(!is_installer(".exe"));
        assert!(!is_installer("setup.exe.zip"));
        assert!(!is_installer("exe"));
        assert!(plain_name("Setup (1).exe"));
        for bad in ["", ".", "..", r"..\x.exe", "a/b.exe", "x.exe:zone", "x.exe ", " x.exe", "x.exe.", "a\u{0}.exe", "a?.exe"] {
            assert!(!plain_name(bad), "{bad:?}");
        }
    }

    #[test]
    fn picks_old_installers_only() {
        let files = vec![
            f("old.exe", 100, 30, 0x20),
            f("new.exe", 999, 3, 0x20),
            f("edge.msi", 50, 14, 0x20),
            f("img.iso", 5000, 400, 0x20),
            f("photo.jpg", 9999, 400, 0x20),
            f("link.exe", 10, 40, 0x400),
            f("folder.exe", 10, 40, 0x10),
            f("cloud.exe", 10, 40, 0x40_0000),
            f("sys.exe", 10, 40, 0x4),
        ];
        let got = pick(&files, NOW);
        assert_eq!(got.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(), vec!["img.iso", "old.exe", "edge.msi"]);
        assert_eq!(got[1].age_days, 30);
    }

    #[test]
    fn list_is_capped() {
        let files: Vec<FileFacts> = (0..80).map(|i| f(&format!("s{i}.exe"), i, 20, 0)).collect();
        let got = pick(&files, NOW);
        assert_eq!(got.len(), MAX_LISTED);
        assert_eq!(got[0].bytes, 79);
    }

    #[test]
    fn future_dates_are_not_old() {
        assert_eq!(age_days(NOW + DAY, NOW), 0);
        assert!(pick(&[FileFacts { name: "x.exe".into(), bytes: 1, modified_secs: NOW + 10 * DAY, attributes: 0 }], NOW).is_empty());
    }

    #[test]
    fn rechecked_before_moving() {
        let seen = pick(&[f("old.exe", 100, 30, 0)], NOW).remove(0);
        assert!(still_same(&seen, Some(&f("old.exe", 100, 30, 0)), NOW).is_ok());
        assert!(still_same(&seen, None, NOW).unwrap_err().contains("isn't in Downloads"));
        assert!(still_same(&seen, Some(&f("old.exe", 101, 30, 0)), NOW).unwrap_err().contains("changed"));
        assert!(still_same(&seen, Some(&f("old.exe", 100, 29, 0)), NOW).unwrap_err().contains("changed"));
        assert!(still_same(&seen, Some(&f("old.exe", 100, 30, 0x400)), NOW).unwrap_err().contains("link"));
        assert!(still_same(&seen, Some(&f("other.exe", 100, 30, 0)), NOW).is_err());
        let sneaky = OldInstaller { name: r"..\Documents\thesis.exe".into(), ..seen.clone() };
        assert!(still_same(&sneaky, Some(&f(r"..\Documents\thesis.exe", 100, 30, 0)), NOW).is_err());
        let txt = OldInstaller { name: "notes.txt".into(), ..seen };
        assert!(still_same(&txt, Some(&f("notes.txt", 100, 30, 0)), NOW).is_err());
    }
}
