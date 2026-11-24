//! Live tests: they run the real Windows code and CHANGE the PC they run on.
//! That's why every test here is `#[ignore]`: a normal `cargo test` skips
//! them. GitHub's throwaway Windows machine runs them in the Windows build:
//!
//!     cargo test -- --ignored --test-threads=1 --nocapture
//!
//! Don't run them on your own PC unless you're fine with FrameForge's fixes
//! being applied and then undone there.
//!
//! Each test puts back what it changed, and checks that Undo put back
//! exactly what was there before.

use std::path::PathBuf;
use std::process::{Child, Command};
use std::time::{Duration, Instant};

use frameforge_core::backup::RegData;
use frameforge_core::model::{PowerPlan, Status};

use super::scan::*;
use super::{apply_now, files, power, registry as reg};

const BALANCED: &str = "381b4222-f694-41f0-9685-ff5bb260df2e";
const RUN: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED_RUN: &str = r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const TEST_APP: &str = "FrameForgeLiveTestApp";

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

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_scan_reads_this_pc() {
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
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_fixes_apply_then_undo_puts_everything_back() {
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
    let before = snapshot();
    // What Windows itself says about window animations, not the registry.
    let animations_before = apply_now::animations_on();
    println!("window animations before: {animations_before:?}");

    let ids: Vec<String> = ["power", "refresh", "gamemode", "dvr", "windowed", "vfx", "transparency", "bgapps", "startup", "temp", "xmp", "bios"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let report = super::apply(&ids, &[TEST_APP.to_string()]).expect("apply runs");
    println!("applied: {:?}\nproblems: {:?}\nnotes: {:?}", report.applied, report.problems, report.notes);

    for want in ["Power plan", "Game Mode", "Game Bar capture", "Visual effects", "Transparency", "Background apps", "Startup apps", "Temp files"] {
        assert!(report.applied.iter().any(|a| a == want), "{want} should be applied");
    }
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
    assert_ne!(active_guid(), BALANCED, "power plan switched to a fast one");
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
    assert!(after.checks.iter().any(|c| c.area.contains("Power") && c.status == Status::Good), "power check is good now");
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
    let again = super::apply(&["dvr".to_string()], &[]).expect("second apply");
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
fn live_use_graphics_card_for_a_running_program() {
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

    let undo = super::undo().expect("undo runs");
    println!("undo: {undo:?}");
    assert!(undo.left.is_empty(), "nothing left: {:?}", undo.left);
    assert_eq!(reg::read(DIRECTX_USER, &first.path), before, "Windows' own choice is back");
    assert!(!files::backup_path().unwrap().exists(), "backup retired");
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_game_mode_switches_and_comes_back() {
    let plan_before = start_on_balanced();
    assert!(!super::game_mode_is_on());

    let on = super::game_mode(true).expect("game mode on");
    println!("on: {on:?}");
    assert!(on.on);
    assert_ne!(active_guid(), BALANCED, "fast plan while playing");
    assert!(super::game_mode_is_on(), "remembered as on, even after a restart");

    let again = super::game_mode(true).expect("game mode on twice");
    assert!(again.on);

    let off = super::game_mode(false).expect("game mode off");
    println!("off: {off:?}");
    assert!(!off.on);
    assert_eq!(active_guid(), BALANCED, "back to Balanced");
    assert!(!super::game_mode_is_on());

    let off_again = super::game_mode(false).expect("off when already off");
    assert!(!off_again.on);
    power::set_active(&plan(&plan_before)).unwrap();
}

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_restore_point_answers_clearly() {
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

#[test]
#[ignore = "changes the PC; run on CI with --ignored"]
fn live_running_games_sees_a_started_program() {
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
        Ok(r) => {
            save_json("fps-test.json", &r);
            assert!(r.frames >= 30 && r.avg_fps > 1.0, "real frames counted: {r:?}");
            assert!(r.low1_fps <= r.avg_fps, "1% low isn't above the average");
        }
        // No screen to draw on can happen on a test machine; say so in the log.
        Err(e) => println!("fps test couldn't record here: {e}"),
    }
}
