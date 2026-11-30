//! The Recycle Bin, through Windows' own shell calls. Reading it changes
//! nothing. Emptying it only happens for the "recycle-bin" fix, after the
//! person ticked a second box that named its size, and only when it holds no
//! more than that now (core/src/cleanup.rs `recycle_bin_ok`).

use frameforge_core::cleanup;
use frameforge_core::model::RecycleBin;

/// SHQUERYRBINFO. shellapi.h packs it to 8 on 64-bit Windows, which is the
/// plain C layout here: 24 bytes.
#[repr(C)]
struct QueryInfo {
    size_of: u32,
    bytes: i64,
    items: i64,
}

const SHERB_NOCONFIRMATION: u32 = 0x1;
const SHERB_NOPROGRESSUI: u32 = 0x2;
const SHERB_NOSOUND: u32 = 0x4;

#[link(name = "shell32")]
extern "system" {
    fn SHQueryRecycleBinW(root: *const u16, info: *mut QueryInfo) -> i32;
    fn SHEmptyRecycleBinW(window: *mut core::ffi::c_void, root: *const u16, flags: u32) -> i32;
}

/// What's in the Recycle Bin on every drive. None when Windows didn't say.
pub fn read() -> Option<RecycleBin> {
    let mut info = QueryInfo { size_of: std::mem::size_of::<QueryInfo>() as u32, bytes: 0, items: 0 };
    // Safety: a null root means every drive, and `info` is the size it says.
    let hr = unsafe { SHQueryRecycleBinW(std::ptr::null(), &mut info) };
    if hr < 0 || info.bytes < 0 || info.items < 0 {
        return None;
    }
    Some(RecycleBin { bytes: info.bytes as u64, items: info.items as u64 })
}

/// Empties the Recycle Bin on every drive, then reads it again. `confirmed`
/// is the size the person said yes to.
pub fn empty(confirmed: Option<u64>) -> Result<String, String> {
    let before = read().ok_or("Windows didn't say what's in the Recycle Bin, so it was left as it is")?;
    cleanup::recycle_bin_ok(confirmed, before.bytes)?;
    // No Windows box of its own: the person already said yes in FrameForge,
    // to this size.
    // Safety: no window, a null root (every drive) and plain flags.
    let hr = unsafe { SHEmptyRecycleBinW(std::ptr::null_mut(), std::ptr::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
    let after = read();
    let left = after.map_or(0, |a| a.bytes);
    if hr < 0 && left >= before.bytes {
        return Err("Windows didn't empty the Recycle Bin".into());
    }
    let freed = before.bytes.saturating_sub(left);
    let mut note = format!("Emptied the Recycle Bin and freed {}.", cleanup::size_words(freed));
    match after {
        Some(a) if a.bytes > 0 => note.push_str(&format!(
            " {} stayed (often a file an open app is still using).",
            cleanup::size_words(a.bytes)
        )),
        Some(_) => {}
        None => note.push_str(" Windows didn't say what's left in it."),
    }
    Ok(note)
}
