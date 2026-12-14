//! TweakHawk core: the rules behind the scan, the fix list and Undo.
//!
//! How the pieces fit:
//! - `model`  : the data shapes (checks, fixes, readings).
//! - `parse`  : small readers for text Windows gives us (powercfg, dates...).
//! - `rules`  : readings in, checks + score + fixes out.
//! - `backup` : remembers originals and plans the Undo.
//! - `battery`: the Battery health card and the screen and sleep timeouts
//!   on This PC, and when the screen-off-on-battery fix is offered.
//! - `bgapps` : the Background apps tab (Chrome, Edge, Discord, Wallpaper
//!   Engine while you play) and its cost meter.
//! - `bloat`  : the Bloatware Radar (read only), the Store and browser
//!   background blockers' lists, and what they may never touch.
//! - `busy`   : counts changes running now, so Quit can wait for them.
//! - `device` : desktop, laptop or gaming laptop, and built-in graphics.
//! - `gpu`    : NVIDIA / AMD presets (Most fps, Balanced, Best looks).
//! - `gpu_backup` : old driver values, so a preset can be undone.
//! - `history` : the change history in Settings, and what may be put back.
//! - `driver_panel` : NVIDIA Control Panel and AMD Software settings, one at a time.
//! - `temp`   : the careful temp folder cleanup.
//! - `profiles` : game profiles (which game is running).
//! - `fps`    : reads Intel PresentMon's CSV for the real fps test.
//! - `calm`   : calming background apps while Game mode is on.
//! - `noise`  : the Background noise card: what runs and what wakes up (read only).
//! - `state`  : whether a setting is On, Off or Unknown, and how we checked.
//! - `live`   : graphics card use from Windows' GPU Engine counters, and the
//!   CPU meter Home and the game strip share.
//! - `cpu_heat` : CPU heat from a monitor app you already run (HWiNFO...).
//! - `usb`    : the USB port finder (which port your mouse and keyboard are in).
//! - `hw`     : PCIe lanes, Resizable BAR and Ryzen X3D chips (read only).
//! - `library`: game drives: where launchers keep games, HDD or SSD, free room.
//! - `link`   : the cable's speed and duplex, Wi-Fi signal and band (read only).
//! - `tasks`  : other companies' updaters that Task Scheduler starts (read only).
//! - `edid`   : a screen's own modes and refresh range.
//! - `paths`  : the registry places TweakHawk reads and changes.
//! - `preview`: "What will this change?" before a fix runs.
//! - `recovery`: the recovery kit Settings exports (a checked backup copy).
//! - `runs`   : what an fps test means: the likely limit, slowdowns, run tags,
//!   advice for this PC, and Keep or Revert after a change.
//! - `autopsy`: what lined up with each hitch during an fps test.
//! - `drift`  : "My Known-Good Setup" and what changed since, only by reading.
//! - `footprint`: the RAM and CPU TweakHawk itself uses.
//! - `startup`: TweakHawk's own "Start with Windows" line in the Run list.
//! - `settings_link`: the only Windows Settings pages TweakHawk may open.
//! - `update` : auto-update rules (key, address, versions, release notes).
//! - `overlays`: which game overlays are on, from Steam's settings file and
//!   the apps running now. Only reads.
//! - `strip`  : the game strip (a small see-through CPU/GPU/RAM bar): which
//!   corner, and where on the screen that is.
//!
//! None of it calls Windows. The app in `src-tauri/src` does that, then
//! asks this crate what the numbers mean.

pub mod anticheat;
pub mod autopsy;
pub mod backup;
pub mod battery;
pub mod bgapps;
pub mod bloat;
pub mod busy;
pub mod calm;
pub mod cleanup;
pub mod cpu_heat;
pub mod crashes;
pub mod device;
pub mod drift;
pub mod driver_panel;
pub mod edid;
pub mod footprint;
pub mod fps;
pub mod game_health;
pub mod gpu;
pub mod gpu_backup;
pub mod history;
pub mod hw;
pub mod installers;
pub mod library;
pub mod look;
pub mod link;
pub mod live;
pub mod model;
pub mod noise;
pub mod optimizers;
pub mod overlays;
pub mod stability;
pub mod parse;
pub mod paths;
pub mod preview;
pub mod profiles;
pub mod recovery;
pub mod rules;
pub mod runs;
pub mod settings_link;
pub mod shader;
pub mod ssd_health;
pub mod storage_sense;
pub mod storage_walk;
pub mod startup;
pub mod strip;
pub mod state;
pub mod tasks;
pub mod treemap;
pub mod temp;
pub mod update;
pub mod usb;
pub mod vitals;
pub mod wake;
pub mod winver;

pub use model::*;
pub use rules::build_report;
