//! Deletes old temp files through an open file, not by path.
//!
//! The walk (core/src/temp.rs) finds the files first and the deletes come
//! later, one by one. A program running as you could swap a folder in Temp
//! for a junction in between, so a delete by path would land wherever the
//! junction points. That only matters when FrameForge runs as administrator,
//! but then it would let any program you run delete any file. So for each
//! file, right before it goes:
//! 1. Every folder from Temp down to the file is looked at again: none may
//!    be a link or junction.
//! 2. The file itself is opened (never what a link in its place points to),
//!    and that open file is checked: still a plain file, still old.
//! 3. Windows is asked where that open file really is. It must still be
//!    inside Temp.
//! 4. Only then is a read-only mark cleared, and the file deleted through
//!    the same open file, so nothing can swap it in between.

use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::time::SystemTime;

use frameforge_core::temp;

use super::sys;

/// Deletes the old files under `root`, the checked temp folder. Returns
/// (files deleted, bytes freed). Nothing is deleted if Windows won't say
/// where the temp folder really is.
pub fn clean(root: &Path, cutoff: SystemTime) -> (u64, u64) {
    // fs::canonicalize asks Windows for the folder's real full path, the
    // same way as for each file below. The folder itself was checked not to
    // be a link, and it's checked again before every delete.
    let Ok(root_final) = fs::canonicalize(root) else { return (0, 0) };
    let root_final = root_final.to_string_lossy().into_owned();
    temp::clean_with(root, cutoff, |path| remove(root, &root_final, path, cutoff))
}

// Clearing the read-only mark on Windows doesn't open the file to other
// users the way it would on Unix.
#[allow(clippy::permissions_set_readonly_false)]
fn remove(root: &Path, root_final: &str, path: &Path, cutoff: SystemTime) -> bool {
    if !temp::folders_still_plain(root, path) {
        return false;
    }
    let Ok(file) = fs::OpenOptions::new()
        .access_mode(sys::DELETE | sys::FILE_READ_ATTRIBUTES | sys::FILE_WRITE_ATTRIBUTES)
        .share_mode(sys::FILE_SHARE_READ | sys::FILE_SHARE_WRITE | sys::FILE_SHARE_DELETE)
        .custom_flags(sys::FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    else {
        // Often in use by an open app: it stays.
        return false;
    };
    // Read from the open file, not the path.
    let Ok(meta) = file.metadata() else { return false };
    if temp::is_link(&meta) || !meta.is_file() || !temp::is_old(&meta, cutoff) {
        return false;
    }
    if !final_path(&file).is_some_and(|p| temp::final_path_is_under(root_final, &p)) {
        return false;
    }
    let read_only = meta.permissions().readonly();
    if read_only {
        // On an open file, set_permissions changes that file through its
        // handle, never by path.
        let mut writable = meta.permissions();
        writable.set_readonly(false);
        if file.set_permissions(writable).is_err() {
            return false;
        }
    }
    let delete: u8 = 1;
    // Safety: FILE_DISPOSITION_INFO is one byte (DeleteFile), and the handle
    // is open with DELETE access until `file` is dropped.
    let deleted = unsafe {
        sys::SetFileInformationByHandle(
            file.as_raw_handle(),
            sys::FILE_DISPOSITION_INFO_CLASS,
            (&delete as *const u8).cast(),
            1,
        )
    } != 0;
    if !deleted && read_only {
        // Still there: put the mark back.
        let _ = file.set_permissions(meta.permissions());
    }
    // The file goes when this last handle to it closes.
    drop(file);
    deleted
}

/// Where Windows says an open file really is, like
/// `\\?\C:\Users\Sam\AppData\Local\Temp\a.tmp`. Links and junctions on the
/// way are already followed in this answer.
fn final_path(file: &fs::File) -> Option<String> {
    let mut buf = vec![0u16; 1024];
    loop {
        // Safety: the buffer and its length; Windows writes at most that many.
        let n = unsafe { sys::GetFinalPathNameByHandleW(file.as_raw_handle(), buf.as_mut_ptr(), buf.len() as u32, 0) } as usize;
        if n == 0 {
            return None;
        }
        if n < buf.len() {
            return Some(String::from_utf16_lossy(&buf[..n]));
        }
        // Too small: n is the size it needs, with the ending 0.
        if n > 32_768 {
            return None;
        }
        buf.resize(n + 1, 0);
    }
}
