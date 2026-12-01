//! The Wi-Fi network this PC is on: its signal and band, with Windows' own
//! Wi-Fi functions (wlanapi.dll). Only reads Windows' last list of networks
//! nearby: no new scan is started and no setting is changed.
//!
//! Windows 11 24H2 asks the person for location access the first time an
//! app reads Wi-Fi details. A scan shouldn't pop that up, so scan.rs only
//! calls this on Windows versions from before that change.

use std::ffi::c_void;

use frameforge_core::link::{self, WifiReading};

use super::sys::Guid;

/// DOT11_SSID: a network name of up to 32 bytes.
#[repr(C)]
#[derive(Clone, Copy)]
struct Ssid {
    len: u32,
    bytes: [u8; 32],
}

impl Ssid {
    fn name(&self) -> &[u8] {
        &self.bytes[..(self.len as usize).min(32)]
    }
}

/// WLAN_INTERFACE_INFO.
#[repr(C)]
struct InterfaceInfo {
    guid: Guid,
    description: [u16; 256],
    state: u32,
}

/// WLAN_INTERFACE_INFO_LIST, with its first entry.
#[repr(C)]
struct InterfaceList {
    count: u32,
    index: u32,
    first: InterfaceInfo,
}

/// WLAN_CONNECTION_ATTRIBUTES: the network the adapter is on.
#[repr(C)]
struct Connection {
    state: u32,
    mode: u32,
    profile: [u16; 256],
    // WLAN_ASSOCIATION_ATTRIBUTES
    ssid: Ssid,
    bss_type: u32,
    bssid: [u8; 6],
    phy_type: u32,
    phy_index: u32,
    signal_quality: u32,
    rx_rate: u32,
    tx_rate: u32,
    // WLAN_SECURITY_ATTRIBUTES
    security_enabled: i32,
    one_x_enabled: i32,
    auth: u32,
    cipher: u32,
}

/// WLAN_BSS_ENTRY: one access point Windows last saw.
#[repr(C)]
struct BssEntry {
    ssid: Ssid,
    phy_id: u32,
    bssid: [u8; 6],
    bss_type: u32,
    phy_type: u32,
    rssi: i32,
    link_quality: u32,
    in_reg_domain: u8,
    beacon_period: u16,
    timestamp: u64,
    host_timestamp: u64,
    capability: u16,
    center_khz: u32,
    rate_len: u32,
    rates: [u16; 126],
    ie_offset: u32,
    ie_size: u32,
}

/// WLAN_BSS_LIST, with its first entry.
#[repr(C)]
struct BssList {
    total_size: u32,
    count: u32,
    first: BssEntry,
}

// The sizes Windows' headers give; a wrong layout would read the wrong bytes.
const _: () = assert!(std::mem::size_of::<InterfaceInfo>() == 532);
const _: () = assert!(std::mem::offset_of!(InterfaceList, first) == 8);
const _: () = assert!(std::mem::size_of::<Connection>() == 604);
const _: () = assert!(std::mem::offset_of!(Connection, signal_quality) == 576);
const _: () = assert!(std::mem::size_of::<BssEntry>() == 360);
const _: () = assert!(std::mem::offset_of!(BssEntry, rssi) == 56);
const _: () = assert!(std::mem::offset_of!(BssEntry, center_khz) == 92);
const _: () = assert!(std::mem::offset_of!(BssList, first) == 8);

#[link(name = "wlanapi")]
extern "system" {
    fn WlanOpenHandle(version: u32, reserved: *mut c_void, negotiated: *mut u32, handle: *mut isize) -> u32;
    fn WlanCloseHandle(handle: isize, reserved: *mut c_void) -> u32;
    fn WlanEnumInterfaces(handle: isize, reserved: *mut c_void, list: *mut *mut InterfaceList) -> u32;
    fn WlanQueryInterface(
        handle: isize,
        guid: *const Guid,
        opcode: u32,
        reserved: *mut c_void,
        size: *mut u32,
        data: *mut *mut c_void,
        value_type: *mut u32,
    ) -> u32;
    fn WlanGetNetworkBssList(
        handle: isize,
        guid: *const Guid,
        ssid: *const Ssid,
        bss_type: u32,
        security: i32,
        reserved: *mut c_void,
        list: *mut *mut BssList,
    ) -> u32;
    fn WlanFreeMemory(memory: *mut c_void);
}

const CLIENT_VERSION_2: u32 = 2;
const INTERFACE_CONNECTED: u32 = 1;
const OPCODE_CURRENT_CONNECTION: u32 = 7;
const BSS_TYPE_ANY: u32 = 3;

/// Frees memory wlanapi gave us, once.
struct Owned<T>(*mut T);

impl<T> Drop for Owned<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // Safety: memory wlanapi allocated, freed once.
            unsafe { WlanFreeMemory(self.0.cast()) };
        }
    }
}

struct Client(isize);

impl Drop for Client {
    fn drop(&mut self) {
        // Safety: a handle WlanOpenHandle gave us, closed once.
        unsafe { WlanCloseHandle(self.0, std::ptr::null_mut()) };
    }
}

/// The connected Wi-Fi network's signal and band. None when there's no
/// Wi-Fi adapter, it isn't connected, or Windows won't say.
pub fn read() -> Option<WifiReading> {
    let mut negotiated = 0u32;
    let mut handle = 0isize;
    // Safety: places for Windows to write the version and handle into.
    if unsafe { WlanOpenHandle(CLIENT_VERSION_2, std::ptr::null_mut(), &mut negotiated, &mut handle) } != 0 {
        return None;
    }
    let client = Client(handle);
    let mut list: *mut InterfaceList = std::ptr::null_mut();
    // Safety: Windows fills `list`; Owned frees it.
    if unsafe { WlanEnumInterfaces(client.0, std::ptr::null_mut(), &mut list) } != 0 || list.is_null() {
        return None;
    }
    let list = Owned(list);
    // Safety: Windows says how many entries follow the first one in memory.
    let count = unsafe { (*list.0).count } as usize;
    let first: *const InterfaceInfo = unsafe { std::ptr::addr_of!((*list.0).first) };
    let guid = (0..count.min(16))
        // Safety: inside the list Windows gave us.
        .map(|i| unsafe { &*first.add(i) })
        .find(|i| i.state == INTERFACE_CONNECTED)
        .map(|i| i.guid)?;

    let mut size = 0u32;
    let mut data: *mut c_void = std::ptr::null_mut();
    let mut value_type = 0u32;
    // Safety: Windows fills `data` with a WLAN_CONNECTION_ATTRIBUTES.
    let r = unsafe {
        WlanQueryInterface(
            client.0,
            &guid,
            OPCODE_CURRENT_CONNECTION,
            std::ptr::null_mut(),
            &mut size,
            &mut data,
            &mut value_type,
        )
    };
    if r != 0 || data.is_null() || (size as usize) < std::mem::size_of::<Connection>() {
        drop(Owned(data));
        return None;
    }
    let conn = Owned(data.cast::<Connection>());
    // Safety: checked above that Windows gave a whole structure.
    let (quality, ssid, bssid) = unsafe { ((*conn.0).signal_quality, (*conn.0).ssid, (*conn.0).bssid) };
    let mut out = WifiReading {
        quality: Some(quality).filter(|q| *q <= 100),
        ..WifiReading::default()
    };

    let mut bss: *mut BssList = std::ptr::null_mut();
    // Safety: Windows fills `bss` with its last list of access points.
    let r = unsafe { WlanGetNetworkBssList(client.0, &guid, std::ptr::null(), BSS_TYPE_ANY, 0, std::ptr::null_mut(), &mut bss) };
    if r == 0 && !bss.is_null() {
        let bss = Owned(bss);
        // Safety: as above, the count and size Windows gives bound the reads.
        let (total, count) = unsafe { ((*bss.0).total_size as usize, (*bss.0).count as usize) };
        let fits = (total.saturating_sub(8)) / std::mem::size_of::<BssEntry>();
        let first: *const BssEntry = unsafe { std::ptr::addr_of!((*bss.0).first) };
        for i in 0..count.min(fits).min(512) {
            // Safety: inside the list Windows gave us.
            let e = unsafe { &*first.add(i) };
            if e.bssid == bssid {
                out.rssi_dbm = Some(e.rssi);
                out.freq_khz = Some(e.center_khz);
            }
            let other_band = matches!(link::band(e.center_khz), Some(link::Band::G5 | link::Band::G6));
            if other_band && e.ssid.name() == ssid.name() && !ssid.name().is_empty() {
                out.also_on_5ghz = true;
            }
        }
    }
    Some(out)
}
