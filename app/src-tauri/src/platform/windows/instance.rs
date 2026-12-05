//! One TweakHawk at a time. With "Start with Windows" it may already be
//! running in the tray, so opening it again brings that window forward
//! instead of starting a second copy (two copies would both watch game
//! profiles and both try to turn Game mode on and off).

use std::ffi::c_void;

use frameforge_core::startup::{claim_decision, instance_verdict, Claim, OLD_COPY_TEXT, OLD_COPY_TITLE};

use super::{processes, sys};

/// Per sign-in session, so two people signed in to one PC each get their own.
const NAME: &str = r"Local\TweakHawk.App";
/// The lock old copies used when the app was called FrameForge.
const OLD_NAME: &str = r"Local\FrameForge.App";
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;

#[link(name = "user32")]
extern "system" {
    fn FindWindowExW(parent: *mut c_void, after: *mut c_void, class: *const u16, title: *const u16) -> *mut c_void;
    fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
    fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
}

const MB_ICONINFORMATION: u32 = 0x40;
const MB_SETFOREGROUND: u32 = 0x1_0000;

/// True when this is the only copy. Otherwise shows the running copy's
/// window (or says an old FrameForge copy is running) and returns false,
/// and this copy should quit.
pub fn claim() -> bool {
    // Made with permissions every copy can open, so a copy running as
    // administrator and one that isn't still see each other.
    let (handle, error) = sys::open_shared_mutex(NAME);
    let new = instance_verdict(!handle.is_null(), error);
    // Holding the old lock too keeps an old FrameForge from starting
    // alongside this copy later.
    let (old_handle, old_error) = sys::open_shared_mutex(OLD_NAME);
    let old = instance_verdict(!old_handle.is_null(), old_error);
    match claim_decision(new, old) {
        // Both kept open until TweakHawk exits; Windows closes them then.
        Claim::Run => true,
        Claim::ShowRunning => {
            close(handle);
            close(old_handle);
            bring_forward();
            false
        }
        Claim::OldCopyRunning => {
            close(handle);
            close(old_handle);
            let text = sys::wide(OLD_COPY_TEXT);
            let title = sys::wide(OLD_COPY_TITLE);
            // Safety: 0-ended strings that live past the call; no owner window.
            unsafe {
                MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONINFORMATION | MB_SETFOREGROUND)
            };
            false
        }
    }
}

fn close(handle: *mut c_void) {
    if !handle.is_null() {
        // Safety: a handle we just got and haven't closed.
        unsafe { sys::CloseHandle(handle) };
    }
}

/// Shows the window titled "TweakHawk" that belongs to a program with this
/// program's file name. A folder window with the same title is left alone.
fn bring_forward() {
    let me = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    let Some(me) = me else { return };
    let title = sys::wide("TweakHawk");
    let mut after: *mut c_void = std::ptr::null_mut();
    loop {
        // Safety: a 0-ended title; Windows returns the next top-level window or null.
        let hwnd = unsafe { FindWindowExW(std::ptr::null_mut(), after, std::ptr::null(), title.as_ptr()) };
        if hwnd.is_null() {
            return;
        }
        after = hwnd;
        let mut pid = 0u32;
        // Safety: a window handle Windows just gave us and a number to fill.
        unsafe { sys::GetWindowThreadProcessId(hwnd, &mut pid) };
        let theirs = processes::image_path(pid)
            .and_then(|p| p.rsplit('\\').next().map(str::to_lowercase));
        if theirs.as_deref() == Some(me.as_str()) && pid != std::process::id() {
            // Safety: showing a window changes only how it looks.
            unsafe {
                ShowWindow(hwnd, SW_SHOW);
                ShowWindow(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
            return;
        }
    }
}
