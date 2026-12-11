//! Temp file cleanup, your own temp folder only.
//!
//! Deleting files is the one fix that can't be undone, so it has the most
//! guard rails:
//! 1. The folder must be exactly `%LOCALAPPDATA%\Temp`, inside your own
//!    profile, and must not itself be a link or junction to somewhere else.
//! 2. We walk the folder ourselves and never follow links or junctions,
//!    so a link can't lead the cleanup somewhere else.
//! 3. Only files made AND last changed more than one day ago (not in use).
//!    Locked files are skipped.
//! 4. Right before each delete, every folder from the temp folder down to
//!    the file is looked at again, so a folder swapped for a junction after
//!    the walk can't send the delete somewhere else. The app goes further on
//!    Windows: it opens the file itself and checks where Windows says that
//!    file really is before deleting it through that open file.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Drops Windows' "long path" prefix and any ending backslash. Neither
/// changes where the folder is.
fn plain(path: &str) -> &str {
    path.strip_prefix(r"\\?\").unwrap_or(path).trim_end_matches('\\')
}

/// Checks the temp folder path before we touch anything in it.
/// - `local_app_data` is the real full path of `%LOCALAPPDATA%` on disk.
/// - `resolved` is the real full path of `%LOCALAPPDATA%\Temp` on disk.
/// - `root_is_link` says whether `%LOCALAPPDATA%\Temp` itself is a link or
///   junction. Resolving a junction lands wherever it points, so such a
///   folder is refused before any path is compared.
///
/// Returns the folder only if it passes every check.
pub fn safe_temp_root(local_app_data: &str, user_profile: &str, resolved: &str, root_is_link: bool) -> Option<String> {
    safe_local_root(local_app_data, user_profile, resolved, root_is_link, "Temp")
}

/// The GPU shader cache folders TweakHawk may clear, under `%LOCALAPPDATA%`.
/// Games and drivers rebuild them.
pub const SHADER_CACHES: [&str; 6] = [
    r"D3DSCache",
    r"NVIDIA\DXCache",
    r"NVIDIA\GLCache",
    r"AMD\DxCache",
    r"AMD\DxcCache",
    r"AMD\VkCache",
];

/// The same, under `%USERPROFILE%\AppData\LocalLow`, where current NVIDIA
/// drivers keep theirs. Checked with `safe_local_low_root`.
pub const SHADER_CACHES_LOCAL_LOW: [&str; 2] = [r"NVIDIA\PerDriverVersion\DXCache", r"NVIDIA\PerDriverVersion\GLCache"];

/// Every shader cache folder, for the fix's preview: where each list lives,
/// then its folders.
pub fn shader_cache_places() -> String {
    format!(
        "AppData\\Local: {}; AppData\\LocalLow: {}",
        SHADER_CACHES.join(", "),
        SHADER_CACHES_LOCAL_LOW.join(", ")
    )
}

/// Like `safe_local_root`, for one folder `sub` under your LocalLow folder.
/// `local_low` is the real full path of LocalLow on disk, which must be
/// exactly `<user_profile>\AppData\LocalLow`.
pub fn safe_local_low_root(local_low: &str, user_profile: &str, resolved: &str, root_is_link: bool, sub: &str) -> Option<String> {
    let expected = format!("{}\\appdata\\locallow", plain(user_profile).to_lowercase());
    if plain(local_low).to_lowercase() != expected {
        return None;
    }
    safe_local_root(local_low, user_profile, resolved, root_is_link, sub)
}

/// Like `safe_temp_root`, for one folder `sub` (like `NVIDIA\DXCache`) under
/// `%LOCALAPPDATA%`. `resolved` is its real path on disk, so a link anywhere
/// on the way (like a junction for `NVIDIA`) lands somewhere else and fails.
pub fn safe_local_root(local_app_data: &str, user_profile: &str, resolved: &str, root_is_link: bool, sub: &str) -> Option<String> {
    let sub = sub.trim_matches('\\');
    if sub.is_empty() || sub.split('\\').any(|p| p.is_empty() || p == "." || p == "..") {
        return None;
    }
    if local_app_data.trim().is_empty() || user_profile.trim().is_empty() || root_is_link {
        return None;
    }
    let full = plain(resolved);
    let profile = plain(user_profile);
    let lower = full.to_lowercase();
    // No ".." tricks anywhere in the path.
    if full.split('\\').any(|part| part == "..") || local_app_data.split('\\').any(|part| part == "..") {
        return None;
    }
    // Must be inside your profile folder...
    if !lower.starts_with(&format!("{}\\", profile.to_lowercase())) {
        return None;
    }
    // ...and be exactly your app data folder's Temp, not any folder that
    // happens to be called Temp (Documents\Temp, C:\Users\You\Temp...).
    if lower != format!("{}\\{}", plain(local_app_data).to_lowercase(), sub.to_lowercase()) {
        return None;
    }
    Some(full.to_string())
}

/// True for links and junctions (Windows "reparse points").
pub fn is_link(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    meta.file_type().is_symlink()
}

/// Made and last changed before `cutoff`. A file copied or unpacked today
/// keeps an old "changed" time, so that alone doesn't make it old.
pub fn is_old(meta: &fs::Metadata, cutoff: SystemTime) -> bool {
    let changed_old = meta.modified().map(|t| t < cutoff).unwrap_or(false);
    // Windows always knows when a file was made. Other systems (only used
    // for the tests) may not; there the changed time decides.
    let made_old = meta.created().map(|t| t < cutoff).unwrap_or(!cfg!(windows));
    changed_old && made_old
}

/// Every file under `root` made and last changed before `cutoff`, with its size.
pub fn old_files(root: &Path, cutoff: SystemTime) -> Vec<(PathBuf, u64)> {
    let mut found = Vec::new();
    // Checked again here: the folder itself must never be a link, even if
    // it was swapped for one after the safety check.
    match fs::symlink_metadata(root) {
        Ok(meta) if !is_link(&meta) && meta.is_dir() => {}
        _ => return found,
    }
    // A "stack" of folders still to look in, instead of a function that calls
    // itself. Very deep folders can't crash it this way.
    let mut to_visit = vec![root.to_path_buf()];
    while let Some(dir) = to_visit.pop() {
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            // symlink_metadata looks at the link itself, never where it points.
            let Ok(meta) = fs::symlink_metadata(entry.path()) else { continue };
            if is_link(&meta) {
                continue;
            }
            if meta.is_dir() {
                to_visit.push(entry.path());
            } else if is_old(&meta, cutoff) {
                found.push((entry.path(), meta.len()));
            }
        }
    }
    found
}

/// `days` ago: for Windows' own Temp folder, a week, like Disk Cleanup.
pub fn cutoff_days(days: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60)
}

/// Checks Windows' own Temp folder before anything in it is touched.
/// `windows` is the real full path of the Windows folder, from Windows
/// itself, and `resolved` the real full path of its `Temp` on disk. Only
/// exactly `<Windows>\Temp`, never a link or junction in its place.
pub fn safe_windows_temp_root(windows: &str, resolved: &str, root_is_link: bool) -> Option<String> {
    if root_is_link || windows.trim().is_empty() {
        return None;
    }
    let full = plain(resolved);
    let win = plain(windows);
    if full.split('\\').any(|p| p == "..") || win.split('\\').any(|p| p == "..") || win.len() < 3 {
        return None;
    }
    (full.to_lowercase() == format!("{}\\temp", win.to_lowercase())).then(|| full.to_string())
}

/// One day ago: anything newer might still be in use.
pub fn default_cutoff() -> SystemTime {
    SystemTime::now() - Duration::from_secs(24 * 60 * 60)
}

/// The folders a file found under `root` sits in, from `root` itself down to
/// the file's own folder. None if the path isn't plainly under `root` (no
/// "..", ".", or a drive or root of its own on the way), so nothing outside
/// can be reached through it.
pub fn folders_between(root: &Path, file: &Path) -> Option<Vec<PathBuf>> {
    use std::path::Component;
    let rest = file.strip_prefix(root).ok()?;
    let parts: Vec<&std::ffi::OsStr> = rest
        .components()
        .map(|c| match c {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect::<Option<_>>()?;
    // The last part is the file itself.
    let (_, folders) = parts.split_last()?;
    let mut out = vec![root.to_path_buf()];
    let mut at = root.to_path_buf();
    for name in folders {
        at.push(name);
        out.push(at.clone());
    }
    Some(out)
}

/// True when every folder between `root` and `file` is still a real folder,
/// not a link or junction. Looked at right before a delete, since a program
/// can swap a folder for a junction after the walk found the file.
pub fn folders_still_plain(root: &Path, file: &Path) -> bool {
    folders_between(root, file).is_some_and(|folders| {
        folders
            .iter()
            .all(|dir| fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir() && !is_link(&meta)))
    })
}

/// True when `file`, a full path Windows gave for an open file (like
/// `\\?\C:\Users\Sam\AppData\Local\Temp\a.tmp`), is inside `root`, the
/// temp folder's own full path asked the same way. Case doesn't matter on
/// Windows. Any ".." refuses it.
pub fn final_path_is_under(root: &str, file: &str) -> bool {
    let root = plain(root).to_lowercase();
    let file = plain(file).to_lowercase();
    if root.is_empty() || file.split('\\').any(|part| part == "..") || root.split('\\').any(|part| part == "..") {
        return false;
    }
    file.len() > root.len() + 1 && file.starts_with(&format!("{root}\\"))
}

/// Deletes the old files. Returns (files deleted, bytes freed).
/// Files that are in use just stay where they are.
pub fn clean(root: &Path, cutoff: SystemTime) -> (u64, u64) {
    clean_with(root, cutoff, |path| remove(root, path))
}

/// `clean` with the delete done by `remove`, which gets each file's path and
/// says whether it deleted it. The app passes its own, which deletes through
/// an open file on Windows.
pub fn clean_with(root: &Path, cutoff: SystemTime, mut remove: impl FnMut(&Path) -> bool) -> (u64, u64) {
    let mut deleted = 0;
    let mut freed = 0;
    for (path, size) in old_files(root, cutoff) {
        if remove(&path) {
            deleted += 1;
            freed += size;
        }
    }
    (deleted, freed)
}

/// Deletes one file found by `old_files`, after checking again that no
/// folder on the way has become a link. On Windows a read-only file can't
/// be deleted until that mark is cleared (the script's `Remove-Item -Force`
/// does the same), and that only happens after the check.
fn remove(root: &Path, path: &Path) -> bool {
    if !folders_still_plain(root, path) {
        return false;
    }
    match fs::symlink_metadata(path) {
        Ok(meta) if !is_link(&meta) && meta.is_file() => {}
        _ => return false,
    }
    match fs::remove_file(path) {
        Ok(()) => true,
        #[cfg(windows)]
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => remove_read_only(root, path),
        Err(_) => false,
    }
}

// On Windows this only clears the file's read-only mark; it doesn't open the
// file to other users the way it would on Unix.
#[cfg(windows)]
#[allow(clippy::permissions_set_readonly_false)]
fn remove_read_only(root: &Path, path: &Path) -> bool {
    // Look again right before: only a plain read-only file, never a link,
    // with no link on the way.
    if !folders_still_plain(root, path) {
        return false;
    }
    let Ok(meta) = fs::symlink_metadata(path) else { return false };
    if is_link(&meta) || !meta.is_file() || !meta.permissions().readonly() {
        return false;
    }
    let mut writable = meta.permissions();
    writable.set_readonly(false);
    if fs::set_permissions(path, writable).is_err() {
        return false;
    }
    if fs::remove_file(path).is_ok() {
        return true;
    }
    // Still there (often an open app is using it): put the mark back.
    let _ = fs::set_permissions(path, meta.permissions());
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_temp_must_be_exactly_windows_temp() {
        assert_eq!(super::safe_windows_temp_root(r"C:\Windows", r"\\?\C:\Windows\Temp", false).as_deref(), Some(r"C:\Windows\Temp"));
        assert_eq!(super::safe_windows_temp_root(r"C:\Windows\", r"C:\Windows\TEMP\", false).as_deref(), Some(r"C:\Windows\TEMP"));
        assert!(super::safe_windows_temp_root(r"C:\Windows", r"C:\Windows\Temp", true).is_none(), "a junction in its place");
        assert!(super::safe_windows_temp_root(r"C:\Windows", r"C:\Windows\System32", false).is_none());
        assert!(super::safe_windows_temp_root(r"C:\Windows", r"C:\Windows\Temp\..\System32", false).is_none());
        assert!(super::safe_windows_temp_root(r"C:\Windows", r"D:\Temp", false).is_none());
        assert!(super::safe_windows_temp_root("", r"\Temp", false).is_none());
    }

    use super::*;

    #[test]
    fn root_checks() {
        let p = r"C:\Users\Sam";
        let l = r"C:\Users\Sam\AppData\Local";
        let ok = |resolved: &str| safe_temp_root(l, p, resolved, false);
        assert_eq!(
            ok(r"C:\Users\Sam\AppData\Local\Temp").as_deref(),
            Some(r"C:\Users\Sam\AppData\Local\Temp")
        );
        assert!(ok(r"\\?\C:\Users\Sam\AppData\Local\Temp\").is_some());
        assert!(ok(r"c:\users\sam\appdata\local\temp").is_some(), "case doesn't matter on Windows");
        assert!(
            safe_temp_root(r"\\?\C:\Users\Sam\AppData\Local\", p, r"\\?\C:\Users\Sam\AppData\Local\Temp", false).is_some(),
            "both resolved the long way"
        );
        assert!(ok(r"C:\Windows\Temp").is_none(), "outside your profile");
        assert!(ok(r"C:\Users\Sammy\AppData\Local\Temp").is_none(), "a different profile");
        assert!(ok(r"C:\Users\Sam\Documents").is_none(), "not a Temp folder");
        assert!(ok(r"C:\Users\Sam\..\Bob\Temp").is_none());
        assert!(safe_temp_root("", p, r"C:\Users\Sam\AppData\Local\Temp", false).is_none());
    }

    #[test]
    fn only_the_app_data_temp_folder_counts() {
        let p = r"C:\Users\Sam";
        let l = r"C:\Users\Sam\AppData\Local";
        let ok = |resolved: &str| safe_temp_root(l, p, resolved, false);
        // Inside the profile and called Temp, but not the real one: a
        // junctioned Temp folder resolves to places like these.
        assert!(ok(r"C:\Users\Sam\Documents\Temp").is_none());
        assert!(ok(r"C:\Users\Sam\Temp").is_none());
        assert!(ok(r"C:\Users\Sam\AppData\Local\Other\Temp").is_none());
        assert!(ok(r"C:\Users\Sam\AppData\Local\Temp\Temp").is_none());
        // The Temp folder itself is a link or junction: refused, even though
        // the path looks right.
        assert!(safe_temp_root(l, p, r"C:\Users\Sam\AppData\Local\Temp", true).is_none());
    }

    #[cfg(unix)]
    #[test]
    fn walk_skips_links_and_new_files() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("frameforge-test-{}", std::process::id()));
        let temp = base.join("Temp");
        let outside = base.join("Precious");
        fs::create_dir_all(temp.join("sub")).unwrap();
        fs::create_dir_all(&outside).unwrap();
        fs::write(temp.join("old.tmp"), b"12345").unwrap();
        fs::write(temp.join("sub").join("old2.tmp"), b"123").unwrap();
        fs::write(outside.join("keep.txt"), b"do not delete").unwrap();
        symlink(&outside, temp.join("link-to-precious")).unwrap();
        symlink(outside.join("keep.txt"), temp.join("file-link")).unwrap();

        // A cutoff in the future makes every real file count as "old".
        let future = SystemTime::now() + Duration::from_secs(60);
        let mut found: Vec<String> = old_files(&temp, future)
            .iter()
            .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        found.sort();
        assert_eq!(found, ["old.tmp", "old2.tmp"]);

        // With the normal one-day cutoff, files made just now are left alone.
        assert!(old_files(&temp, default_cutoff()).is_empty());

        let (deleted, freed) = clean(&temp, future);
        assert_eq!((deleted, freed), (2, 8));
        assert!(outside.join("keep.txt").exists(), "the link target must survive");

        // A Temp folder that is itself a link is never walked.
        let linked = base.join("LinkedTemp");
        symlink(&outside, &linked).unwrap();
        assert!(old_files(&linked, future).is_empty());
        assert!(outside.join("keep.txt").exists());
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn folders_between_the_root_and_a_file() {
        let root = Path::new("/home/sam/Temp");
        let got = folders_between(root, Path::new("/home/sam/Temp/a/b/old.tmp")).unwrap();
        assert_eq!(
            got,
            [
                PathBuf::from("/home/sam/Temp"),
                PathBuf::from("/home/sam/Temp/a"),
                PathBuf::from("/home/sam/Temp/a/b")
            ]
        );
        assert_eq!(
            folders_between(root, Path::new("/home/sam/Temp/old.tmp")).unwrap(),
            [PathBuf::from("/home/sam/Temp")]
        );
        // Not under the root, the root itself, or a ".." on the way.
        assert!(folders_between(root, Path::new("/home/sam/Other/old.tmp")).is_none());
        assert!(folders_between(root, Path::new("/home/sam/TempX/old.tmp")).is_none());
        assert!(folders_between(root, root).is_none());
        assert!(folders_between(root, Path::new("/home/sam/Temp/../Other/old.tmp")).is_none());
        assert!(folders_between(root, Path::new("/home/sam/Temp/a/../../x.tmp")).is_none());
    }

    #[test]
    fn final_path_must_stay_under_the_root() {
        let root = r"\\?\C:\Users\Sam\AppData\Local\Temp";
        assert!(final_path_is_under(root, r"\\?\C:\Users\Sam\AppData\Local\Temp\sub\a.tmp"));
        assert!(
            final_path_is_under(root, r"\\?\c:\users\sam\appdata\local\temp\a.tmp"),
            "case doesn't matter"
        );
        assert!(final_path_is_under(
            r"C:\Users\Sam\AppData\Local\Temp\",
            r"\\?\C:\Users\Sam\AppData\Local\Temp\a.tmp"
        ));
        // A junction in Temp led the open somewhere else.
        assert!(!final_path_is_under(root, r"\\?\C:\Windows\System32\kernel32.dll"));
        assert!(!final_path_is_under(root, r"\\?\C:\Users\Sam\AppData\Local\TempX\a.tmp"));
        assert!(!final_path_is_under(root, root), "the folder itself isn't a file in it");
        assert!(!final_path_is_under(root, r"\\?\C:\Users\Sam\AppData\Local\Temp\..\x.tmp"));
        assert!(!final_path_is_under("", r"\\?\C:\a.tmp"));
        assert!(
            !final_path_is_under(root, r"\\?\D:\Users\Sam\AppData\Local\Temp\a.tmp"),
            "another drive"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_swapped_for_a_link_after_the_walk_is_not_followed() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("frameforge-swap-{}", std::process::id()));
        let temp = base.join("Temp");
        let precious = base.join("Precious");
        fs::create_dir_all(temp.join("sub")).unwrap();
        fs::create_dir_all(&precious).unwrap();
        fs::write(temp.join("sub").join("same.name"), b"old").unwrap();
        fs::write(precious.join("same.name"), b"keep me").unwrap();
        let future = SystemTime::now() + Duration::from_secs(60);
        let found = old_files(&temp, future);
        assert_eq!(found.len(), 1);
        // Between the walk and the delete, sub becomes a link to Precious.
        fs::remove_dir_all(temp.join("sub")).unwrap();
        symlink(&precious, temp.join("sub")).unwrap();
        assert!(!folders_still_plain(&temp, &found[0].0));
        assert!(!remove(&temp, &found[0].0));
        assert!(precious.join("same.name").exists(), "the file behind the link must survive");
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_new_file_with_an_old_changed_time_stays() {
        let dir = std::env::temp_dir().join(format!("frameforge-age-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("unpacked.tmp");
        fs::write(&file, b"x").unwrap();
        // Unpacked or copied just now, but stamped as changed long ago.
        let two_days_ago = SystemTime::now() - Duration::from_secs(2 * 24 * 60 * 60);
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(two_days_ago)
            .unwrap();
        let made_known = fs::metadata(&file).unwrap().created().is_ok();
        if made_known {
            assert!(old_files(&dir, default_cutoff()).is_empty(), "made today, so not old");
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn shader_cache_roots() {
        let l = r"C:\Users\Sam\AppData\Local";
        let p = r"C:\Users\Sam";
        let ok = |resolved: &str, sub: &str| safe_local_root(l, p, resolved, false, sub);
        assert!(ok(r"C:\Users\Sam\AppData\Local\NVIDIA\DXCache", r"NVIDIA\DXCache").is_some());
        assert!(ok(r"C:\Users\Sam\AppData\Local\D3DSCache", "D3DSCache").is_some());
        // A junction for NVIDIA resolves somewhere else.
        assert!(ok(r"D:\Elsewhere\DXCache", r"NVIDIA\DXCache").is_none());
        assert!(ok(r"C:\Users\Sam\AppData\Local\Temp", r"NVIDIA\DXCache").is_none());
        assert!(ok(r"C:\Users\Sam\AppData\Local", r"..").is_none());
        assert!(ok(r"C:\Users\Sam\AppData\Local\NVIDIA\DXCache", r"NVIDIA\..\NVIDIA\DXCache").is_none());
        assert!(safe_local_root(l, p, r"C:\Users\Sam\AppData\Local\AMD\DxCache", true, r"AMD\DxCache").is_none());
        for sub in SHADER_CACHES {
            assert!(ok(&format!("{l}\\{sub}"), sub).is_some(), "{sub}");
        }
        assert!(SHADER_CACHES.contains(&r"AMD\DxcCache") && SHADER_CACHES.contains(&r"AMD\VkCache"));
    }

    #[test]
    fn local_low_shader_cache_roots() {
        let low = r"C:\Users\Sam\AppData\LocalLow";
        let p = r"C:\Users\Sam";
        let ok = |base: &str, resolved: &str, sub: &str| safe_local_low_root(base, p, resolved, false, sub);
        for sub in SHADER_CACHES_LOCAL_LOW {
            assert!(ok(low, &format!("{low}\\{sub}"), sub).is_some(), "{sub}");
        }
        let sub = r"NVIDIA\PerDriverVersion\DXCache";
        // Only your own LocalLow, not Local or another folder.
        assert!(ok(r"C:\Users\Sam\AppData\Local", &format!(r"C:\Users\Sam\AppData\Local\{sub}"), sub).is_none());
        assert!(ok(r"D:\LocalLow", &format!(r"D:\LocalLow\{sub}"), sub).is_none());
        // A junction on the way resolves somewhere else.
        assert!(ok(low, r"D:\Elsewhere\DXCache", sub).is_none());
        assert!(safe_local_low_root(low, p, &format!("{low}\\{sub}"), true, sub).is_none());
        assert!(ok(low, &format!("{low}\\NVIDIA"), r"NVIDIA\..\NVIDIA").is_none());
        let places = shader_cache_places();
        assert!(places.contains(r"AMD\VkCache") && places.contains(r"LocalLow: NVIDIA\PerDriverVersion\DXCache"), "{places}");
    }

}
