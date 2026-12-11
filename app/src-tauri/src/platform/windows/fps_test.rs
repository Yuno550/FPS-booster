//! The real fps test, using Intel's free PresentMon tool (MIT license).
//! TweakHawk doesn't download it: the person gets it from Intel's GitHub page
//! and puts it in TweakHawk's tools folder. We run it for a set time on the
//! game they name, then read the CSV it writes.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use frameforge_core::autopsy::{self, Load, Snapshot};
use frameforge_core::fps;
use frameforge_core::profiles::normalize_exe;
use frameforge_core::runs::{self, RunTags, TestRun, Throttle};
use serde::Serialize;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PresentMonStatus {
    /// The file name, like PresentMon-2.3.1-x64.exe. None when it isn't there.
    pub found: Option<String>,
    pub folder: String,
}

fn tools() -> Result<PathBuf, String> {
    Ok(super::files::folder()?.join("tools"))
}

fn find() -> Result<(PathBuf, Option<PathBuf>), String> {
    let dir = tools()?;
    let names: Vec<String> = std::fs::read_dir(&dir)
        .map(|it| it.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    let exe = fps::pick_presentmon(&names).map(|n| dir.join(n));
    Ok((dir, exe))
}

pub fn status() -> Result<PresentMonStatus, String> {
    let (dir, exe) = find()?;
    Ok(PresentMonStatus {
        found: exe.and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())),
        folder: dir.to_string_lossy().into_owned(),
    })
}

/// Makes the tools folder if needed and opens it in File Explorer.
pub fn open_folder() -> Result<(), String> {
    let dir = tools()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't make the tools folder: {e}"))?;
    Command::new(super::sys::windows_folder().join("explorer.exe"))
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("File Explorer didn't open: {e}"))
}

/// Checks Intel signed this PresentMon file before it runs. The tools folder
/// is in your own profile, so any program you run could drop a file there,
/// and the fps test often runs as administrator.
pub(super) fn check_signed(exe: &Path) -> Result<(), String> {
    if fps::signed_by_intel(&signature(exe)?) {
        Ok(())
    } else {
        Err("This PresentMon file isn't signed by Intel, so TweakHawk won't start it. Get PresentMon from Intel's GitHub page and put it in the tools folder again.".into())
    }
}

/// What Windows says about the file's signature: the status, the signer, and
/// whether the signer's chain ends in a root trusted for the whole PC (see
/// `fps::signed_by_intel`).
///
/// Elevated, this PowerShell must not run anything your own account can
/// plant. With PSModulePath removed, Windows PowerShell still looks in your
/// Documents\WindowsPowerShell\Modules first when it loads a command's module
/// by itself. So the one module it needs is loaded by full path from
/// Windows PowerShell's own folder ($PSHOME) and the command is called by its
/// module-qualified name, and everything else is plain .NET, which never
/// loads a module.
///
/// The chain is built with the PC's own (machine) stores, not your account's,
/// and its root must be in the machine-wide Root or AuthRoot store, which
/// only administrators can add to. Intel's certificate isn't pinned, so a
/// newer PresentMon signed with a renewed certificate still passes. The
/// signing time was already checked by Windows (signatures are time
/// stamped), so an expired leaf doesn't fail the chain here. Revocation was
/// already checked by Windows too, so this check doesn't ask about it again.
/// The certificates inside the file are offered for the middle of the chain,
/// so it builds without Intel's issuing certificate being on the PC.
pub(super) fn signature(exe: &Path) -> Result<String, String> {
    // The path goes in through a variable, so no file name can change the command.
    const CHECK: &str = "$ErrorActionPreference = 'Stop'; \
        Import-Module ($PSHOME + '\\Modules\\Microsoft.PowerShell.Security\\Microsoft.PowerShell.Security.psd1'); \
        $s = Microsoft.PowerShell.Security\\Get-AuthenticodeSignature -LiteralPath $env:FRAMEFORGE_CHECK; \
        $s.Status.ToString(); \
        $c = $s.SignerCertificate; \
        if ($null -eq $c) { ''; 'NoMachineRoot'; return }; \
        $c.Subject; \
        $chain = [System.Security.Cryptography.X509Certificates.X509Chain]::new($true); \
        $p = $chain.ChainPolicy; \
        $p.RevocationMode = 'NoCheck'; \
        $p.VerificationFlags = 'IgnoreNotTimeValid, IgnoreCtlNotTimeValid'; \
        [void]$p.ApplicationPolicy.Add([System.Security.Cryptography.Oid]::new('1.3.6.1.5.5.7.3.3')); \
        $extra = [System.Security.Cryptography.X509Certificates.X509Certificate2Collection]::new(); \
        try { $extra.Import($env:FRAMEFORGE_CHECK) } catch { }; \
        $p.ExtraStore.AddRange($extra); \
        $built = $chain.Build($c); \
        $root = $chain.ChainElements[$chain.ChainElements.Count - 1].Certificate; \
        $trusted = $false; \
        foreach ($name in @('Root', 'AuthRoot')) { \
            $store = [System.Security.Cryptography.X509Certificates.X509Store]::new($name, 'LocalMachine'); \
            try { \
                $store.Open('ReadOnly, OpenExistingOnly'); \
                if ($store.Certificates.Find('FindByThumbprint', $root.Thumbprint, $false).Count -gt 0) { $trusted = $true } \
            } catch { } finally { $store.Close() } \
        }; \
        if ($built -and $trusted -and $root.Subject -eq $root.Issuer) { 'MachineRoot' } else { 'NoMachineRoot' }";
    let out = super::sys::output_within(
        super::sys::plain_env(&mut Command::new(super::restore::powershell()))
            .args(["-NoProfile", "-NonInteractive", "-Command", CHECK])
            .env("FRAMEFORGE_CHECK", exe)
            // PowerShell 7 points this at its own modules, which Windows
            // PowerShell can't load, and then the check prints nothing.
            .env_remove("PSModulePath")
            .creation_flags(CREATE_NO_WINDOW),
        Duration::from_secs(30),
    )
    .map_err(|e| format!("Windows PowerShell didn't start to check PresentMon: {e}"))?
    .ok_or("Windows took too long to say whether PresentMon is signed")?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.trim().is_empty() {
        return Err(format!(
            "Windows didn't say whether PresentMon is signed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(text)
}

/// SECURITY_ATTRIBUTES, for making a folder with its own permissions.
// Mirrors a Windows structure: Windows reads the fields, Rust never does.
#[allow(dead_code)]
#[repr(C)]
struct SecurityAttributes {
    length: u32,
    descriptor: *mut c_void,
    inherit: i32,
}

#[link(name = "advapi32")]
extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        sddl: *const u16,
        revision: u32,
        descriptor: *mut *mut c_void,
        size: *mut u32,
    ) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateDirectoryW(path: *const u16, attributes: *const SecurityAttributes) -> i32;
    fn LocalFree(memory: *mut c_void) -> *mut c_void;
}

const SDDL_REVISION_1: u32 = 1;

/// Who may change the run folder: only SYSTEM and Administrators (full
/// control). "P" stops the folder taking any permissions from the one above.
/// The owner-rights entry (OW, read and run only) means whoever owns a file
/// in there can't hand themselves write access either.
const ADMINS_ONLY: &str = "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;OW)";

/// A new, empty folder made for one fps test: PresentMon is copied in, its
/// signature is checked there, it runs from there and writes its CSV there.
/// The whole folder is deleted when this is dropped.
///
/// Why a copy: the tools folder is in your own profile, so any program you
/// run could swap the file between the signature check and the start, or
/// put a DLL next to it for PresentMon to load. When TweakHawk runs as
/// administrator the run folder goes in Windows' own Temp folder with only
/// SYSTEM and Administrators allowed to write, so nothing that isn't
/// administrator can change the checked copy or add files beside it. When
/// TweakHawk isn't administrator, PresentMon runs with the same rights as
/// everything else you run, so a plain new folder is used: there is no
/// higher right to protect, and the folder still holds nothing but PresentMon.
struct RunFolder(PathBuf);

impl RunFolder {
    fn new() -> Result<RunFolder, String> {
        // A new name each time, so nothing can be waiting at that path already.
        // Making the folder fails if the name is taken.
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let name = format!("{}{}-{stamp}", runs::RUN_FOLDER_PREFIX, std::process::id());
        if super::scan::is_admin() {
            let parent = super::sys::windows_folder().join("Temp");
            remove_stale_runs(&parent, stamp);
            let path = parent.join(name);
            make_admins_only_folder(&path)?;
            Ok(RunFolder(path))
        } else {
            let parent = super::files::folder()?.join("runs");
            std::fs::create_dir_all(&parent).map_err(|e| format!("Couldn't make a folder for PresentMon: {e}"))?;
            remove_stale_runs(&parent, stamp);
            let path = parent.join(name);
            std::fs::create_dir(&path).map_err(|e| format!("Couldn't make a folder for PresentMon: {e}"))?;
            Ok(RunFolder(path))
        }
    }
}

/// Deletes test folders that an earlier TweakHawk left behind (closed in
/// the middle of a test). Only folders with our exact name pattern that are
/// over an hour old; anything else in `parent` is left alone.
fn remove_stale_runs(parent: &Path, now_nanos: u128) {
    let Ok(entries) = std::fs::read_dir(parent) else { return };
    for entry in entries.flatten() {
        let is_dir = entry.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink());
        if is_dir && entry.file_name().to_str().is_some_and(|n| runs::stale_run_folder(n, now_nanos)) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

impl Drop for RunFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Makes a new folder that only SYSTEM and Administrators can write to.
/// Fails if anything is at that path already.
fn make_admins_only_folder(path: &Path) -> Result<(), String> {
    let sddl = super::sys::wide(ADMINS_ONLY);
    let mut descriptor: *mut c_void = std::ptr::null_mut();
    // Safety: a null-ended string, and a place for Windows to put the
    // permissions it builds. The size isn't needed, so it's null.
    let built = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut descriptor, std::ptr::null_mut())
    };
    if built == 0 || descriptor.is_null() {
        return Err(format!("Couldn't make a locked folder for PresentMon: {}", std::io::Error::last_os_error()));
    }
    let attributes = SecurityAttributes {
        length: std::mem::size_of::<SecurityAttributes>() as u32,
        descriptor,
        inherit: 0,
    };
    let wide_path: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    // Safety: a null-ended path and the attributes above, both alive for the call.
    let made = unsafe { CreateDirectoryW(wide_path.as_ptr(), &attributes) } != 0;
    // Read the error before LocalFree can change it.
    let error = (!made).then(std::io::Error::last_os_error);
    // Safety: Windows allocated the descriptor with LocalAlloc; freed once.
    unsafe { LocalFree(descriptor) };
    match error {
        None => Ok(()),
        Some(e) => Err(format!("Couldn't make a locked folder for PresentMon: {e}")),
    }
}

/// PresentMon's beta options for honest fps: which frames frame generation
/// made (FrameType), and the PC latency games with Reflex report. Input lag
/// is recorded by default; --no_track_input is never passed.
const BETA_ARGS: [&str; 2] = ["--track_frame_type", "--track_pc_latency"];

/// A PresentMon that stops this soon, without a CSV, didn't take an option.
const EARLY_EXIT: Duration = Duration::from_secs(5);

/// One PresentMon recording, with the graphics card watched alongside.
struct Recording<'a> {
    exe: &'a Path,
    csv: &'a Path,
    folder: &'a Path,
    game: &'a str,
    seconds: u32,
    dll_path: &'a str,
}

enum Recorded {
    Done(std::process::ExitStatus, Throttle, Vec<Snapshot>),
    /// PresentMon stopped at once with the beta options: try without them.
    Rejected,
}

impl Recording<'_> {
    fn run(&self, beta: bool) -> Result<Recorded, String> {
        let secs = self.seconds.to_string();
        // Watch the graphics card while PresentMon records. Only reads.
        let stop = Arc::new(AtomicBool::new(false));
        let sampler = {
            let stop = stop.clone();
            let game = self.game.to_string();
            std::thread::spawn(move || sample(&stop, &game))
        };
        let stop_sampler = || {
            stop.store(true, Ordering::Relaxed);
            sampler.join().unwrap_or_default()
        };
        let extra: &[&str] = if beta { &BETA_ARGS } else { &[] };
        let started = Instant::now();
        let child = Command::new(self.exe)
            .args(["--process_name", self.game, "--output_file"])
            .arg(self.csv)
            .args([
                "--timed", &secs,
                "--terminate_after_timed",
                "--stop_existing_session",
                "--session_name", "TweakHawk",
                "--no_console_stats",
            ])
            .args(extra)
            .current_dir(self.folder)
            .env("PATH", self.dll_path)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                stop_sampler();
                return Err(format!("PresentMon didn't start: {e}"));
            }
        };
        // PresentMon stops itself after `seconds`; give it extra time to start and write.
        let deadline = Instant::now() + Duration::from_secs(self.seconds as u64 + 30);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(250)),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    stop_sampler();
                    return Err("PresentMon didn't finish in time, so the test was stopped.".into());
                }
            }
        };
        let (throttle, snapshots) = stop_sampler();
        if beta && !status.success() && started.elapsed() < EARLY_EXIT && !self.csv.exists() {
            return Ok(Recorded::Rejected);
        }
        Ok(Recorded::Done(status, throttle, snapshots))
    }
}

pub fn run(game: &str, seconds: u32) -> Result<TestRun, String> {
    let game = normalize_exe(game).ok_or("Type the game's program name, like cs2.exe.")?;
    let seconds = seconds.clamp(10, 300);
    let (_, exe) = find()?;
    let exe = exe.ok_or("PresentMon isn't in TweakHawk's tools folder yet. Use Open tools folder, then put PresentMon's .exe file there.")?;
    let wanted = game.to_lowercase();
    if !super::processes::running().iter().any(|r| r.to_lowercase() == wanted) {
        return Err(format!("{game} isn't running. Start the game, get into a match or level, then run the test."));
    }
    // Copy first, then check and run the copy, so the file that was checked
    // is the file that runs (see RunFolder).
    let run_dir = RunFolder::new()?;
    let copy = run_dir.0.join("PresentMon.exe");
    let bytes = std::fs::File::open(&exe)
        .map_err(|e| e.to_string())
        .and_then(|f| fps::read_capped(f, fps::MAX_EXE_BYTES))
        .map_err(|e| format!("Couldn't read PresentMon from the tools folder: {e}"))?;
    std::fs::write(&copy, bytes).map_err(|e| format!("Couldn't copy PresentMon to run it: {e}"))?;
    check_signed(&copy)?;
    let csv = run_dir.0.join("frames.csv");
    // Only Windows' own folders on the DLL path, so a DLL left in a folder
    // on your PATH can't be picked up. Started inside the run folder, so
    // TweakHawk's own current folder isn't searched either.
    let dll_path = format!("{};{}", super::sys::system32().display(), super::sys::windows_folder().display());
    // What the PC is set to, read before recording, so the saved test shows
    // the settings it was recorded with.
    let mut tags = tags();
    // The installed updates list, read before recording starts so the query
    // can't cost the game frames. A slow list is picked up after the test.
    let update = newest_update();
    let early = update.recv_timeout(Duration::from_secs(3)).ok();
    let job = Recording { exe: &copy, csv: &csv, folder: &run_dir.0, game: &game, seconds, dll_path: &dll_path };
    // First with the honest-fps options. A PresentMon too old to know them
    // stops at once, so the test runs again without them.
    let (status, throttle, snapshots) = match job.run(true)? {
        Recorded::Done(status, throttle, snapshots) => (status, throttle, snapshots),
        Recorded::Rejected => match job.run(false)? {
            Recorded::Done(status, throttle, snapshots) => (status, throttle, snapshots),
            // Only a run with the beta options can be turned down.
            Recorded::Rejected => return Err("PresentMon stopped as soon as it started.".into()),
        },
    };
    let text = std::fs::File::open(&csv).map_err(|e| e.to_string()).and_then(|f| fps::read_capped(f, fps::MAX_CSV_BYTES)).map(|b| fps::csv_text(&b)).map_err(|_| {
        if status.success() {
            "PresentMon didn't save any frames. Keep the game in front while the test runs.".to_string()
        } else {
            "PresentMon couldn't record. Run TweakHawk as administrator, or add your account to the Performance Log Users group.".to_string()
        }
    })?;
    // The run folder, with the copy and the CSV, is deleted when `run_dir` drops.
    let frames = fps::parse_presentmon_frames(&text, &game)?;
    let result = fps::summarize_frames(&frames, &game)?;
    let refresh = super::display::read()
        .ok()
        .and_then(|d| d.into_iter().find(|s| s.primary))
        .map(|s| s.current_hz as f64)
        .filter(|hz| *hz > 0.0);
    tags.windows_kb = early.or_else(|| update.recv_timeout(Duration::from_secs(5)).ok()).flatten();
    let diagnosis = runs::diagnose(&result, &throttle, refresh);
    let advice = runs::advice(&diagnosis, &result, &advice_inputs());
    Ok(TestRun {
        diagnosis,
        throttle_notes: runs::throttle_notes(&throttle),
        throttle,
        tags,
        autopsy: autopsy::autopsy(&frames, &snapshots),
        advice,
        result,
    })
}

/// What the PC is like, for advice that fits it. Quick reads only (no
/// 2-second process sample), and every one may be missing.
fn advice_inputs() -> runs::AdviceInputs {
    let wmi = super::wmi_reads::connect(None).ok();
    let power = super::scan::power_source();
    let device = frameforge_core::device::DeviceReading {
        chassis_types: wmi.as_ref().map(super::wmi_reads::chassis_types).unwrap_or_default(),
        has_battery: wmi.as_ref().map(super::wmi_reads::has_battery).unwrap_or(false),
        power,
    };
    let gpu_name = wmi
        .as_ref()
        .and_then(|c| super::wmi_reads::gpus(c).ok())
        .and_then(|g| frameforge_core::rules::main_gpu(&g).map(|m| m.name.clone()))
        .unwrap_or_default();
    let narrow_pcie = if frameforge_core::device::is_dedicated(&gpu_name) {
        super::pcie::read(&gpu_name).and_then(|b| match frameforge_core::hw::link_verdict(&b.link) {
            frameforge_core::hw::LinkVerdict::Narrow { width, max_width } => Some((width, max_width)),
            _ => None,
        })
    } else {
        None
    };
    let single_channel = wmi.as_ref().and_then(|c| super::wmi_reads::ram(c).ok()).is_some_and(|r| r.sticks.len() == 1);
    let usb_suspend_on = super::power::read()
        .ok()
        .and_then(|p| super::power::read_ac(&p.active_guid, frameforge_core::paths::USB_SUBGROUP, frameforge_core::paths::USB_SELECTIVE_SUSPEND))
        .is_some_and(|v| v != 0);
    runs::AdviceInputs {
        laptop: frameforge_core::device::is_portable(&device),
        on_battery: power.is_some_and(|p| p.on_battery),
        x3d: super::scan::is_x3d(),
        narrow_pcie,
        single_channel,
        usb_suspend_on,
    }
}

/// Counter paths for the once-a-second snapshots: video memory in use, each
/// program's CPU time and read and write bytes (files and network), each
/// program's use of the graphics card, its process id and how long it has
/// run, and how far Windows held the CPU below its normal speed.
const SNAPSHOT_COUNTERS: [&str; 7] = [
    r"\GPU Adapter Memory(*)\Dedicated Usage",
    r"\Process(*)\% Processor Time",
    r"\Process(*)\IO Data Bytes/sec",
    r"\GPU Engine(*)\Utilization Percentage",
    r"\Process(*)\ID Process",
    r"\Process(*)\Elapsed Time",
    r"\Processor Information(_Total)\% Performance Limit",
];

/// The busiest program in one counter's list, other than the game and
/// Windows' totals. `scale` turns the raw number into what's shown.
fn busiest(list: Option<Vec<(String, f64)>>, game: &str, scale: f64) -> Option<Load> {
    let mut best: Option<Load> = None;
    for (name, value) in list.unwrap_or_default() {
        let Some(name) = autopsy::clean_process(&name, game) else { continue };
        let value = value / scale;
        if value.is_finite() && best.as_ref().is_none_or(|b| value > b.value) {
            best = Some(Load { name, value });
        }
    }
    best
}

/// Reads the graphics card once a second until `stop` is set: NVIDIA's
/// slowdown reasons, AMD's hotspot heat, and Windows' own GPU use and heat,
/// plus a snapshot for the stutter autopsy (video memory, the busiest other
/// programs, programs that just started, and Windows' CPU speed limit).
/// Only reads; a reading the PC doesn't have is skipped.
pub(super) fn sample(stop: &AtomicBool, game: &str) -> (Throttle, Vec<Snapshot>) {
    let mut t = Throttle::default();
    let mut snaps: Vec<Snapshot> = Vec::new();
    let started = Instant::now();
    let nvidia = super::presets::open_nvidia_perf().ok();
    let amd = super::presets::open_amd().ok();
    let amd_gpus = amd.as_ref().and_then(|a| a.adlx.gpus().ok()).unwrap_or_default();
    let monitor = amd.as_ref().and_then(|a| a.adlx.monitor().ok());
    let counters = super::live::Counters::open(&SNAPSHOT_COUNTERS);
    let cores = std::thread::available_parallelism().map(|n| n.get() as f64).unwrap_or(1.0);
    let vram_total_mb = super::dxgi::screens().iter().map(|s| s.vram as f64 / 1_048_576.0).fold(None, |m: Option<f64>, v| {
        if v > 0.0 { Some(m.map_or(v, |m| m.max(v))) } else { m }
    });
    let (mut use_sum, mut use_count) = (0.0, 0u32);
    let _ = super::live::gpu_percent(); // the first call starts Windows' counters
    let max = |a: Option<f64>, b: f64| Some(a.map_or(b, |a| a.max(b)));
    loop {
        // Wait a second, a tenth at a time, so the end of the test isn't held up.
        for _ in 0..10 {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }
        let mut snap = Snapshot { at: started.elapsed().as_secs_f64(), vram_total_mb, ..Snapshot::default() };
        if let Some(bits) = nvidia.as_ref().and_then(|n| n.perf.reasons()) {
            t.add_nvidia(bits);
            snap.nv_reasons = Some(bits);
        }
        if let (Some(a), Some(m)) = (&amd, &monitor) {
            for g in &amd_gpus {
                if let Some(c) = a.adlx.hotspot(m, g) {
                    t.amd_hotspot_max = max(t.amd_hotspot_max, c);
                }
            }
        }
        if let Some(c) = super::live::gpu_temp() {
            t.gpu_temp_max = max(t.gpu_temp_max, c);
        }
        if let Some(u) = super::live::gpu_percent() {
            use_sum += u;
            use_count += 1;
        }
        if let Some(c) = counters.as_ref().filter(|c| c.collect()) {
            snap.vram_used_mb = c
                .values(0)
                .and_then(|v| v.into_iter().map(|(_, b)| b).filter(|b| b.is_finite()).reduce(f64::max))
                .map(|b| b / 1_048_576.0);
            snap.top_cpu = busiest(c.values(1), game, cores);
            snap.top_disk = busiest(c.values(2), game, 1_048_576.0);
            if let (Some(engines), Some(pids)) = (c.values(3), c.values(4)) {
                snap.top_gpu = autopsy::gpu_user(&engines, &pids, game);
            }
            // The first snapshot would list everything that started just
            // before the test, so it's left out.
            if !snaps.is_empty() {
                snap.started = c.values(5).map(|e| autopsy::just_started(&e, game)).unwrap_or_default();
            }
            if let Some(limit) = c.values(6).and_then(|v| v.into_iter().map(|(_, p)| p).find(|p| p.is_finite())) {
                t.add_cpu_limit(limit);
                snap.cpu_limit_pct = Some(limit);
            }
        }
        snaps.push(snap);
    }
    if use_count > 0 {
        t.gpu_use_avg = Some(use_sum / use_count as f64);
    }
    // ADLX's readings go before ADLX itself shuts down.
    drop(monitor);
    drop(amd_gpus);
    drop(amd);
    (t, snaps)
}

/// What the PC was set to during the test: the GPU preset, the driver
/// version and the fixes in effect. Nothing that names the PC or a person.
fn tags() -> RunTags {
    let preset = super::files::load_gpu_backup().ok().and_then(|b| b.preset);
    let driver = super::wmi_reads::connect(None)
        .ok()
        .and_then(|c| super::wmi_reads::gpus(&c).ok())
        .and_then(|g| frameforge_core::rules::main_gpu(&g).map(|m| m.driver_version.clone()))
        .filter(|d| !d.trim().is_empty());
    let fixes = super::files::load_backup().map(|b| runs::applied_fixes(&b)).unwrap_or_default();
    let windows = frameforge_core::winver::version_text(
        super::scan::windows_build(),
        super::registry::read_u32(frameforge_core::paths::WINDOWS_VERSION, "UBR"),
    );
    RunTags { preset, driver, fixes, windows, windows_kb: None }
}

/// The newest update Windows lists, read on its own thread (the list can
/// take a few seconds). The test waits up to 3 seconds before it records,
/// and up to 5 more after, then goes without it.
fn newest_update() -> std::sync::mpsc::Receiver<Option<String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(frameforge_core::winver::newest_kb(&super::wmi_reads::hotfixes()));
    });
    rx
}
