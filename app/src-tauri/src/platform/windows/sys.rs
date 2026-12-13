//! The few Windows functions TweakHawk calls directly, written out by hand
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

/// PROCESS_MEMORY_COUNTERS_EX, for TweakHawk's own memory in the status bar.
#[repr(C)]
pub struct MemoryCounters {
    pub cb: u32,
    pub page_fault_count: u32,
    pub peak_working_set_size: usize,
    pub working_set_size: usize,
    pub quota_peak_paged_pool_usage: usize,
    pub quota_paged_pool_usage: usize,
    pub quota_peak_non_paged_pool_usage: usize,
    pub quota_non_paged_pool_usage: usize,
    pub pagefile_usage: usize,
    pub peak_pagefile_usage: usize,
    pub private_usage: usize,
}

impl MemoryCounters {
    pub fn new() -> MemoryCounters {
        // Safety: all numbers, so all zeros is valid.
        let mut m: MemoryCounters = unsafe { std::mem::zeroed() };
        m.cb = std::mem::size_of::<MemoryCounters>() as u32;
        m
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
    pub fn K32GetProcessMemoryInfo(process: *mut c_void, counters: *mut MemoryCounters, size: u32) -> i32;
    pub fn GetFirmwareType(kind: *mut u32) -> i32;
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

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn GetOEMCP() -> u32;
    fn MultiByteToWideChar(code_page: u32, flags: u32, text: *const u8, text_len: i32, out: *mut u16, out_len: i32) -> i32;
}

/// What a console tool like powercfg printed into a pipe. It writes in the
/// OEM code page (850 in much of Europe, say), not UTF-8, so a plan named
/// "Höchstleistung" would read wrong as UTF-8. Falls back to UTF-8 if
/// Windows can't convert it.
#[cfg(windows)]
pub fn from_oem(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    if let Ok(len) = i32::try_from(bytes.len()) {
        // Safety: the first call only asks how many UTF-16 units are
        // needed; the second fills a buffer of exactly that many.
        unsafe {
            let page = GetOEMCP();
            let need = MultiByteToWideChar(page, 0, bytes.as_ptr(), len, std::ptr::null_mut(), 0);
            if need > 0 {
                let mut buf = vec![0u16; need as usize];
                let got = MultiByteToWideChar(page, 0, bytes.as_ptr(), len, buf.as_mut_ptr(), need);
                if got > 0 {
                    buf.truncate(got as usize);
                    return String::from_utf16_lossy(&buf);
                }
            }
        }
    }
    String::from_utf8_lossy(bytes).into_owned()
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

/// Who may wait for TweakHawk's lock: anyone signed in (the lock is in this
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

/// Opens the mutex called `name`, making it if nobody has, with
/// LOCK_PERMISSIONS so a copy running as administrator and one that isn't
/// can both open it. Gives the handle (null when Windows refused) and
/// Windows' error code right after, which says whether it already existed.
#[cfg(windows)]
pub fn open_shared_mutex(name: &str) -> (*mut c_void, u32) {
    let sddl = wide(LOCK_PERMISSIONS);
    let mut descriptor: *mut c_void = std::ptr::null_mut();
    // Safety: a 0-ended text, and Windows writes one pointer we free below.
    if unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), 1, &mut descriptor, std::ptr::null_mut()) } == 0 {
        return (std::ptr::null_mut(), unsafe { GetLastError() });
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
    // Safety: Windows allocated the descriptor with LocalAlloc; freed once.
    unsafe { LocalFree(descriptor) };
    (handle, error)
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
        let (handle, error) = open_shared_mutex(name);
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

/// A Windows GUID, laid out the way Windows keeps it. 16 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// FOLDERID_LocalAppData, {F1B32785-6FBA-4FCF-9D55-7B8E7F157091}.
pub const FOLDERID_LOCAL_APP_DATA: Guid = Guid {
    data1: 0xF1B3_2785,
    data2: 0x6FBA,
    data3: 0x4FCF,
    data4: [0x9D, 0x55, 0x7B, 0x8E, 0x7F, 0x15, 0x70, 0x91],
};

/// FOLDERID_LocalAppDataLow, {A520A1A4-1780-4FF6-BD18-167343C5AF16}: your
/// AppData\LocalLow, where current NVIDIA drivers keep their shader caches.
pub const FOLDERID_LOCAL_APP_DATA_LOW: Guid = Guid {
    data1: 0xA520_A1A4,
    data2: 0x1780,
    data3: 0x4FF6,
    data4: [0xBD, 0x18, 0x16, 0x73, 0x43, 0xC5, 0xAF, 0x16],
};

/// FOLDERID_RoamingAppData, {3EB685DB-65F9-4CF6-A03A-E3EF65729F3D}: your
/// AppData\Roaming, where Discord keeps its cache.
pub const FOLDERID_ROAMING_APP_DATA: Guid = Guid {
    data1: 0x3EB6_85DB,
    data2: 0x65F9,
    data3: 0x4CF6,
    data4: [0xA0, 0x3A, 0xE3, 0xEF, 0x65, 0x72, 0x9F, 0x3D],
};

/// FOLDERID_Profile, {5E6C858F-0E22-4760-9AFE-EA3317B67173}: your profile
/// folder, like C:\Users\Sam.
pub const FOLDERID_PROFILE: Guid = Guid {
    data1: 0x5E6C_858F,
    data2: 0x0E22,
    data3: 0x4760,
    data4: [0x9A, 0xFE, 0xEA, 0x33, 0x17, 0xB6, 0x71, 0x73],
};

/// FOLDERID_Documents, {FDD39AD0-238F-46AF-ADB4-6C85480369C7}: your
/// Documents folder, wherever OneDrive or you moved it.
pub const FOLDERID_DOCUMENTS: Guid = Guid {
    data1: 0xFDD3_9AD0,
    data2: 0x238F,
    data3: 0x46AF,
    data4: [0xAD, 0xB4, 0x6C, 0x85, 0x48, 0x03, 0x69, 0xC7],
};

/// FOLDERID_ProgramFiles, {905E63B6-C1BF-494E-B29C-65B732D3D21A}.
pub const FOLDERID_PROGRAM_FILES: Guid = Guid {
    data1: 0x905E_63B6,
    data2: 0xC1BF,
    data3: 0x494E,
    data4: [0xB2, 0x9C, 0x65, 0xB7, 0x32, 0xD3, 0xD2, 0x1A],
};

/// FOLDERID_ProgramFilesX86, {7C5A40EF-A0FB-4BFC-874A-C0F2E0B9FA8E}.
pub const FOLDERID_PROGRAM_FILES_X86: Guid = Guid {
    data1: 0x7C5A_40EF,
    data2: 0xA0FB,
    data3: 0x4BFC,
    data4: [0x87, 0x4A, 0xC0, 0xF2, 0xE0, 0xB9, 0xFA, 0x8E],
};

#[cfg(windows)]
#[link(name = "shell32")]
extern "system" {
    fn SHGetKnownFolderPath(id: *const Guid, flags: u32, token: *mut c_void, path: *mut *mut u16) -> i32;
}

#[cfg(windows)]
#[link(name = "ole32")]
extern "system" {
    fn CoTaskMemFree(memory: *mut c_void);
}

/// A folder by its Windows id, asked of Windows itself instead of read from
/// settings like LOCALAPPDATA or USERPROFILE, which whatever started
/// TweakHawk could have changed. None if Windows won't say.
#[cfg(windows)]
pub fn known_folder(id: &Guid) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let mut path: *mut u16 = std::ptr::null_mut();
    // Safety: Windows fills `path` with a 0-ended text it made, which must be
    // freed with CoTaskMemFree whether or not the call worked.
    let result = unsafe { SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut path) };
    let folder = if result >= 0 && !path.is_null() {
        let mut len = 0;
        // Safety: the text ends with a 0, and we stop there.
        while unsafe { *path.add(len) } != 0 {
            len += 1;
        }
        let text = unsafe { std::slice::from_raw_parts(path, len) };
        Some(PathBuf::from(std::ffi::OsString::from_wide(text)))
    } else {
        None
    };
    unsafe { CoTaskMemFree(path.cast()) };
    folder.filter(|p| p.is_absolute())
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn SetDefaultDllDirectories(flags: u32) -> i32;
}

/// LOAD_LIBRARY_SEARCH_DEFAULT_DIRS: the app's folder, System32 and folders
/// added on purpose. Not the current folder and not PATH.
const LOAD_LIBRARY_SEARCH_DEFAULT_DIRS: u32 = 0x1000;

/// From now on, DLLs loaded later (by TweakHawk, Tauri or WebView2) come
/// only from the app's folder and System32. Best effort: on failure Windows
/// keeps its usual search, as before.
#[cfg(windows)]
pub fn safe_dll_search() {
    // Safety: takes a plain number and changes only where this process looks.
    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    }
}

/// Starts `cmd` with only the plain Windows settings (see
/// parse::child_env_keep), and PATH, SystemRoot and windir from Windows'
/// own folders, so nothing set by whatever started TweakHawk loads into a
/// program it runs as administrator.
#[cfg(windows)]
pub fn plain_env(cmd: &mut std::process::Command) -> &mut std::process::Command {
    cmd.env_clear();
    for (name, value) in std::env::vars_os() {
        if name.to_str().is_some_and(frameforge_core::parse::child_env_keep) {
            cmd.env(name, value);
        }
    }
    let win = windows_folder();
    let sys32 = system32();
    let path = format!("{};{};{}", sys32.display(), win.display(), sys32.join(r"WindowsPowerShell\v1.0").display());
    cmd.env("SystemRoot", &win).env("windir", &win).env("PATH", path)
}

/// Runs `cmd` like `Command::output`, but gives up after `limit`: the
/// program is stopped and Ok(None) comes back. Without a limit a program
/// that hangs (PowerShell, powercfg, fsutil) would keep Apply or the scan
/// busy until TweakHawk restarts. What it prints is read on other threads,
/// so a full pipe can't stall it; up to 1 MB of each is kept.
pub fn output_within(cmd: &mut std::process::Command, limit: std::time::Duration) -> std::io::Result<Option<std::process::Output>> {
    use std::io::Read;
    use std::process::Stdio;
    fn read_all<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<Vec<u8>> {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if let Some(mut p) = pipe {
                let _ = p.by_ref().take(1 << 20).read_to_end(&mut bytes);
                // The rest is read and dropped, so the program never waits on a full pipe.
                let _ = std::io::copy(&mut p, &mut std::io::sink());
            }
            bytes
        })
    }
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let stdout = read_all(child.stdout.take());
    let stderr = read_all(child.stderr.take());
    let started = std::time::Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) if started.elapsed() < limit => std::thread::sleep(std::time::Duration::from_millis(50)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                // The reading threads end on their own once the pipes close.
                return Ok(None);
            }
            Err(e) => {
                let _ = child.kill();
                return Err(e);
            }
        }
    };
    Ok(Some(std::process::Output {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    }))
}

/// For deleting a temp file through an open handle (see temp_clean.rs).
pub const DELETE: u32 = 0x0001_0000;
pub const FILE_READ_ATTRIBUTES: u32 = 0x0080;
pub const FILE_WRITE_ATTRIBUTES: u32 = 0x0100;
pub const FILE_SHARE_READ: u32 = 0x1;
pub const FILE_SHARE_WRITE: u32 = 0x2;
pub const FILE_SHARE_DELETE: u32 = 0x4;
/// Open a link or junction itself, never what it points to.
pub const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
/// FILE_INFO_BY_HANDLE_CLASS: FileDispositionInfo.
pub const FILE_DISPOSITION_INFO_CLASS: i32 = 4;

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    pub fn GetFinalPathNameByHandleW(file: *mut c_void, path: *mut u16, size: u32, flags: u32) -> u32;
    pub fn SetFileInformationByHandle(file: *mut c_void, class: i32, info: *const c_void, size: u32) -> i32;
}

/// The real System32 folder, from Windows itself and not the SystemRoot
/// setting, which whatever started TweakHawk could have changed. Windows'
/// own programs (powercfg, PowerShell, fsutil) run from here by full path.
pub fn system32() -> PathBuf {
    ask_folder(GetSystemDirectoryW, r"C:\Windows\System32")
}

/// The real Windows folder, asked the same way.
pub fn windows_folder() -> PathBuf {
    ask_folder(GetSystemWindowsDirectoryW, r"C:\Windows")
}

/// Some(true) when Windows started in UEFI mode, Some(false) for legacy
/// BIOS, None when Windows doesn't say (FIRMWARE_TYPE: 1 BIOS, 2 UEFI).
/// Only reads; no admin needed.
#[cfg(windows)]
pub fn uefi() -> Option<bool> {
    let mut kind = 0u32;
    // Safety: Windows writes one number into `kind`.
    let ok = unsafe { GetFirmwareType(&mut kind) } != 0;
    match (ok, kind) {
        (true, 1) => Some(false),
        (true, 2) => Some(true),
        _ => None,
    }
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
        assert_eq!(std::mem::size_of::<Guid>(), 16);
    }

    #[test]
    fn text() {
        assert_eq!(wide("A"), vec![65, 0]);
        let mut buf = [0u16; 8];
        buf[..2].copy_from_slice(&[72, 105]);
        assert_eq!(from_wide(&buf), "Hi");
    }
}
