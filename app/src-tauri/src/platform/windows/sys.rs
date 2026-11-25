//! The few Windows functions FrameForge calls directly, written out by hand
//! from Microsoft's docs (wingdi.h, winuser.h, libloaderapi.h). The structs
//! are tested for size on any computer; the functions only exist on Windows.

use std::ffi::c_void;
use std::path::PathBuf;

/// Text for Windows: UTF-16 with a 0 at the end.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Text from a fixed Windows buffer, up to the first 0.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// DISPLAY_DEVICEW. 840 bytes.
#[repr(C)]
pub struct DisplayDevice {
    pub cb: u32,
    pub device_name: [u16; 32],
    pub device_string: [u16; 128],
    pub state_flags: u32,
    pub device_id: [u16; 128],
    pub device_key: [u16; 128],
}

impl DisplayDevice {
    pub fn new() -> DisplayDevice {
        // Safety: all numbers, so all zeros is valid.
        let mut d: DisplayDevice = unsafe { std::mem::zeroed() };
        d.cb = std::mem::size_of::<DisplayDevice>() as u32;
        d
    }
}

pub const DISPLAY_DEVICE_ATTACHED_TO_DESKTOP: u32 = 0x1;
pub const DISPLAY_DEVICE_PRIMARY_DEVICE: u32 = 0x4;
pub const DISPLAY_DEVICE_MIRRORING_DRIVER: u32 = 0x8;

/// DEVMODEW, display half. 220 bytes. The printer fields share space with
/// the display ones (a C union), which is the `union_part` here.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DevMode {
    pub device_name: [u16; 32],
    pub spec_version: u16,
    pub driver_version: u16,
    pub size: u16,
    pub driver_extra: u16,
    pub fields: u32,
    pub union_part: [u32; 4],
    pub color: i16,
    pub duplex: i16,
    pub y_resolution: i16,
    pub tt_option: i16,
    pub collate: i16,
    pub form_name: [u16; 32],
    pub log_pixels: u16,
    pub bits_per_pel: u32,
    pub pels_width: u32,
    pub pels_height: u32,
    pub display_flags: u32,
    pub display_frequency: u32,
    pub rest: [u32; 8],
}

impl DevMode {
    pub fn new() -> DevMode {
        // Safety: all numbers, so all zeros is valid.
        let mut d: DevMode = unsafe { std::mem::zeroed() };
        d.size = std::mem::size_of::<DevMode>() as u16;
        d
    }
}

pub const ENUM_CURRENT_SETTINGS: u32 = 0xFFFF_FFFF;
pub const DM_BITSPERPEL: u32 = 0x0004_0000;
pub const DM_PELSWIDTH: u32 = 0x0008_0000;
pub const DM_PELSHEIGHT: u32 = 0x0010_0000;
pub const DM_DISPLAYFREQUENCY: u32 = 0x0040_0000;
pub const DM_INTERLACED: u32 = 0x2;
pub const CDS_UPDATEREGISTRY: u32 = 0x1;
/// SYSTEM_POWER_STATUS. 12 bytes.
#[repr(C)]
#[derive(Default)]
pub struct PowerStatus {
    /// 0 = on battery, 1 = plugged in, 255 = unknown.
    pub ac_line_status: u8,
    /// 128 = no battery.
    pub battery_flag: u8,
    /// 0 to 100, 255 = unknown.
    pub battery_life_percent: u8,
    /// 1 = battery saver is on.
    pub system_status_flag: u8,
    pub battery_life_time: u32,
    pub battery_full_life_time: u32,
}

/// PROCESSENTRY32W, for listing running programs. 568 bytes on 64-bit Windows.
#[repr(C)]
pub struct ProcessEntry {
    pub size: u32,
    pub usage: u32,
    pub process_id: u32,
    pub default_heap_id: usize,
    pub module_id: u32,
    pub threads: u32,
    pub parent_process_id: u32,
    pub pri_class_base: i32,
    pub flags: u32,
    pub exe_file: [u16; 260],
}

impl ProcessEntry {
    pub fn new() -> ProcessEntry {
        // Safety: all numbers, so all zeros is valid.
        let mut p: ProcessEntry = unsafe { std::mem::zeroed() };
        p.size = std::mem::size_of::<ProcessEntry>() as u32;
        p
    }
}

pub const TH32CS_SNAPPROCESS: u32 = 0x2;
/// Enough to ask where a program is installed, and nothing more.
pub const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;

/// For efficiency mode: change and read a program's priority settings.
pub const PROCESS_SET_INFORMATION: u32 = 0x0200;
pub const PROCESS_QUERY_INFORMATION: u32 = 0x0400;
/// For trimming a program's memory (EmptyWorkingSet).
pub const PROCESS_SET_QUOTA: u32 = 0x0100;
pub const NORMAL_PRIORITY_CLASS: u32 = 0x20;
pub const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;
/// PROCESS_INFORMATION_CLASS values.
pub const PROCESS_MEMORY_PRIORITY: i32 = 0;
pub const PROCESS_POWER_THROTTLING: i32 = 4;
pub const MEMORY_PRIORITY_VERY_LOW: u32 = 1;
pub const PROCESS_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
pub const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;
pub const PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION: u32 = 0x4;

/// PROCESS_POWER_THROTTLING_STATE: EcoQoS on or off, or left to Windows.
#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct PowerThrottling {
    pub version: u32,
    pub control_mask: u32,
    pub state_mask: u32,
}

pub const CDS_TEST: u32 = 0x2;
pub const DISP_CHANGE_SUCCESSFUL: i32 = 0;
pub const DISP_CHANGE_RESTART: i32 = 1;
/// Only look in C:\Windows\System32 for a DLL, so a planted copy elsewhere
/// can't be loaded instead of the real driver file.
pub const LOAD_LIBRARY_SEARCH_SYSTEM32: u32 = 0x800;

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    pub fn LoadLibraryExW(name: *const u16, file: *mut c_void, flags: u32) -> *mut c_void;
    pub fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    pub fn FreeLibrary(module: *mut c_void) -> i32;
    pub fn GetSystemPowerStatus(out: *mut PowerStatus) -> i32;
    pub fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> *mut c_void;
    pub fn Process32FirstW(snapshot: *mut c_void, entry: *mut ProcessEntry) -> i32;
    pub fn Process32NextW(snapshot: *mut c_void, entry: *mut ProcessEntry) -> i32;
    pub fn CloseHandle(handle: *mut c_void) -> i32;
    pub fn OpenProcess(access: u32, inherit: i32, process_id: u32) -> *mut c_void;
    pub fn QueryFullProcessImageNameW(process: *mut c_void, flags: u32, name: *mut u16, size: *mut u32) -> i32;
    pub fn GetProcessTimes(process: *mut c_void, creation: *mut u64, exit: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    pub fn GetPriorityClass(process: *mut c_void) -> u32;
    pub fn SetPriorityClass(process: *mut c_void, class: u32) -> i32;
    pub fn GetProcessInformation(process: *mut c_void, class: i32, info: *mut c_void, size: u32) -> i32;
    pub fn SetProcessInformation(process: *mut c_void, class: i32, info: *const c_void, size: u32) -> i32;
    pub fn K32EmptyWorkingSet(process: *mut c_void) -> i32;
}

#[cfg(windows)]
#[link(name = "user32")]
extern "system" {
    pub fn EnumDisplayDevicesW(device: *const u16, index: u32, out: *mut DisplayDevice, flags: u32) -> i32;
    pub fn EnumDisplaySettingsW(device: *const u16, mode: u32, out: *mut DevMode) -> i32;
    pub fn ChangeDisplaySettingsExW(device: *const u16, mode: *mut DevMode, hwnd: *mut c_void, flags: u32, param: *mut c_void) -> i32;
    pub fn GetForegroundWindow() -> *mut c_void;
    pub fn GetWindowThreadProcessId(hwnd: *mut c_void, process_id: *mut u32) -> u32;
    pub fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, flags: u32) -> i32;
    pub fn SendMessageTimeoutW(
        hwnd: isize,
        msg: u32,
        wparam: usize,
        lparam: *const u16,
        flags: u32,
        timeout_ms: u32,
        result: *mut usize,
    ) -> isize;
}

/// ANIMATIONINFO: the "Animate windows when minimizing and maximizing" switch.
#[repr(C)]
pub struct AnimationInfo {
    pub size: u32,
    pub min_animate: i32,
}

impl AnimationInfo {
    pub fn new(on: bool) -> AnimationInfo {
        AnimationInfo {
            size: std::mem::size_of::<AnimationInfo>() as u32,
            min_animate: i32::from(on),
        }
    }
}

pub const SPI_GETANIMATION: u32 = 0x0048;
pub const SPI_SETANIMATION: u32 = 0x0049;
pub const SPIF_SENDCHANGE: u32 = 0x2;
pub const HWND_BROADCAST: isize = 0xFFFF;
pub const WM_SETTINGCHANGE: u32 = 0x001A;
pub const SMTO_ABORTIFHUNG: u32 = 0x2;

/// A driver DLL from System32. Unloaded when dropped.
#[cfg(windows)]
pub struct Library(*mut c_void);

#[cfg(windows)]
impl Library {
    pub fn system32(name: &str) -> Option<Library> {
        let name = wide(name);
        let handle = unsafe { LoadLibraryExW(name.as_ptr(), std::ptr::null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        (!handle.is_null()).then_some(Library(handle))
    }

    /// The address of an exported function, or None.
    pub fn function(&self, name: &str) -> Option<*mut c_void> {
        let mut c = name.as_bytes().to_vec();
        c.push(0);
        let f = unsafe { GetProcAddress(self.0, c.as_ptr()) };
        (!f.is_null()).then_some(f)
    }
}

#[cfg(windows)]
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.0);
        }
    }
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
    fn GetSystemWindowsDirectoryW(buffer: *mut u16, size: u32) -> u32;
}

fn ask_folder(call: unsafe extern "system" fn(*mut u16, u32) -> u32, fallback: &str) -> PathBuf {
    let mut buf = [0u16; 512];
    // Safety: the buffer and its length; Windows writes at most that many.
    let n = unsafe { call(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if n == 0 || n >= buf.len() {
        return PathBuf::from(fallback);
    }
    PathBuf::from(String::from_utf16_lossy(&buf[..n]))
}

/// SECURITY_ATTRIBUTES, for an object made with its own permissions.
// Mirrors a Windows structure: Windows reads the fields, Rust never does.
#[allow(dead_code)]
#[repr(C)]
pub struct SecurityAttributes {
    pub length: u32,
    pub descriptor: *mut c_void,
    pub inherit: i32,
}

pub const WAIT_OBJECT_0: u32 = 0;
pub const WAIT_ABANDONED: u32 = 0x80;
pub const WAIT_TIMEOUT: u32 = 0x102;
/// Enough to wait for a mutex and let it go, and nothing more.
pub const SYNCHRONIZE: u32 = 0x0010_0000;
pub const MUTEX_MODIFY_STATE: u32 = 0x0001;

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexExW(attributes: *const SecurityAttributes, name: *const u16, flags: u32, access: u32) -> *mut c_void;
    fn WaitForSingleObject(handle: *mut c_void, ms: u32) -> u32;
    fn ReleaseMutex(handle: *mut c_void) -> i32;
    fn GetLastError() -> u32;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

#[cfg(windows)]
#[link(name = "advapi32")]
extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        sddl: *const u16,
        revision: u32,
        descriptor: *mut *mut c_void,
        size: *mut u32,
    ) -> i32;
}

/// Who may wait for FrameForge's lock: anyone signed in (the lock is in this
/// sign-in's own "Local" space, so that means your own programs), only to
/// wait for it and let it go. Set on purpose so a copy running as
/// administrator and one that isn't can both open it, whichever made it.
const LOCK_PERMISSIONS: &str = "D:(A;;0x100001;;;AU)(A;;0x100001;;;SY)(A;;0x100001;;;BA)";

/// Why a named mutex couldn't be taken.
#[cfg(windows)]
pub enum MutexError {
    /// Another program held it for the whole wait.
    Busy,
    /// Windows refused, with this error code.
    Failed(u32),
}

/// A named Windows mutex, shared by every process in this sign-in. Held
/// until dropped. Windows lets it go by itself if the process ends while
/// holding it.
#[cfg(windows)]
pub struct NamedMutex(*mut c_void);

#[cfg(windows)]
impl NamedMutex {
    /// Waits up to `timeout_ms` for the mutex called `name`, making it if
    /// nobody has yet. One that a crashed process left behind counts as free:
    /// the files it guards are only ever swapped in whole.
    pub fn acquire(name: &str, timeout_ms: u32) -> Result<NamedMutex, MutexError> {
        let sddl = wide(LOCK_PERMISSIONS);
        let mut descriptor: *mut c_void = std::ptr::null_mut();
        // Safety: a 0-ended text, and Windows writes one pointer we free below.
        if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut descriptor, std::ptr::null_mut()) } == 0 {
            return Err(MutexError::Failed(unsafe { GetLastError() }));
        }
        let attributes = SecurityAttributes {
            length: std::mem::size_of::<SecurityAttributes>() as u32,
            descriptor,
            inherit: 0,
        };
        let name = wide(name);
        // Safety: both pointers live until the call returns.
        let handle = unsafe { CreateMutexExW(&attributes, name.as_ptr(), 0, SYNCHRONIZE | MUTEX_MODIFY_STATE) };
        let error = unsafe { GetLastError() };
        unsafe { LocalFree(descriptor) };
        if handle.is_null() {
            return Err(MutexError::Failed(error));
        }
        // Safety: a handle we just opened.
        match unsafe { WaitForSingleObject(handle, timeout_ms) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(NamedMutex(handle)),
            other => {
                let e = if other == WAIT_TIMEOUT { MutexError::Busy } else { MutexError::Failed(unsafe { GetLastError() }) };
                unsafe { CloseHandle(handle) };
                Err(e)
            }
        }
    }
}

#[cfg(windows)]
impl Drop for NamedMutex {
    fn drop(&mut self) {
        // Safety: we own the handle, and this thread took the mutex (the
        // raw pointer keeps NamedMutex on the thread that made it).
        unsafe {
            ReleaseMutex(self.0);
            CloseHandle(self.0);
        }
    }
}

/// The real System32 folder, from Windows itself and not the SystemRoot
/// setting, which whatever started FrameForge could have changed. Windows'
/// own programs (powercfg, PowerShell, fsutil) run from here by full path.
pub fn system32() -> PathBuf {
    ask_folder(GetSystemDirectoryW, r"C:\Windows\System32")
}

/// The real Windows folder, asked the same way.
pub fn windows_folder() -> PathBuf {
    ask_folder(GetSystemWindowsDirectoryW, r"C:\Windows")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_match_windows() {
        assert_eq!(std::mem::size_of::<DisplayDevice>(), 840);
        assert_eq!(std::mem::size_of::<DevMode>(), 220);
        assert_eq!(std::mem::size_of::<PowerStatus>(), 12);
        assert_eq!(std::mem::size_of::<AnimationInfo>(), 8);
        assert_eq!(std::mem::size_of::<PowerThrottling>(), 12);
        assert_eq!(std::mem::offset_of!(PowerStatus, battery_life_time), 4);
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(std::mem::size_of::<ProcessEntry>(), 568);
            assert_eq!(std::mem::offset_of!(ProcessEntry, exe_file), 44);
        }
        assert_eq!(std::mem::offset_of!(DevMode, fields), 72);
        assert_eq!(std::mem::offset_of!(DevMode, bits_per_pel), 168);
        assert_eq!(std::mem::offset_of!(DevMode, pels_width), 172);
        assert_eq!(std::mem::offset_of!(DevMode, display_frequency), 184);
    }

    #[test]
    fn text() {
        assert_eq!(wide("A"), vec![65, 0]);
        let mut buf = [0u16; 8];
        buf[..2].copy_from_slice(&[72, 105]);
        assert_eq!(from_wide(&buf), "Hi");
    }
}
