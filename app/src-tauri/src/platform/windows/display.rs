//! Screens and their refresh rates, the same list Settings > System >
//! Display > Advanced display shows.

use frameforge_core::edid;
use frameforge_core::gpu::{top_refresh_rate, DisplayMode};
use frameforge_core::model::DisplayReading;

use super::sys::*;
use super::{dxgi, registry as reg};

/// Asks for the monitor's device path instead of its plain id.
const EDD_GET_DEVICE_INTERFACE_NAME: u32 = 0x1;

/// The screen's own EDID, from the copy Windows keeps in the registry.
fn edid_of(adapter_device: &[u16]) -> Option<edid::Edid> {
    let mut monitor = DisplayDevice::new();
    // Safe: fills `monitor` with the first monitor on this output.
    if unsafe { EnumDisplayDevicesW(adapter_device.as_ptr(), 0, &mut monitor, EDD_GET_DEVICE_INTERFACE_NAME) } == 0 {
        return None;
    }
    let key = edid::registry_key(&from_wide(&monitor.device_id))?;
    edid::parse(&reg::read_bytes(&key, "EDID")?)
}

fn mode_of(d: &DevMode) -> DisplayMode {
    DisplayMode {
        width: d.pels_width,
        height: d.pels_height,
        bits: d.bits_per_pel,
        hz: d.display_frequency,
        interlaced: d.display_flags & DM_INTERLACED != 0,
    }
}

/// The mode a screen uses right now.
fn current(device: &[u16]) -> Option<DevMode> {
    let mut d = DevMode::new();
    let ok = unsafe { EnumDisplaySettingsW(device.as_ptr(), ENUM_CURRENT_SETTINGS, &mut d) };
    (ok != 0).then_some(d)
}

/// Every mode Windows offers for this screen (only ones the monitor says it can show).
fn modes(device: &[u16]) -> Vec<DisplayMode> {
    let mut out = Vec::new();
    for i in 0.. {
        let mut d = DevMode::new();
        if unsafe { EnumDisplaySettingsW(device.as_ptr(), i, &mut d) } == 0 {
            break;
        }
        out.push(mode_of(&d));
        if i > 4000 {
            break; // no real screen has this many; stop rather than loop forever
        }
    }
    out
}

/// Every screen that's switched on, main screen marked.
pub fn read() -> Result<Vec<DisplayReading>, String> {
    let chips = dxgi::screens();
    let mut list = Vec::new();
    for i in 0..16 {
        let mut dev = DisplayDevice::new();
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), i, &mut dev, 0) } == 0 {
            break;
        }
        let on = dev.state_flags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP != 0;
        let mirror = dev.state_flags & DISPLAY_DEVICE_MIRRORING_DRIVER != 0;
        if !on || mirror {
            continue;
        }
        let device = from_wide(&dev.device_name);
        let device_w = wide(&device);
        let Some(now) = current(&device_w) else { continue };
        let now = mode_of(&now);
        // The monitor's own name is one level down.
        let mut monitor = DisplayDevice::new();
        let name = if unsafe { EnumDisplayDevicesW(device_w.as_ptr(), 0, &mut monitor, 0) } != 0 {
            from_wide(&monitor.device_string)
        } else {
            from_wide(&dev.device_string)
        };
        // At this level DeviceString is the graphics chip, like "NVIDIA GeForce RTX 3060".
        let mut adapter = from_wide(&dev.device_string);
        let chip = chips.iter().find(|c| c.device.eq_ignore_ascii_case(&device));
        if let Some(c) = chip.filter(|c| !c.chip.trim().is_empty()) {
            // DXGI names the chip the screen is really wired to.
            adapter = c.chip.clone();
        }
        let edid = edid_of(&device_w);
        list.push(DisplayReading {
            name,
            current_hz: now.hz,
            max_hz: top_refresh_rate(&modes(&device_w), &now),
            primary: dev.state_flags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0,
            adapter,
            adapter_vram: chip.map(|c| c.vram),
            edid_max_hz: edid.as_ref().and_then(|e| e.top_rate_at(now.width, now.height)),
            vrr_range: edid.as_ref().and_then(|e| e.vrr_range),
            vrr_capable: edid.as_ref().and_then(|e| e.vrr),
            device,
        });
    }
    if list.is_empty() {
        Err("Windows didn't list any screens".into())
    } else {
        Ok(list)
    }
}

/// The refresh rate a screen runs at now.
pub fn current_hz(device: &str) -> Option<u32> {
    current(&wide(device)).map(|d| d.display_frequency)
}

/// Changes only the refresh rate, keeping size and colors. Asks Windows to
/// test it first, and saves it so it stays after a restart.
pub fn set_refresh(device: &str, hz: u32) -> Result<(), String> {
    set_refresh_mode(device, hz, false)
}

/// For Undo: writes the rate even when the screen already runs at it. A
/// change that waited for a restart is saved in Windows' settings but not
/// running yet, and writing the running rate again cancels it.
pub fn set_refresh_always(device: &str, hz: u32) -> Result<(), String> {
    set_refresh_mode(device, hz, true)
}

fn set_refresh_mode(device: &str, hz: u32, always: bool) -> Result<(), String> {
    let device_w = wide(device);
    let mut mode = current(&device_w).ok_or("Windows didn't say how the screen is set up")?;
    if mode.display_frequency == hz && !always {
        return Ok(());
    }
    mode.display_frequency = hz;
    mode.fields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_BITSPERPEL | DM_DISPLAYFREQUENCY;
    let null = std::ptr::null_mut();
    let test = unsafe { ChangeDisplaySettingsExW(device_w.as_ptr(), &mut mode, null, CDS_TEST, null) };
    if test != DISP_CHANGE_SUCCESSFUL {
        return Err(format!("Windows says your screen can't run at {hz} Hz"));
    }
    match unsafe { ChangeDisplaySettingsExW(device_w.as_ptr(), &mut mode, null, CDS_UPDATEREGISTRY, null) } {
        // Ask the screen again, so "done" means it really runs at that rate now.
        DISP_CHANGE_SUCCESSFUL => match current_hz(device) {
            Some(now) if now == hz => Ok(()),
            Some(now) => Err(format!("Windows said yes, but the screen still runs at {now} Hz")),
            None => Err("Windows didn't say what the screen runs at now".into()),
        },
        DISP_CHANGE_RESTART => Err("Windows needs a restart to change the refresh rate".into()),
        code => Err(format!("Windows didn't change the refresh rate (code {code})")),
    }
}
