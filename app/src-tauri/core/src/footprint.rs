//! FrameForge's own footprint: the RAM and CPU the app itself uses, for the
//! status bar and the tray tooltip. Its window is drawn by WebView2, which
//! runs in child processes (msedgewebview2.exe), so those count too.
//!
//! Only the math lives here. The Windows side reads the process list and
//! each process's times and memory.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// What FrameForge uses right now.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Usage {
    /// Private memory of FrameForge and its WebView2 processes, in MB.
    pub ram_mb: u32,
    /// Percent of the whole CPU since the last reading. None on the first
    /// reading, which has nothing to compare with.
    pub cpu: Option<f32>,
    /// How many processes were counted.
    pub processes: u32,
}

/// Most processes counted, so a strange process list can't run away.
pub const MAX_FAMILY: usize = 64;

/// The names a child of FrameForge may have and still count. A process id
/// can be reused, so a stranger whose old parent had FrameForge's id now
/// would otherwise be counted.
const CHILD_NAMES: [&str; 1] = ["msedgewebview2.exe"];

/// FrameForge's own id, then every WebView2 process started from it at any
/// depth. `list` is (process id, parent id, name) for every running process.
pub fn family(root: u32, list: &[(u32, u32, String)]) -> Vec<u32> {
    let mut out = vec![root];
    let mut i = 0;
    while i < out.len() && out.len() < MAX_FAMILY {
        let parent = out[i];
        for (pid, ppid, name) in list {
            if *ppid == parent
                && *pid != parent
                && *pid != 0
                && !out.contains(pid)
                && CHILD_NAMES.iter().any(|n| name.eq_ignore_ascii_case(n))
                && out.len() < MAX_FAMILY
            {
                out.push(*pid);
            }
        }
        i += 1;
    }
    out
}

/// Percent of the whole CPU used between two readings of the summed process
/// time (kernel + user, in 100 ns units, as Windows gives it), over
/// `elapsed_ms` on a PC with `cores` logical cores. Rounded to 0.1.
pub fn cpu_percent(before_100ns: u64, now_100ns: u64, elapsed_ms: u64, cores: u32) -> Option<f32> {
    if elapsed_ms == 0 || cores == 0 || now_100ns < before_100ns {
        // A WebView2 process ended in between: its time left the sum.
        return None;
    }
    let busy_ms = (now_100ns - before_100ns) as f64 / 10_000.0;
    let pct = busy_ms / (elapsed_ms as f64 * f64::from(cores)) * 100.0;
    Some(((pct.clamp(0.0, 100.0) * 10.0).round() / 10.0) as f32)
}

/// The tray icon's tooltip.
pub fn tooltip(u: Option<&Usage>) -> String {
    match u {
        None => "FrameForge".into(),
        Some(u) => match u.cpu {
            Some(cpu) => format!("FrameForge: {} MB RAM, {cpu:.1}% CPU", u.ram_mb),
            None => format!("FrameForge: {} MB RAM", u.ram_mb),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, ppid: u32, name: &str) -> (u32, u32, String) {
        (pid, ppid, name.to_string())
    }

    #[test]
    fn the_family_is_frameforge_and_its_webview() {
        let list = vec![
            p(4, 0, "System"),
            p(100, 50, "frameforge.exe"),
            p(200, 100, "msedgewebview2.exe"),
            p(201, 200, "msedgewebview2.exe"),
            p(202, 200, "MSEdgeWebView2.exe"),
            p(300, 100, "conhost.exe"),
            p(400, 1, "msedgewebview2.exe"),
            p(500, 201, "game.exe"),
        ];
        assert_eq!(family(100, &list), vec![100, 200, 201, 202]);
    }

    #[test]
    fn loops_and_reused_ids_never_run_away() {
        let list = vec![p(10, 10, "msedgewebview2.exe"), p(11, 12, "msedgewebview2.exe"), p(12, 11, "msedgewebview2.exe"), p(0, 10, "msedgewebview2.exe")];
        assert_eq!(family(10, &list), vec![10]);
        assert_eq!(family(11, &list), vec![11, 12]);
        let many: Vec<_> = (1..500).map(|i| p(1000 + i, 1000, "msedgewebview2.exe")).collect();
        assert_eq!(family(1000, &many).len(), MAX_FAMILY);
    }

    #[test]
    fn cpu_is_a_share_of_the_whole_pc() {
        // 100 ms of CPU over one second on 4 cores = 2.5%.
        assert_eq!(cpu_percent(0, 1_000_000, 1000, 4), Some(2.5));
        assert_eq!(cpu_percent(5, 5, 1000, 8), Some(0.0));
        assert_eq!(cpu_percent(0, 500_000_000, 1000, 2), Some(100.0), "never over 100");
        assert_eq!(cpu_percent(10, 5, 1000, 8), None, "a process ended in between");
        assert_eq!(cpu_percent(0, 10, 0, 8), None);
        assert_eq!(cpu_percent(0, 10, 1000, 0), None);
    }

    #[test]
    fn the_tooltip_says_what_it_knows() {
        assert_eq!(tooltip(None), "FrameForge");
        assert_eq!(tooltip(Some(&Usage { ram_mb: 142, cpu: Some(0.4), processes: 5 })), "FrameForge: 142 MB RAM, 0.4% CPU");
        assert_eq!(tooltip(Some(&Usage { ram_mb: 142, cpu: None, processes: 5 })), "FrameForge: 142 MB RAM");
    }
}
