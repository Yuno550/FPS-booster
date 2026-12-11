//! The Clean up card: the fixes that free space by deleting files. Each one
//! frees space, never fps, and none can be undone, so none is picked for
//! you. Sizes come from the read-only scan.
//!
//! - Temp files: see temp.rs.
//! - GPU shader caches are not on this card. Games need them to run smooth,
//!   and wiping them makes games stutter while they rebuild. Resetting them
//!   is an Advanced fix behind a second confirm, for a cache that went bad.
//! - Crash dumps: copies of an app's memory that Windows saves when one of
//!   your apps crashes, for its makers to debug. Only your own
//!   `%LOCALAPPDATA%\CrashDumps`, files older than a day, through the same
//!   checked deleter as temp files.
//! - Recycle Bin: emptied only after you tick a second box that names its
//!   size, and only if it hasn't grown since you saw that size.
//! - Windows' own Temp folder (`C:\Windows\Temp`): needs administrator,
//!   files older than a week (Disk Cleanup's own rule), same checked deleter.
//! - Launcher web caches: Steam's, Discord's and the Epic Games Launcher's
//!   built-in browser caches, files older than a day. Each launcher rebuilds
//!   them. A launcher that's open is skipped, both in the scan and at Apply,
//!   so nothing it's using is pulled out from under it.
//!
//! Left out on purpose: the thumbnail cache (File Explorer keeps those files
//! open and rewrites them all the time, so a delete mostly fails; Windows'
//! own Disk Cleanup does it), Windows Update leftovers and Windows.old (that's
//! Windows Update and your way back after an upgrade; Settings > System >
//! Storage > Cleanup recommendations does both).

/// The fixes on the Clean up card, in the order they show.
pub const CLEANUP_FIXES: [&str; 5] = ["temp", "windows-temp", "launcher-cache", "crash-dumps", "recycle-bin"];

/// The Advanced fix that deletes the GPU shader caches. It needs a second
/// confirm, like the Recycle Bin, and it isn't on the Clean up card.
pub const SHADER_RESET: &str = "shader-cache";

/// Fixes that delete files, so History and the apply summary say "Deleted
/// (can't be undone)": the Clean up card's and the shader cache reset.
pub fn deletes_files(id: &str) -> bool {
    CLEANUP_FIXES.contains(&id) || id == SHADER_RESET
}

/// Files in Windows' own Temp folder count as old after this many days.
pub const WINDOWS_TEMP_DAYS: u64 = 7;

/// Windows' Temp or the launcher caches under this size aren't worth a fix.
pub const WINDOWS_TEMP_MIN: u64 = 50 * 1_048_576;
pub const LAUNCHER_CACHE_MIN: u64 = 50 * 1_048_576;

/// Which app data folder a launcher keeps its cache in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Base {
    /// `%LOCALAPPDATA%`
    Local,
    /// `%APPDATA%`
    Roaming,
}

/// One launcher's web cache: where it is and which programs mean it's open.
pub struct LauncherCacheSpot {
    pub name: &'static str,
    pub base: Base,
    /// Folders under the base, each one cleared on its own.
    pub folders: &'static [&'static str],
    /// A folder under the base whose children named like `webcache` or
    /// `webcache_4147` are caches too (Epic makes a new one per version).
    pub numbered_in: Option<&'static str>,
    /// Any of these running means the launcher is open.
    pub programs: &'static [&'static str],
}

pub const LAUNCHER_CACHES: [LauncherCacheSpot; 3] = [
    LauncherCacheSpot {
        name: "Steam",
        base: Base::Local,
        folders: &[r"Steam\htmlcache"],
        numbered_in: None,
        programs: &["steam.exe", "steamwebhelper.exe"],
    },
    LauncherCacheSpot {
        name: "Discord",
        base: Base::Roaming,
        folders: &[r"discord\Cache", r"discord\Code Cache", r"discord\GPUCache"],
        numbered_in: None,
        programs: &["discord.exe"],
    },
    LauncherCacheSpot {
        name: "Epic Games",
        base: Base::Local,
        folders: &[],
        numbered_in: Some(r"EpicGamesLauncher\Saved"),
        programs: &["epicgameslauncher.exe", "epicwebhelper.exe"],
    },
];

/// True for Epic's cache folder names: `webcache`, or `webcache_` and digits.
pub fn numbered_cache_name(name: &str) -> bool {
    match name.to_ascii_lowercase().strip_prefix("webcache") {
        Some("") => true,
        Some(rest) => rest.strip_prefix('_').is_some_and(|d| !d.is_empty() && d.len() <= 8 && d.bytes().all(|b| b.is_ascii_digit())),
        None => false,
    }
}

/// True when any of the launcher's programs is in `running` (names as
/// Windows lists them, any case).
pub fn launcher_open(spot: &LauncherCacheSpot, running: &[String]) -> bool {
    running.iter().any(|r| spot.programs.iter().any(|p| p.eq_ignore_ascii_case(r)))
}

/// "Steam and Discord": the names of the launchers with something to clear
/// that are closed, and the ones skipped because they're open.
pub fn launcher_names(caches: &[crate::model::LauncherCache]) -> (Vec<String>, Vec<String>) {
    let closed = caches.iter().filter(|c| !c.running && c.bytes > 0).map(|c| c.name.clone()).collect();
    let open = caches.iter().filter(|c| c.running).map(|c| c.name.clone()).collect();
    (closed, open)
}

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
/// in bytes), and only when it holds exactly that size now. Something put in
/// it since you looked wasn't part of your OK, and a smaller bin can still
/// hold a new file if another one was restored meanwhile.
pub fn recycle_bin_ok(confirmed: Option<u64>, now: u64) -> Result<(), String> {
    match confirmed {
        None => Err("emptying the Recycle Bin needs your OK on its size, so it was left as it is".into()),
        Some(_) if now == 0 => Err("the Recycle Bin is already empty".into()),
        Some(c) if now > c => Err(format!(
            "the Recycle Bin holds more now ({}) than when you said yes ({}), so it was left as it is. Scan again to see the new size",
            size_words(now),
            size_words(c)
        )),
        Some(c) if now != c => Err(format!(
            "the Recycle Bin changed since you said yes ({} then, {} now), so it was left as it is. Scan again to see what's in it",
            size_words(c),
            size_words(now)
        )),
        Some(_) => Ok(()),
    }
}

/// What one clean-up run did, from how many old files it deleted and how
/// many old files are still there after it. A run that deleted nothing must
/// not be logged as "Deleted" or counted as applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanOutcome {
    /// At least one old file was deleted.
    Deleted,
    /// No file was old enough, so there was nothing to do.
    NothingOld,
    /// Old files were there, but none of them could be deleted.
    NoneDeleted,
}

/// See [`CleanOutcome`].
pub fn clean_outcome(deleted: u64, left: usize) -> CleanOutcome {
    if deleted > 0 {
        CleanOutcome::Deleted
    } else if left > 0 {
        CleanOutcome::NoneDeleted
    } else {
        CleanOutcome::NothingOld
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
        let shrank = recycle_bin_ok(Some(gb), gb / 2).unwrap_err();
        assert!(shrank.contains("changed since"), "a smaller bin may still hold a new file: {shrank}");
        let grew = recycle_bin_ok(Some(gb), gb + 1).unwrap_err();
        assert!(grew.contains("holds more now"), "{grew}");
        assert!(recycle_bin_ok(Some(gb), 0).is_err(), "nothing to empty");
    }
    #[test]
    fn a_clean_up_that_deleted_nothing_is_not_a_delete() {
        assert_eq!(clean_outcome(3, 0), CleanOutcome::Deleted);
        assert_eq!(clean_outcome(3, 2), CleanOutcome::Deleted, "some went, some stayed");
        assert_eq!(clean_outcome(0, 0), CleanOutcome::NothingOld);
        assert_eq!(clean_outcome(0, 5), CleanOutcome::NoneDeleted);
    }

    #[test]
    fn epic_cache_names_are_exact() {
        for ok in ["webcache", "webcache_4147", "WebCache_4430"] {
            assert!(numbered_cache_name(ok), "{ok}");
        }
        for bad in ["webcache_", "webcache4147", "webcache_41a7", "webcache_123456789", "webcache_1\\..", "Saved", "xwebcache"] {
            assert!(!numbered_cache_name(bad), "{bad}");
        }
    }

    #[test]
    fn an_open_launcher_is_skipped() {
        let steam = &LAUNCHER_CACHES[0];
        assert!(launcher_open(steam, &["SteamWebHelper.exe".into()]));
        assert!(!launcher_open(steam, &["discord.exe".into()]));
        let caches = vec![
            crate::model::LauncherCache { name: "Steam".into(), bytes: 900, running: true },
            crate::model::LauncherCache { name: "Discord".into(), bytes: 500, running: false },
            crate::model::LauncherCache { name: "Epic Games".into(), bytes: 0, running: false },
        ];
        let (closed, open) = launcher_names(&caches);
        assert_eq!(closed, ["Discord"]);
        assert_eq!(open, ["Steam"]);
    }

    #[test]
    fn every_cache_folder_is_a_plain_relative_path() {
        for spot in &LAUNCHER_CACHES {
            for f in spot.folders.iter().chain(spot.numbered_in.iter()) {
                assert!(!f.contains(':') && !f.starts_with('\\') && !f.split('\\').any(|p| p.is_empty() || p == ".."), "{f}");
            }
            assert!(!spot.programs.is_empty());
        }
    }

}
