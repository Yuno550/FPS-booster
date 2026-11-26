//! Calms background apps while Game mode is on (see core/src/calm.rs for
//! why and which). Each program's priority, memory priority and efficiency
//! (EcoQoS) values are saved to calm.json BEFORE anything changes, every
//! change is read back, and `stop` puts the old values back and checks them.
//!
//! A program is only ever touched while it is the same program: its id AND
//! its start time must match, so one that closed and had its id reused is
//! left alone. Values someone changed by hand while Game mode was on are
//! kept: only the ones still set the way FrameForge set them go back.

use std::ffi::c_void;

use frameforge_core::calm::{self, CalmState, CalmedProcess};

use super::sys::{self, PowerThrottling};
use super::{files, live, processes};

/// What calming did, for Game mode's note.
pub struct Calmed {
    pub count: usize,
    pub freed: u64,
}

/// Calms every program on the calm list, except `game` (a game profile's
/// program) and every program named like the one in front. From the Home
/// switch (no `game`), browsers are left alone too, in case the game is in one.
pub fn start(game: Option<&str>) -> Result<Calmed, String> {
    start_with(|name| calm::should_calm(name, game), game)
}

/// `pick` chooses the programs by file name. The live test uses its own.
pub(super) fn start_with(pick: impl Fn(&str) -> bool, game: Option<&str>) -> Result<Calmed, String> {
    let mut state = files::load_calm()?;
    // Programs saved earlier that have closed since, or whose id now belongs
    // to another program: nothing of them is left to put back.
    state.processes.retain(|p| !matches!(find(p), Found::Gone));
    let front = foreground_pid();
    let own = std::process::id();
    let mut all: Vec<(String, u32)> = Vec::new();
    processes::each(|name, pid| {
        all.push((name, pid));
        false
    });
    // A browser or launcher runs as many processes with one name: skip them
    // all when one of them owns the window in front.
    let front_name = all.iter().find(|(_, pid)| Some(*pid) == front).map(|(n, _)| n.clone());
    let targets: Vec<u32> = all
        .iter()
        .filter(|(name, pid)| {
            let skip = *pid == own
                || front_name.as_ref().is_some_and(|f| f.eq_ignore_ascii_case(name))
                || game.is_some_and(|g| g.eq_ignore_ascii_case(name));
            !skip && pick(name)
        })
        .map(|(_, pid)| *pid)
        .collect();

    // Read and save every original first, then change.
    let mut fresh: Vec<CalmedProcess> = Vec::new();
    for pid in targets {
        let Some(h) = Handle::open(pid) else { continue };
        let Some(before) = h.read(pid) else { continue };
        if state.has(pid, before.started) {
            continue; // Already calmed (Game mode turned on twice).
        }
        // Already in efficiency mode on its own (Edge does this to its tabs):
        // nothing to gain, and leaving it keeps the put-back exact.
        if before.throttle.is_some_and(|(c, s)| c & s & sys::PROCESS_POWER_THROTTLING_EXECUTION_SPEED != 0)
            || before.priority != sys::NORMAL_PRIORITY_CLASS
            || before.memory_priority == sys::MEMORY_PRIORITY_VERY_LOW
        {
            continue;
        }
        fresh.push(before);
    }
    if fresh.is_empty() {
        // Saved even with nothing in it: calm.json is also the mark that
        // Game mode is on, so it still reads as on after a restart.
        files::save_calm(&state)?;
        return Ok(Calmed { count: 0, freed: 0 });
    }
    state.processes.extend(fresh.iter().cloned());
    files::save_calm(&state)?;

    let mut done: Vec<&CalmedProcess> = Vec::new();
    for p in &fresh {
        match Handle::same(p).map(|h| (h.calm(p), h)) {
            Some((true, _)) => done.push(p),
            Some((false, h)) => {
                // Didn't take: put back what did, and forget it once it's back.
                if h.put_back(p) {
                    state.forget(p.pid, p.started);
                }
            }
            None => state.forget(p.pid, p.started),
        }
    }
    // Kept even when empty, as the mark that Game mode is on (see above).
    files::save_calm(&state)?;

    // RAM: only once, only when it's tight (see core/src/calm.rs).
    let mut freed = 0;
    if let Some((total, before)) = live::memory() {
        if calm::should_trim(total, before) {
            for p in &done {
                if let Some(h) = Handle::same(p) {
                    h.trim();
                }
            }
            if let Some((_, after)) = live::memory() {
                freed = after.saturating_sub(before);
            }
        }
    }
    Ok(Calmed { count: done.len(), freed })
}

/// Puts every calmed program back and says how many. Ok once nothing is left;
/// what couldn't go back stays in calm.json for the next try.
pub fn stop() -> Result<usize, String> {
    let state = files::load_calm()?;
    if state.processes.is_empty() {
        files::clear_calm()?;
        return Ok(0);
    }
    let mut restored = 0;
    let mut left: Vec<CalmedProcess> = Vec::new();
    let mut problems: Vec<String> = Vec::new();
    for p in &state.processes {
        match find(p) {
            // Closed since: nothing of it is left to put back.
            Found::Gone => {}
            Found::Same(h) if h.put_back(p) => restored += 1,
            // Couldn't change it back, or couldn't even open it (it may run as
            // administrator while FrameForge doesn't): keep it for next time.
            Found::Same(_) | Found::Unknown => {
                problems.push(p.exe.clone());
                left.push(p.clone());
            }
        }
    }
    if left.is_empty() {
        files::clear_calm()?;
        Ok(restored)
    } else {
        files::save_calm(&CalmState { processes: left })?;
        Err(format!(
            "couldn't put these background apps back to normal: {}. Open FrameForge as administrator and try again, or close and reopen them to reset them.",
            problems.join(", ")
        ))
    }
}

/// For the live test: a program's priority, memory priority and efficiency masks.
#[cfg(test)]
pub(super) type Values = (u32, u32, Option<(u32, u32)>);

#[cfg(test)]
pub(super) fn values(pid: u32) -> Option<Values> {
    let h = Handle::open(pid)?;
    Some((h.priority()?, h.memory_priority()?, h.throttle()))
}

/// For the live test: what a person changing a priority by hand does.
#[cfg(test)]
pub(super) fn set_priority(pid: u32, class: u32) -> bool {
    Handle::open(pid).is_some_and(|h| h.set_priority(class))
}

/// For the live test: test machines start programs below normal, the way a
/// browser on a gaming PC never does, so the test makes it normal first.
#[cfg(test)]
pub(super) fn make_normal(pid: u32) -> bool {
    Handle::open(pid).is_some_and(|h| h.set_priority(sys::NORMAL_PRIORITY_CLASS) && h.set_memory_priority(5))
}

/// For the live test: the one-time memory trim on one program.
#[cfg(test)]
pub(super) fn trim(pid: u32) -> bool {
    Handle::open(pid).is_some_and(|h| h.trim())
}

pub fn is_on() -> bool {
    files::calm_saved()
}

/// Whether a saved program is still running, as far as Windows will say.
enum Found {
    Same(Handle),
    /// Closed, or its id now belongs to another program.
    Gone,
    /// Still there (or Windows won't say), but FrameForge can't open it.
    Unknown,
}

fn find(p: &CalmedProcess) -> Found {
    if let Some(h) = Handle::open(p.pid) {
        return match h.started() {
            Some(t) if t == p.started => Found::Same(h),
            Some(_) => Found::Gone,
            None => Found::Unknown,
        };
    }
    // Full rights refused. A look-only handle still tells its start time.
    if let Some(t) = Handle::open_limited(p.pid).and_then(|h| h.started()) {
        return if t == p.started { Found::Unknown } else { Found::Gone };
    }
    let mut running = false;
    processes::each(|_, pid| {
        running = pid == p.pid;
        running
    });
    if running {
        Found::Unknown
    } else {
        Found::Gone
    }
}

/// For the live test: when a program started, read with look-only rights.
#[cfg(test)]
pub(super) fn started_of(pid: u32) -> Option<u64> {
    Handle::open_limited(pid)?.started()
}

/// For the live test: whether `find` can tell this program is there but
/// out of reach (true), gone (false) or open (None).
#[cfg(test)]
pub(super) fn out_of_reach(p: &CalmedProcess) -> Option<bool> {
    match find(p) {
        Found::Same(_) => None,
        Found::Unknown => Some(true),
        Found::Gone => Some(false),
    }
}

fn foreground_pid() -> Option<u32> {
    // Safety: plain calls; a null window just gives no id.
    let hwnd = unsafe { sys::GetForegroundWindow() };
    if hwnd.is_null() {
        return None;
    }
    let mut pid = 0u32;
    unsafe { sys::GetWindowThreadProcessId(hwnd, &mut pid) };
    (pid != 0).then_some(pid)
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        // Safety: a handle we opened and only close here.
        unsafe { sys::CloseHandle(self.0) };
    }
}

impl Handle {
    fn open(pid: u32) -> Option<Handle> {
        let rights = sys::PROCESS_QUERY_INFORMATION
            | sys::PROCESS_QUERY_LIMITED_INFORMATION
            | sys::PROCESS_SET_INFORMATION
            | sys::PROCESS_SET_QUOTA;
        // Safety: a handle (or null) that Drop closes.
        let h = unsafe { sys::OpenProcess(rights, 0, pid) };
        (!h.is_null()).then_some(Handle(h))
    }

    fn open_limited(pid: u32) -> Option<Handle> {
        // Safety: a handle (or null) that Drop closes.
        let h = unsafe { sys::OpenProcess(sys::PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        (!h.is_null()).then_some(Handle(h))
    }

    /// The program saved in `p`, only if it is still that same program.
    fn same(p: &CalmedProcess) -> Option<Handle> {
        match find(p) {
            Found::Same(h) => Some(h),
            _ => None,
        }
    }

    fn started(&self) -> Option<u64> {
        let (mut created, mut exit, mut kernel, mut user) = (0u64, 0u64, 0u64, 0u64);
        // Safety: four places for Windows to write a FILETIME into.
        let ok = unsafe { sys::GetProcessTimes(self.0, &mut created, &mut exit, &mut kernel, &mut user) } != 0;
        (ok && created != 0).then_some(created)
    }

    fn priority(&self) -> Option<u32> {
        // Safety: a live handle with query rights.
        let p = unsafe { sys::GetPriorityClass(self.0) };
        (p != 0).then_some(p)
    }

    fn memory_priority(&self) -> Option<u32> {
        let mut m = 0u32;
        // Safety: MEMORY_PRIORITY_INFORMATION is one u32, the size passed.
        let ok = unsafe { sys::GetProcessInformation(self.0, sys::PROCESS_MEMORY_PRIORITY, (&mut m as *mut u32).cast(), 4) } != 0;
        ok.then_some(m)
    }

    fn throttle(&self) -> Option<(u32, u32)> {
        let mut t = PowerThrottling { version: sys::PROCESS_POWER_THROTTLING_CURRENT_VERSION, ..Default::default() };
        // Safety: `t` is a local of the size passed.
        let ok = unsafe {
            sys::GetProcessInformation(self.0, sys::PROCESS_POWER_THROTTLING, (&mut t as *mut PowerThrottling).cast(), std::mem::size_of::<PowerThrottling>() as u32)
        } != 0;
        ok.then_some((t.control_mask, t.state_mask))
    }

    fn read(&self, pid: u32) -> Option<CalmedProcess> {
        let exe = processes::image_path(pid)?.rsplit('\\').next()?.to_lowercase();
        Some(CalmedProcess {
            pid,
            started: self.started()?,
            exe,
            priority: self.priority()?,
            memory_priority: self.memory_priority()?,
            throttle: self.throttle(),
        })
    }

    fn set_priority(&self, class: u32) -> bool {
        // Safety: a live handle with set rights.
        unsafe { sys::SetPriorityClass(self.0, class) != 0 }
    }

    fn set_memory_priority(&self, m: u32) -> bool {
        // Safety: as in memory_priority.
        unsafe { sys::SetProcessInformation(self.0, sys::PROCESS_MEMORY_PRIORITY, (&m as *const u32).cast(), 4) != 0 }
    }

    fn set_throttle(&self, control: u32, state: u32) -> bool {
        let t = PowerThrottling { version: sys::PROCESS_POWER_THROTTLING_CURRENT_VERSION, control_mask: control, state_mask: state };
        // Safety: as in throttle.
        unsafe { sys::SetProcessInformation(self.0, sys::PROCESS_POWER_THROTTLING, (&t as *const PowerThrottling).cast(), std::mem::size_of::<PowerThrottling>() as u32) != 0 }
    }

    /// Efficiency mode on, then read back. True only when Windows shows all
    /// of it. Ignoring timer requests is extra: older Windows may refuse it.
    fn calm(&self, before: &CalmedProcess) -> bool {
        if !self.set_memory_priority(sys::MEMORY_PRIORITY_VERY_LOW) || !self.set_priority(sys::BELOW_NORMAL_PRIORITY_CLASS) {
            return false;
        }
        if before.throttle.is_some() {
            let speed = sys::PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
            let both = speed | sys::PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION;
            if !self.set_throttle(both, both) && !self.set_throttle(speed, speed) {
                return false;
            }
        }
        self.is_calmed(before.throttle.is_some())
    }

    fn is_calmed(&self, throttle: bool) -> bool {
        let speed = sys::PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
        self.priority() == Some(sys::BELOW_NORMAL_PRIORITY_CLASS)
            && self.memory_priority() == Some(sys::MEMORY_PRIORITY_VERY_LOW)
            && (!throttle || self.throttle().is_some_and(|(c, s)| c & s & speed != 0))
    }

    /// Puts back each value that is still the way FrameForge set it, then
    /// reads them back. True when nothing FrameForge set is left.
    fn put_back(&self, p: &CalmedProcess) -> bool {
        if self.priority() == Some(sys::BELOW_NORMAL_PRIORITY_CLASS) {
            self.set_priority(frameforge_core::calm::priority_to_put_back(p.priority));
        }
        if self.memory_priority() == Some(sys::MEMORY_PRIORITY_VERY_LOW) {
            self.set_memory_priority(frameforge_core::calm::memory_priority_to_put_back(p.memory_priority));
        }
        let speed = sys::PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
        if let (Some((c, s)), Some((now_c, now_s))) = (p.throttle, self.throttle()) {
            if now_c & now_s & speed != 0 {
                self.set_throttle(c, s);
            }
        }
        self.priority() != Some(sys::BELOW_NORMAL_PRIORITY_CLASS)
            && self.memory_priority() != Some(sys::MEMORY_PRIORITY_VERY_LOW)
            && (p.throttle.is_none() || self.throttle().is_some_and(|(c, s)| c & s & speed == 0))
    }

    /// Windows pages the program's memory out now; it pages back in as used.
    fn trim(&self) -> bool {
        // Safety: a live handle with PROCESS_SET_QUOTA and query rights.
        unsafe { sys::K32EmptyWorkingSet(self.0) != 0 }
    }
}
