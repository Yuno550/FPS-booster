//! The real fps test, using Intel's free PresentMon tool (MIT license).
//! FrameForge doesn't download it: the person gets it from Intel's GitHub page
//! and puts it in FrameForge's tools folder. We run it for a set time on the
//! game they name, then read the CSV it writes.

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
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
/// put a DLL next to it for PresentMon to load. When FrameForge runs as
/// administrator the run folder goes in Windows' own Temp folder with only
/// SYSTEM and Administrators allowed to write, so nothing that isn't
/// administrator can change the checked copy or add files beside it. When
/// FrameForge isn't administrator, PresentMon runs with the same rights as
/// everything else you run, so a plain new folder is used: there is no
/// higher right to protect, and the folder still holds nothing but PresentMon.
struct RunFolder(PathBuf);

impl RunFolder {
    fn new() -> Result<RunFolder, String> {
        // A new name each time, so nothing can be waiting at that path already.
        // Making the folder fails if the name is taken.
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        let name = format!("FrameForge-PresentMon-{}-{stamp}", std::process::id());
        if super::scan::is_admin() {
            let path = super::sys::windows_folder().join("Temp").join(name);
            make_admins_only_folder(&path)?;
            Ok(RunFolder(path))
        } else {
            let parent = super::files::folder()?.join("runs");
            std::fs::create_dir_all(&parent).map_err(|e| format!("Couldn't make a folder for PresentMon: {e}"))?;
            let path = parent.join(name);
            std::fs::create_dir(&path).map_err(|e| format!("Couldn't make a folder for PresentMon: {e}"))?;
            Ok(RunFolder(path))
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

pub fn run(game: &str, seconds: u32) -> Result<FpsResult, String> {
    let game = normalize_exe(game).ok_or("Type the game's program name, like cs2.exe.")?;
    let seconds = seconds.clamp(10, 300);
    let (_, exe) = find()?;
    let exe = exe.ok_or("PresentMon isn't in FrameForge's tools folder yet. Use Open tools folder, then put PresentMon's .exe file there.")?;
    if !super::processes::running().iter().any(|r| r.eq_ignore_ascii_case(&game)) {
        return Err(format!("{game} isn't running. Start the game, get into a match or level, then run the test."));
    }
    // Copy first, then check and run the copy, so the file that was checked
    // is the file that runs (see RunFolder).
    let run_dir = RunFolder::new()?;
    let copy = run_dir.0.join("PresentMon.exe");
    let bytes = std::fs::read(&exe).map_err(|e| format!("Couldn't read PresentMon from the tools folder: {e}"))?;
    std::fs::write(&copy, bytes).map_err(|e| format!("Couldn't copy PresentMon to run it: {e}"))?;
    check_signed(&copy)?;
    let csv = run_dir.0.join("frames.csv");
    let secs = seconds.to_string();
    // Only Windows' own folders on the DLL path, so a DLL left in a folder
    // on your PATH can't be picked up. Started inside the run folder, so
    // FrameForge's own current folder isn't searched either.
    let dll_path = format!("{};{}", super::sys::system32().display(), super::sys::windows_folder().display());
    let mut child = Command::new(&copy)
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
        .current_dir(&run_dir.0)
        .env("PATH", &dll_path)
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
    // The run folder, with the copy and the CSV, is deleted when `run_dir` drops.
    fps::parse_presentmon(&text, &game)
}
