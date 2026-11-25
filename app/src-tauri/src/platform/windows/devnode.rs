//! Windows' device tree (cfgmgr32), shared by the USB port finder and the
//! graphics card's PCIe reads. Everything here only reads: no driver,
//! nothing installed, nothing changed.

use std::ffi::c_void;

pub type DevInst = u32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Guid {
    pub a: u32,
    pub b: u16,
    pub c: u16,
    pub d: [u8; 8],
}

#[repr(C)]
pub struct DevPropKey {
    pub fmtid: Guid,
    pub pid: u32,
}

pub const CR_SUCCESS: u32 = 0;
pub const CR_BUFFER_SMALL: u32 = 0x1A;
pub const DEVPROP_TYPE_UINT32: u32 = 0x07;
pub const DEVPROP_TYPE_STRING: u32 = 0x12;
const CM_GETIDLIST_FILTER_PRESENT: u32 = 0x100;

#[link(name = "cfgmgr32")]
extern "system" {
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
    fn CM_Get_Device_ID_List_SizeW(len: *mut u32, filter: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_ID_ListW(filter: *const u16, buffer: *mut u16, len: u32, flags: u32) -> u32;
    fn CM_Get_DevNode_PropertyW(inst: DevInst, key: *const DevPropKey, kind: *mut u32, buffer: *mut u8, len: *mut u32, flags: u32) -> u32;
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn locate(id: &str) -> Option<DevInst> {
    let w = wide(id);
    let mut inst = 0;
    // Safe: looks a device up by id into `inst`.
    (unsafe { CM_Locate_DevNodeW(&mut inst, w.as_ptr(), 0) } == CR_SUCCESS).then_some(inst)
}

pub fn id_of(inst: DevInst) -> Option<String> {
    let mut buf = [0u16; 512];
    // Safe: `buf` is 512 characters and we say so.
    if unsafe { CM_Get_Device_IDW(inst, buf.as_mut_ptr(), buf.len() as u32, 0) } != CR_SUCCESS {
        return None;
    }
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..end]))
}

pub fn parent(inst: DevInst) -> Option<DevInst> {
    let mut parent = 0;
    // Safe: reads the parent device into `parent`.
    (unsafe { CM_Get_Parent(&mut parent, inst, 0) } == CR_SUCCESS).then_some(parent)
}

pub fn parent_id(inst: DevInst) -> Option<String> {
    id_of(parent(inst)?)
}

pub fn registry_text(inst: DevInst, property: u32) -> String {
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

pub fn registry_number(inst: DevInst, property: u32) -> Option<u32> {
    let mut value = 0u32;
    let mut len = 4u32;
    let mut kind = 0;
    // Safe: `len` is the size of `value` in bytes.
    let ok =
        unsafe { CM_Get_DevNode_Registry_PropertyW(inst, property, &mut kind, (&mut value as *mut u32).cast(), &mut len, 0) } == CR_SUCCESS;
    (ok && len == 4).then_some(value)
}

/// A device property that holds a text, or "" when it has none.
pub fn property_text(inst: DevInst, key: &DevPropKey) -> String {
    let mut buf = [0u8; 1024];
    let mut len = buf.len() as u32;
    let mut kind = 0;
    // Safe: `len` is the size of `buf` in bytes.
    let ok = unsafe { CM_Get_DevNode_PropertyW(inst, key, &mut kind, buf.as_mut_ptr(), &mut len, 0) } == CR_SUCCESS;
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

/// A device property that holds one number, or None.
pub fn property_u32(inst: DevInst, key: &DevPropKey) -> Option<u32> {
    let mut value = 0u32;
    let mut len = 4u32;
    let mut kind = 0;
    // Safe: `len` is the size of `value` in bytes.
    let ok = unsafe { CM_Get_DevNode_PropertyW(inst, key, &mut kind, (&mut value as *mut u32).cast(), &mut len, 0) } == CR_SUCCESS;
    (ok && kind == DEVPROP_TYPE_UINT32 && len == 4).then_some(value)
}

pub fn split_multi(buf: &[u16]) -> Vec<String> {
    buf.split(|&c| c == 0)
        .filter(|s| !s.is_empty())
        .map(String::from_utf16_lossy)
        .collect()
}

/// Every device id Windows has present. A device plugged in between asking
/// for the list's size and reading it makes the list too long for the
/// buffer, so that is asked again a few times. Any other failure is an
/// error, so the screen never shows an empty list as if nothing were there.
pub fn all_present_ids() -> Result<Vec<String>, String> {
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
