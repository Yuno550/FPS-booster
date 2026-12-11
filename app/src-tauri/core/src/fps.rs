//! The real fps test. Intel's free PresentMon tool records every frame a game
//! shows and writes them to a CSV file. This file reads that CSV and works out
//! the average fps and the "1% low" (how bad the worst stutters are).

/// One test's result, for the Results screen.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub struct FpsResult {
    pub game: String,
    pub frames: usize,
    pub seconds: f64,
    pub avg_fps: f64,
    /// Average fps of the slowest 1% of frames.
    pub low1_fps: f64,
    /// Same for the slowest 0.1%, the rare big hitches.
    pub low01_fps: f64,
    /// The middle frame time in milliseconds.
    #[cfg_attr(feature = "serde", serde(default))]
    pub median_ms: f64,
    /// Frames that took more than twice the median: the hitches you feel.
    #[cfg_attr(feature = "serde", serde(default))]
    pub stutter_spikes: usize,
    /// How spread out the frame times are: (90th - 10th percentile) / median.
    /// A frame cap gives a very small number.
    #[cfg_attr(feature = "serde", serde(default))]
    pub spread: f64,
    /// The middle share of each frame the graphics card was busy, 0 to 1,
    /// from PresentMon's GPUBusy column. None when PresentMon didn't write it.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub gpu_busy_share: Option<f64>,
    /// Share of frames shown with vsync on (SyncInterval 1 or more), 0 to 1.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub vsync_share: Option<f64>,
}

/// One frame from PresentMon's file.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Frame {
    /// Time since the frame before, in milliseconds.
    pub ms: f64,
    /// How long the graphics card worked on it, in milliseconds.
    pub gpu_busy_ms: Option<f64>,
    /// 0 = vsync off for this frame, 1 or more = on.
    pub sync_interval: Option<u32>,
}

/// Columns that hold the time between frames, in milliseconds. PresentMon 2
/// writes MsBetweenPresents by default (older 2.0 builds called it FrameTime).
const FRAME_TIME_COLUMNS: [&str; 3] = ["MsBetweenPresents", "FrameTime", "MsBetweenAppStart"];

/// Columns that hold how long the graphics card worked on each frame, in
/// milliseconds. PresentMon 2's default output calls it GPUBusy; some 2.0
/// builds wrote MsGPUBusy, and the older metrics with --track_gpu write
/// MsGPUActive.
const GPU_BUSY_COLUMNS: [&str; 3] = ["GPUBusy", "MsGPUBusy", "MsGPUActive"];

/// One CSV line's cells. A cell in quotes may hold commas, and "" inside
/// quotes is one quote mark, so an app name with a comma in it doesn't move
/// the columns after it.
fn split_row(line: &str) -> Vec<String> {
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => cells.push(std::mem::take(&mut cell).trim().to_string()),
            _ => cell.push(c),
        }
    }
    cells.push(cell.trim().to_string());
    cells
}

/// PresentMon's file as text. A byte that isn't UTF-8 (another program's name
/// in an older code page, say) becomes a stand-in character instead of
/// failing the whole test, and the invisible "BOM" mark some tools put at
/// the start is dropped so the first column's name still matches.
/// The most TweakHawk reads of PresentMon's CSV. Five minutes at 1,000 fps
/// is about 45 MB, so a bigger file is something else, and reading it all
/// could run the PC out of memory.
pub const MAX_CSV_BYTES: u64 = 128 * 1024 * 1024;
/// The most it reads of PresentMon's .exe (Intel's is a few MB).
pub const MAX_EXE_BYTES: u64 = 64 * 1024 * 1024;

/// Reads at most `max` bytes, or says the file is too big.
pub fn read_capped(from: impl std::io::Read, max: u64) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    from.take(max + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > max {
        return Err(format!("the file is bigger than {} MB, so TweakHawk didn't read it", max / (1024 * 1024)));
    }
    Ok(bytes)
}

pub fn csv_text(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.strip_prefix('\u{feff}').unwrap_or(&text).to_string()
}

/// Reads PresentMon's CSV. Frames from other programs (like Discord's
/// overlay) are skipped when `game` is given. A game can have more than one
/// swap chain (a launcher window, a splash screen): only the one with the
/// most frames counts, or the frame times would mix.
pub fn parse_presentmon(csv: &str, game: &str) -> Result<FpsResult, String> {
    let frames = parse_presentmon_frames(csv, game)?;
    summarize_frames(&frames, &game.to_lowercase())
}

/// The frames `parse_presentmon` reads, in the order the game showed them,
/// for the stutter autopsy (see `autopsy.rs`).
pub fn parse_presentmon_frames(csv: &str, game: &str) -> Result<Vec<Frame>, String> {
    let mut lines = csv.lines().filter(|l| !l.trim().is_empty());
    let header = lines.next().ok_or("PresentMon wrote an empty file. Was the game open and showing frames?")?;
    let cols = split_row(header.trim_start_matches('\u{feff}'));
    let time_col = FRAME_TIME_COLUMNS
        .iter()
        .find_map(|name| cols.iter().position(|c| c.eq_ignore_ascii_case(name)))
        .ok_or("PresentMon's file has no frame time column. TweakHawk needs PresentMon 2.")?;
    let app_col = cols.iter().position(|c| c.eq_ignore_ascii_case("Application"));
    let chain_col = cols.iter().position(|c| c.eq_ignore_ascii_case("SwapChainAddress"));
    let busy_col = GPU_BUSY_COLUMNS
        .iter()
        .find_map(|name| cols.iter().position(|c| c.eq_ignore_ascii_case(name)));
    let sync_col = cols.iter().position(|c| c.eq_ignore_ascii_case("SyncInterval"));
    let game = game.to_lowercase();

    let mut chains: Vec<(String, Vec<Frame>)> = Vec::new();
    for line in lines {
        let row = split_row(line);
        if let (Some(i), false) = (app_col, game.is_empty()) {
            if row.get(i).map(|a| a.to_lowercase()) != Some(game.clone()) {
                continue;
            }
        }
        // Skip "NA" and silly values (a frame over 10 seconds is a pause, not a frame).
        if let Some(ms) = row.get(time_col).and_then(|v| v.parse::<f64>().ok()) {
            if ms > 0.0 && ms < 10_000.0 {
                let frame = Frame {
                    ms,
                    gpu_busy_ms: busy_col
                        .and_then(|i| row.get(i))
                        .and_then(|v| v.parse::<f64>().ok())
                        .filter(|b| b.is_finite() && *b >= 0.0),
                    sync_interval: sync_col.and_then(|i| row.get(i)).and_then(|v| v.parse::<u32>().ok()),
                };
                let chain = chain_col.and_then(|i| row.get(i)).cloned().unwrap_or_default();
                match chains.iter_mut().find(|(c, _)| *c == chain) {
                    Some((_, t)) => t.push(frame),
                    None => chains.push((chain, vec![frame])),
                }
            }
        }
    }
    Ok(chains.into_iter().map(|(_, t)| t).max_by_key(|t| t.len()).unwrap_or_default())
}

/// The value at `share` (0 to 1) of a sorted list. The autopsy's hitches
/// use it too, so its median matches the Results screen's.
pub(crate) fn percentile(sorted: &[f64], share: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let i = ((sorted.len() - 1) as f64 * share).round() as usize;
    sorted[i.min(sorted.len() - 1)]
}

/// Everything on the Results screen from PresentMon's frames: the fps, the
/// lows, the stutter spikes, and what the graphics card and vsync were doing.
pub fn summarize_frames(frames: &[Frame], game: &str) -> Result<FpsResult, String> {
    let times: Vec<f64> = frames.iter().map(|f| f.ms).collect();
    let mut r = summarize(&times, game)?;
    // GPUBusy share: only from frames that have it, and only when most do.
    let mut shares: Vec<f64> = frames
        .iter()
        .filter_map(|f| f.gpu_busy_ms.map(|b| (b / f.ms).min(1.0)))
        .collect();
    if shares.len() * 2 >= frames.len() {
        shares.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        r.gpu_busy_share = Some(percentile(&shares, 0.5));
    }
    let synced: Vec<u32> = frames.iter().filter_map(|f| f.sync_interval).collect();
    if synced.len() * 2 >= frames.len() {
        r.vsync_share = Some(synced.iter().filter(|&&s| s >= 1).count() as f64 / synced.len() as f64);
    }
    Ok(r)
}

/// Average fps and the lows from a list of frame times in milliseconds.
pub fn summarize(times: &[f64], game: &str) -> Result<FpsResult, String> {
    if times.len() < 30 {
        return Err("Too few frames were recorded. Keep the game open and in front while the test runs.".into());
    }
    let total_ms: f64 = times.iter().sum();
    let mut slow = times.to_vec();
    slow.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
    let low = |share: f64| {
        let n = ((times.len() as f64 * share).ceil() as usize).max(1);
        let avg_ms = slow[..n].iter().sum::<f64>() / n as f64;
        1000.0 / avg_ms
    };
    let mut sorted = times.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = percentile(&sorted, 0.5);
    Ok(FpsResult {
        game: game.to_string(),
        frames: times.len(),
        seconds: total_ms / 1000.0,
        avg_fps: times.len() as f64 * 1000.0 / total_ms,
        low1_fps: low(0.01),
        low01_fps: low(0.001),
        median_ms: median,
        stutter_spikes: stutter_spikes(times, median),
        spread: if median > 0.0 { (percentile(&sorted, 0.9) - percentile(&sorted, 0.1)) / median } else { 0.0 },
        gpu_busy_share: None,
        vsync_share: None,
    })
}

/// Frames that took more than twice the median frame time.
pub fn stutter_spikes(times: &[f64], median: f64) -> usize {
    times.iter().filter(|&&t| t > 2.0 * median).count()
}

/// PresentMon's file name has its version in it, like PresentMon-2.3.1-x64.exe.
/// Picks the right file from a folder listing.
pub fn pick_presentmon(names: &[String]) -> Option<String> {
    let mut found: Vec<&String> = names
        .iter()
        .filter(|n| {
            let l = n.to_lowercase();
            l.starts_with("presentmon") && l.ends_with(".exe") && !l.contains("service") && !l.contains("x86")
        })
        .collect();
    // Newest version last, comparing the numbers (2.10.0 is newer than 2.3.1).
    found.sort_by(|a, b| version_of(a).cmp(&version_of(b)).then_with(|| a.cmp(b)));
    found.last().map(|s| s.to_string())
}

/// The version numbers in a PresentMon file name: [2, 3, 1] for
/// PresentMon-2.3.1-x64.exe. Only numbers that stand on their own count, so
/// the 64 in x64 or in an old PresentMon64-1.6.0.exe isn't the version. No
/// version: empty, which sorts first.
fn version_of(name: &str) -> Vec<u32> {
    let mut prev = ' ';
    let mut start = None;
    for (i, c) in name.char_indices() {
        if c.is_ascii_digit() && !prev.is_ascii_alphanumeric() {
            start = Some(i);
            break;
        }
        prev = c;
    }
    let Some(start) = start else {
        return Vec::new();
    };
    name[start..]
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()
        .unwrap_or("")
        .split('.')
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// What our PowerShell check prints on its third line when the signer's
/// certificate leads up to a root in the PC's own (machine-wide) trusted
/// stores. Only administrators can add a root there.
pub const MACHINE_ROOT: &str = "MachineRoot";

/// Reads the three lines our PowerShell check prints: the signature status,
/// the signer, and whether the signer's chain ends in a machine-wide root.
/// True only for a valid signature from Intel that leads to such a root.
///
/// "Valid" alone isn't enough: Windows also accepts a root from your own
/// account's store, which any program you run can add one to, so a home-made
/// "Intel Corporation" certificate could pass.
pub fn signed_by_intel(out: &str) -> bool {
    let mut lines = out.lines().map(str::trim);
    let status = lines.next().unwrap_or("");
    let signer = lines.next().unwrap_or("");
    let root = lines.next().unwrap_or("");
    status == "Valid" && dn_parts(signer).iter().any(|part| part == "O=Intel Corporation") && root == MACHINE_ROOT
}

/// Splits a certificate's name ("CN=x, O=y") into its parts. A comma inside
/// quotes or after a backslash belongs to the value, so a name like
/// OU="a, O=Intel Corporation, b" is one part and doesn't pass for Intel.
fn dn_parts(dn: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut part = String::new();
    let mut quoted = false;
    let mut escaped = false;
    for c in dn.chars() {
        if escaped {
            part.push(c);
            escaped = false;
            continue;
        }
        match c {
            '\\' => {
                part.push(c);
                escaped = true;
            }
            '"' => {
                part.push(c);
                quoted = !quoted;
            }
            ',' | ';' if !quoted => parts.push(std::mem::take(&mut part).trim().to_string()),
            _ => part.push(c),
        }
    }
    parts.push(part.trim().to_string());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_huge_file_isnt_read() {
        assert_eq!(read_capped(&b"abc"[..], 3).unwrap(), b"abc");
        assert!(read_capped(&b"abcd"[..], 3).is_err());
        assert!(read_capped(std::io::repeat(b'x'), 1024).is_err(), "an endless file stops at the cap");
    }

    #[test]
    fn only_intel_signed_presentmon_runs() {
        let intel = "CN=Intel Corporation, O=Intel Corporation, L=Santa Clara, S=California, C=US";
        assert!(signed_by_intel(&format!("Valid\r\n{intel}\r\nMachineRoot\r\n")));
        assert!(!signed_by_intel("NotSigned\r\n\r\nNoMachineRoot\r\n"));
        assert!(!signed_by_intel("HashMismatch\nCN=Intel Corporation, O=Intel Corporation\nMachineRoot\n"), "changed after signing");
        assert!(!signed_by_intel("Valid\nCN=Evil, O=Not Intel Corporation\nMachineRoot\n"));
        assert!(!signed_by_intel("Valid\nCN=Intel Corporation, O=Intel Corporation Fake\nMachineRoot\n"));
        assert!(!signed_by_intel(""));
        // Valid only because of a root in your own account's store.
        assert!(!signed_by_intel(&format!("Valid\n{intel}\nNoMachineRoot\n")));
        // An older check that printed no third line.
        assert!(!signed_by_intel(&format!("Valid\n{intel}\n")));
        assert!(!signed_by_intel(&format!("Valid\n{intel}\nMachineRootX\n")));
        // Intel's name hidden inside another part's quoted or escaped value.
        assert!(!signed_by_intel("Valid\nCN=Evil, OU=\"a, O=Intel Corporation, b\", O=Evil\nMachineRoot\n"));
        assert!(!signed_by_intel("Valid\nCN=Evil\\, O=Intel Corporation, O=Evil\nMachineRoot\n"));
    }

    fn csv(rows: &[(&str, &str)]) -> String {
        let mut s = String::from("Application,ProcessID,SwapChainAddress,PresentRuntime,MsBetweenPresents,MsBetweenDisplayChange\n");
        for (app, ms) in rows {
            s.push_str(&format!("{app},1234,0x1,DXGI,{ms},{ms}\n"));
        }
        s
    }

    #[test]
    fn steady_60_fps() {
        let rows: Vec<(&str, &str)> = (0..600).map(|_| ("cs2.exe", "16.667")).collect();
        let r = parse_presentmon(&csv(&rows), "cs2.exe").unwrap();
        assert_eq!(r.frames, 600);
        assert!((r.avg_fps - 60.0).abs() < 0.1);
        assert!((r.low1_fps - 60.0).abs() < 0.1);
        assert!((r.seconds - 10.0).abs() < 0.01);
    }

    #[test]
    fn stutters_show_in_the_lows() {
        // 990 frames at 10 ms (100 fps) and 10 hitches at 50 ms.
        let mut rows: Vec<(&str, &str)> = (0..990).map(|_| ("game.exe", "10")).collect();
        rows.extend((0..10).map(|_| ("game.exe", "50")));
        rows.push(("discord.exe", "1"));
        rows.push(("game.exe", "NA"));
        let r = parse_presentmon(&csv(&rows), "GAME.exe").unwrap();
        assert_eq!(r.frames, 1000);
        assert!((r.avg_fps - 1000.0 * 1000.0 / 10_400.0).abs() < 0.01);
        assert!((r.low1_fps - 20.0).abs() < 0.01, "{}", r.low1_fps);
        assert!((r.low01_fps - 20.0).abs() < 0.01);
    }

    #[test]
    fn busiest_swap_chain_only() {
        let mut s = String::from("Application,SwapChainAddress,MsBetweenPresents\n");
        for _ in 0..300 {
            s.push_str("game.exe,0xGAME,10\n");
        }
        for _ in 0..50 {
            s.push_str("game.exe,0xMENU,100\n");
        }
        let r = parse_presentmon(&s, "game.exe").unwrap();
        assert_eq!(r.frames, 300);
        assert!((r.avg_fps - 100.0).abs() < 0.01);
    }

    #[test]
    fn old_column_name_and_bad_files() {
        let mut s = String::from("Application,\"FrameTime\"\n");
        for _ in 0..40 {
            s.push_str("a.exe,20\n");
        }
        assert!((parse_presentmon(&s, "").unwrap().avg_fps - 50.0).abs() < 0.01);
        assert!(parse_presentmon("", "a.exe").is_err());
        assert!(parse_presentmon("Application,Other\na.exe,1\n", "a.exe").is_err());
        assert!(parse_presentmon(&csv(&[("a.exe", "16")]), "a.exe").is_err(), "too few frames");
    }

    #[test]
    fn stutter_spikes_are_frames_over_twice_the_median() {
        // 990 frames at 10 ms, 10 at 50 ms: median 10, so the 10 slow ones count.
        let mut times = vec![10.0; 990];
        times.extend([50.0; 10]);
        times.push(20.0); // exactly 2x is not a spike
        let r = summarize(&times, "g.exe").unwrap();
        assert_eq!(r.median_ms, 10.0);
        assert_eq!(r.stutter_spikes, 10);
        assert!(r.spread < 0.01, "steady frames: {}", r.spread);
        assert_eq!(r.gpu_busy_share, None);
    }

    /// PresentMon 2's default columns (FrameTime, GPUBusy, SyncInterval).
    #[test]
    fn presentmon_2_gpu_busy_and_vsync() {
        let mut s = String::from("Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,FrameTime,CPUBusy,CPUWait,GPUBusy,GPUWait\n");
        for i in 0..200 {
            // The card is busy 9.5 of every 10 ms: the card is the limit.
            let sync = if i < 150 { 1 } else { 0 };
            s.push_str(&format!("game.exe,1,0x1,DXGI,{sync},0,10.0,4.0,6.0,9.5,0.5\n"));
        }
        let r = parse_presentmon(&s, "game.exe").unwrap();
        assert_eq!(r.frames, 200);
        assert!((r.gpu_busy_share.unwrap() - 0.95).abs() < 1e-9);
        assert!((r.vsync_share.unwrap() - 0.75).abs() < 1e-9);
    }

    /// The older metrics with --track_gpu write MsGPUActive.
    #[test]
    fn older_columns_gpu_active() {
        let mut s = String::from("Application,SwapChainAddress,SyncInterval,MsBetweenPresents,MsGPUActive\n");
        for _ in 0..100 {
            s.push_str("a.exe,0x1,0,8,4\n");
        }
        let r = parse_presentmon(&s, "a.exe").unwrap();
        assert!((r.gpu_busy_share.unwrap() - 0.5).abs() < 1e-9);
        assert_eq!(r.vsync_share, Some(0.0));
    }

    /// A column that is mostly NA tells us nothing, so it's left out.
    #[test]
    fn gpu_busy_only_when_most_frames_have_it() {
        let mut s = String::from("Application,MsBetweenPresents,GPUBusy\n");
        for i in 0..100 {
            let busy = if i < 30 { "5" } else { "NA" };
            s.push_str(&format!("a.exe,10,{busy}\n"));
        }
        assert_eq!(parse_presentmon(&s, "a.exe").unwrap().gpu_busy_share, None);
        // A busy time longer than the frame (it overlaps the next) counts as fully busy.
        let mut s = String::from("Application,MsBetweenPresents,GPUBusy\n");
        for _ in 0..40 {
            s.push_str("a.exe,10,12\n");
        }
        assert_eq!(parse_presentmon(&s, "a.exe").unwrap().gpu_busy_share, Some(1.0));
    }

    /// Regression: a BOM before "Application" hid the column, so the game
    /// filter turned off and other programs' frames were counted.
    #[test]
    fn bom_at_the_start_keeps_the_game_filter() {
        let mut s = String::from("\u{feff}Application,SwapChainAddress,MsBetweenPresents\n");
        for _ in 0..100 {
            s.push_str("game.exe,0x1,10\n");
        }
        for _ in 0..500 {
            s.push_str("discord.exe,0x1,1\n");
        }
        let r = parse_presentmon(&s, "game.exe").unwrap();
        assert_eq!(r.frames, 100);
        assert!((r.avg_fps - 100.0).abs() < 0.01);
        let r = parse_presentmon(&csv_text(s.as_bytes()), "game.exe").unwrap();
        assert_eq!(r.frames, 100);
    }

    /// Regression: one non-UTF-8 byte made the whole file unreadable.
    #[test]
    fn bytes_that_arent_utf8_dont_fail_the_file() {
        let mut bytes = b"\xEF\xBB\xBFApplication,MsBetweenPresents\n".to_vec();
        bytes.extend_from_slice(b"caf\xE9.exe,5\n");
        for _ in 0..40 {
            bytes.extend_from_slice(b"game.exe,20\n");
        }
        let text = csv_text(&bytes);
        assert!(text.starts_with("Application"));
        let r = parse_presentmon(&text, "game.exe").unwrap();
        assert_eq!(r.frames, 40);
    }

    /// Regression: a comma inside a quoted app name moved every column after it.
    #[test]
    fn quoted_cells_can_hold_commas() {
        assert_eq!(split_row(r#""a, b.exe",1,"say ""hi""",x "#), ["a, b.exe", "1", r#"say "hi""#, "x"]);
        let mut s = String::from("Application,ProcessID,MsBetweenPresents\n");
        for _ in 0..40 {
            s.push_str("\"Game, The.exe\",12,10\n");
        }
        let r = parse_presentmon(&s, "game, the.exe").unwrap();
        assert_eq!(r.frames, 40);
        assert!((r.avg_fps - 100.0).abs() < 0.01);
    }

    #[test]
    fn finds_presentmon_exe() {
        let names = ["readme.txt", "PresentMon-2.3.1-x64.exe", "PresentMon-2.6.0-x64.exe", "PresentMonService.exe"]
            .map(String::from);
        assert_eq!(pick_presentmon(&names).as_deref(), Some("PresentMon-2.6.0-x64.exe"));
        assert_eq!(pick_presentmon(&["other.exe".to_string()]), None);
        // Numbers, not text: 2.10.0 is newer than 2.3.1 and 2.9.0.
        let names = ["PresentMon-2.10.0-x64.exe", "PresentMon-2.3.1-x64.exe", "PresentMon-2.9.0-x64.exe"].map(String::from);
        assert_eq!(pick_presentmon(&names).as_deref(), Some("PresentMon-2.10.0-x64.exe"));
        let names = ["PresentMon64-1.6.0.exe", "PresentMon-2.3.1-x64.exe", "PresentMon.exe"].map(String::from);
        assert_eq!(pick_presentmon(&names).as_deref(), Some("PresentMon-2.3.1-x64.exe"));
    }

    #[test]
    fn reads_presentmon_versions() {
        assert_eq!(version_of("PresentMon-2.3.1-x64.exe"), [2, 3, 1]);
        assert_eq!(version_of("PresentMon-2.10.0.exe"), [2, 10, 0]);
        assert_eq!(version_of("PresentMon64-1.6.0.exe"), [1, 6, 0]);
        assert_eq!(version_of("PresentMon.exe"), Vec::<u32>::new());
        assert_eq!(version_of("PresentMon-x64.exe"), Vec::<u32>::new(), "the 64 of x64 isn't a version");
    }
}
