//! Making a registry change show up right away, where Windows allows it.
//!
//! Some settings are only read by Windows when you sign in. For those, the
//! registry value is the real setting and it kicks in after a sign-out. A
//! few can be switched on the spot, and this file does that, then asks
//! Windows how they are now.

use std::ffi::c_void;

use super::sys::*;

/// Is "Animate windows when minimizing and maximizing" on right now?
/// None if Windows wouldn't say.
pub fn animations_on() -> Option<bool> {
    let mut info = AnimationInfo::new(true);
    let ok = unsafe { SystemParametersInfoW(SPI_GETANIMATION, info.size, (&mut info as *mut AnimationInfo).cast::<c_void>(), 0) };
    (ok != 0).then_some(info.min_animate != 0)
}

/// Switches window animations on or off now. The registry value is already
/// written by the caller, so this only changes what's running and tells
/// open apps. False if Windows refused.
pub fn set_animations(on: bool) -> bool {
    let mut info = AnimationInfo::new(on);
    let ok = unsafe { SystemParametersInfoW(SPI_SETANIMATION, info.size, (&mut info as *mut AnimationInfo).cast::<c_void>(), SPIF_SENDCHANGE) };
    ok != 0
}

/// Tells every open window that a setting changed, the same message the
/// Settings app sends. "ImmersiveColorSet" makes the taskbar and Start pick
/// up the transparency switch without a sign-out.
pub fn tell_windows(area: &str) {
    let text = wide(area);
    let mut result = 0usize;
    // A timeout and "skip hung windows", so one frozen app can't freeze FrameForge.
    unsafe {
        SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, 0, text.as_ptr(), SMTO_ABORTIFHUNG, 2000, &mut result);
    }
}

/// SystemParametersInfo's mouse calls: [first step, second step, on].
const SPI_GETMOUSE: u32 = 0x0003;
const SPI_SETMOUSE: u32 = 0x0004;

/// The pointer speed-up Windows is running now. None if Windows wouldn't say.
pub fn mouse_accel() -> Option<[i32; 3]> {
    let mut v = [0i32; 3];
    let ok = unsafe { SystemParametersInfoW(SPI_GETMOUSE, 0, v.as_mut_ptr().cast::<c_void>(), 0) };
    (ok != 0).then_some(v)
}

/// Changes the running pointer speed-up and tells open apps. The registry
/// is already written by the caller. False if Windows refused.
pub fn set_mouse_accel(values: [i32; 3]) -> bool {
    let mut v = values;
    let ok = unsafe { SystemParametersInfoW(SPI_SETMOUSE, 0, v.as_mut_ptr().cast::<c_void>(), SPIF_SENDCHANGE) };
    ok != 0
}

/// SystemParametersInfo's Accessibility calls, in the order FrameForge keeps
/// the three features (Sticky, Filter, Toggle Keys): (get, set, struct size
/// in bytes). Each struct starts with its size, then its dwFlags; FILTERKEYS
/// has four more numbers after that, which are read and written back as
/// they were.
const ACCESS_CALLS: [(u32, u32, u32); 3] = [(0x003A, 0x003B, 8), (0x0032, 0x0033, 24), (0x0034, 0x0035, 8)];

/// The struct as six u32s: [size, flags, then FILTERKEYS' timings].
fn access_get(i: usize) -> Option<[u32; 6]> {
    let (get, _, size) = ACCESS_CALLS[i];
    let mut v = [0u32; 6];
    v[0] = size;
    let ok = unsafe { SystemParametersInfoW(get, size, v.as_mut_ptr().cast::<c_void>(), 0) };
    (ok != 0).then_some(v)
}

/// The switches Windows runs now for each of the three, None where Windows
/// wouldn't say.
pub fn access_flags() -> [Option<u32>; 3] {
    [0, 1, 2].map(|i| access_get(i).map(|v| v[1]))
}

/// Sets one feature's switches now, keeping every other part of its
/// struct as Windows had it, and tells open apps. The registry is written
/// by the caller. False if Windows refused or wouldn't read it first.
pub fn set_access_flags(i: usize, flags: u32) -> bool {
    let (_, set, size) = ACCESS_CALLS[i];
    let Some(mut v) = access_get(i) else { return false };
    v[0] = size;
    v[1] = flags;
    let ok = unsafe { SystemParametersInfoW(set, size, v.as_mut_ptr().cast::<c_void>(), SPIF_SENDCHANGE) };
    ok != 0
}
