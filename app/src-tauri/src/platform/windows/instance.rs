//! One FrameForge at a time. With "Start with Windows" it may already be
//! running in the tray, so opening it again brings that window forward
//! instead of starting a second copy (two copies would both watch game
//! profiles and both try to turn Game mode on and off).

use std::ffi::c_void;

use super::{processes, sys};

/// Per sign-in session, so two people signed in to one PC each get their own.
const NAME: &str = r"Local\FrameForge.App";
const ERROR_ALREADY_EXISTS: u32 = 183;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexW(attributes: *const c_void, initial_owner: i32, name: *const u16) -> *mut c_void;
    fn GetLastError() -> u32;
}

#[link(name = "user32")]
extern "system" {
    fn FindWindowExW(parent: *mut c_void, after: *mut c_void, class: *const u16, title: *const u16) -> *mut c_void;
    fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
    fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
}

/// True when this is the only copy. Otherwise shows the running copy's
/// window and returns false, and this copy should quit.
pub fn claim() -> bool {
    let name = sys::wide(NAME);
    // Safety: a 0-ended name; no security attributes (the session's default).
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) };
    let error = unsafe { GetLastError() };
    if handle.is_null() {
        // Can't tell: better two copies than none.
        return true;
    }
    if error != ERROR_ALREADY_EXISTS {
        // Kept open until FrameForge exits; Windows closes it then.
        return true;
    }
    // Safety: the handle we just got.
    unsafe { sys::CloseHandle(handle) };
    bring_forward();
    false
}

/// Shows the window titled "FrameForge" that belongs to a program with this
/// program's file name. A folder window with the same title is left alone.
fn bring_forward() {
    let me = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()));
    let Some(me) = me else { return };
    let title = sys::wide("FrameForge");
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
