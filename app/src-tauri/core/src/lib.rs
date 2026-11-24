//! FrameForge core: the rules behind the scan, the fix list and Undo.
//!
//! How the pieces fit:
//! - `model`  : the data shapes (checks, fixes, readings).
//! - `parse`  : small readers for text Windows gives us (powercfg, dates...).
//! - `rules`  : readings in, checks + score + fixes out.
//! - `backup` : remembers originals and plans the Undo.
//! - `temp`   : the careful temp folder cleanup.
//!
//! None of it calls Windows. The app in `src-tauri/src` does that, then
//! asks this crate what the numbers mean.

pub mod backup;
pub mod model;
pub mod parse;
pub mod rules;
pub mod temp;

pub use model::*;
pub use rules::build_report;
