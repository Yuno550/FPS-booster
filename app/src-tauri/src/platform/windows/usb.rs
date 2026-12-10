//! The USB port finder's Windows side: lists the device tree (what Device
//! Manager shows under "Devices by connection") and asks each USB hub what
//! speed its devices run at and how often they ask to be read, and reads
//! each hub's "Allow the computer to turn off this device to save power"
//! box from WMI. Only reads: no driver, nothing installed, nothing changed
//! (the optional USB hub fix in fixes.rs makes the one change). The rules
//! are in core/src/usb.rs.

use std::ffi::c_void;

use frameforge_core::usb::{self, HubPower, Node, UsbReport};

use super::devnode::{
    all_present_ids, locate, parent_id, property_text, registry_number, registry_text, split_multi, wide, DevInst, DevPropKey, Guid,
    CR_SUCCESS,
};

/// The name a device reports about itself (DEVPKEY_Device_BusReportedDeviceDesc).
const BUS_REPORTED_NAME: DevPropKey = DevPropKey {
    fmtid: Guid {
        a: 0x540b_947e,
        b: 0x8b40,
        c: 0x45bc,
        d: [0xa8, 0xa2, 0x6a, 0x0b, 0x89, 0x4c, 0xbd, 0xa2],
    },
    pid: 4,
};
/// GUID_DEVINTERFACE_USB_HUB.
const USB_HUB: Guid = Guid {
    a: 0xf18a_0e88,
    b: 0xc30c,
    c: 0x11d0,
    d: [0x88, 0x15, 0x00, 0xa0, 0xc9, 0x06, 0xbe, 0xd8],
};

const CM_DRP_DEVICEDESC: u32 = 0x01;
const CM_DRP_SERVICE: u32 = 0x05;
const CM_DRP_CLASS: u32 = 0x08;
const CM_DRP_FRIENDLYNAME: u32 = 0x0D;
const CM_DRP_CAPABILITIES: u32 = 0x10;
const CM_DRP_ADDRESS: u32 = 0x1D;
/// CM_DEVCAP_REMOVABLE: the device can be unplugged from its port.
const CM_DEVCAP_REMOVABLE: u32 = 0x4;

#[link(name = "cfgmgr32")]
extern "system" {
    fn CM_Get_Device_Interface_List_SizeW(len: *mut u32, class: *const Guid, id: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_Interface_ListW(class: *const Guid, id: *const u16, buffer: *mut u16, len: u32, flags: u32) -> u32;
}

#[link(name = "kernel32")]
extern "system" {
    fn CreateFileW(
        name: *const u16,
        access: u32,
        share: u32,
        security: *const c_void,
        disposition: u32,
        flags: u32,
        template: *mut c_void,
    ) -> *mut c_void;
    fn DeviceIoControl(
        handle: *mut c_void,
        code: u32,
        input: *mut c_void,
        in_len: u32,
        output: *mut c_void,
        out_len: u32,
        returned: *mut u32,
        overlapped: *mut c_void,
    ) -> i32;
    fn CloseHandle(handle: *mut c_void) -> i32;
}

const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ_WRITE: u32 = 0x1 | 0x2;
const OPEN_EXISTING: u32 = 3;
/// IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX: a question to the hub, it changes nothing.
const GET_CONNECTION_EX: u32 = 0x0022_0448;

/// Splits a list of strings that ends with two nulls.
fn bus_reported_name(inst: DevInst) -> String {
    property_text(inst, &BUS_REPORTED_NAME)
}

/// Every device Windows has present, as plain facts.
fn read_nodes() -> Result<Vec<Node>, String> {
    Ok(all_present_ids()?
        .into_iter()
        .filter_map(|id| {
            let inst = locate(&id)?;
            let friendly = registry_text(inst, CM_DRP_FRIENDLYNAME);
            let usb = id.to_ascii_uppercase().starts_with("USB\\");
            Some(Node {
                parent: parent_id(inst),
                service: registry_text(inst, CM_DRP_SERVICE),
                class: registry_text(inst, CM_DRP_CLASS),
                name: if friendly.is_empty() {
                    registry_text(inst, CM_DRP_DEVICEDESC)
                } else {
                    friendly
                },
                bus_name: if usb { bus_reported_name(inst) } else { String::new() },
                port: if usb { registry_number(inst, CM_DRP_ADDRESS) } else { None },
                removable: if usb {
                    registry_number(inst, CM_DRP_CAPABILITIES).map(|c| c & CM_DEVCAP_REMOVABLE != 0)
                } else {
                    None
                },
                id,
                speed: None,
                poll_ms: None,
            })
        })
        .collect())
}

/// The path to open a hub by, so it can be asked about its ports.
fn hub_path(hub_id: &str) -> Option<String> {
    let id = wide(hub_id);
    let mut len = 0u32;
    // Safe: asks for the size of the hub's interface list into `len`.
    if unsafe { CM_Get_Device_Interface_List_SizeW(&mut len, &USB_HUB, id.as_ptr(), 0) } != CR_SUCCESS || len <= 1 {
        return None;
    }
    let mut buf = vec![0u16; len as usize];
    // Safe: `buf` holds `len` characters, as Windows asked for.
    if unsafe { CM_Get_Device_Interface_ListW(&USB_HUB, id.as_ptr(), buf.as_mut_ptr(), len, 0) } != CR_SUCCESS {
        return None;
    }
    split_multi(&buf).into_iter().next()
}

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        // Safe: closes a handle we opened and nobody else holds.
        unsafe { CloseHandle(self.0) };
    }
}

fn open_hub(path: &str) -> Option<Handle> {
    let w = wide(path);
    // Ask with no access first; some hubs only answer a handle opened the
    // way Microsoft's USBView opens it. Either way only questions are sent.
    for access in [0, GENERIC_WRITE] {
        // Safe: opens the hub by its interface path; -1 means it failed.
        let h = unsafe {
            CreateFileW(
                w.as_ptr(),
                access,
                FILE_SHARE_READ_WRITE,
                std::ptr::null(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            )
        };
        if !h.is_null() && h as isize != -1 {
            return Some(Handle(h));
        }
    }
    None
}

fn ask_port(hub: &Handle, port: u32) -> Option<(usb::Speed, Option<f64>)> {
    let mut buf = [0u8; 35 + 32 * 11];
    buf[..4].copy_from_slice(&port.to_le_bytes());
    let mut returned = 0u32;
    let len = buf.len() as u32;
    let ptr = buf.as_mut_ptr().cast();
    // Safe: the same buffer goes in and out, and its size is given both times.
    let ok = unsafe { DeviceIoControl(hub.0, GET_CONNECTION_EX, ptr, len, ptr, len, &mut returned, std::ptr::null_mut()) } != 0;
    if !ok {
        return None;
    }
    usb::parse_connection(&buf[..(returned as usize).min(buf.len())])
}

/// Fills in speed and polling for every USB device plugged straight into a hub.
fn ask_hubs(nodes: &mut [Node]) {
    let mut opened: Vec<(String, Option<Handle>)> = Vec::new();
    for i in 0..nodes.len() {
        let (Some(parent), Some(port)) = (nodes[i].parent.clone(), nodes[i].port) else {
            continue;
        };
        let on_a_hub = nodes.iter().any(|n| n.id.eq_ignore_ascii_case(&parent) && usb::is_hub(n));
        if !nodes[i].id.to_ascii_uppercase().starts_with("USB\\") || !on_a_hub {
            continue;
        }
        let slot = match opened.iter().position(|(id, _)| id.eq_ignore_ascii_case(&parent)) {
            Some(at) => at,
            None => {
                opened.push((parent.clone(), hub_path(&parent).and_then(|p| open_hub(&p))));
                opened.len() - 1
            }
        };
        if let Some(handle) = &opened[slot].1 {
            if let Some((speed, poll)) = ask_port(handle, port) {
                nodes[i].speed = Some(speed);
                nodes[i].poll_ms = poll;
            }
        }
    }
}

/// The USB screen: every mouse and keyboard, where it's plugged in, a
/// badge, and the power box of each hub they're on.
pub fn read() -> Result<UsbReport, String> {
    let mut nodes = read_nodes()?;
    ask_hubs(&mut nodes);
    let mut report = usb::report(&nodes);
    report.hub_power = hub_power(&nodes, &report);
    Ok(report)
}

/// The device tree only, without asking any hub about its ports. For the
/// scan, the USB hub fix and its Undo, which each read it again.
pub(super) fn tree() -> Result<Vec<Node>, String> {
    read_nodes()
}

/// The hubs each USB mouse, keyboard or receiver is on, with Device
/// Manager's power box for each, read from WMI now.
pub(super) fn hub_power(nodes: &[Node], report: &UsbReport) -> Vec<HubPower> {
    let rows = super::wmi_reads::device_power_rows();
    usb::hub_power(usb::input_hubs(nodes, report), rows.as_deref().map_err(String::as_str))
}

/// For the scan: None when Windows wouldn't list its devices.
pub(super) fn scan_hubs() -> Option<Vec<HubPower>> {
    let nodes = read_nodes().ok()?;
    let report = usb::report(&nodes);
    Some(hub_power(&nodes, &report))
}

/// The raw tree, for the live test.
#[cfg(test)]
pub(super) fn nodes() -> Vec<Node> {
    read_nodes().expect("Windows lists its devices")
}
