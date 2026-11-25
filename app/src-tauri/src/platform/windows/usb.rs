//! The USB port finder's Windows side: lists the device tree (what Device
//! Manager shows under "Devices by connection") and asks each USB hub what
//! speed its devices run at and how often they ask to be read. Only reads:
//! no driver, nothing installed, nothing changed. The rules are in
//! core/src/usb.rs.

use std::ffi::c_void;

use frameforge_core::usb::{self, Node, UsbReport};

type DevInst = u32;

#[repr(C)]
#[derive(Clone, Copy)]
struct Guid {
    a: u32,
    b: u16,
    c: u16,
    d: [u8; 8],
}

#[repr(C)]
struct DevPropKey {
    fmtid: Guid,
    pid: u32,
}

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

const CR_SUCCESS: u32 = 0;
const CR_BUFFER_SMALL: u32 = 0x1A;
const CM_GETIDLIST_FILTER_PRESENT: u32 = 0x100;
const CM_DRP_DEVICEDESC: u32 = 0x01;
const CM_DRP_SERVICE: u32 = 0x05;
const CM_DRP_CLASS: u32 = 0x08;
const CM_DRP_FRIENDLYNAME: u32 = 0x0D;
const CM_DRP_CAPABILITIES: u32 = 0x10;
const CM_DRP_ADDRESS: u32 = 0x1D;
/// CM_DEVCAP_REMOVABLE: the device can be unplugged from its port.
const CM_DEVCAP_REMOVABLE: u32 = 0x4;
const DEVPROP_TYPE_STRING: u32 = 0x12;

#[link(name = "cfgmgr32")]
extern "system" {
    fn CM_Get_Device_ID_List_SizeW(len: *mut u32, filter: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_ID_ListW(filter: *const u16, buffer: *mut u16, len: u32, flags: u32) -> u32;
    fn CM_Locate_DevNodeW(inst: *mut DevInst, id: *const u16, flags: u32) -> u32;
    fn CM_Get_Parent(parent: *mut DevInst, inst: DevInst, flags: u32) -> u32;
    fn CM_Get_Device_IDW(inst: DevInst, buffer: *mut u16, len: u32, flags: u32) -> u32;
    fn CM_Get_DevNode_Registry_PropertyW(
        inst: DevInst,
        property: u32,
        kind: *mut u32,
        buffer: *mut c_void,
        len: *mut u32,
        flags: u32,
    ) -> u32;
    fn CM_Get_DevNode_PropertyW(inst: DevInst, key: *const DevPropKey, kind: *mut u32, buffer: *mut u8, len: *mut u32, flags: u32) -> u32;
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

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Splits a list of strings that ends with two nulls.
fn split_multi(buf: &[u16]) -> Vec<String> {
    buf.split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// Every device id Windows has present. A device plugged in between asking
/// for the list's size and reading it makes the list too long for the
/// buffer, so that is asked again a few times. Any other failure is an
/// error, so the screen never shows an empty list as if nothing were there.
fn all_present_ids() -> Result<Vec<String>, String> {
    for _ in 0..5 {
        let mut len = 0u32;
        // Safe: asks for the size of the list into `len`.
        let code = unsafe { CM_Get_Device_ID_List_SizeW(&mut len, std::ptr::null(), CM_GETIDLIST_FILTER_PRESENT) };
        if code != CR_SUCCESS {
            return Err(format!("Windows didn't say how many devices it has (code {code})."));
        }
        if len == 0 {
            return Ok(Vec::new());
        }
        let mut buf = vec![0u16; len as usize];
        // Safe: `buf` holds `len` characters, as Windows asked for.
        let code = unsafe { CM_Get_Device_ID_ListW(std::ptr::null(), buf.as_mut_ptr(), len, CM_GETIDLIST_FILTER_PRESENT) };
        match code {
            CR_SUCCESS => return Ok(split_multi(&buf)),
            // The list grew in between: ask for the new size.
            CR_BUFFER_SMALL => continue,
            _ => return Err(format!("Windows didn't list its devices (code {code}).")),
        }
    }
    Err("The device list kept changing while Windows listed it. Press Refresh to try again.".into())
}

fn locate(id: &str) -> Option<DevInst> {
    let w = wide(id);
    let mut inst = 0;
    // Safe: looks a device up by id into `inst`.
    (unsafe { CM_Locate_DevNodeW(&mut inst, w.as_ptr(), 0) } == CR_SUCCESS).then_some(inst)
}

fn id_of(inst: DevInst) -> Option<String> {
    let mut buf = [0u16; 512];
    // Safe: `buf` is 512 characters and we say so.
    if unsafe { CM_Get_Device_IDW(inst, buf.as_mut_ptr(), buf.len() as u32, 0) } != CR_SUCCESS {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

fn parent_id(inst: DevInst) -> Option<String> {
    let mut parent = 0;
    // Safe: reads the parent device into `parent`.
    if unsafe { CM_Get_Parent(&mut parent, inst, 0) } != CR_SUCCESS {
        return None;
    }
    id_of(parent)
}

fn registry_text(inst: DevInst, property: u32) -> String {
    let mut buf = [0u16; 512];
    let mut len = (buf.len() * 2) as u32;
    let mut kind = 0;
    // Safe: `len` is the size of `buf` in bytes.
    if unsafe { CM_Get_DevNode_Registry_PropertyW(inst, property, &mut kind, buf.as_mut_ptr().cast(), &mut len, 0) } != CR_SUCCESS {
        return String::new();
    }
    let chars = (len as usize / 2).min(buf.len());
    let end = buf[..chars].iter().position(|&c| c == 0).unwrap_or(chars);
    String::from_utf16_lossy(&buf[..end])
}

fn registry_number(inst: DevInst, property: u32) -> Option<u32> {
    let mut value = 0u32;
    let mut len = 4u32;
    let mut kind = 0;
    // Safe: `len` is the size of `value` in bytes.
    let ok =
        unsafe { CM_Get_DevNode_Registry_PropertyW(inst, property, &mut kind, (&mut value as *mut u32).cast(), &mut len, 0) } == CR_SUCCESS;
    (ok && len == 4).then_some(value)
}

fn bus_reported_name(inst: DevInst) -> String {
    let mut buf = [0u8; 1024];
    let mut len = buf.len() as u32;
    let mut kind = 0;
    // Safe: `len` is the size of `buf` in bytes.
    let ok = unsafe { CM_Get_DevNode_PropertyW(inst, &BUS_REPORTED_NAME, &mut kind, buf.as_mut_ptr(), &mut len, 0) } == CR_SUCCESS;
    if !ok || kind != DEVPROP_TYPE_STRING {
        return String::new();
    }
    let n = (len as usize).min(buf.len()) / 2;
    let chars: Vec<u16> = (0..n)
        .map(|i| u16::from_le_bytes([buf[2 * i], buf[2 * i + 1]]))
        .take_while(|&c| c != 0)
        .collect();
    String::from_utf16_lossy(&chars)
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

/// The USB screen: every mouse and keyboard, where it's plugged in, and a badge.
pub fn read() -> Result<UsbReport, String> {
    let mut nodes = read_nodes()?;
    ask_hubs(&mut nodes);
    Ok(usb::report(&nodes))
}

/// The raw tree, for the live test.
#[cfg(test)]
pub(super) fn nodes() -> Vec<Node> {
    read_nodes().expect("Windows lists its devices")
}
