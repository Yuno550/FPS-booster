//! The Storage Map's scan: what's taking up a drive. Only reads. It lists
//! folders, never opens a file, and has no way to delete anything.
//!
//! One scan at a time, on a thread of its own, so the window keeps
//! working. It stops after core's SCAN_SECONDS, or when you press Stop,
//! with what it found until then. Links, junctions and cloud-only files
//! (anything marked as a reparse point) are skipped, so nothing is counted
//! twice and OneDrive never downloads a file because of TweakHawk. What
//! to keep is decided in core/src/storage_walk.rs.

use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use frameforge_core::storage_walk::{self as walk, Item, Lister, ScanProgress};
use frameforge_core::treemap::{self, Tree, View};
use frameforge_core::vitals::DriveSpace;

use super::{games, reveal, vitals};

/// FILE_ATTRIBUTE_OFFLINE and the two "recall" marks: the file's data
/// isn't on this drive.
const NOT_HERE: u32 = 0x1000 | 0x4_0000 | 0x40_0000;

struct State {
    /// Which scan this is, so a stopped scan's thread can't overwrite a
    /// newer one's result.
    run: u64,
    drive: String,
    tree: Option<Tree>,
    progress: ScanProgress,
    started: Instant,
    cancel: Arc<AtomicBool>,
    items: Arc<AtomicU64>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
static RUNS: AtomicU64 = AtomicU64::new(0);

/// Lists one folder with Rust's own read_dir, which on Windows reads the
/// size and marks from the folder listing itself, without opening files.
struct FsLister {
    root: PathBuf,
    cancel: Arc<AtomicBool>,
    items: Arc<AtomicU64>,
    until: Instant,
}

impl Lister for FsLister {
    fn list(&mut self, names: &[String]) -> Option<Vec<Item>> {
        let mut path = self.root.clone();
        for n in names {
            path.push(n);
        }
        let entries = std::fs::read_dir(&path).ok()?;
        let mut out = Vec::new();
        for e in entries.flatten() {
            self.items.fetch_add(1, Ordering::Relaxed);
            // DirEntry::metadata doesn't follow links on Windows.
            let Ok(md) = e.metadata() else { continue };
            let attrs = md.file_attributes();
            if attrs & reveal::REPARSE_POINT != 0 {
                continue;
            }
            // A name Windows allows but that isn't valid text can't be
            // walked into by name, so it's left out.
            let Some(name) = e.file_name().to_str().map(str::to_string) else { continue };
            if md.is_dir() {
                out.push(Item::Folder { name });
            } else if attrs & NOT_HERE == 0 {
                out.push(Item::File { name, bytes: md.len() });
            }
        }
        Some(out)
    }

    fn stop(&mut self) -> bool {
        self.cancel.load(Ordering::Relaxed) || Instant::now() >= self.until
    }
}

/// The fixed drives with their free room, for the drive picker.
pub fn drives() -> Vec<DriveSpace> {
    vitals::drive_spaces()
}

/// Starts a scan of `drive` ("C:"), stopping any scan still running.
pub fn start(drive: &str) -> Result<ScanProgress, String> {
    let drive = walk::drive_letter(drive).ok_or("Pick one of this PC's drives")?;
    if !games::fixed_drive_letters().contains(&drive) {
        return Err(format!("{drive} isn't one of this PC's fixed drives"));
    }
    let run = RUNS.fetch_add(1, Ordering::SeqCst) + 1;
    let cancel = Arc::new(AtomicBool::new(false));
    let items = Arc::new(AtomicU64::new(0));
    let progress = ScanProgress { drive: drive.clone(), running: true, ..Default::default() };
    {
        let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = state.as_ref() {
            old.cancel.store(true, Ordering::Relaxed);
        }
        *state = Some(State {
            run,
            drive: drive.clone(),
            tree: None,
            progress: progress.clone(),
            started: Instant::now(),
            cancel: cancel.clone(),
            items: items.clone(),
        });
    }
    let mut lister = FsLister {
        root: PathBuf::from(format!("{drive}\\")),
        cancel: cancel.clone(),
        items,
        until: Instant::now() + Duration::from_secs(walk::SCAN_SECONDS),
    };
    std::thread::Builder::new()
        .name("storage-scan".into())
        .spawn(move || {
            let (tree, w) = walk::scan_drive(&drive, &mut lister);
            let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(s) = state.as_mut().filter(|s| s.run == run) {
                s.progress.running = false;
                s.progress.done = true;
                s.progress.partial = w.partial;
                s.progress.cancelled = cancel.load(Ordering::Relaxed);
                s.progress.denied = w.denied;
                s.progress.items = s.items.load(Ordering::Relaxed);
                s.progress.seconds = s.started.elapsed().as_secs();
                s.tree = Some(tree);
            }
        })
        .map_err(|e| format!("The scan didn't start: {e}"))?;
    Ok(progress)
}

/// How the scan is going, or the last scan's result.
pub fn status() -> ScanProgress {
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    match state.as_ref() {
        None => ScanProgress::default(),
        Some(s) => {
            let mut p = s.progress.clone();
            if p.running {
                p.items = s.items.load(Ordering::Relaxed);
                p.seconds = s.started.elapsed().as_secs();
            }
            p
        }
    }
}

/// Stops the scan; what it found so far stays.
pub fn cancel() {
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = state.as_ref() {
        s.cancel.store(true, Ordering::Relaxed);
    }
}

/// What the map shows for folder `id` (0 is the drive), on a `width` by
/// `height` map.
pub fn view(id: usize, width: f64, height: f64) -> Result<View, String> {
    let (w, h) = (clamp_size(width), clamp_size(height));
    let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let tree = state.as_ref().and_then(|s| s.tree.as_ref()).ok_or("Scan a drive first")?;
    treemap::view(tree, id, w, h, walk::join).ok_or_else(|| "That folder isn't in the scan any more".to_string())
}

fn clamp_size(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(100.0, 4000.0)
    } else {
        1000.0
    }
}

/// "Look closer": reads one folder that was past the first scan's depth,
/// then shows it. Takes up to core's CLOSER_SECONDS.
pub fn closer(id: usize, width: f64, height: f64) -> Result<View, String> {
    let (run, drive, name, names) = {
        let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let s = state.as_ref().ok_or("Scan a drive first")?;
        if s.progress.running {
            return Err("Wait for the scan to finish first".into());
        }
        let tree = s.tree.as_ref().ok_or("Scan a drive first")?;
        let node = tree.nodes.get(id).ok_or("That folder isn't in the scan any more")?;
        if !node.is_dir || id == 0 {
            return Err("That isn't a folder".into());
        }
        (s.run, s.drive.clone(), node.name.clone(), walk::names_below_root(tree, id))
    };
    let mut lister = FsLister {
        root: PathBuf::from(format!("{drive}\\")),
        cancel: Arc::new(AtomicBool::new(false)),
        items: Arc::new(AtomicU64::new(0)),
        until: Instant::now() + Duration::from_secs(walk::CLOSER_SECONDS),
    };
    let (sub, w) = walk::scan_folder(&name, &names, &mut lister);
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let s = state.as_mut().filter(|s| s.run == run).ok_or("A new scan started, so that look was left out")?;
    let tree = s.tree.as_mut().ok_or("Scan a drive first")?;
    // Check it's still the same folder before putting the new parts in.
    if walk::names_below_root(tree, id) != names {
        return Err("That folder isn't in the scan any more".into());
    }
    walk::graft(tree, id, &sub);
    if w.partial {
        s.progress.partial = true;
    }
    s.progress.denied += w.denied;
    treemap::view(tree, id, clamp_size(width), clamp_size(height), walk::join).ok_or_else(|| "That folder isn't in the scan any more".to_string())
}

/// Opens Explorer at a file or folder from the scan.
pub fn open(id: usize) -> Result<(), String> {
    let path = {
        let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let tree = state.as_ref().and_then(|s| s.tree.as_ref()).ok_or("Scan a drive first")?;
        walk::path(tree, id).ok_or("That isn't in the scan any more")?
    };
    reveal::open(&PathBuf::from(path))
}
