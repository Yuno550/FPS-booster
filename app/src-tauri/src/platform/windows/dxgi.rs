//! DXGI, the part of DirectX that knows which graphics chip each screen is
//! wired to. On a desktop with a graphics card, a screen on the built-in
//! chip's port runs games on the slow chip (or copies every frame across).
//!
//! Only reads: it opens no window and creates no 3D device.

use std::ffi::c_void;

use super::sys::{from_wide, Library};

#[repr(C)]
struct Iid {
    a: u32,
    b: u16,
    c: u16,
    d: [u8; 8],
}

/// IID_IDXGIFactory1.
const IID_FACTORY1: Iid = Iid {
    a: 0x770a_ae78,
    b: 0xf26f,
    c: 0x4dba,
    d: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87],
};

/// DXGI_ADAPTER_DESC1. Mirrors Windows: some fields are only there for the layout.
#[allow(dead_code)]
#[repr(C)]
struct AdapterDesc1 {
    description: [u16; 128],
    vendor_id: u32,
    device_id: u32,
    sub_sys_id: u32,
    revision: u32,
    dedicated_video_memory: usize,
    dedicated_system_memory: usize,
    shared_system_memory: usize,
    luid_low: u32,
    luid_high: i32,
    flags: u32,
}

/// DXGI_OUTPUT_DESC.
#[allow(dead_code)]
#[repr(C)]
struct OutputDesc {
    device_name: [u16; 32],
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    attached_to_desktop: i32,
    rotation: u32,
    monitor: *mut c_void,
}

/// DXGI_ADAPTER_FLAG_SOFTWARE: Microsoft's software renderer, not a chip.
const ADAPTER_FLAG_SOFTWARE: u32 = 2;
/// PCI vendor id Microsoft uses for its stand-in adapters.
const MICROSOFT_VENDOR: u32 = 0x1414;

type CreateFactory1 = unsafe extern "system" fn(*const Iid, *mut *mut c_void) -> i32;
type EnumIndexed = unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32;
type GetAdapterDesc1 = unsafe extern "system" fn(*mut c_void, *mut AdapterDesc1) -> i32;
type GetOutputDesc = unsafe extern "system" fn(*mut c_void, *mut OutputDesc) -> i32;
type Release = unsafe extern "system" fn(*mut c_void) -> u32;

// Places in each object's method table (IUnknown, IDXGIObject, then each interface's own).
const RELEASE: usize = 2;
const FACTORY_ENUM_ADAPTERS1: usize = 12;
const ADAPTER_ENUM_OUTPUTS: usize = 7;
const ADAPTER_GET_DESC1: usize = 10;
const OUTPUT_GET_DESC: usize = 7;

/// A COM object we hold one reference to. Released when dropped.
struct Com(*mut c_void);

impl Com {
    /// The method at `index` in the object's table.
    ///
    /// Safety: `T` must be the method's real signature.
    unsafe fn method<T: Copy>(&self, index: usize) -> T {
        let table = *(self.0 as *const *const *const c_void);
        let f = *table.add(index);
        std::mem::transmute_copy::<*const c_void, T>(&f)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // Safe: every Com holds one reference, given back here once.
        unsafe {
            let release: Release = self.method(RELEASE);
            release(self.0);
        }
    }
}

/// One screen and the graphics chip it's wired to.
#[derive(Debug, Clone)]
pub struct ScreenChip {
    /// Like `\\.\DISPLAY1`, the same name the display list uses.
    pub device: String,
    pub chip: String,
    /// The chip's own video memory, in bytes. Built-in chips have little or none.
    pub vram: u64,
}

/// Every screen DXGI lists, with its chip. Empty when DXGI can't be read.
pub fn screens() -> Vec<ScreenChip> {
    let mut out = Vec::new();
    let Some(dxgi) = Library::system32("dxgi.dll") else { return out };
    let Some(create) = dxgi.function("CreateDXGIFactory1") else { return out };
    // Safe: CreateDXGIFactory1's real signature.
    let create: CreateFactory1 = unsafe { std::mem::transmute::<*mut c_void, CreateFactory1>(create) };
    let mut raw = std::ptr::null_mut();
    // Safe: asks for a factory into `raw`.
    if unsafe { create(&IID_FACTORY1, &mut raw) } < 0 || raw.is_null() {
        return out;
    }
    let factory = Com(raw);
    for a in 0..16 {
        let mut raw = std::ptr::null_mut();
        // Safe: IDXGIFactory1::EnumAdapters1. Fails once past the last chip.
        let ok = unsafe { factory.method::<EnumIndexed>(FACTORY_ENUM_ADAPTERS1)(factory.0, a, &mut raw) } >= 0;
        if !ok || raw.is_null() {
            break;
        }
        let adapter = Com(raw);
        // Safe: zeroes are a valid DXGI_ADAPTER_DESC1 to fill.
        let mut desc: AdapterDesc1 = unsafe { std::mem::zeroed() };
        // Safe: IDXGIAdapter1::GetDesc1 fills `desc`.
        if unsafe { adapter.method::<GetAdapterDesc1>(ADAPTER_GET_DESC1)(adapter.0, &mut desc) } < 0 {
            continue;
        }
        // Microsoft's own adapters (Basic Render Driver, Basic Display) are
        // stand-ins with no driver, not a chip a screen is wired to.
        if desc.flags & ADAPTER_FLAG_SOFTWARE != 0 || desc.vendor_id == MICROSOFT_VENDOR {
            continue;
        }
        let chip = from_wide(&desc.description);
        for o in 0..16 {
            let mut raw = std::ptr::null_mut();
            // Safe: IDXGIAdapter::EnumOutputs. Fails once past the last screen.
            let ok = unsafe { adapter.method::<EnumIndexed>(ADAPTER_ENUM_OUTPUTS)(adapter.0, o, &mut raw) } >= 0;
            if !ok || raw.is_null() {
                break;
            }
            let output = Com(raw);
            // Safe: zeroes are a valid DXGI_OUTPUT_DESC to fill.
            let mut od: OutputDesc = unsafe { std::mem::zeroed() };
            // Safe: IDXGIOutput::GetDesc fills `od`.
            if unsafe { output.method::<GetOutputDesc>(OUTPUT_GET_DESC)(output.0, &mut od) } < 0 {
                continue;
            }
            out.push(ScreenChip {
                device: from_wide(&od.device_name),
                chip: chip.clone(),
                vram: desc.dedicated_video_memory as u64,
            });
        }
    }
    out
}
