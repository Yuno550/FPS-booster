//! The Clean up card: the fixes that free space by deleting files. Each one
//! frees space, never fps, and none can be undone, so none is picked for
//! you. Sizes come from the read-only scan.
//!
//! - Temp files and shader caches: see temp.rs.
//! - Crash dumps: copies of an app's memory that Windows saves when one of
//!   your apps crashes, for its makers to debug. Only your own
//!   `%LOCALAPPDATA%\CrashDumps`, files older than a day, through the same
//!   checked deleter as temp files.
//! - Recycle Bin: emptied only after you tick a second box that names its
//!   size, and only if it hasn't grown since you saw that size.
//!
//! Left out on purpose: the thumbnail cache (File Explorer keeps those files
//! open and rewrites them all the time, so a delete mostly fails; Windows'
//! own Disk Cleanup does it), Windows Update leftovers and Windows.old (that's
//! Windows Update and your way back after an upgrade; Settings > System >
//! Storage > Cleanup recommendations does both).

/// The fixes on the Clean up card, in the order they show.
pub const CLEANUP_FIXES: [&str; 4] = ["temp", "shader-cache", "crash-dumps", "recycle-bin"];

/// The crash dumps folder under `%LOCALAPPDATA%`.
pub const CRASH_DUMPS: &str = "CrashDumps";

/// Crash dumps under this size aren't worth a fix.
pub const CRASH_DUMPS_MIN: u64 = 32 * 1_048_576;

/// A Recycle Bin under this size isn't worth a fix.
pub const RECYCLE_BIN_MIN: u64 = 100 * 1_048_576;

/// 840 MB, 2.4 GB: what the card shows for a size.
pub fn size_words(bytes: u64) -> String {
    const MB: f64 = 1_048_576.0;
    const GB: f64 = 1_073_741_824.0;
    let b = bytes as f64;
    if b >= GB {
        let gb = (b / GB * 10.0).round() / 10.0;
        if gb.fract() == 0.0 {
            format!("{gb:.0} GB")
        } else {
            format!("{gb:.1} GB")
        }
    } else {
        let mb = (b / MB).round() as u64;
        format!("{} MB", crate::parse::thousands(mb.max(1)))
    }
}

/// May the Recycle Bin be emptied? Only with your OK on a size (`confirmed`,
/// in bytes), and only when it holds no more now than that size: something
/// put in it since you looked wasn't part of your OK.
pub fn recycle_bin_ok(confirmed: Option<u64>, now: u64) -> Result<(), String> {
    match confirmed {
        None => Err("emptying the Recycle Bin needs your OK on its size, so it was left as it is".into()),
        Some(_) if now == 0 => Err("the Recycle Bin is already empty".into()),
        Some(c) if now > c => Err(format!(
            "the Recycle Bin holds more now ({}) than when you said yes ({}), so it was left as it is. Scan again to see the new size",
            size_words(now),
            size_words(c)
        )),
        Some(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_plainly() {
        assert_eq!(size_words(0), "1 MB", "never says 0 MB for a row that's shown");
        assert_eq!(size_words(840 * 1_048_576), "840 MB");
        assert_eq!(size_words(1_500 * 1_048_576), "1.5 GB");
        assert_eq!(size_words(2 * 1_073_741_824), "2 GB");
        assert_eq!(size_words(1_000 * 1_048_576), "1,000 MB");
    }

    #[test]
    fn the_recycle_bin_needs_an_ok_on_its_size() {
        let gb = 1_073_741_824;
        assert!(recycle_bin_ok(None, gb).is_err(), "no OK, no emptying");
        assert!(recycle_bin_ok(Some(gb), gb).is_ok());
        assert!(recycle_bin_ok(Some(gb), gb / 2).is_ok(), "less is fine: you OK'd more");
        let grew = recycle_bin_ok(Some(gb), gb + 1).unwrap_err();
        assert!(grew.contains("holds more now"), "{grew}");
        assert!(recycle_bin_ok(Some(gb), 0).is_err(), "nothing to empty");
    }
}
