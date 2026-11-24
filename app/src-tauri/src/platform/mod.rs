//! Picks the right code for the computer we're built on.
//! `#[cfg(windows)]` = only compile this on Windows. The rest of the app
//! calls `platform::scan()` and never needs to know which one it got.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::*;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
pub use self::other::*;
