//! Live tests: they run the real Windows code and CHANGE the PC they run on.
//! That's why every test here is `#[ignore]`: a normal `cargo test` skips
//! them. GitHub's throwaway Windows machine runs them in the Windows build:
//!
//!     cargo test -- --ignored --test-threads=1 --nocapture
//!
//! Don't run them on your own PC unless you're fine with TweakHawk's fixes
//! being applied and then undone there.
//!
//! Each test puts back what it changed, and checks that Undo put back
//! exactly what was there before. If a test fails partway, its `PutBack`
//! guard undoes its fixes, removes the backup it left and puts the power plan
//! and registry values back, so the next test starts clean.
//!
//! `live_script_scan_states_and_ignore` takes about two minutes on a laptop.

use std::ffi::c_void;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use frameforge_core::backup::RegData;
use frameforge_core::model::{PowerPlan, Status};

use super::scan::*;
use super::{apply_now, calm, files, power, registry as reg, sys};

const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const RUN: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_RUN: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const TEST_APP: &str = "TweakHawkLiveTestApp";

/// Where the test writes the scan results for a person to read (CI uploads it).
fn out_dir() -> Option<PathBuf> {
    let dir = PathBuf::from(std::env::var_os("FRAMEFORGE_LIVE_OUT")?);
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir)
}

fn save_json<T: serde::Serialize>(name: &str, value: &T) {
    if let Some(dir) = out_dir() {
        let text = serde_json::to_string_pretty(value).expect("report turns into JSON");
        std::fs::write(dir.join(name), &text).expect("write live test output");
    }
    // Also in the log, so it can be read without downloading anything.
    println!("==== {name} ====\n{}\n==== end {name} ====", serde_json::to_string(value).unwrap_or_default());
}

/// Every registry value the safe fixes touch.
fn watched() -> Vec<(&'static str, &'static str)> {
    vec![
        (GAMEBAR, "AutoGameModeEnabled"),
        (GAMEBAR, "AllowAutoGameMode"),
        (GAMEDVR, "AppCaptureEnabled"),
        (GAMEDVR, "HistoricalCaptureEnabled"),
        (GAMECONFIG, "GameDVR_Enabled"),
        (VISUAL_FX, "VisualFXSetting"),
        (WINDOW_METRICS, "MinAnimate"),
        (EXPLORER_ADVANCED, "TaskbarAnimations"),
        (EXPLORER_ADVANCED, "ListviewAlphaSelect"),
        (EXPLORER_ADVANCED, "ListviewShadow"),
        (DWM, "EnableAeroPeek"),
        (PERSONALIZE, "EnableTransparency"),
        (BACKGROUND_APPS, "GlobalUserDisabled"),
        (SEARCH, "BackgroundAppGlobalToggle"),
        (DIRECTX_USER, DIRECTX_GLOBAL),
        (APPROVED_RUN, TEST_APP),
    ]
}

fn snapshot() -> Vec<Option<RegData>> {
    watched().iter().map(|(p, n)| reg::read(p, n)).collect()
}

fn active_guid() -> String {
    power::read().expect("powercfg reads the plans").active_guid
}

fn plan(guid: &str) -> PowerPlan {
    PowerPlan { guid: guid.into(), name: "test".into() }
}

/// Starts from the Balanced plan, so the power fix has something to do.
fn start_on_balanced() -> String {
    let before = active_guid();
    power::set_active(&plan(BALANCED)).expect("switch to Balanced");
    assert_eq!(active_guid(), BALANCED);
    before
}

/// The faster plan the power fix and Game mode would switch to from here.
/// None on a PC with only Balanced and an OEM plan (no High performance or
/// Ultimate), or on a dual-CCD X3D chip: then both leave the plan alone.
fn fast_plan_here() -> Option<PowerPlan> {
    if is_x3d() {
        return None;
    }
    frameforge_core::rules::power_target_for(&power::read().expect("powercfg reads the plans"), super::fixes::is_portable_now())
}

fn backup_exists() -> bool {
    files::backup_path().map(|p| p.exists()).unwrap_or(false)
}

/// Puts the PC back when a live test stops partway: a failed assert panics
/// past the test's own clean-up at the end. Made first thing in every test.
/// On a normal return it does nothing, the test has put everything back.
/// Each step is best effort and never panics (a panic while panicking aborts).
struct PutBack {
    plan: String,
    plans: Vec<String>,
    values: Vec<(&'static str, &'static str, Option<RegData>)>,
    had_backup: bool,
    game_mode_was_on: bool,
}

impl PutBack {
    fn new() -> Self {
        let power = power::read().ok();
        let mut list = watched();
        list.push((RUN, TEST_APP));
        PutBack {
            plan: power.as_ref().map(|p| p.active_guid.clone()).unwrap_or_default(),
            plans: power.map(|p| p.plans.into_iter().map(|p| p.guid).collect()).unwrap_or_default(),
            values: list.into_iter().map(|(p, n)| (p, n, reg::read(p, n))).collect(),
            had_backup: backup_exists(),
            game_mode_was_on: super::game_mode_is_on(),
        }
    }
}

impl Drop for PutBack {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            return;
        }
        eprintln!("live test stopped partway: putting the PC back");
        if !self.game_mode_was_on && super::game_mode_is_on() {
            if let Err(e) = super::game_mode(false, true, false, None) {
                eprintln!("  Game mode off: {e}");
            }
        }
        // The test's own fixes first, from the backup they wrote, then the
        // backup itself, so the next test doesn't start with one.
        if !self.had_backup && backup_exists() {
            match super::undo() {
                Ok(r) => eprintln!("  undo: {} put back, left {:?}", r.restored, r.left),
                Err(e) => eprintln!("  undo: {e}"),
            }
            if let Ok(path) = files::backup_path() {
                if path.exists() {
                    if let Err(e) = std::fs::remove_file(&path) {
                        eprintln!("  remove {}: {e}", path.display());
                    }
                }
            }
        }
        for (path, name, was) in &self.values {
            if reg::read(path, name) == *was {
                continue;
            }
            let done = match was {
                Some(v) => reg::restore(path, name, v),
                None => reg::delete(path, name),
            };
            if let Err(e) = done {
                eprintln!("  {path}\\{name}: {e}");
            }
        }
        let Ok(now) = power::read() else { return };
        if !self.plan.is_empty() && !now.active_guid.eq_ignore_ascii_case(&self.plan) {
            if let Err(e) = power::set_active(&plan(&self.plan)) {
                eprintln!("  power plan: {e}");
            }
        }
        // Plan copies the test made (Ultimate copies) go too.
        for p in now.plans.iter().filter(|p| !self.plans.iter().any(|g| g.eq_ignore_ascii_case(&p.guid))) {
            if let Err(e) = power::delete_plan(&p.guid) {
                eprintln!("  remove plan {}: {e}", p.name);
            }
        }
    }
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_scan_reads_this_pc() {
    let _put_back = PutBack::new();
    let started = Instant::now();
    let report = super::scan().expect("scan works");
    println!("scan took {:?}, score {}, device {:?}", started.elapsed(), report.score, report.device);
    println!("pc: {:?}", report.pc);
    for c in &report.checks {
        println!("  {:?} {}: {} (-{})", c.status, c.area, c.detail, c.penalty);
    }
    save_json("scan.json", &report);
    assert!(report.score <= 100);
    assert!(report.checks.len() >= 8, "every area gets a check");
    assert!(!report.fixes.is_empty(), "there's a fix list");
    assert!(report.is_admin, "GitHub's runner is admin, the scan should see that");
    // The runner's screen is a Hyper-V one: not a "20 year old driver".
    if report.pc.gpu.contains("Hyper-V") {
        let c = report.checks.iter().find(|c| c.area == "GPU driver").expect("GPU driver check");
        assert_eq!(c.status, Status::Info, "{}", c.detail);
    }
    assert!(started.elapsed() < Duration::from_secs(60), "the scan should take under a minute");
    // The scan only reads.
    assert!(!files::backup_path().unwrap().exists(), "scan must not write a backup");
    // fsutil answers on an admin PC (this drive reads as neither SSD nor
    // HDD, so the scan itself skips it). Windows has TRIM on by default.
    let trim = trim_on();
    println!("TRIM on: {trim:?}");
    assert_eq!(trim, Some(true));
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_fixes_apply_then_undo_puts_everything_back() {
    let _put_back = PutBack::new();
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let plan_before = start_on_balanced();
    // A pretend startup app, so the startup fix has one to turn off.
    reg::restore(RUN, TEST_APP, &RegData::Str(r"C:\Windows\System32\notepad.exe".into())).expect("add test startup app");
    // Start with window animations on, so the visual effects fix has
    // something real to switch off. Put back the runner's own setting at the end.
    let min_animate_runner = reg::read(WINDOW_METRICS, "MinAnimate");
    let animations_runner = apply_now::animations_on();
    reg::restore(WINDOW_METRICS, "MinAnimate", &RegData::Str("1".into())).expect("animations on in the registry");
    apply_now::set_animations(true);
    // DirectX settings with another entry already in them, so the test sees
    // the windowed games fix keep it.
    let directx_runner = reg::read(DIRECTX_USER, DIRECTX_GLOBAL);
    reg::restore(DIRECTX_USER, DIRECTX_GLOBAL, &RegData::Str("VRROptimizeEnable=0;".into())).expect("seed DirectX settings");
    let has_windowed = windows_build() >= 22621;
    println!("windows build {}, windowed games fix offered: {has_windowed}", windows_build());
    // A PC with only Balanced and an OEM plan has nothing faster to switch to.
    let fast = fast_plan_here();
    println!("fast plan from Balanced: {fast:?}");
    let before = snapshot();
    // What Windows itself says about window animations, not the registry.
    let animations_before = apply_now::animations_on();
    println!("window animations before: {animations_before:?}");

    let ids: Vec<String> = ["power", "refresh", "gamemode", "dvr", "windowed", "vfx", "transparency", "bgapps", "startup", "temp", "xmp", "bios"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let report = super::apply(&ids, &[frameforge_core::rules::startup_id(APPROVED_RUN, TEST_APP)], &[], None, None).expect("apply runs");
    println!("applied: {:?}\nproblems: {:?}\nnotes: {:?}", report.applied, report.problems, report.notes);

    for want in ["Game Mode", "Game Bar capture", "Visual effects", "Transparency", "Background apps", "Startup apps"] {
        assert!(report.applied.iter().any(|a| a == want), "{want} should be applied");
    }
    let power_applied = report.applied.iter().any(|a| a == "Power plan");
    assert_eq!(power_applied, fast.is_some(), "Power plan is applied only when a faster plan exists");
    // A runner's temp folder may hold no file older than a day: then nothing
    // is deleted and it says so, instead of "Deleted 0". On a PC in use, old
    // files an open app holds can't go, and the report says so.
    assert!(
        report.applied.iter().chain(&report.unchanged).any(|a| a == "Temp files")
            || report.problems.iter().any(|p| p.starts_with("Temp files:") && p.contains("couldn't be deleted")),
        "Temp files should be applied, have had nothing to delete, or name the files in use"
    );
    assert!(!report.notes.iter().any(|n| n.starts_with("Deleted 0 ")), "a clean-up that deleted nothing isn't reported as a delete");
    if has_windowed {
        assert!(report.applied.iter().any(|a| a == "Windowed games"), "Windowed games should be applied");
        assert_eq!(
            reg::read_text(DIRECTX_USER, DIRECTX_GLOBAL).as_deref(),
            Some("VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;"),
            "windowed games on, the other DirectX setting kept"
        );
    } else {
        assert!(report.problems.iter().any(|p| p.starts_with("Windowed games:")), "refused before 22H2");
    }
    assert!(report.problems.iter().any(|p| p.contains("\"xmp\"") && p.contains("yourself")), "XMP is never applied");
    assert!(report.problems.iter().any(|p| p.contains("\"bios\"")), "unknown ids are refused");

    // Check each change really landed.
    if fast.is_some() {
        assert_ne!(active_guid(), BALANCED, "power plan switched to a fast one");
    } else {
        assert_eq!(active_guid(), BALANCED, "no faster plan here, so the plan is left alone");
    }
    assert_eq!(reg::read_u32(GAMEBAR, "AutoGameModeEnabled"), Some(1));
    assert_eq!(reg::read_u32(GAMEDVR, "AppCaptureEnabled"), Some(0));
    assert_eq!(reg::read_u32(GAMECONFIG, "GameDVR_Enabled"), Some(0));
    assert_eq!(reg::read_u32(VISUAL_FX, "VisualFXSetting"), Some(3));
    assert_eq!(reg::read_text(WINDOW_METRICS, "MinAnimate").as_deref(), Some("0"));
    assert_eq!(reg::read_u32(EXPLORER_ADVANCED, "TaskbarAnimations"), Some(0));
    assert_eq!(reg::read_u32(DWM, "EnableAeroPeek"), Some(0));
    assert_eq!(reg::read_u32(PERSONALIZE, "EnableTransparency"), Some(0));
    assert_eq!(reg::read_u32(BACKGROUND_APPS, "GlobalUserDisabled"), Some(1));
    assert_eq!(reg::read_u32(SEARCH, "BackgroundAppGlobalToggle"), Some(0), "Settings' own switch is off too");
    // Visual effects aren't only saved: Windows reports animations off now.
    let animations_after = apply_now::animations_on();
    println!("window animations after fixes: {animations_after:?}");
    if animations_before.is_some() {
        assert_eq!(animations_before, Some(true), "the test started with animations on");
        assert_eq!(animations_after, Some(false), "Windows itself says window animations are off");
    }
    // Every fix that says "applied" made its check in the scan come out good.
    let switch = reg::read_bytes(APPROVED_RUN, TEST_APP).expect("startup switch written");
    assert_eq!(switch.first(), Some(&3), "startup app marked off, like Task Manager does");
    assert!(files::backup_path().unwrap().exists(), "backup written before changes");

    // The scan sees the fixes.
    let after = super::scan().expect("scan after fixes");
    save_json("scan-after-fixes.json", &after);
    for c in &after.checks {
        println!("  after: {:?} {}: {}", c.status, c.area, c.detail);
    }
    if fast.is_some() {
        assert!(after.checks.iter().any(|c| c.area.contains("Power") && c.status == Status::Good), "power check is good now");
    }
    for area in ["Power plan", "Game Mode", "Game Bar capture", "Windowed games", "Visual effects", "Transparency"] {
        if let Some(c) = after.checks.iter().find(|c| c.area == area) {
            assert!(
                c.status == Status::Good || c.status == Status::Info,
                "{area} was applied, so the scan must not still flag it: {:?} {}",
                c.status,
                c.detail
            );
        }
    }

    // A second run changes nothing new and keeps the first backup.
    let again = super::apply(&["dvr".to_string()], &[], &[], None, None).expect("second apply");
    assert_eq!(again.applied, vec!["Game Bar capture".to_string()]);

    let undo = super::undo().expect("undo runs");
    println!("undo: {undo:?}");
    assert!(undo.left.is_empty(), "nothing left after Undo: {:?}", undo.left);
    assert!(undo.restored > 0);
    assert_eq!(snapshot(), before, "every value is back how it was");
    assert_eq!(apply_now::animations_on(), animations_before, "window animations are back how they were, right now");
    assert_eq!(active_guid(), BALANCED, "power plan is back");
    assert!(!files::backup_path().unwrap().exists(), "backup retired after a full Undo");

    let twice = super::undo().expect("second undo");
    assert!(twice.nothing_to_undo, "a second Undo has nothing to do");

    if animations_runner.is_some() {
        assert_eq!(apply_now::animations_on(), Some(true), "Undo switched animations back on, right now");
    }
    match min_animate_runner {
        Some(v) => reg::restore(WINDOW_METRICS, "MinAnimate", &v).expect("put MinAnimate back"),
        None => reg::delete(WINDOW_METRICS, "MinAnimate").expect("remove MinAnimate"),
    }
    if let Some(on) = animations_runner {
        apply_now::set_animations(on);
    }
    match directx_runner {
        Some(v) => reg::restore(DIRECTX_USER, DIRECTX_GLOBAL, &v).expect("put DirectX settings back"),
        None => reg::delete(DIRECTX_USER, DIRECTX_GLOBAL).expect("remove DirectX settings"),
    }
    reg::delete(RUN, TEST_APP).expect("remove test startup app");
    power::set_active(&plan(&plan_before)).expect("put the runner's plan back");
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_compatibility_flags_for_a_running_program() {
    let _put_back = PutBack::new();
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let me = std::env::current_exe().expect("own path");
    let exe = me.file_name().unwrap().to_string_lossy().to_string();
    let path = me.to_string_lossy().to_string();
    let before = reg::read(APPCOMPAT_LAYERS, &path);
    // Something of the person's own on the line already: it has to stay.
    reg::restore(APPCOMPAT_LAYERS, &path, &RegData::Str("~ RUNASINVOKER".into())).expect("plant a flag of the person's own");

    let first = super::set_compat_flags(&exe, true, true).expect("set both flags");
    println!("first: {first:?}");
    assert!(first.path.eq_ignore_ascii_case(&path));
    assert_eq!(first.flags.len(), 2);
    assert_eq!(
        reg::read_text(APPCOMPAT_LAYERS, &path).as_deref(),
        Some("~ RUNASINVOKER DISABLEDXMAXIMIZEDWINDOWEDMODE HIGHDPIAWARE")
    );
    assert!(super::set_compat_flags(&exe, true, true).expect("again").flags.is_empty(), "already on");
    assert!(super::set_compat_flags("svchost.exe", true, false).is_err(), "never for Windows' own programs");

    let list = super::compat_choices().expect("list");
    assert!(list.iter().any(|c| c.path.eq_ignore_ascii_case(&path) && c.flags.len() == 2), "listed: {list:?}");

    // Put back takes off only TweakHawk's two.
    super::remove_compat_choice(&path).expect("put back");
    assert_eq!(reg::read_text(APPCOMPAT_LAYERS, &path).as_deref(), Some("~ RUNASINVOKER"));
    assert!(super::compat_choices().expect("list again").is_empty());

    // Undo too, and with nothing else on the line the value goes.
    reg::delete(APPCOMPAT_LAYERS, &path).expect("clear the line");
    super::set_compat_flags(&exe, true, false).expect("set one flag");
    let undo = super::undo().expect("undo runs");
    assert!(undo.left.is_empty(), "nothing left: {:?}", undo.left);
    assert_eq!(reg::read(APPCOMPAT_LAYERS, &path), None, "the line is gone");
    assert!(!files::backup_path().unwrap().exists(), "backup retired");

    match before {
        Some(v) => reg::restore(APPCOMPAT_LAYERS, &path, &v).expect("put the runner's line back"),
        None => reg::delete(APPCOMPAT_LAYERS, &path).expect("leave no line"),
    }
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_use_graphics_card_for_a_running_program() {
    let _put_back = PutBack::new();
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    // This test program is running and isn't part of Windows, like a game.
    let me = std::env::current_exe().expect("own path");
    let exe = me.file_name().unwrap().to_string_lossy().to_string();
    let before = reg::read(DIRECTX_USER, &me.to_string_lossy());
    println!("{exe} at {}, before: {before:?}", me.display());

    let first = super::use_graphics_card(&exe).expect("use the graphics card");
    println!("first: {first:?}");
    assert!(first.changed);
    assert!(first.path.eq_ignore_ascii_case(&me.to_string_lossy()), "Windows' path for it: {}", first.path);
    assert_eq!(reg::read_text(DIRECTX_USER, &first.path).as_deref(), Some("GpuPreference=2;"));
    assert!(files::backup_path().unwrap().exists(), "backed up first");

    let again = super::use_graphics_card(&exe).expect("second time");
    assert!(!again.changed, "already set, nothing new");

    assert!(super::use_graphics_card("not-running-frameforge.exe").is_err(), "needs the game running");
    assert!(super::use_graphics_card("svchost.exe").is_err(), "never for Windows' own programs");

    // The game list shows it, and Remove puts only that one back.
    let list = super::gpu_choices().expect("list the games");
    assert!(list.iter().any(|p| p.eq_ignore_ascii_case(&first.path)), "listed: {list:?}");
    assert!(super::remove_gpu_choice(r"C:\Not\Set\By\TweakHawk.exe").is_err(), "only programs TweakHawk set");
    super::remove_gpu_choice(&first.path).expect("remove it");
    assert_eq!(reg::read(DIRECTX_USER, &first.path), before, "Windows' own choice is back");
    assert!(super::gpu_choices().expect("list again").is_empty());
    assert!(!files::backup_path().unwrap().exists(), "nothing else was backed up, so the backup is retired");

    // Undo puts it back too.
    super::use_graphics_card(&exe).expect("set it again");
    let undo = super::undo().expect("undo runs");
    println!("undo: {undo:?}");
    assert!(undo.left.is_empty(), "nothing left: {:?}", undo.left);
    assert_eq!(reg::read(DIRECTX_USER, &first.path), before, "Windows' own choice is back");
    assert!(!files::backup_path().unwrap().exists(), "backup retired");
}

/// Mouse, USB selective suspend, the GPU scheduling trial and shader caches:
/// the preview reads what's there, each change is read back, and Undo puts
/// every one back, the pointer Windows is running included.
#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_phase_two_fixes_apply_then_undo() {
    let _put_back = PutBack::new();
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let plan_before = start_on_balanced();
    let mouse_names = ["MouseSpeed", "MouseThreshold1", "MouseThreshold2"];
    let mouse_runner: Vec<Option<RegData>> = mouse_names.iter().map(|n| reg::read(MOUSE, n)).collect();
    let accel_runner = apply_now::mouse_accel();
    let usb_runner = power::read_ac(BALANCED, USB_SUBGROUP, USB_SELECTIVE_SUSPEND);
    let hags_before = reg::read_u32(GRAPHICS, "HwSchMode");
    println!("runner: mouse {mouse_runner:?} live {accel_runner:?}, USB suspend {usb_runner:?}, HwSchMode {hags_before:?}");

    // Start with Enhance pointer precision and USB selective suspend on.
    for (n, v) in mouse_names.iter().zip(["1", "6", "10"]) {
        reg::restore(MOUSE, n, &RegData::Str(v.into())).expect("seed mouse");
    }
    apply_now::set_mouse_accel([6, 10, 1]);
    power::write_ac(BALANCED, USB_SUBGROUP, USB_SELECTIVE_SUSPEND, 1).expect("USB suspend on");
    let accel_before = apply_now::mouse_accel();

    // The preview reads the values as they are, and the scan wrote nothing.
    let scan = super::scan().expect("scan");
    let mouse = scan.fixes.iter().find(|f| f.id == "mouse").expect("mouse fix offered");
    println!("mouse preview: {:?}", mouse.changes);
    assert_eq!(mouse.changes.len(), 3);
    assert_eq!(mouse.changes[0].now, "\"1\"");
    assert_eq!(mouse.changes[0].new, "\"0\"");
    assert!(scan.fixes.iter().any(|f| f.id == "usb-suspend"), "USB suspend fix offered");
    assert!(!files::backup_path().unwrap().exists(), "the preview only reads");

    let ids: Vec<String> = ["mouse", "usb-suspend", "hags", "shader-cache"].iter().map(|s| s.to_string()).collect();
    let report = super::apply(&ids, &[], &[], None, shader_cache_bytes()).expect("apply runs");
    println!("applied: {:?}\nproblems: {:?}\nnotes: {:?}", report.applied, report.problems, report.notes);
    assert!(report.applied.iter().any(|a| a == "Enhance pointer precision"));
    assert!(report.applied.iter().any(|a| a == "USB selective suspend"));
    assert_eq!(reg::read_text(MOUSE, "MouseSpeed").as_deref(), Some("0"));
    if accel_before.is_some() {
        assert_eq!(apply_now::mouse_accel(), Some([0, 0, 0]), "Windows runs the pointer without speed-up now");
    }
    assert_eq!(power::read_ac(BALANCED, USB_SUBGROUP, USB_SELECTIVE_SUSPEND), Some(0));
    match hags_before {
        Some(1) => assert_eq!(reg::read_u32(GRAPHICS, "HwSchMode"), Some(2), "trial switched it on"),
        Some(2) => assert!(report.notes.iter().any(|n| n.contains("already on"))),
        _ => assert!(report.problems.iter().any(|p| p.starts_with("GPU scheduling:") && p.contains("doesn't offer")), "no GPU scheduling here"),
    }
    if shader_cache_roots().is_empty() {
        assert!(report.problems.iter().any(|p| p.starts_with("Shader caches:")));
    } else {
        assert!(report.applied.iter().chain(&report.unchanged).any(|a| a == "Shader caches"));
        assert!(!report.notes.iter().any(|n| n.starts_with("Deleted 0 ")), "a clean-up that deleted nothing isn't reported as a delete");
    }

    let undo = super::undo().expect("undo runs");
    println!("undo: {undo:?}");
    assert!(undo.left.is_empty(), "nothing left after Undo: {:?}", undo.left);
    assert_eq!(reg::read_text(MOUSE, "MouseSpeed").as_deref(), Some("1"));
    assert_eq!(apply_now::mouse_accel(), accel_before, "the pointer Windows runs is back too");
    assert_eq!(power::read_ac(BALANCED, USB_SUBGROUP, USB_SELECTIVE_SUSPEND), Some(1));
    assert_eq!(reg::read_u32(GRAPHICS, "HwSchMode"), hags_before);
    assert!(!files::backup_path().unwrap().exists(), "backup retired after a full Undo");

    for (n, v) in mouse_names.iter().zip(&mouse_runner) {
        match v {
            Some(v) => reg::restore(MOUSE, n, v).expect("put mouse back"),
            None => reg::delete(MOUSE, n).expect("remove mouse value"),
        }
    }
    if let Some(a) = accel_runner {
        apply_now::set_mouse_accel(a);
    }
    if let Some(v) = usb_runner {
        power::write_ac(BALANCED, USB_SUBGROUP, USB_SELECTIVE_SUSPEND, v).expect("put USB suspend back");
    }
    power::set_active(&plan(&plan_before)).expect("put the runner's plan back");
}

/// Calm Windows: Widgets, Start web search, tips and ads. The preview reads
/// first, the fixes save each value (missing ones too) and read it back,
/// and Undo puts every one back as it was.
#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_calm_windows_fixes_apply_then_undo() {
    let _put_back = PutBack::new();
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let admin = is_admin();
    let mut targets = frameforge_core::preview::targets_for("widgets", false, None, admin);
    targets.extend(frameforge_core::preview::targets_for("tips", false, None, admin));
    let before: Vec<Option<RegData>> = targets.iter().map(|t| reg::read(t.path, t.name)).collect();
    println!("admin {admin}, before: {before:?}");

    // Windows' defaults (one value missing, one on), so both fixes are offered.
    reg::delete(ADVERTISING, "Enabled").expect("clear the advertising ID value");
    reg::restore(CONTENT_DELIVERY, "SoftLandingEnabled", &RegData::Dword(1)).expect("seed tips on");
    let scan = super::scan().expect("scan");
    println!("noise: {:?}", scan.noise);
    assert!(scan.noise.count.is_some(), "the process list was read");
    let tips = scan.fixes.iter().find(|f| f.id == "tips").expect("tips fix offered");
    assert_eq!(tips.changes.len(), 8);
    assert!(tips.changes.iter().any(|c| c.place.ends_with(r"AdvertisingInfo\Enabled") && c.now == "Not set (Windows default)"));
    assert!(!files::backup_path().unwrap().exists(), "the scan and preview only read");

    let ids: Vec<String> = ["widgets", "tips"].iter().map(|s| s.to_string()).collect();
    let report = super::apply(&ids, &[], &[], None, None).expect("apply runs");
    println!("applied: {:?}\nproblems: {:?}\nnotes: {:?}", report.applied, report.problems, report.notes);
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    for t in &targets {
        let now = reg::read(t.path, t.name);
        if t.name == "TaskbarDa" && now != Some(t.new.clone()) {
            // Some Windows builds refuse this one. The note says so.
            assert!(report.notes.iter().any(|n| n.contains("Widgets button")));
            continue;
        }
        assert_eq!(now, Some(t.new.clone()), "{}\\{}", t.path, t.name);
    }

    let undo = super::undo().expect("undo runs");
    println!("undo: {undo:?}");
    assert!(undo.left.is_empty(), "nothing left after Undo: {:?}", undo.left);
    assert_eq!(reg::read(ADVERTISING, "Enabled"), None, "a value that wasn't there is gone again");
    assert_eq!(reg::read_u32(CONTENT_DELIVERY, "SoftLandingEnabled"), Some(1));
    assert!(!files::backup_path().unwrap().exists(), "backup retired after a full Undo");

    for (t, v) in targets.iter().zip(&before) {
        match v {
            Some(v) => reg::restore(t.path, t.name, v).expect("put the runner's value back"),
            None => reg::delete(t.path, t.name).expect("remove the seeded value"),
        }
    }
}

/// The crash watchdog: a mark from a run that's gone, with Game mode on,
/// asks for recovery once; this run's own mark never does.
#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_startup_check_spots_an_unclean_exit() {
    let _put_back = PutBack::new();
    let mark = files::folder().unwrap().join("running.txt");
    // Nothing runs with process id 4294967290.
    std::fs::create_dir_all(mark.parent().unwrap()).unwrap();
    std::fs::write(&mark, "4294967290").unwrap();
    assert!(!super::startup_check(), "Game mode is off, so nothing to put back");
    assert_eq!(files::running_mark(), Some(std::process::id()), "this run's mark");
    assert!(!super::startup_check(), "our own mark is no crash");

    std::fs::write(&mark, "4294967290").unwrap();
    let plan_before = active_guid();
    super::game_mode(true, true, false, None).expect("Game mode on");
    assert!(super::game_mode_is_on());
    assert!(super::startup_check(), "a run that's gone left Game mode on");
    super::game_mode(false, true, false, None).expect("Game mode off");
    assert_eq!(active_guid(), plan_before, "Game mode put the plan back");
    super::clean_exit();
    assert!(!mark.exists(), "a normal close removes the mark");
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_game_mode_switches_and_comes_back() {
    let _put_back = PutBack::new();
    let plan_before = start_on_balanced();
    assert!(!super::game_mode_is_on());
    let fast = fast_plan_here();
    println!("fast plan from Balanced: {fast:?}");

    let on = super::game_mode(true, true, false, None).expect("game mode on");
    println!("on: {on:?}");
    assert!(on.on);
    if fast.is_some() {
        assert_ne!(active_guid(), BALANCED, "fast plan while playing");
    } else {
        assert_eq!(active_guid(), BALANCED, "no faster plan here, so Game mode leaves the plan alone");
    }
    assert!(super::game_mode_is_on(), "remembered as on, even after a restart");

    let again = super::game_mode(true, true, false, None).expect("game mode on twice");
    assert!(again.on);

    let off = super::game_mode(false, true, false, None).expect("game mode off");
    println!("off: {off:?}");
    assert!(!off.on);
    assert_eq!(off.restored, 0, "nothing was calmed");
    assert_eq!(active_guid(), BALANCED, "back to Balanced");
    assert!(!super::game_mode_is_on());

    let off_again = super::game_mode(false, true, false, None).expect("off when already off");
    assert!(!off_again.on);
    power::set_active(&plan(&plan_before)).unwrap();
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_restore_point_answers_clearly() {
    let _put_back = PutBack::new();
    let started = Instant::now();
    let result = super::restore_point();
    println!("restore point after {:?}: {result:?}", started.elapsed());
    // Windows Server (GitHub's runner) has no System Restore, so an error is
    // expected there. Either way it must come back with a plain sentence.
    match result {
        Ok(note) => assert!(!note.is_empty()),
        Err(e) => assert!(e.contains("restore point"), "error says what failed: {e}"),
    }
    assert!(started.elapsed() < Duration::from_secs(180), "doesn't hang");
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_presets_on_a_pc_without_nvidia_or_amd() {
    let _put_back = PutBack::new();
    let report = super::scan().expect("scan");
    println!("gpus: {:?}, presets: {:?}", report.pc.gpu, report.presets);
    for id in ["maxfps", "balanced", "quality"] {
        let r = super::apply_preset(id);
        println!("{id}: {r:?}");
        let r = r.expect("a preset never fails outright without a GPU driver");
        assert!(r.applied.iter().all(|a| !a.contains("NVIDIA") && !a.contains("AMD")), "no driver settings claimed");
    }
    assert!(super::apply_preset("turbo").is_err(), "unknown preset refused");
    let undo = super::undo_preset().expect("undo preset");
    println!("undo preset: {undo:?}");
    assert!(undo.left.is_empty(), "{:?}", undo.left);
}

struct Kill(Child);
impl Drop for Kill {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn ping(seconds: u32) -> (Kill, u32) {
    let child = Command::new("ping").args(["-n", &seconds.to_string(), "127.0.0.1"]).spawn().expect("start ping");
    let pid = child.id();
    std::thread::sleep(Duration::from_millis(500));
    (Kill(child), pid)
}

fn is_ping(name: &str) -> bool {
    name.eq_ignore_ascii_case("ping.exe")
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_calm_background_apps_and_put_them_back() {
    let _put_back = PutBack::new();
    assert!(!calm::is_on(), "nothing calmed before the test");
    let speed = sys::PROCESS_POWER_THROTTLING_EXECUTION_SPEED;
    let (child, pid) = ping(60);
    let started = calm::values(pid).expect("read ping's values");
    println!("as started: {started:?}");
    // Not normal priority to start with: left alone, nothing saved.
    if started.0 != sys::NORMAL_PRIORITY_CLASS {
        assert_eq!(calm::start_with(is_ping, None).unwrap().count, 0);
        assert!(calm::is_on(), "nothing calmed, but Game mode is marked on");
        assert_eq!(calm::values(pid), Some(started));
        assert_eq!(calm::stop().unwrap(), 0);
        assert!(!calm::is_on());
    }
    assert!(calm::make_normal(pid));
    let before = calm::values(pid).unwrap();
    println!("before: {before:?}");
    assert_eq!(before.0, sys::NORMAL_PRIORITY_CLASS);

    // The game is never calmed, by name.
    let skipped = calm::start_with(is_ping, Some("PING.EXE")).expect("calm with ping as the game");
    assert_eq!(skipped.count, 0);
    assert_eq!(calm::values(pid), Some(before), "the game is left alone");
    assert!(calm::is_on() && super::game_mode_is_on(), "with nothing to calm, Game mode still reads as on");
    assert_eq!(calm::stop().unwrap(), 0);

    // Calmed, saved first, and read back.
    let c = calm::start_with(is_ping, None).expect("calm ping");
    assert_eq!(c.count, 1);
    let saved = files::load_calm().expect("calm.json");
    assert_eq!(saved.processes.len(), 1);
    assert_eq!((saved.processes[0].pid, saved.processes[0].exe.as_str()), (pid, "ping.exe"));
    let during = calm::values(pid).unwrap();
    println!("calmed: {during:?}");
    assert_eq!(during.0, sys::BELOW_NORMAL_PRIORITY_CLASS);
    assert_eq!(during.1, sys::MEMORY_PRIORITY_VERY_LOW);
    if before.2.is_some() {
        let (c, s) = during.2.expect("efficiency masks readable");
        assert_ne!(c & s & speed, 0, "efficiency mode on");
    }
    assert!(calm::is_on() && super::game_mode_is_on(), "Game mode reads as on after a restart");
    assert!(calm::trim(pid), "the one-time memory trim works");

    // Turning it on again doesn't save the calmed values as the originals.
    assert_eq!(calm::start_with(is_ping, None).unwrap().count, 0);
    assert_eq!(files::load_calm().unwrap().processes.len(), 1);

    // Put back exactly.
    assert_eq!(calm::stop().expect("put back"), 1);
    assert_eq!(calm::values(pid), Some(before), "exactly as before");
    assert!(!calm::is_on(), "calm.json is gone");

    // A choice made by hand while calmed is kept.
    calm::start_with(is_ping, None).unwrap();
    assert!(calm::set_priority(pid, 0x80)); // HIGH_PRIORITY_CLASS
    assert_eq!(calm::stop().unwrap(), 1);
    let after = calm::values(pid).unwrap();
    assert_eq!(after.0, 0x80, "your priority stays");
    assert_eq!(after.1, before.1, "memory priority is back");
    assert!(calm::set_priority(pid, sys::NORMAL_PRIORITY_CLASS));

    // Undo all puts calmed apps back too.
    calm::start_with(is_ping, None).unwrap();
    let undo = super::undo().expect("undo all");
    println!("undo: {undo:?}");
    assert!(undo.left.is_empty(), "{:?}", undo.left);
    assert_eq!(calm::values(pid), Some(before));
    assert!(!calm::is_on());

    // An app that closed while calmed: nothing to put back, no error.
    calm::start_with(is_ping, None).unwrap();
    drop(child);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!(calm::stop().expect("closed app"), 0);
    assert!(!calm::is_on());

    // Its id taken by another program later: that one is never touched.
    let (_reuse, other) = ping(30);
    let fake = |pid: u32, started: u64, exe: &str| frameforge_core::calm::CalmedProcess {
        pid,
        started,
        exe: exe.into(),
        priority: sys::NORMAL_PRIORITY_CLASS,
        memory_priority: 5,
        throttle: Some((0, 0)),
    };
    assert_eq!(calm::out_of_reach(&fake(other, 1, "ping.exe")), Some(false), "a reused id reads as gone");
    // A stale entry for that id doesn't stop the new program being calmed.
    assert!(calm::make_normal(other));
    files::save_calm(&frameforge_core::calm::CalmState { processes: vec![fake(other, 1, "ping.exe")] }).unwrap();
    assert_eq!(calm::start_with(is_ping, None).unwrap().count, 1, "the stale entry is dropped, the new program calmed");
    let saved = files::load_calm().unwrap();
    assert_eq!(saved.processes.len(), 1);
    assert_ne!(saved.processes[0].started, 1, "only the real one is saved");
    assert_eq!(calm::stop().unwrap(), 1);
    assert!(!calm::is_on());

    // Running but out of reach (a protected Windows program here, like an
    // app run as administrator when TweakHawk isn't): kept for next time,
    // never dropped as if it had closed.
    let mut csrss = None;
    super::processes::each(|name, pid| {
        if name.eq_ignore_ascii_case("csrss.exe") {
            csrss = Some(pid);
        }
        csrss.is_some()
    });
    let csrss = csrss.expect("csrss.exe runs on every Windows");
    let started = calm::started_of(csrss).unwrap_or(1);
    let locked = fake(csrss, started, "csrss.exe");
    assert_eq!(calm::out_of_reach(&locked), Some(true), "csrss is running but can't be changed");
    files::save_calm(&frameforge_core::calm::CalmState { processes: vec![locked] }).unwrap();
    let e = calm::stop().expect_err("can't put it back");
    assert!(e.contains("csrss.exe") && e.contains("administrator"), "{e}");
    assert!(calm::is_on(), "kept in calm.json for another try");
    files::clear_calm().unwrap();
    assert!(!calm::is_on());

    // Through Game mode, with the power plan left alone.
    let plan_before = active_guid();
    let (_child, pid) = ping(30);
    assert!(calm::make_normal(pid));
    let on = super::game_mode(true, false, true, None).expect("game mode on");
    println!("game mode: {on:?}");
    assert_eq!(active_guid(), plan_before, "power plan switching was off");
    let off = super::game_mode(false, false, true, None).expect("game mode off");
    assert!(!off.on);
    assert_eq!(calm::values(pid).map(|v| v.0), Some(sys::NORMAL_PRIORITY_CLASS));
    assert!(!super::game_mode_is_on());
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_running_games_sees_a_started_program() {
    let _put_back = PutBack::new();
    let wanted = vec!["ping.exe".to_string(), "not-a-game.exe".to_string()];
    let child = Kill(Command::new("ping").args(["-n", "30", "127.0.0.1"]).spawn().expect("start ping"));
    std::thread::sleep(Duration::from_millis(500));
    let found = super::running_games(&wanted);
    println!("found: {found:?}");
    assert_eq!(found, vec!["ping.exe".to_string()]);
    drop(child);
    std::thread::sleep(Duration::from_millis(500));
    assert!(super::running_games(&wanted).is_empty(), "gone after it closes");
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_fps_test() {
    let _put_back = PutBack::new();
    let status = super::presentmon_status().expect("status");
    println!("presentmon: found {:?} in {}", status.found, status.folder);
    if status.found.is_none() {
        let e = super::fps_test("cs2.exe", 10).unwrap_err();
        assert!(e.contains("tools folder"), "{e}");
        return;
    }
    // A game that isn't running gets a plain answer.
    let e = super::fps_test("not-running-game.exe", 10).unwrap_err();
    assert!(e.contains("isn't running"), "{e}");
    // A spinning square in Edge presents frames like a game does.
    let edge = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
    let page = "data:text/html,<style>@keyframes s{to{transform:rotate(1turn)}}div{width:300px;height:300px;margin:80px;background:%23D83995;animation:s 1s linear infinite}</style><div></div>";
    let browser = Command::new(edge)
        .args(["--no-first-run", "--no-default-browser-check", "--user-data-dir=C:\\ff-edge", &format!("--app={page}")])
        .spawn()
        .map(Kill);
    std::thread::sleep(Duration::from_secs(5));
    let r = super::fps_test("msedge.exe", 10);
    println!("msedge.exe: {r:?}");
    drop(browser);
    let _ = Command::new("taskkill").args(["/IM", "msedge.exe", "/F"]).output();
    match r {
        Ok(run) => {
            save_json("fps-test.json", &run);
            let r = &run.result;
            assert!(r.frames >= 30 && r.avg_fps > 1.0, "real frames counted: {r:?}");
            assert!(r.low1_fps <= r.avg_fps, "1% low isn't above the average");
            assert!(r.median_ms > 0.0 && r.stutter_spikes <= r.frames);
            // Honest fps: Edge has no frame generation, so none can be seen.
            println!(
                "honest fps: shown {:?}, frame gen {:?}, rendered {:?}, input lag {:?}, pc latency {:?}, fast path {:?}",
                r.shown_fps, r.frame_gen, r.rendered_fps, r.input_lag_ms, r.pc_latency_ms, r.fast_path_share
            );
            assert_ne!(r.frame_gen.as_deref(), Some("seen"));
            assert!(r.shown_fps.is_none_or(|f| f > 0.0 && f <= r.avg_fps * 1.5));
            println!("diagnosis: {:?}\nthrottle: {:?}\nnotes: {:?}\ntags: {:?}", run.diagnosis, run.throttle, run.throttle_notes, run.tags);
            assert!(!run.diagnosis.title.is_empty());
            // The runner has no NVIDIA card, so no NVIDIA slowdown can be claimed.
            assert_eq!(run.throttle.nv_samples, 0);
            assert!(run.throttle_notes.iter().all(|n| !n.text.contains("NVIDIA")));
        }
        // No screen to draw on can happen on a test machine; say so in the log.
        Err(e) => println!("fps test couldn't record here: {e}"),
    }
}

#[test]
#[ignore = "reads the graphics card for a few seconds; run on CI with --ignored"]
fn live_fps_sampler_only_reads() {
    let _put_back = PutBack::new();
    let before = snapshot();
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let handle = {
        let stop = stop.clone();
        std::thread::spawn(move || super::fps_test::sample(&stop, "nogame.exe"))
    };
    std::thread::sleep(Duration::from_millis(3500));
    let started = Instant::now();
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    let (t, snaps) = handle.join().expect("sampler finished");
    println!("sampler: {t:?}, stopped in {:?}", started.elapsed());
    println!("snapshots: {snaps:?}");
    // Stutter autopsy snapshots: one a second, in order, with sane numbers.
    assert!((2..=4).contains(&snaps.len()), "about one a second: {}", snaps.len());
    assert!(snaps.windows(2).all(|w| w[1].at > w[0].at));
    for s in &snaps {
        if let Some(c) = &s.top_cpu {
            assert!(c.value >= 0.0 && c.value <= 100.5, "share of the whole CPU: {}", c.value);
            assert!(!c.name.contains('#') && !c.name.eq_ignore_ascii_case("_total") && !c.name.eq_ignore_ascii_case("idle"));
        }
        if let Some(d) = &s.top_disk {
            assert!(d.value >= 0.0, "{}", d.value);
        }
    }
    assert!(started.elapsed() < Duration::from_secs(2), "stops promptly");
    assert_eq!(t.nv_samples, 0, "no NVIDIA card on the runner");
    if let Some(u) = t.gpu_use_avg {
        assert!((0.0..=100.0).contains(&u), "{u}");
    }
    assert_eq!(snapshot(), before, "reading changed nothing");
}

#[test]
#[ignore = "runs PowerShell on the PresentMon file CI downloads; run on CI with --ignored"]
fn live_presentmon_signature_check() {
    let _put_back = PutBack::new();
    let dir = super::files::folder().expect("app data folder").join("tools");
    let names: Vec<String> = std::fs::read_dir(&dir)
        .map(|it| it.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    let Some(name) = frameforge_core::fps::pick_presentmon(&names) else {
        println!("no PresentMon here, so the signature check wasn't tried");
        return;
    };
    let exe = dir.join(&name);
    println!("{name} signature: {:?}", super::fps_test::signature(&exe));
    super::fps_test::check_signed(&exe).expect("Intel's own PresentMon passes");
    // A copy with one byte of the program changed must fail.
    let fake = dir.join("PresentMon-0.0.0-x64-changed.exe");
    let mut bytes = std::fs::read(&exe).expect("read PresentMon");
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0xFF;
    std::fs::write(&fake, bytes).expect("write the changed copy");
    let r = super::fps_test::check_signed(&fake);
    let _ = std::fs::remove_file(&fake);
    assert!(r.is_err(), "a changed file is refused");
    println!("{name}: signed by Intel; a changed copy is refused");
}

#[test]
#[ignore = "reads this machine's folders; run on CI with --ignored"]
fn live_windows_folders_come_from_windows() {
    let _put_back = PutBack::new();
    let sys32 = super::sys::system32();
    assert!(sys32.join("powercfg.exe").is_file(), "{}", sys32.display());
    assert!(sys32.join(r"WindowsPowerShell\v1.0\powershell.exe").is_file());
    assert!(super::sys::windows_folder().join("explorer.exe").is_file());
}

#[test]
#[ignore = "reads live counters; run on CI with --ignored"]
fn live_gpu_use_reads_like_task_manager() {
    let _put_back = PutBack::new();
    // The fps test may have opened the counters already; if not, the first
    // second has nothing to compare with.
    let _first = super::live::read();
    std::thread::sleep(Duration::from_millis(1500));
    let second = super::live::read();
    println!("gpu use: {:?}", second.gpu);
    if let Some(g) = second.gpu {
        assert!((0.0..=100.0).contains(&g), "{g}");
    }
    assert!(second.cpu >= 0.0 && second.ram_total_gb > 0.0);
}

#[test]
#[ignore = "reads live counters; run on CI with --ignored"]
fn live_gpu_heat_reads_or_says_none() {
    let _put_back = PutBack::new();
    // gpu_temp itself, not read(), so the GPU use test still gets the first read.
    let t = super::live::gpu_temp();
    println!("gpu heat: {t:?}");
    if let Some(c) = t {
        assert!((1.0..=150.0).contains(&c), "{c}");
    }
}

// --- CPU heat from a monitor app ---------------------------------------------
//
// No monitor app runs on GitHub's machine, so these put stand-in data where
// HWiNFO and LibreHardwareMonitor put theirs, check TweakHawk reads it, and
// take it away again.

#[link(name = "kernel32")]
extern "system" {
    // Same shapes as cpu_heat.rs declares, so Rust sees one function each.
    fn CreateFileMappingW(file: isize, security: *const c_void, protect: u32, high: u32, low: u32, name: *const u16) -> *mut c_void;
    fn MapViewOfFile(mapping: *mut c_void, access: u32, high: u32, low: u32, bytes: usize) -> *mut c_void;
    fn UnmapViewOfFile(view: *const c_void) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

#[test]
#[ignore = "makes a shared memory block named like HWiNFO's; run on CI with --ignored"]
fn live_cpu_heat_from_hwinfo_block() {
    let _put_back = PutBack::new();
    use frameforge_core::cpu_heat::sample_hwinfo_block;
    assert_eq!(super::cpu_heat::from_hwinfo(), None, "no HWiNFO open yet");

    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let block = sample_hwinfo_block(
        now,
        &["System: Test board", "CPU [#0]: Intel Core i5-12400F: DTS", "GPU [#0]: Test GPU"],
        &[(0, 1, "Motherboard", "\u{b0}C", 33.0), (2, 1, "GPU Temperature", "\u{b0}C", 55.0), (1, 1, "Core Max", "\u{b0}C", 70.0), (1, 1, "CPU Package", "\u{b0}C", 64.5)],
    );
    let name: Vec<u16> = super::cpu_heat::HWINFO_BLOCK.encode_utf16().chain(std::iter::once(0)).collect();
    // PAGE_READWRITE, backed by the page file (-1), sized to the block.
    let mapping = unsafe { CreateFileMappingW(-1, std::ptr::null(), 0x04, 0, block.len() as u32, name.as_ptr()) };
    assert!(!mapping.is_null(), "make the stand-in block: {}", std::io::Error::last_os_error());
    let view = unsafe { MapViewOfFile(mapping, 0x0002, 0, 0, block.len()) };
    assert!(!view.is_null(), "map the stand-in block");
    unsafe { std::ptr::copy_nonoverlapping(block.as_ptr(), view as *mut u8, block.len()) };

    let read = super::cpu_heat::from_hwinfo();
    // Home's path too (not live::read(), so the GPU use test still gets the first read).
    let home = super::cpu_heat::read();
    println!("cpu heat from the stand-in HWiNFO block: {read:?}, Home gets {home:?}");

    unsafe {
        UnmapViewOfFile(view);
        CloseHandle(mapping);
    }
    assert_eq!(read, Some(64.5), "CPU Package, not the GPU or board");
    assert_eq!(home, Some((64.5, frameforge_core::cpu_heat::Source::HwInfo)));
    assert_eq!(super::cpu_heat::from_hwinfo(), None, "gone once HWiNFO closes");
}

/// Windows' System32 folder, for running its tools in these tests.
fn test_system32() -> PathBuf {
    PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())).join("System32")
}

/// Removes the stand-in LibreHardwareMonitor list from WMI.
fn remove_lhm_namespace() {
    let ps = test_system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
    let _ = Command::new(ps)
        .env_remove("PSModulePath")
        .args(["-NoProfile", "-NonInteractive", "-Command", "Get-CimInstance -Namespace root -ClassName __Namespace -Filter \"Name='LibreHardwareMonitor'\" | Remove-CimInstance"])
        .output();
}

#[test]
#[ignore = "adds a WMI list named like LibreHardwareMonitor's; run on CI with --ignored"]
fn live_cpu_heat_from_librehardwaremonitor_wmi() {
    let _put_back = PutBack::new();
    use frameforge_core::cpu_heat::Source;
    remove_lhm_namespace();
    let ask = || std::thread::spawn(|| super::cpu_heat::from_wmi(Source::LibreHardwareMonitor)).join().unwrap();
    assert_eq!(ask(), None, "no LibreHardwareMonitor open yet");

    // The same shape LibreHardwareMonitor publishes: a Sensor class with
    // Name, SensorType, Parent and Value.
    let mof = r#"#pragma namespace("\\\\.\\root")
instance of __Namespace { Name = "LibreHardwareMonitor"; };
#pragma namespace("\\\\.\\root\\LibreHardwareMonitor")
class Sensor {
  [key] string Identifier;
  string Name;
  string SensorType;
  string Parent;
  real32 Value;
};
instance of Sensor { Identifier = "/amdcpu/0/temperature/2"; Name = "Core (Tctl/Tdie)"; SensorType = "Temperature"; Parent = "/amdcpu/0"; Value = 47.5; };
instance of Sensor { Identifier = "/amdcpu/0/temperature/3"; Name = "Core Max"; SensorType = "Temperature"; Parent = "/amdcpu/0"; Value = 52; };
instance of Sensor { Identifier = "/amdcpu/0/load/0"; Name = "CPU Total"; SensorType = "Load"; Parent = "/amdcpu/0"; Value = 12; };
instance of Sensor { Identifier = "/gpu-nvidia/0/temperature/0"; Name = "GPU Core"; SensorType = "Temperature"; Parent = "/gpu-nvidia/0"; Value = 61; };
"#;
    let file = std::env::temp_dir().join(format!("frameforge-lhm-{}.mof", std::process::id()));
    std::fs::write(&file, mof).unwrap();
    let out = Command::new(test_system32().join(r"wbem\mofcomp.exe")).arg(&file).output().expect("run mofcomp");
    let _ = std::fs::remove_file(&file);
    assert!(out.status.success(), "mofcomp: {}", String::from_utf8_lossy(&out.stdout));

    let read = ask();
    // Through Home's path too: the WMI thread asks right away.
    let _ = super::cpu_heat::read();
    std::thread::sleep(Duration::from_secs(3));
    let home = super::cpu_heat::read();
    println!("cpu heat from the stand-in LibreHardwareMonitor list: {read:?}, Home gets {home:?}");

    remove_lhm_namespace();
    assert_eq!(read, Some(47.5), "Tctl/Tdie, not the GPU or the load");
    assert_eq!(home, Some((47.5, Source::LibreHardwareMonitor)));
    assert_eq!(ask(), None, "gone once LibreHardwareMonitor closes");
}

/// The USB port finder only reads, so this just checks it runs and saves what
/// it saw. GitHub's machines are virtual, so they usually have no USB mouse.
#[test]
#[ignore = "reads the PC; run on CI with --ignored"]
fn live_usb_ports_read_this_pc() {
    let _put_back = PutBack::new();
    let nodes = super::usb::nodes();
    assert!(nodes.len() > 10, "Windows lists more than 10 devices, got {}", nodes.len());
    assert!(nodes.iter().all(|n| !n.id.is_empty()));
    let with_parent = nodes.iter().filter(|n| n.parent.is_some()).count();
    assert!(with_parent * 2 > nodes.len(), "most devices have a parent");
    let report = super::usb_ports().expect("the USB ports read");
    println!("USB: {} devices, {} controllers", report.devices.len(), report.controllers.len());
    for c in &report.controllers {
        println!("  {}: {} ({}), {} devices", c.label, c.name, c.maker, c.devices.len());
    }
    for d in &report.devices {
        println!("  {} -> {:?} {:?} {:?}Hz {:?}", d.name, d.verdict, d.speed, d.poll_hz, d.reasons);
    }
    // The hub power box is only read here, never changed.
    match super::wmi_reads::device_power_rows() {
        Ok(rows) => println!("Device power boxes Windows lists: {}", rows.len()),
        Err(e) => println!("Device power boxes: couldn't read ({e})"),
    }
    for h in &report.hub_power {
        println!("  hub {} holds {:?}: {:?}", h.name, h.holds, h.state);
        assert!(!h.source.is_empty(), "every hub says how it was checked");
    }
    save_json("usb-ports.json", &report);
}

/// The driver panel reads every setting without changing one. GitHub's
/// machines have no NVIDIA or AMD card, so there it says so instead.
#[test]
#[ignore = "reads the PC; run on CI with --ignored"]
fn live_driver_panel_reads_only() {
    let _put_back = PutBack::new();
    let before = super::files::load_gpu_backup().unwrap();
    let panel = super::driver_panel(false, false).expect("reading the panel never fails on a working PC");
    println!("Driver panel: {} ({} rows) {}", panel.app, panel.rows.len(), panel.problem);
    for r in &panel.rows {
        println!("  {}: {} (suggested {})", r.label, r.now_text, r.suggested);
    }
    assert!(!panel.rows.is_empty() || !panel.problem.is_empty(), "an empty panel says why");
    assert_eq!(super::files::load_gpu_backup().unwrap(), before, "reading saved nothing");
    save_json("driver-panel.json", &panel);
}

/// The Phase 1 hardware reads only read and never panic. GitHub's machines
/// are virtual (no graphics card, no EDID), so most come back empty there.
#[test]
#[ignore = "reads the PC; run on CI with --ignored"]
fn live_hardware_reads_only() {
    let _put_back = PutBack::new();
    let before = super::files::load_backup().ok();
    for s in super::dxgi::screens() {
        println!("DXGI: {} on {} ({} MB)", s.device, s.chip, s.vram >> 20);
    }
    let screens = super::display::read().expect("Windows lists a screen");
    for d in &screens {
        println!(
            "Screen {}: {} Hz now, {} Hz top, EDID top {:?}, range {:?}, VRR {:?}, on {} ({:?} bytes)",
            d.device, d.current_hz, d.max_hz, d.edid_max_hz, d.vrr_range, d.vrr_capable, d.adapter, d.adapter_vram
        );
        assert!(d.current_hz > 0, "a screen in use has a refresh rate");
    }
    println!("Device Guard: {:?}", super::wmi_reads::device_guard());
    println!("TPM: {:?}", super::wmi_reads::tpm(super::scan::is_admin()));
    println!("Windows: {:?}, newest update listed: {:?}", frameforge_core::winver::version_text(super::scan::windows_build(), super::registry::read_u32(frameforge_core::paths::WINDOWS_VERSION, "UBR")), frameforge_core::winver::newest_kb(&super::wmi_reads::hotfixes()));
    println!("CPU: {} (two-part X3D: {})", cpu_name_quick(), is_x3d());
    println!("Xbox Game Bar app installed: {:?}", super::scan::game_bar_installed());
    let gpus = super::wmi_reads::connect(None).and_then(|c| super::wmi_reads::gpus(&c)).unwrap_or_default();
    for g in &gpus {
        println!("PCIe for {}: {:?}", g.name, super::pcie::read(&g.name));
    }
    assert_eq!(super::pcie::read(""), None);
    assert_eq!(super::files::load_backup().ok(), before, "reading saved nothing");
}

/// "Start with Windows": on saves the old value first and reads it back,
/// off puts it back, and both Undo all and `fps-booster.ps1 -Undo` take it
/// off again. The scan never offers to turn TweakHawk's own line off.
#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_start_with_windows_on_off_and_undo() {
    let _put_back = PutBack::new();
    use frameforge_core::backup::registry_id;
    use frameforge_core::startup::{run_command, RUN_KEY, RUN_NAME};

    assert!(reg::read(RUN_KEY, RUN_NAME).is_none(), "the runner starts without TweakHawk in its Run list");
    let exe = std::env::current_exe().expect("own path").display().to_string();
    let id = registry_id(RUN_KEY, RUN_NAME);

    // On: in the backup first, then written and read back.
    let s = super::startup::set(true).expect("turns on");
    assert!(s.on && !s.other_copy && !s.off_in_task_manager, "{s:?}");
    assert_eq!(reg::read_text(RUN_KEY, RUN_NAME).as_deref(), Some(run_command(&exe).as_str()));
    assert!(files::load_backup().expect("backup").has(&id), "the old value (none) is saved");
    assert_eq!(super::startup::status().expect("status"), s, "status reads the same");
    // The scan reads the exact line. (That it never offers to turn it off is
    // tested in core, startup::tests: this test program isn't frameforge.exe.)
    let items = startup_items().expect("startup list");
    let line = items.iter().find(|i| i.name == RUN_NAME && !i.machine).expect("the scan sees the line");
    assert_eq!(line.command, run_command(&exe));

    // Off: put back from the backup, and the entry leaves the backup.
    let s = super::startup::set(false).expect("turns off");
    assert!(!s.on);
    assert!(reg::read(RUN_KEY, RUN_NAME).is_none(), "the line is gone");
    assert!(!files::load_backup().expect("backup").has(&id), "nothing left to undo");
    // Off again is fine.
    assert!(!super::startup::set(false).expect("off twice").on);

    // On, then Undo all.
    super::startup::set(true).expect("on again");
    let r = super::undo().expect("undo all");
    assert!(r.left.is_empty(), "{:?}", r.left);
    assert!(reg::read(RUN_KEY, RUN_NAME).is_none(), "Undo all took it off");

    // On, then the script's -Undo, which shares the backup file.
    super::startup::set(true).expect("on for the script");
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(r"..\..\fps-booster.ps1");
    let ps = sys::system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
    let out = Command::new(ps)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-Undo")
        .output()
        .expect("run fps-booster.ps1 -Undo");
    println!("{}", String::from_utf8_lossy(&out.stdout));
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    assert!(reg::read(RUN_KEY, RUN_NAME).is_none(), "fps-booster.ps1 -Undo took it off");
}

/// Phase A: the scan's On, Off and Couldn't verify answers match what
/// Windows itself reports, and a missing value is never read as Off.
#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_scan_states_match_windows() {
    let _put_back = PutBack::new();
    use frameforge_core::model::SettingState;
    let find = |r: &frameforge_core::model::ScanReport, area: &str| r.checks.iter().find(|c| c.area == area).cloned();
    let game_mode_before = reg::read(GAMEBAR, "AutoGameModeEnabled");

    // Mouse: the scan follows Windows' live answer.
    let live = apply_now::mouse_accel().expect("Windows answers SPI_GETMOUSE");
    let scan = super::scan().expect("scan");
    let mouse = find(&scan, "Mouse").expect("mouse row");
    println!("mouse live {live:?}: {:?} ({:?})", mouse.state, mouse.source);
    let want = if live[2] != 0 { SettingState::On } else { SettingState::Off };
    assert_eq!(mouse.state, Some(want));
    assert!(mouse.source.as_deref().unwrap_or("").contains("live"));

    // Game Mode with no value: Windows' default (on), never Off.
    reg::delete(GAMEBAR, "AutoGameModeEnabled").expect("clear Game Mode's value");
    let scan = super::scan().expect("scan");
    let gm = find(&scan, "Game Mode").expect("game mode row");
    println!("game mode not set: {:?} {:?} ({:?})", gm.status, gm.state, gm.source);
    assert_ne!(gm.state, Some(SettingState::Off), "a missing value is not Off");
    assert!(!scan.fixes.iter().any(|f| f.id == "gamemode"), "no fix for a setting that's on");

    // Game Mode set off: Off, with the fix offered.
    reg::restore(GAMEBAR, "AutoGameModeEnabled", &RegData::Dword(0)).expect("seed Game Mode off");
    let scan = super::scan().expect("scan");
    assert_eq!(find(&scan, "Game Mode").and_then(|c| c.state), Some(SettingState::Off));
    assert!(scan.fixes.iter().any(|f| f.id == "gamemode"));

    // Every row says how it was checked, and a row that couldn't be
    // verified costs nothing.
    for c in &scan.checks {
        assert!(c.source.as_deref().is_some_and(|s| !s.is_empty()), "{} has no source", c.area);
        if c.status == Status::Unknown {
            assert_eq!(c.penalty, 0, "{}", c.area);
        }
    }
    save_json("scan-states.json", &scan);

    // Put Game Mode back as it was.
    match game_mode_before {
        Some(v) => reg::restore(GAMEBAR, "AutoGameModeEnabled", &v).expect("put Game Mode back"),
        None => reg::delete(GAMEBAR, "AutoGameModeEnabled").expect("put Game Mode back"),
    }
    assert!(!files::backup_path().unwrap().exists(), "the scan never writes a backup");
}

/// Runs `fps-booster.ps1 -ScanOnly` with Windows PowerShell and returns what it printed.
fn run_script_scan(extra: &[&str]) -> String {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(r"..\..\fps-booster.ps1");
    let ps = sys::system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
    let out = Command::new(ps)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-ScanOnly")
        .args(extra)
        .output()
        .expect("run fps-booster.ps1 -ScanOnly");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    println!("{text}");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    text
}

/// The report line for one check, and the "how:" line under it.
fn script_row<'a>(text: &'a str, area: &str) -> (&'a str, Option<&'a str>) {
    let lines: Vec<&str> = text.lines().collect();
    let i = lines
        .iter()
        .position(|l| l.contains("] ") && l.split("] ").nth(1).is_some_and(|r| r.starts_with(area) && r[area.len()..].starts_with(' ')))
        .unwrap_or_else(|| panic!("no {area} row"));
    let how = lines[i + 1..].iter().take(2).find(|l| l.trim_start().starts_with("how: ")).map(|l| l.trim());
    (lines[i], how)
}

fn script_score(text: &str) -> u32 {
    let line = text.lines().find(|l| l.contains("FPS SCORE")).expect("score line");
    let n = line.split("]  ").nth(1).and_then(|r| r.split('/').next()).expect("score number");
    n.trim().parse().expect("a number")
}

/// The script's scan says On, Off or Couldn't verify the same way the app
/// does, notes how it checked, and -Ignore leaves a row out of the score.
#[test]
#[ignore = "changes Game Mode, then puts it back; run on CI with --ignored --test-threads=1"]
fn live_script_scan_states_and_ignore() {
    let _put_back = PutBack::new();
    let game_mode_before = reg::read(GAMEBAR, "AutoGameModeEnabled");
    let backup_before = files::backup_path().unwrap().exists();

    // Not set: Windows' default, on. Never Off, and no fix.
    reg::delete(GAMEBAR, "AutoGameModeEnabled").expect("clear Game Mode's value");
    let text = run_script_scan(&[]);
    let (row, how) = script_row(&text, "Game Mode");
    assert!(row.contains("[ OK ]") && row.trim_end().ends_with("On"), "{row}");
    assert_eq!(how, Some("how: Windows default, on (not set)"));

    // Set off: Off, read from the setting.
    reg::restore(GAMEBAR, "AutoGameModeEnabled", &RegData::Dword(0)).expect("seed Game Mode off");
    let text = run_script_scan(&[]);
    let (row, how) = script_row(&text, "Game Mode");
    assert!(row.contains("[FIX!]") && row.trim_end().ends_with("Off"), "{row}");
    assert_eq!(how, Some("how: Read from Windows' settings"));

    // GPU scheduling: On, Off or Couldn't verify, matching the value.
    let (row, how) = script_row(&text, "GPU scheduling");
    match reg::read_u32(GRAPHICS, "HwSchMode") {
        Some(2) => assert!(row.contains("[ OK ]"), "{row}"),
        Some(1) => assert!(row.contains("[WARN]"), "{row}"),
        None => {
            assert!(row.contains("[ ?? ]") && row.contains("Couldn't verify"), "{row}");
            assert_eq!(how, Some("how: Not set"));
        }
        Some(n) => assert!(row.contains(&format!("unexpected value ({n})")), "{row}"),
    }

    // Ignore: the row moves under Ignored, out of the score. (Scores aren't
    // compared between runs: Background CPU is measured fresh each time.)
    let text = run_script_scan(&["-Ignore", "game mode"]);
    assert!(text.contains("Ignored (1, not in the score)"), "the ignored list is shown");
    assert!(script_score(&text) > 0);
    let ignored_at = text.find("Ignored (1").unwrap();
    let row_at = text.find(script_row(&text, "Game Mode").0).unwrap();
    assert!(row_at > ignored_at, "Game Mode is listed under Ignored");

    // A name the script doesn't know gets a warning, not silence.
    let text = run_script_scan(&["-Ignore", "Game Mood"]);
    assert!(text.contains("no check is called 'Game Mood'"), "unknown names are reported");
    assert!(!text.contains("Ignored ("), "nothing was ignored");
    assert!(script_row(&text, "Game Mode").0.contains("[FIX!]"), "Game Mode still counts");

    // Put Game Mode back as it was. A scan never writes a backup.
    match game_mode_before {
        Some(v) => reg::restore(GAMEBAR, "AutoGameModeEnabled", &v).expect("put Game Mode back"),
        None => reg::delete(GAMEBAR, "AutoGameModeEnabled").expect("put Game Mode back"),
    }
    assert_eq!(files::backup_path().unwrap().exists(), backup_before, "-ScanOnly never writes a backup");
}

#[test]
#[ignore = "changes Game Mode and transparency, then puts them back; run on CI with --ignored --test-threads=1"]
fn live_revert_only_the_changes_between_tests() {
    let _put_back = PutBack::new();
    use frameforge_core::paths::{GAMEBAR, PERSONALIZE};
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let gm_before = reg::read(GAMEBAR, "AutoGameModeEnabled");
    let tr_before = reg::read(PERSONALIZE, "EnableTransparency");
    // Both off, so both fixes are offered.
    reg::restore(GAMEBAR, "AutoGameModeEnabled", &RegData::Dword(0)).expect("seed Game Mode off");
    reg::restore(PERSONALIZE, "EnableTransparency", &RegData::Dword(1)).expect("seed transparency on");
    let ids: Vec<String> = ["gamemode", "transparency"].iter().map(|s| s.to_string()).collect();
    let report = super::apply(&ids, &[], &[], None, None).expect("apply runs");
    assert!(report.problems.is_empty(), "{:?}", report.problems);
    assert_eq!(reg::read_u32(GAMEBAR, "AutoGameModeEnabled"), Some(1));
    assert_eq!(reg::read_u32(PERSONALIZE, "EnableTransparency"), Some(0));

    // "Revert in 1 click" for the transparency fix only.
    let r = super::revert_changes(&["transparency".to_string()], false).expect("revert runs");
    println!("revert: {r:?}");
    assert!(r.left.is_empty(), "{:?}", r.left);
    assert_eq!(r.restored, 1);
    assert_eq!(reg::read_u32(PERSONALIZE, "EnableTransparency"), Some(1), "transparency is back");
    assert_eq!(reg::read_u32(GAMEBAR, "AutoGameModeEnabled"), Some(1), "Game Mode stays fixed");
    let left = frameforge_core::runs::applied_fixes(&files::load_backup().expect("backup still there"));
    assert_eq!(left, ["gamemode"], "only Game Mode's original is still saved");

    // A fix that isn't applied: nothing to undo, nothing changed.
    let none = super::revert_changes(&["vfx".to_string()], false).expect("revert runs");
    assert!(none.nothing_to_undo);

    let undo = super::undo().expect("undo runs");
    assert!(undo.left.is_empty(), "{:?}", undo.left);
    assert_eq!(reg::read_u32(GAMEBAR, "AutoGameModeEnabled"), Some(0), "Undo all still puts Game Mode back");
    assert!(!files::backup_path().unwrap().exists(), "backup retired after a full Undo");
    for (name, path, v) in [("AutoGameModeEnabled", GAMEBAR, gm_before), ("EnableTransparency", PERSONALIZE, tr_before)] {
        match v {
            Some(v) => reg::restore(path, name, &v).expect("put the runner's value back"),
            None => reg::delete(path, name).expect("remove the seeded value"),
        }
    }
}

#[test]
#[ignore = "changes Game Mode, then puts it back; run on CI with --ignored --test-threads=1"]
fn live_drift_guard_finds_a_setting_that_went_back() {
    let _put_back = PutBack::new();
    use frameforge_core::paths::GAMEBAR;
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let gm_before = reg::read(GAMEBAR, "AutoGameModeEnabled");
    reg::restore(GAMEBAR, "AutoGameModeEnabled", &RegData::Dword(1)).expect("seed Game Mode on");

    // Save the known-good copy: only reads Windows, only writes our own file.
    let info = super::save_known_good().expect("save runs");
    assert!(info.checks > 10, "{info:?}");
    assert!(!files::backup_path().unwrap().exists(), "saving the copy changes nothing in Windows");
    let first = super::scan().expect("scan runs");
    assert_eq!(first.known_good.as_ref().map(|k| k.saved_at), Some(info.saved_at));
    assert!(
        !first.drift.as_ref().is_some_and(|d| d.fixes.iter().any(|f| f == "gamemode")),
        "nothing went back yet: {:?}",
        first.drift
    );

    // Something (like Windows Update) turns Game Mode off again.
    reg::restore(GAMEBAR, "AutoGameModeEnabled", &RegData::Dword(0)).expect("turn Game Mode off");
    let drifted = super::scan().expect("scan runs");
    let d = drifted.drift.expect("the banner shows");
    println!("drift: {d:?}");
    assert!(d.fixes.iter().any(|f| f == "gamemode"), "{d:?}");
    assert!(d.items.iter().any(|i| i.area == "Game Mode"), "{d:?}");
    assert_eq!(reg::read_u32(GAMEBAR, "AutoGameModeEnabled"), Some(0), "the scan only read");

    // "Restore my setup" uses the normal fix: backup first, then read-back.
    let applied = super::apply(&["gamemode".to_string()], &[], &[], None, None).expect("apply runs");
    assert!(applied.problems.is_empty(), "{:?}", applied.problems);
    assert_eq!(reg::read_u32(GAMEBAR, "AutoGameModeEnabled"), Some(1));
    assert!(files::backup_path().unwrap().exists(), "the original was saved first");
    let after = super::scan().expect("scan runs");
    assert!(!after.drift.as_ref().is_some_and(|d| d.fixes.iter().any(|f| f == "gamemode")), "{:?}", after.drift);

    // Undo still works, and forgetting the copy removes the banner.
    let undo = super::undo().expect("undo runs");
    assert!(undo.left.is_empty(), "{:?}", undo.left);
    super::forget_known_good().expect("forget runs");
    assert_eq!(files::load_known_good(), None);
    assert_eq!(super::scan().expect("scan runs").known_good, None);
    match gm_before {
        Some(v) => reg::restore(GAMEBAR, "AutoGameModeEnabled", &v).expect("put the runner's value back"),
        None => reg::delete(GAMEBAR, "AutoGameModeEnabled").expect("remove the seeded value"),
    }
}

#[test]
#[ignore = "reads this PC; run on CI with --ignored"]
fn live_own_usage_reads_this_process() {
    let _put_back = PutBack::new();
    let first = super::own_usage().expect("reads its own process");
    println!("first: {first:?}");
    assert!(first.processes >= 1);
    assert!(first.ram_mb > 0 && first.ram_mb < 4096, "{first:?}");
    // Some work, so the second reading has CPU time to compare.
    let mut x = 0u64;
    for i in 0..30_000_000u64 {
        x = x.wrapping_add(i * i);
    }
    std::hint::black_box(x);
    std::thread::sleep(Duration::from_millis(200));
    let second = super::own_usage().expect("reads again");
    println!("second: {second:?}");
    let cpu = second.cpu.expect("a second reading has a CPU number");
    assert!((0.0..=100.0).contains(&cpu), "{second:?}");
    assert!(frameforge_core::footprint::tooltip(Some(&second)).starts_with("TweakHawk: "));
}

// --- Dec 1: everything added since Nov 26 ------------------------------------
//
// These run the fixes added after the last Windows build on Nov 26, then
// Undo, on GitHub's throwaway Windows machine. Undo must put every value
// back exactly; anything else that looks wrong is printed as a FINDING and
// fails the test at the end, after the machine is cleaned up, so one run
// shows every problem at once.

const TASK_FOLDER: &str = r"\TweakHawkLiveTest\";
const TASK_NAME: &str = "NightlyHelper";

/// Every value the fixes added since Nov 26 may write.
fn new_watched() -> Vec<(&'static str, &'static str)> {
    use frameforge_core::paths as p;
    let mut v = vec![
        (p::SESSION_POWER, "HiberbootEnabled"),
        (p::DO_CONFIG, "DODownloadMode"),
        (p::DO_SETTINGS, "DownloadMode"),
        (p::COPILOT_POLICY_USER, "TurnOffWindowsCopilot"),
        (p::WINDOWS_AI_POLICY_USER, "DisableAIDataAnalysis"),
    ];
    v.extend(frameforge_core::preview::hotkey_places());
    v
}

fn new_snapshot() -> Vec<Option<RegData>> {
    new_watched().iter().map(|(p, n)| reg::read(p, n)).collect()
}

fn schtasks(args: &[&str]) -> bool {
    Command::new(sys::system32().join("schtasks.exe")).args(args).status().map(|s| s.success()).unwrap_or(false)
}

fn test_task_state() -> Option<String> {
    let tasks = super::sched::read().ok()?;
    tasks.iter().find(|t| t.path.eq_ignore_ascii_case(TASK_FOLDER) && t.name == TASK_NAME).map(|t| t.state.clone())
}

fn plan_guids() -> Vec<String> {
    let mut v: Vec<String> = power::read().map(|r| r.plans.iter().map(|p| p.guid.to_lowercase()).collect()).unwrap_or_default();
    v.sort();
    v
}

/// The scan row each new fix's title belongs to.
fn area_for(title: &str) -> &str {
    match title {
        "USB selective suspend" => "USB power saving",
        "Delivery Optimization sharing" => "Delivery Optimization",
        "Older Copilot sidebar" => "Copilot",
        "Recall snapshots" => "Recall",
        other => other,
    }
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_new_fixes_since_nov26_apply_then_undo() {
    let _put_back = PutBack::new();
    use frameforge_core::paths as p;
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let mut findings: Vec<String> = Vec::new();
    println!("windows build {}, admin {}", windows_build(), is_admin());

    // Seed this machine so each fix has something real to change. Each
    // seeded value is put back at the end, whatever happens.
    let runner = new_snapshot();
    let seeds: Vec<(&str, &str, RegData)> = vec![
        (p::DO_CONFIG, "DODownloadMode", RegData::Dword(1)),
        // Dec 5: Settings' own copy, in the Network Service account (HKU\S-1-5-20).
        (p::DO_SETTINGS, "DownloadMode", RegData::Dword(1)),
        (p::SESSION_POWER, "HiberbootEnabled", RegData::Dword(1)),
    ];
    for (path, name, data) in &seeds {
        if let Err(e) = reg::restore(path, name, data) {
            println!("couldn't seed {path}\\{name}: {e}");
        }
    }
    // Sticky Keys with its shortcut on and the feature off: Windows' default.
    let sticky_runner = reg::read(p::ACCESS_STICKY, "Flags");
    let _ = reg::restore(p::ACCESS_STICKY, "Flags", &RegData::Str("510".into()));
    // Another company's scheduled task, so the task fix has one to offer.
    let made_task = schtasks(&[
        "/Create", "/F", "/TN", &format!("{TASK_FOLDER}{TASK_NAME}"),
        "/TR", r#""C:\Program Files\TweakHawkLiveTest\helper.exe""#, "/SC", "DAILY", "/ST", "03:00",
    ]);
    println!("test task made: {made_task}, state {:?}", test_task_state());
    let task_id = format!("{TASK_FOLDER}{TASK_NAME}");
    let read_started = Instant::now();
    let listed = super::sched::read();
    println!("task list read in {:?}: {:?}", read_started.elapsed(), listed.as_ref().map(|t| t.len()));
    let offered = listed
        .as_ref()
        .map(|t| frameforge_core::tasks::task_offer(t).iter().any(|x| frameforge_core::tasks::task_id(x) == task_id))
        .unwrap_or(false);
    if let Err(e) = &listed {
        findings.push(format!("Task Scheduler's list couldn't be read: {e}"));
    } else if made_task && !offered {
        findings.push("the scheduled task fix doesn't offer a plain third-party task".into());
    }

    // What everything looks like before the fixes.
    let before = new_snapshot();
    let plans_before = plan_guids();
    let active_before = active_guid();
    let usb_before = power::read_ac(&active_before, p::USB_SUBGROUP, p::USB_SELECTIVE_SUSPEND);
    let wifi_before = power::read_ac(&active_before, p::WIFI_SUBGROUP, p::WIFI_POWER_SAVING);
    let hib_before = hibernation_now();
    let task_before = test_task_state();
    println!("before: hibernation {hib_before:?}, usb {usb_before:?}, wifi {wifi_before:?}, task {task_before:?}, plans {plans_before:?}");

    // The scan: every new setting row says On, Off or Unknown and how it checked.
    let scan_before = super::scan().expect("scan before");
    save_json("scan-before-new-fixes.json", &scan_before);
    let setting_rows = ["Accessibility shortcuts", "Copilot", "Delivery Optimization", "Fast Startup", "Hibernation", "Recall", "USB power saving", "Wi-Fi power saving"];
    for c in scan_before.checks.iter().filter(|c| setting_rows.contains(&c.area.as_str())) {
        println!("  before: {} {:?} {:?} {} | how: {:?}", c.area, c.status, c.state, c.detail, c.source);
        if c.state.is_none() || c.source.is_none() {
            findings.push(format!("{} has no On/Off/Unknown state or no How we checked", c.area));
        }
    }
    for area in ["Uptime", "Scheduled updaters"] {
        match scan_before.checks.iter().find(|c| c.area == area) {
            Some(c) => println!("  before: {} {:?} {}", c.area, c.status, c.detail),
            None => println!("  before: no {area} row"),
        }
    }
    if let Some(c) = scan_before.checks.iter().find(|c| c.area == "Scheduled updaters" && c.status == Status::Unknown) {
        findings.push(format!("the scan couldn't read Task Scheduler: {}", c.detail));
    }

    let ids: Vec<String> = [
        "usb-suspend", "wifi-power", "fast-startup", "hibernate-off", "ultimate-plan", "delivery-opt",
        "access-hotkeys", "copilot-off", "recall-off", "sched-tasks", "windows-temp", "shader-cache", "launcher-cache",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let tasks = if offered { vec![task_id.clone()] } else { vec![] };
    let report = super::apply(&ids, &[], &tasks, None, shader_cache_bytes()).expect("apply runs");
    save_json("apply-new-fixes.json", &report);
    println!("applied: {:?}\nunchanged: {:?}\nproblems: {:?}\nnotes: {:?}", report.applied, report.unchanged, report.problems, report.notes);

    // Each change that says applied is really there, read back from Windows.
    let applied = |t: &str| report.applied.iter().any(|a| a == t);
    if applied("USB selective suspend") && power::read_ac(&active_guid(), p::USB_SUBGROUP, p::USB_SELECTIVE_SUSPEND) != Some(0) {
        findings.push("USB selective suspend says applied but isn't 0".into());
    }
    if applied("Wi-Fi power saving") && power::read_ac(&active_guid(), p::WIFI_SUBGROUP, p::WIFI_POWER_SAVING) != Some(0) {
        findings.push("Wi-Fi power saving says applied but isn't 0".into());
    }
    if applied("Fast Startup") && reg::read_u32(p::SESSION_POWER, "HiberbootEnabled") != Some(0) {
        findings.push("Fast Startup says applied but HiberbootEnabled isn't 0".into());
    }
    if reg::read_error(p::DO_SETTINGS, "DownloadMode").is_some() {
        findings.push(format!("Settings' Delivery Optimization copy under HKU couldn't be read as admin: {:?}", reg::read_error(p::DO_SETTINGS, "DownloadMode")));
    }
    if applied("Delivery Optimization sharing") && reg::read_u32(p::DO_SETTINGS, "DownloadMode") != Some(0) {
        findings.push("Delivery Optimization says applied but Settings' DownloadMode (HKU S-1-5-20) isn't 0".into());
    }
    if applied("Delivery Optimization sharing") && reg::read_u32(p::DO_CONFIG, "DODownloadMode") != Some(0) {
        findings.push("Delivery Optimization says applied but DODownloadMode isn't 0".into());
    }
    if applied("Older Copilot sidebar") && reg::read_u32(p::COPILOT_POLICY_USER, "TurnOffWindowsCopilot") != Some(1) {
        findings.push("Copilot says applied but the policy isn't 1".into());
    }
    if applied("Accessibility shortcuts") && reg::read_text(p::ACCESS_STICKY, "Flags").as_deref() == Some("510") {
        findings.push("Accessibility shortcuts says applied but Sticky Keys still has its shortcut on".into());
    }
    if applied("Scheduled tasks") && !test_task_state().is_some_and(|s| s.eq_ignore_ascii_case("disabled")) {
        findings.push(format!("Scheduled tasks says applied but the test task is {:?}", test_task_state()));
    }
    if offered && !applied("Scheduled tasks") {
        findings.push("the offered test task wasn't turned off".into());
    }
    if applied("Hibernation") && hibernation_now() != Some(false) {
        findings.push("Hibernation says applied but Windows still shows it on".into());
    }

    // A clean-up that deleted nothing says so, and isn't counted as applied.
    for n in report.notes.iter().filter(|n| n.starts_with("Deleted 0 ")) {
        findings.push(format!("a clean-up deleted nothing but was reported as a delete: {n}"));
    }

    // The scan sees each applied fix.
    let after = super::scan().expect("scan after");
    save_json("scan-after-new-fixes.json", &after);
    for t in &report.applied {
        let area = area_for(t);
        if let Some(c) = after.checks.iter().find(|c| c.area == area) {
            println!("  after: {} {:?} {:?} {}", c.area, c.status, c.state, c.detail);
            if !(c.status == Status::Good || c.status == Status::Info) {
                findings.push(format!("{t} was applied but the scan still shows {:?}: {}", c.status, c.detail));
            }
        }
    }

    // History lists the changes.
    let rows = super::history::rows();
    println!("history rows: {}", rows.len());
    for r in rows.iter().take(20) {
        println!("  history: {:?} {} {} -> {} ({:?}, put back: {})", r.kind, r.name, r.before, r.after, r.status, r.can_put_back);
    }
    if !report.applied.is_empty() && rows.is_empty() {
        findings.push("History is empty after fixes were applied".into());
    }

    // The recovery kit is written next to the live backup.
    match super::recovery::export() {
        Ok(r) => {
            println!("recovery kit: {} kept, {} skipped, in {}", r.kept, r.skipped, r.folder);
            let dir = sys::known_folder(&sys::FOLDERID_DOCUMENTS).map(|d| d.join(frameforge_core::recovery::FOLDER));
            for f in ["backup.json", "fps-booster.ps1", "Undo-TweakHawk.cmd", "READ ME.txt"] {
                if !dir.as_ref().is_some_and(|d| d.join(f).exists()) {
                    findings.push(format!("the recovery kit has no {f}"));
                }
            }
            if let Some(d) = dir {
                let _ = std::fs::remove_dir_all(d);
            }
        }
        Err(e) => findings.push(format!("the recovery kit couldn't be written: {e}")),
    }

    // Undo puts everything back.
    let undo = super::undo().expect("undo runs");
    println!("undo: {undo:?}");
    if !undo.left.is_empty() {
        findings.push(format!("Undo left {:?}", undo.left));
    }
    let after_undo = new_snapshot();
    for (((path, name), was), now) in new_watched().iter().zip(&before).zip(&after_undo) {
        if was != now {
            findings.push(format!("Undo didn't put back {path}\\{name}: was {was:?}, now {now:?}"));
        }
    }
    if active_guid() != active_before {
        findings.push(format!("Undo didn't put the power plan back: {} not {active_before}", active_guid()));
    }
    if plan_guids() != plans_before {
        findings.push(format!("the power plan list changed: {:?} not {plans_before:?}", plan_guids()));
    }
    if power::read_ac(&active_before, p::USB_SUBGROUP, p::USB_SELECTIVE_SUSPEND) != usb_before {
        findings.push("Undo didn't put USB selective suspend back".into());
    }
    if power::read_ac(&active_before, p::WIFI_SUBGROUP, p::WIFI_POWER_SAVING) != wifi_before {
        findings.push("Undo didn't put Wi-Fi power saving back".into());
    }
    if hibernation_now() != hib_before {
        findings.push(format!("hibernation is {:?} after Undo, was {hib_before:?}", hibernation_now()));
    }
    if test_task_state() != task_before {
        findings.push(format!("the test task is {:?} after Undo, was {task_before:?}", test_task_state()));
    }
    if files::backup_path().unwrap().exists() {
        findings.push("the backup is still there after a full Undo".into());
        // So the next test doesn't start from this one's leftovers.
        let _ = std::fs::remove_file(files::backup_path().unwrap());
    }

    // Clean up: the test task, the seeds, Sticky Keys.
    if made_task {
        let _ = schtasks(&["/Delete", "/F", "/TN", &task_id]);
    }
    for ((path, name), was) in new_watched().iter().zip(&runner) {
        let _ = match was {
            Some(v) => reg::restore(path, name, v),
            None => reg::delete(path, name),
        };
    }
    let _ = match &sticky_runner {
        Some(v) => reg::restore(p::ACCESS_STICKY, "Flags", v),
        None => reg::delete(p::ACCESS_STICKY, "Flags"),
    };

    for f in &findings {
        println!("FINDING: {f}");
    }
    save_json("new-fixes-findings.json", &findings);
    assert!(findings.is_empty(), "{} finding(s), listed above as FINDING", findings.len());
}

/// Hibernation off and the Ultimate Performance copy, run below the
/// desktop-only gate (GitHub's machine isn't a desktop): Undo turns
/// hibernation back on and removes the added plan, read back from Windows.
#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_hibernation_and_plan_copy_undo() {
    let _put_back = PutBack::new();
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let mut findings: Vec<String> = Vec::new();

    // Hibernation, only where this machine can hibernate.
    let hib = hibernation_now();
    println!("hibernation now: {hib:?}");
    if hib == Some(false) && power::set_hibernate(true).is_ok() {
        println!("turned hibernation on for the test: {:?}", hibernation_now());
    }
    let hib_runner = hib;
    if hibernation_now() == Some(true) {
        {
            let _lock = files::lock_backup().expect("lock");
            let mut b = files::backup_or_empty();
            assert!(b.record_hibernate());
            files::save_backup(&mut b).expect("save");
        }
        power::set_hibernate(false).expect("hibernation off");
        if hibernation_now() != Some(false) {
            findings.push(format!("hibernation off didn't read back: {:?}", hibernation_now()));
        }
        let u = super::undo().expect("undo");
        println!("undo: {u:?}");
        if hibernation_now() != Some(true) {
            findings.push(format!("Undo didn't turn hibernation back on: {:?}", hibernation_now()));
        }
    } else {
        println!("SKIPPED: this machine can't hibernate, so hibernation off needs a real PC");
    }
    if hib_runner == Some(false) {
        let _ = power::set_hibernate(false);
    }

    // The Ultimate Performance copy.
    let plans_before = plan_guids();
    let active_before = active_guid();
    match power::duplicate_ultimate() {
        Ok(copy) => {
            println!("added {} {}", copy.name, copy.guid);
            {
                let _lock = files::lock_backup().expect("lock");
                let mut b = files::backup_or_empty();
                assert!(b.record_plan_copy(&copy.guid, &active_before, "the plan before"));
                files::save_backup(&mut b).expect("save");
            }
            power::set_active(&copy).expect("use the copy");
            assert_eq!(active_guid().to_lowercase(), copy.guid.to_lowercase());
            let u = super::undo().expect("undo");
            println!("undo: {u:?}");
            if !u.left.is_empty() {
                findings.push(format!("Undo left {:?}", u.left));
            }
            if active_guid().to_lowercase() != active_before.to_lowercase() {
                findings.push("Undo didn't switch back to the plan before".into());
            }
            if plan_guids() != plans_before {
                findings.push("Undo didn't remove the added Ultimate Performance plan".into());
            }
        }
        Err(e) => println!("SKIPPED: Windows wouldn't add an Ultimate Performance copy here: {e}"),
    }
    if files::backup_path().unwrap().exists() {
        findings.push("the backup is still there after a full Undo".into());
        // So the next test doesn't start from this one's leftovers.
        let _ = std::fs::remove_file(files::backup_path().unwrap());
    }
    for f in &findings {
        println!("FINDING: {f}");
    }
    assert!(findings.is_empty(), "{} finding(s), listed above as FINDING", findings.len());
}

/// The script's -Undo puts back fixes the app made since Nov 26, from the
/// same backup file: the Accessibility shortcuts and the Copilot policy.
#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_script_undo_puts_back_new_fixes() {
    let _put_back = PutBack::new();
    use frameforge_core::paths as p;
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let sticky_runner = reg::read(p::ACCESS_STICKY, "Flags");
    let _ = reg::restore(p::ACCESS_STICKY, "Flags", &RegData::Str("510".into()));
    // Dec 5: Delivery Optimization with Settings' copy in HKU\S-1-5-20, so
    // the script's Undo has to write there too.
    let runner = new_snapshot();
    let _ = reg::restore(p::DO_CONFIG, "DODownloadMode", &RegData::Dword(1));
    let _ = reg::restore(p::DO_SETTINGS, "DownloadMode", &RegData::Dword(1));
    let before = new_snapshot();
    let report = super::apply(&["access-hotkeys".to_string(), "copilot-off".to_string(), "delivery-opt".to_string()], &[], &[], None, None).expect("apply");
    println!("applied: {:?} unchanged: {:?} problems: {:?}", report.applied, report.unchanged, report.problems);
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(r"..\..\fps-booster.ps1");
    let ps = sys::system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
    let out = Command::new(ps)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&script)
        .arg("-Undo")
        .output()
        .expect("run fps-booster.ps1 -Undo");
    println!("{}", String::from_utf8_lossy(&out.stdout));
    let ok = out.status.success();
    let back = new_snapshot();
    let _ = match &sticky_runner {
        Some(v) => reg::restore(p::ACCESS_STICKY, "Flags", v),
        None => reg::delete(p::ACCESS_STICKY, "Flags"),
    };
    let _ = super::undo();
    for ((path, name), was) in new_watched().iter().zip(&runner) {
        if path.contains("DeliveryOptimization") {
            let _ = match was {
                Some(v) => reg::restore(path, name, v),
                None => reg::delete(path, name),
            };
        }
    }
    assert!(ok, "{}", String::from_utf8_lossy(&out.stderr));
    assert!(report.applied.iter().any(|a| a == "Delivery Optimization sharing"), "delivery-opt applied: {:?}", report.problems);
    assert_eq!(back, before, "fps-booster.ps1 -Undo put every value back");
}

/// Dec 5: a recovery kit copy made before Undo all is used up. The kit's
/// script refuses it, so it can't put old values over a setting you changed
/// since. Before, it put the old value back.
#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_old_kit_copy_is_used_up_after_undo_all() {
    let _put_back = PutBack::new();
    use frameforge_core::paths as p;
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let runner = reg::read(p::GAMEDVR, "AppCaptureEnabled");
    let _ = reg::restore(p::GAMEDVR, "AppCaptureEnabled", &RegData::Dword(1));
    let report = super::apply(&["dvr".to_string()], &[], &[], None, None).expect("apply");
    println!("applied: {:?} problems: {:?}", report.applied, report.problems);
    assert_eq!(reg::read_u32(p::GAMEDVR, "AppCaptureEnabled"), Some(0), "the fix turned capture off");
    let kit = super::recovery::export();
    let dir = sys::known_folder(&sys::FOLDERID_DOCUMENTS).expect("Documents").join(frameforge_core::recovery::FOLDER);
    let undo = super::undo().expect("undo runs");
    let undone = files::folder().unwrap().join(frameforge_core::recovery::UNDONE_FILE);
    let undone_written = undone.exists();
    // After Undo all, you turn capture off yourself.
    let _ = reg::restore(p::GAMEDVR, "AppCaptureEnabled", &RegData::Dword(0));
    let ps = sys::system32().join(r"WindowsPowerShell\v1.0\powershell.exe");
    let out = Command::new(ps)
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(dir.join("fps-booster.ps1"))
        .arg("-Undo")
        .arg("-BackupPath")
        .arg(dir.join("backup.json"))
        .output();
    let text = out.as_ref().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    println!("{text}");
    let now = reg::read_u32(p::GAMEDVR, "AppCaptureEnabled");
    // Clean up before checking, so a failure leaves the runner as it was.
    let _ = match &runner {
        Some(v) => reg::restore(p::GAMEDVR, "AppCaptureEnabled", v),
        None => reg::delete(p::GAMEDVR, "AppCaptureEnabled"),
    };
    let _ = std::fs::remove_dir_all(&dir);
    if files::backup_path().unwrap().exists() {
        let _ = super::undo();
    }
    assert!(kit.is_ok(), "kit: {kit:?}");
    assert!(undo.left.is_empty(), "undo left {:?}", undo.left);
    assert!(undone_written, "Undo all notes when it put everything back");
    assert!(text.contains("already put back by Undo all"), "the script refuses the used-up copy");
    assert_eq!(now, Some(0), "your own later change is kept");
}

/// The RAM bloat fixes (Dec 10): the Store background list, the browser
/// policies and "Restart apps". Each is applied, read back, and Undo puts
/// every value back exactly, the list included. The radar only reads.
#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_ram_bloat_fixes_apply_then_undo() {
    let _put_back = PutBack::new();
    use frameforge_core::{bloat, paths as p};
    assert!(!files::backup_path().unwrap().exists(), "start with no backup");
    let mut findings: Vec<String> = Vec::new();
    let mut watched: Vec<(&str, &str)> = bloat::store_places().to_vec();
    watched.extend(bloat::browser_places());
    watched.push((p::WINLOGON_USER, "RestartApps"));
    let snap = |w: &[(&str, &str)]| -> Vec<Option<RegData>> { w.iter().map(|(path, name)| reg::read(path, name)).collect() };
    let runner = snap(&watched);
    // Seed "Restart apps" on, so its fix has something to change.
    let _ = reg::restore(p::WINLOGON_USER, "RestartApps", &RegData::Dword(1));
    let before = snap(&watched);

    let packages = super::packages::installed();
    let running = super::packages::running();
    println!("store packages: {:?}, running package processes: {:?}", packages.as_ref().map(|v| v.len()), running.as_ref().map(|v| v.len()));
    if packages.is_none() {
        findings.push("the Store app list couldn't be read".into());
    }
    println!("edge {:?}, chrome {:?}", super::packages::has_app_path("msedge.exe"), super::packages::has_app_path("chrome.exe"));

    let scan_before = super::scan().expect("scan before");
    save_json("scan-before-ram-bloat.json", &scan_before);
    for c in scan_before.checks.iter().filter(|c| ["Preinstalled apps", "Store apps in background", "Browsers in background", "Restart apps", "Xbox mode"].contains(&c.area.as_str())) {
        println!("  before: {} {:?} {:?} {} | how: {:?}", c.area, c.status, c.state, c.detail, c.source);
        if c.area != "Preinstalled apps" && (c.state.is_none() || c.source.is_none()) {
            findings.push(format!("{} has no On/Off/Unknown state or no How we checked", c.area));
        }
    }
    for b in &scan_before.noise.bloat {
        println!("  radar: {} running {} ram {:?}", b.name, b.running, b.ram_mb);
        if bloat::is_never(&b.id) {
            findings.push(format!("the radar listed a protected package: {}", b.id));
        }
    }

    let ids: Vec<String> = ["store-bg-deny", "browser-bg", "restart-apps"].iter().map(|s| s.to_string()).collect();
    let report = super::apply(&ids, &[], &[], None, None).expect("apply runs");
    save_json("apply-ram-bloat.json", &report);
    println!("applied: {:?}\nunchanged: {:?}\nproblems: {:?}\nnotes: {:?}", report.applied, report.unchanged, report.problems, report.notes);
    let applied = |t: &str| report.applied.iter().any(|a| a == t);
    if !applied("Reopen apps after sign-in") || reg::read_u32(p::WINLOGON_USER, "RestartApps") != Some(0) {
        findings.push("Restart apps wasn't turned off".into());
    }
    if applied("Browsers in the background") && reg::read_u32(p::EDGE_POLICY, bloat::STARTUP_BOOST).is_none() && super::packages::has_app_path("msedge.exe") == Some(true) {
        findings.push("Edge startup boost says applied but isn't set".into());
    }
    if applied("Store apps in the background") {
        let list = bloat::deny_entries(reg::read(p::APP_PRIVACY, bloat::DENY_VALUE).as_ref()).unwrap_or_default();
        println!("blocked list now: {list:?}");
        if list.iter().any(|e| e.split_once('_').is_some_and(|(n, _)| bloat::is_never(n))) {
            findings.push("the blocked list holds a protected package".into());
        }
    } else if windows_build() >= frameforge_core::state::WIN11 && is_admin() && !report.unchanged.iter().any(|u| u == "Store apps in the background") {
        println!("store fix not applied: {:?}", report.problems);
    }

    let undo = super::undo().expect("undo runs");
    println!("undo: {undo:?}");
    if !undo.left.is_empty() {
        findings.push(format!("Undo left {:?}", undo.left));
    }
    for (((path, name), was), now) in watched.iter().zip(&before).zip(&snap(&watched)) {
        if was != now {
            findings.push(format!("Undo didn't put back {path}\\{name}: was {was:?}, now {now:?}"));
        }
    }
    if files::backup_path().unwrap().exists() {
        findings.push("the backup is still there after a full Undo".into());
        let _ = std::fs::remove_file(files::backup_path().unwrap());
    }
    for ((path, name), was) in watched.iter().zip(&runner) {
        let _ = match was {
            Some(v) => reg::restore(path, name, v),
            None => reg::delete(path, name),
        };
    }
    for f in &findings {
        println!("FINDING: {f}");
    }
    save_json("ram-bloat-findings.json", &findings);
    assert!(findings.is_empty(), "{} finding(s), listed above as FINDING", findings.len());
}
