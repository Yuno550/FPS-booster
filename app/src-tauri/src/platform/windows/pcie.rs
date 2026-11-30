//! The main graphics card's PCIe link (lanes and generation) and its
//! biggest memory window, which shows whether Resizable BAR is on.
//!
//! Only reads Windows' device tree: nothing is changed, no driver is used,
//! and the BIOS is never touched. What the numbers mean is decided in
//! `frameforge_core::hw`.

use std::ffi::c_void;

use frameforge_core::hw::{GpuBusReading, PcieLink};

use super::registry;
use super::devnode::{all_present_ids, id_of, locate, parent, property_u32, registry_text, DevInst, DevPropKey, Guid, CR_SUCCESS};

/// The PCI device properties' group (DEVPKEY_PciDevice_*).
const PCI_DEVICE: Guid = Guid {
    a: 0x3ab2_2e31,
    b: 0x8264,
    c: 0x4b4e,
    d: [0x9a, 0xf5, 0xa8, 0xd2, 0xd8, 0xe3, 0x3e, 0x62],
};
const CURRENT_LINK_SPEED: u32 = 9;
const CURRENT_LINK_WIDTH: u32 = 10;
const MAX_LINK_SPEED: u32 = 11;
const MAX_LINK_WIDTH: u32 = 12;
/// DEVPKEY_PciDevice_InterruptSupport: 1 line-based, 2 MSI, 4 MSI-X.
const INTERRUPT_SUPPORT: u32 = 14;

const CM_DRP_DEVICEDESC: u32 = 0x01;
const CM_DRP_CLASS: u32 = 0x08;
const CM_DRP_FRIENDLYNAME: u32 = 0x0D;
/// The resources Windows gave the device, not the ones it asked for.
const ALLOC_LOG_CONF: u32 = 0x2;
const RES_TYPE_MEM: u32 = 1;
/// Memory windows above 4 GB.
const RES_TYPE_MEM_LARGE: u32 = 7;

#[link(name = "cfgmgr32")]
extern "system" {
    fn CM_Get_First_Log_Conf(conf: *mut usize, inst: DevInst, flags: u32) -> u32;
    fn CM_Get_Next_Res_Des(next: *mut usize, current: usize, kind: u32, found_kind: *mut u32, flags: u32) -> u32;
    fn CM_Get_Res_Des_Data_Size(size: *mut u32, res: usize, flags: u32) -> u32;
    fn CM_Get_Res_Des_Data(res: usize, buffer: *mut c_void, len: u32, flags: u32) -> u32;
    fn CM_Free_Res_Des_Handle(res: usize) -> u32;
    fn CM_Free_Log_Conf_Handle(conf: usize) -> u32;
}

fn key(pid: u32) -> DevPropKey {
    DevPropKey { fmtid: PCI_DEVICE, pid }
}

/// "10DE" from "PCI\VEN_10DE&DEV_2504&...".
fn vendor(id: &str) -> Option<String> {
    if !is_pci(id) {
        return None;
    }
    let i = id.to_ascii_uppercase().find("VEN_")?;
    id.get(i + 4..i + 8).map(|v| v.to_ascii_uppercase())
}

fn is_pci(id: &str) -> bool {
    id.get(..4).is_some_and(|p| p.eq_ignore_ascii_case(r"PCI\"))
}

fn link_of(inst: DevInst) -> PcieLink {
    PcieLink {
        width: property_u32(inst, &key(CURRENT_LINK_WIDTH)),
        max_width: property_u32(inst, &key(MAX_LINK_WIDTH)),
        generation: property_u32(inst, &key(CURRENT_LINK_SPEED)),
        max_generation: property_u32(inst, &key(MAX_LINK_SPEED)),
    }
}

/// AMD and Intel Arc cards have a small PCIe switch on the card itself, so
/// the chip's own link is an internal one. The link to the slot belongs to
/// the switch's upstream port. Walk up through the card's own bridges (same
/// maker), and stop before the slot's root port, which sits right under the
/// PC's root bus (an ACPI device, not a PCI one).
fn slot_side(card: DevInst, card_vendor: &str) -> DevInst {
    let mut best = card;
    let mut cur = card;
    for _ in 0..4 {
        let Some(up) = parent(cur) else { break };
        let Some(up_id) = id_of(up) else { break };
        let above_is_pci = parent(up).and_then(id_of).is_some_and(|id| is_pci(&id));
        if !is_pci(&up_id) || vendor(&up_id).as_deref() != Some(card_vendor) || !above_is_pci {
            break;
        }
        best = up;
        cur = up;
    }
    best
}

/// The biggest memory window Windows gave the card, in bytes.
fn largest_window(inst: DevInst) -> Option<u64> {
    let mut conf = 0usize;
    // Safe: writes a handle into `conf`, freed below.
    if unsafe { CM_Get_First_Log_Conf(&mut conf, inst, ALLOC_LOG_CONF) } != CR_SUCCESS {
        return None;
    }
    let mut biggest: Option<u64> = None;
    for kind in [RES_TYPE_MEM, RES_TYPE_MEM_LARGE] {
        let mut current = conf;
        let mut owned: Option<usize> = None;
        for _ in 0..64 {
            let mut next = 0usize;
            let mut found = 0u32;
            // Safe: walks the list one entry at a time into `next`.
            if unsafe { CM_Get_Next_Res_Des(&mut next, current, kind, &mut found, 0) } != CR_SUCCESS {
                break;
            }
            if let Some(h) = owned.take() {
                // Safe: a handle we got from CM_Get_Next_Res_Des.
                unsafe { CM_Free_Res_Des_Handle(h) };
            }
            owned = Some(next);
            current = next;
            if let Some(size) = window_size(next) {
                biggest = Some(biggest.map_or(size, |b| b.max(size)));
            }
        }
        if let Some(h) = owned {
            // Safe: the last handle from CM_Get_Next_Res_Des.
            unsafe { CM_Free_Res_Des_Handle(h) };
        }
    }
    // Safe: the handle from CM_Get_First_Log_Conf.
    unsafe { CM_Free_Log_Conf_Handle(conf) };
    biggest
}

/// One memory entry's size. Both kinds start the same way: count and type
/// (4 bytes each), then the first and last address (8 bytes each).
fn window_size(res: usize) -> Option<u64> {
    let mut size = 0u32;
    // Safe: writes the entry's size into `size`.
    if unsafe { CM_Get_Res_Des_Data_Size(&mut size, res, 0) } != CR_SUCCESS || !(24..=4096).contains(&size) {
        return None;
    }
    let mut buf = vec![0u8; size as usize];
    // Safe: `buf` is `size` bytes, as Windows said.
    if unsafe { CM_Get_Res_Des_Data(res, buf.as_mut_ptr().cast(), size, 0) } != CR_SUCCESS {
        return None;
    }
    let base = u64::from_le_bytes(buf[8..16].try_into().ok()?);
    let end = u64::from_le_bytes(buf[16..24].try_into().ok()?);
    (end > base).then(|| end - base + 1)
}

/// The card's Interrupt Management key under its device instance. None for
/// an id that could climb out of the Enum key.
fn msi_key(card_id: &str) -> Option<String> {
    let ok = !card_id.is_empty()
        && card_id.split('\\').all(|part| !part.is_empty() && part != "." && part != "..")
        && card_id.chars().all(|c| c.is_ascii_graphic() && c != '/');
    ok.then(|| {
        format!(r"HKLM:\SYSTEM\CurrentControlSet\Enum\{card_id}\Device Parameters\Interrupt Management\MessageSignaledInterruptProperties")
    })
}

/// The graphics card's bus, found by the name in the GPU list. None when
/// the card isn't on PCI (like built-in graphics on some laptops) or the
/// name doesn't match any device.
pub fn read(gpu_name: &str) -> Option<GpuBusReading> {
    if gpu_name.trim().is_empty() {
        return None;
    }
    let ids = all_present_ids().ok()?;
    let (card, card_id) = ids.iter().filter(|id| is_pci(id)).find_map(|id| {
        let inst = locate(id)?;
        if !registry_text(inst, CM_DRP_CLASS).eq_ignore_ascii_case("Display") {
            return None;
        }
        let names = [registry_text(inst, CM_DRP_FRIENDLYNAME), registry_text(inst, CM_DRP_DEVICEDESC)];
        names.iter().any(|n| n.trim().eq_ignore_ascii_case(gpu_name.trim())).then(|| (inst, id.clone()))
    })?;
    let card_vendor = vendor(&card_id)?;
    let slot = slot_side(card, &card_vendor);
    let mut link = link_of(slot);
    if link.width.is_none() {
        link = link_of(card);
    }
    // Read only: the card's own MSI setting. FrameForge never writes under
    // a device's key; a clean driver reinstall is the safe way to change it.
    let msi_key = msi_key(&card_id);
    Some(GpuBusReading {
        gpu: gpu_name.to_string(),
        link,
        largest_bar: largest_window(card),
        msi: msi_key.as_deref().and_then(|k| registry::read_u32(k, "MSISupported")),
        msi_failed: msi_key.as_deref().and_then(|k| registry::read_error(k, "MSISupported")),
        interrupt_support: property_u32(card, &key(INTERRUPT_SUPPORT)),
    })
}
