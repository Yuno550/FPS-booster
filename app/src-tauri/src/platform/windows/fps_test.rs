//! The real fps test, using Intel's free PresentMon tool (MIT license).
//! FrameForge doesn't download it: the person gets it from Intel's GitHub page
//! and puts it in FrameForge's tools folder. We run it for a set time on the
//! game they name, then read the CSV it writes.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use frameforge_core::fps::{self, FpsResult};
use frameforge_core::profiles::normalize_exe;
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
        Err("This PresentMon file isn't signed by Intel, so FrameForge won't start it. Get PresentMon from Intel's GitHub page and put it in the tools folder again.".into())
    }
}

/// What Windows says about the file's signature: the status, then the signer.
pub(super) fn signature(exe: &Path) -> Result<String, String> {
    // The path goes in through a variable, so no file name can change the command.
    const CHECK: &str = "$s = Get-AuthenticodeSignature -LiteralPath $env:FRAMEFORGE_CHECK; \
        $s.Status.ToString(); $s.SignerCertificate.Subject";
    let out = Command::new(super::restore::powershell())
        .args(["-NoProfile", "-NonInteractive", "-Command", CHECK])
        .env("FRAMEFORGE_CHECK", exe)
        // PowerShell 7 points this at its own modules, which Windows
        // PowerShell can't load, and then the check prints nothing.
        .env_remove("PSModulePath")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Windows PowerShell didn't start to check PresentMon: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    if text.trim().is_empty() {
        return Err(format!(
            "Windows didn't say whether PresentMon is signed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(text)
}

pub fn run(game: &str, seconds: u32) -> Result<FpsResult, String> {
    let game = normalize_exe(game).ok_or("Type the game's program name, like cs2.exe.")?;
    let seconds = seconds.clamp(10, 300);
    let (dir, exe) = find()?;
    let exe = exe.ok_or("PresentMon isn't in FrameForge's tools folder yet. Use Open tools folder, then put PresentMon's .exe file there.")?;
    if !super::processes::running().iter().any(|r| r.eq_ignore_ascii_case(&game)) {
        return Err(format!("{game} isn't running. Start the game, get into a match or level, then run the test."));
    }
    check_signed(&exe)?;
    // A new name each time, so nothing can be waiting at that path already.
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let csv = dir.join(format!("fps-test-{}-{stamp}.csv", std::process::id()));
    let secs = seconds.to_string();
    let mut child = Command::new(&exe)
        .args([
            "--process_name", &game,
            "--output_file",
        ])
        .arg(&csv)
        .args([
            "--timed", &secs,
            "--terminate_after_timed",
            "--stop_existing_session",
            "--session_name", "FrameForge",
            "--no_console_stats",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("PresentMon didn't start: {e}"))?;
    // PresentMon stops itself after `seconds`; give it extra time to start and write.
    let deadline = Instant::now() + Duration::from_secs(seconds as u64 + 30);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(250)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("PresentMon didn't finish in time, so the test was stopped.".into());
            }
        }
    };
    let text = std::fs::read_to_string(&csv).map_err(|_| {
        if status.success() {
            "PresentMon didn't save any frames. Keep the game in front while the test runs.".to_string()
        } else {
            "PresentMon couldn't record. Run FrameForge as administrator, or add your account to the Performance Log Users group.".to_string()
        }
    })?;
    let _ = std::fs::remove_file(&csv);
    fps::parse_presentmon(&text, &game)
}
