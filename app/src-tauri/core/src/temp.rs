//! Temp file cleanup, your own temp folder only.
//!
//! Deleting files is the one fix that can't be undone, so it has the most
//! guard rails:
//! 1. The folder must be `%LOCALAPPDATA%\Temp`, inside your own profile.
//! 2. We walk the folder ourselves and never follow links or junctions,
//!    so a link can't lead the cleanup somewhere else.
//! 3. Only files older than one day (not in use). Locked files are skipped.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Checks the temp folder path before we touch anything in it.
/// `resolved` is the real full path of `%LOCALAPPDATA%\Temp` on disk.
/// Returns the folder only if it passes every check.
pub fn safe_temp_root(local_app_data: &str, user_profile: &str, resolved: &str) -> Option<String> {
    if local_app_data.trim().is_empty() || user_profile.trim().is_empty() {
        return None;
    }
    // Windows' "long path" prefix doesn't change where the folder is.
    let full = resolved.strip_prefix(r"\\?\").unwrap_or(resolved).trim_end_matches('\\');
    let profile = user_profile.trim_end_matches('\\');
    let lower = full.to_lowercase();
    // Must be inside your profile folder...
    if !lower.starts_with(&format!("{}\\", profile.to_lowercase())) {
        return None;
    }
    // ...and the folder itself must be called Temp.
    if !lower.ends_with("\\temp") {
        return None;
    }
    // No ".." tricks anywhere in the path.
    if full.split('\\').any(|part| part == "..") {
        return None;
    }
    Some(full.to_string())
}

/// True for links and junctions (Windows "reparse points").
fn is_link(meta: &fs::Metadata) -> bool {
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

/// Every file under `root` last changed before `cutoff`, with its size.
pub fn old_files(root: &Path, cutoff: SystemTime) -> Vec<(PathBuf, u64)> {
    let mut found = Vec::new();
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
            } else if meta.modified().map(|t| t < cutoff).unwrap_or(false) {
                found.push((entry.path(), meta.len()));
            }
        }
    }
    found
}

/// One day ago: anything newer might still be in use.
pub fn default_cutoff() -> SystemTime {
    SystemTime::now() - Duration::from_secs(24 * 60 * 60)
}

/// Deletes the old files. Returns (files deleted, bytes freed).
/// Files that are in use just stay where they are.
pub fn clean(root: &Path, cutoff: SystemTime) -> (u64, u64) {
    let mut deleted = 0;
    let mut freed = 0;
    for (path, size) in old_files(root, cutoff) {
        if fs::remove_file(&path).is_ok() {
            deleted += 1;
            freed += size;
        }
    }
    (deleted, freed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn root_checks() {
        let p = r"C:\Users\Sam";
        let l = r"C:\Users\Sam\AppData\Local";
        assert_eq!(
            safe_temp_root(l, p, r"C:\Users\Sam\AppData\Local\Temp").as_deref(),
            Some(r"C:\Users\Sam\AppData\Local\Temp")
        );
        assert!(safe_temp_root(l, p, r"\\?\C:\Users\Sam\AppData\Local\Temp\").is_some());
        assert!(
            safe_temp_root(l, p, r"c:\users\sam\appdata\local\temp").is_some(),
            "case doesn't matter on Windows"
        );
        assert!(safe_temp_root(l, p, r"C:\Windows\Temp").is_none(), "outside your profile");
        assert!(
            safe_temp_root(l, p, r"C:\Users\Sammy\AppData\Local\Temp").is_none(),
            "a different profile"
        );
        assert!(safe_temp_root(l, p, r"C:\Users\Sam\Documents").is_none(), "not a Temp folder");
        assert!(safe_temp_root(l, p, r"C:\Users\Sam\..\Bob\Temp").is_none());
        assert!(safe_temp_root("", p, r"C:\Users\Sam\AppData\Local\Temp").is_none());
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
        fs::remove_dir_all(&base).unwrap();
    }
}
