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
