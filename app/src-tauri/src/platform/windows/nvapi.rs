//! NVIDIA driver settings through NVAPI, NVIDIA's own public interface
//! (github.com/NVIDIA/nvapi, MIT licence). It's the same store the NVIDIA
//! Control Panel's "Manage 3D settings > Global settings" edits.
//!
//! How NVAPI works: nvapi64.dll exports ONE function, `nvapi_QueryInterface`.
//! You give it a number and it hands back the function for that number.
//! The numbers below come from NVIDIA's nvapi_interface.h.
//!
//! This file has no Windows calls of its own. `open` gets the query
//! function from the caller, so the tests can hand it a fake driver.

use std::ffi::c_void;

pub type QueryInterface = unsafe extern "C" fn(u32) -> *mut c_void;

type Session = *mut c_void;
type Profile = *mut c_void;

// Function ids, from nvapi_interface.h.
const INITIALIZE: u32 = 0x0150_e828;
const UNLOAD: u32 = 0xd22b_dd7e;
const CREATE_SESSION: u32 = 0x0694_d52e;
const DESTROY_SESSION: u32 = 0xdad9_cff8;
const LOAD_SETTINGS: u32 = 0x375d_bd6b;
const SAVE_SETTINGS: u32 = 0xfcbc_7e14;
const GET_GLOBAL_PROFILE: u32 = 0x617b_ff9f;
const GET_SETTING: u32 = 0x73bf_8338;
const SET_SETTING: u32 = 0x577d_d202;
const DELETE_SETTING: u32 = 0xe4a2_6362;
const ENUM_PHYSICAL_GPUS: u32 = 0xe5ac_921f;
const GET_PERF_DECREASE_INFO: u32 = 0x7f7f_4600;

/// NVAPI_MAX_PHYSICAL_GPUS, from nvapi_lite_common.h.
const MAX_PHYSICAL_GPUS: usize = 64;

type GpuHandle = *mut c_void;

// Status codes, from nvapi.h.
pub const OK: i32 = 0;
pub const NVIDIA_DEVICE_NOT_FOUND: i32 = -6;
pub const INVALID_USER_PRIVILEGE: i32 = -137;
pub const SETTING_NOT_FOUND: i32 = -160;

/// Where a setting's value came from (NVDRS_SETTING_LOCATION). Only CURRENT
/// and GLOBAL mean the value sits on the profile we change. BASE (2) and
/// DEFAULT (3) are inherited, so Undo deletes our value to get them back.
const LOCATION_GLOBAL: u32 = 1;
const DWORD_TYPE: u32 = 0;

/// NVDRS_SETTING_V1 from nvapi.h, byte for byte. The two unions are 4100
/// bytes (a binary setting: 4 byte length + 4096 bytes); a DWORD setting
/// uses only the first 4. NVAPI packs it to 4 bytes, which is also what
/// Rust's C layout gives here, since nothing in it is bigger than 4 bytes.
#[repr(C)]
pub struct Setting {
    version: u32,
    name: [u16; 2048],
    pub id: u32,
    kind: u32,
    pub location: u32,
    is_current_predefined: u32,
    is_predefined_valid: u32,
    predefined: [u32; 1025],
    current: [u32; 1025],
}

/// sizeof(NVDRS_SETTING_V1) | (1 << 16), as NVAPI's MAKE_NVAPI_VERSION does.
pub const SETTING_VERSION: u32 = std::mem::size_of::<Setting>() as u32 | (1 << 16);

impl Setting {
    /// An empty setting, on the heap: it's 12 KB, too big to copy around.
    fn boxed() -> Box<Setting> {
        // Safety: every field is a plain number or array of numbers, so all
        // zero bytes is a valid Setting.
        let mut s: Box<Setting> = unsafe { Box::new(std::mem::zeroed()) };
        s.version = SETTING_VERSION;
        s
    }

    pub fn value(&self) -> u32 {
        self.current[0]
    }
}

/// Plain words for an NVAPI status.
pub fn describe(status: i32) -> String {
    match status {
        NVIDIA_DEVICE_NOT_FOUND => "no NVIDIA graphics card was found".into(),
        INVALID_USER_PRIVILEGE => "Windows wants FrameForge to run as administrator for this".into(),
        SETTING_NOT_FOUND => "the setting isn't there".into(),
        -4 => "the NVIDIA driver didn't start".into(),
        -3 => "this driver doesn't offer it".into(),
        other => format!("the NVIDIA driver said no (code {other})"),
    }
}

fn check(status: i32) -> Result<(), String> {
    if status == OK {
        Ok(())
    } else {
        Err(describe(status))
    }
}

/// What a setting holds before we change it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Current {
    /// False when the global profile doesn't set it (the driver default is used).
    pub existed: bool,
    pub value: u32,
}

/// An open settings session on the global profile.
/// Dropping it closes the session and unloads NVAPI.
pub struct Drs {
    session: Session,
    profile: Profile,
    get: unsafe extern "C" fn(Session, Profile, u32, *mut Setting) -> i32,
    set: unsafe extern "C" fn(Session, Profile, *mut Setting) -> i32,
    delete: unsafe extern "C" fn(Session, Profile, u32) -> i32,
    save: unsafe extern "C" fn(Session) -> i32,
    destroy: unsafe extern "C" fn(Session) -> i32,
    unload: unsafe extern "C" fn() -> i32,
}

/// Looks up one function and gives it the right type.
///
/// Safety: `T` must be the C signature NVAPI documents for `id`.
unsafe fn find<T: Copy>(query: QueryInterface, id: u32) -> Result<T, String> {
    let ptr = query(id);
    if ptr.is_null() {
        return Err("this NVIDIA driver is too old for FrameForge's presets".into());
    }
    // A function pointer and a data pointer are the same size on Windows.
    Ok(std::mem::transmute_copy::<*mut c_void, T>(&ptr))
}

impl Drs {
    /// Starts NVAPI, opens a session and loads the current settings.
    ///
    /// Safety: `query` must be nvapi64.dll's real nvapi_QueryInterface (or a
    /// test fake that follows the same rules).
    pub unsafe fn open(query: QueryInterface) -> Result<Drs, String> {
        // Unload is found first: once NVAPI is started, every way out must stop it.
        let init: unsafe extern "C" fn() -> i32 = find(query, INITIALIZE)?;
        let unload: unsafe extern "C" fn() -> i32 = find(query, UNLOAD)?;
        check(init())?;
        let result = (|| {
            let create: unsafe extern "C" fn(*mut Session) -> i32 = find(query, CREATE_SESSION)?;
            let destroy: unsafe extern "C" fn(Session) -> i32 = find(query, DESTROY_SESSION)?;
            let mut session: Session = std::ptr::null_mut();
            check(create(&mut session))?;
            let rest = (|| {
                let load: unsafe extern "C" fn(Session) -> i32 = find(query, LOAD_SETTINGS)?;
                check(load(session))?;
                let global: unsafe extern "C" fn(Session, *mut Profile) -> i32 = find(query, GET_GLOBAL_PROFILE)?;
                let mut profile: Profile = std::ptr::null_mut();
                check(global(session, &mut profile))?;
                Ok::<_, String>(Drs {
                    session,
                    profile,
                    get: find(query, GET_SETTING)?,
                    set: find(query, SET_SETTING)?,
                    delete: find(query, DELETE_SETTING)?,
                    save: find(query, SAVE_SETTINGS)?,
                    destroy,
                    unload,
                })
            })();
            if rest.is_err() {
                destroy(session);
            }
            rest
        })();
        if result.is_err() {
            unload();
        }
        result
    }

    /// Reads one DWORD setting from the global profile.
    pub fn read(&self, id: u32) -> Result<Current, String> {
        self.read_found(id).map(|(c, _)| c)
    }

    /// Like `read`, and also whether the driver gave a value at all. A value
    /// the global profile only inherits (from the base profile) has
    /// `existed: false` but is still the one games get.
    pub fn read_found(&self, id: u32) -> Result<(Current, bool), String> {
        let mut s = Setting::boxed();
        let status = unsafe { (self.get)(self.session, self.profile, id, &mut *s) };
        match status {
            OK => Ok((
                Current {
                    existed: s.location <= LOCATION_GLOBAL,
                    value: s.value(),
                },
                true,
            )),
            SETTING_NOT_FOUND => Ok((Current { existed: false, value: 0 }, false)),
            other => Err(describe(other)),
        }
    }

    /// Writes one DWORD setting. Nothing is final until `save`.
    pub fn write(&self, id: u32, value: u32) -> Result<(), String> {
        let mut s = Setting::boxed();
        s.id = id;
        s.kind = DWORD_TYPE;
        s.current[0] = value;
        check(unsafe { (self.set)(self.session, self.profile, &mut *s) })
    }

    /// Takes a setting off the global profile, so the driver default applies.
    pub fn remove(&self, id: u32) -> Result<(), String> {
        match unsafe { (self.delete)(self.session, self.profile, id) } {
            OK | SETTING_NOT_FOUND => Ok(()),
            other => Err(describe(other)),
        }
    }

    /// Puts back what `read` saw.
    pub fn restore(&self, id: u32, old: Current) -> Result<(), String> {
        if old.existed {
            self.write(id, old.value)
        } else {
            self.remove(id)
        }
    }

    /// Writes every change to the driver. Games started after this use them.
    pub fn save(&self) -> Result<(), String> {
        check(unsafe { (self.save)(self.session) })
    }
}

impl Drop for Drs {
    fn drop(&mut self) {
        unsafe {
            (self.destroy)(self.session);
            (self.unload)();
        }
    }
}

/// The NVIDIA cards, opened to ask why they slow down (NvAPI_GPU_GetPerfDecreaseInfo).
/// Only reads. Dropping it unloads NVAPI.
pub struct Perf {
    gpus: Vec<GpuHandle>,
    reasons: unsafe extern "C" fn(GpuHandle, *mut u32) -> i32,
    unload: unsafe extern "C" fn() -> i32,
}

impl Perf {
    /// Starts NVAPI and lists the NVIDIA cards.
    ///
    /// Safety: as for `Drs::open`.
    pub unsafe fn open(query: QueryInterface) -> Result<Perf, String> {
        // Unload is found first: once NVAPI is started, every way out must stop it.
        let init: unsafe extern "C" fn() -> i32 = find(query, INITIALIZE)?;
        let unload: unsafe extern "C" fn() -> i32 = find(query, UNLOAD)?;
        check(init())?;
        let result = (|| {
            let list: unsafe extern "C" fn(*mut [GpuHandle; MAX_PHYSICAL_GPUS], *mut u32) -> i32 = find(query, ENUM_PHYSICAL_GPUS)?;
            let reasons = find(query, GET_PERF_DECREASE_INFO)?;
            let mut handles: [GpuHandle; MAX_PHYSICAL_GPUS] = [std::ptr::null_mut(); MAX_PHYSICAL_GPUS];
            let mut count = 0u32;
            check(list(&mut handles, &mut count))?;
            let gpus: Vec<GpuHandle> = handles[..(count as usize).min(MAX_PHYSICAL_GPUS)].to_vec();
            if gpus.is_empty() {
                return Err(describe(NVIDIA_DEVICE_NOT_FOUND));
            }
            Ok(Perf { gpus, reasons, unload })
        })();
        if result.is_err() {
            unload();
        }
        result
    }

    /// Why the cards are running slower right now, as NVAPI_GPU_PERF_DECREASE
    /// bits, all cards together. None when no card answered.
    pub fn reasons(&self) -> Option<u32> {
        let mut any = None;
        for &gpu in &self.gpus {
            let mut bits = 0u32;
            // Safety: a handle NVAPI gave us, and a place for one NvU32.
            if unsafe { (self.reasons)(gpu, &mut bits) } == OK {
                any = Some(any.unwrap_or(0) | bits);
            }
        }
        any
    }
}

impl Drop for Perf {
    fn drop(&mut self) {
        unsafe {
            (self.unload)();
        }
    }
}

#[cfg(test)]
mod tests {
    //! A fake NVAPI: a tiny settings store behind the same function ids.
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    /// The fake driver reports this id as inherited from the base profile.
    const INHERITED_ID: u32 = 0x1057_EB71;

    thread_local! {
        static STORE: RefCell<HashMap<u32, u32>> = RefCell::new(HashMap::new());
        static SAVED: RefCell<u32> = const { RefCell::new(0) };
        static OPEN: RefCell<i32> = const { RefCell::new(0) };
        static DENY_SAVE: RefCell<bool> = const { RefCell::new(false) };
    }

    unsafe extern "C" fn ok() -> i32 {
        OPEN.with(|o| *o.borrow_mut() += 1);
        OK
    }
    unsafe extern "C" fn unload() -> i32 {
        OPEN.with(|o| *o.borrow_mut() -= 1);
        OK
    }
    unsafe extern "C" fn create(s: *mut Session) -> i32 {
        *s = 0x1234 as Session;
        OK
    }
    unsafe extern "C" fn one(s: Session) -> i32 {
        assert_eq!(s as usize, 0x1234);
        OK
    }
    unsafe extern "C" fn save(_: Session) -> i32 {
        if DENY_SAVE.with(|d| *d.borrow()) {
            return INVALID_USER_PRIVILEGE;
        }
        SAVED.with(|s| *s.borrow_mut() += 1);
        OK
    }
    unsafe extern "C" fn global(_: Session, p: *mut Profile) -> i32 {
        *p = 0x99 as Profile;
        OK
    }
    unsafe extern "C" fn get(_: Session, p: Profile, id: u32, out: *mut Setting) -> i32 {
        assert_eq!(p as usize, 0x99);
        assert_eq!((*out).version, SETTING_VERSION, "version must be set before the call");
        match STORE.with(|s| s.borrow().get(&id).copied()) {
            Some(v) => {
                (*out).id = id;
                (*out).location = if id == INHERITED_ID { 2 } else { 0 };
                (*out).current[0] = v;
                OK
            }
            None => SETTING_NOT_FOUND,
        }
    }
    unsafe extern "C" fn set(_: Session, _: Profile, s: *mut Setting) -> i32 {
        assert_eq!((*s).version, SETTING_VERSION);
        STORE.with(|st| st.borrow_mut().insert((*s).id, (*s).current[0]));
        OK
    }
    unsafe extern "C" fn delete(_: Session, _: Profile, id: u32) -> i32 {
        match STORE.with(|st| st.borrow_mut().remove(&id)) {
            Some(_) => OK,
            None => SETTING_NOT_FOUND,
        }
    }
    unsafe extern "C" fn query(id: u32) -> *mut c_void {
        let f: usize = match id {
            INITIALIZE => ok as *const () as usize,
            UNLOAD => unload as *const () as usize,
            CREATE_SESSION => create as *const () as usize,
            DESTROY_SESSION | LOAD_SETTINGS => one as *const () as usize,
            SAVE_SETTINGS => save as *const () as usize,
            GET_GLOBAL_PROFILE => global as *const () as usize,
            GET_SETTING => get as *const () as usize,
            SET_SETTING => set as *const () as usize,
            DELETE_SETTING => delete as *const () as usize,
            ENUM_PHYSICAL_GPUS => list_gpus as *const () as usize,
            GET_PERF_DECREASE_INFO => perf_reasons as *const () as usize,
            _ => 0,
        };
        f as *mut c_void
    }
    unsafe extern "C" fn list_gpus(out: *mut [GpuHandle; MAX_PHYSICAL_GPUS], count: *mut u32) -> i32 {
        (*out)[0] = 0x51 as GpuHandle;
        (*out)[1] = 0x52 as GpuHandle;
        *count = 2;
        OK
    }
    unsafe extern "C" fn perf_reasons(gpu: GpuHandle, out: *mut u32) -> i32 {
        match gpu as usize {
            0x51 => {
                *out = 0x2; // power limit
                OK
            }
            // The second card doesn't answer: the first still counts.
            _ => -1,
        }
    }
    /// A driver that has Initialize but not Unload.
    unsafe extern "C" fn no_unload(id: u32) -> *mut c_void {
        if id == UNLOAD {
            std::ptr::null_mut()
        } else {
            query(id)
        }
    }
    /// Regression: Unload was looked up after Initialize, so a driver
    /// without it was left started.
    #[test]
    fn never_left_started_without_unload() {
        OPEN.with(|o| *o.borrow_mut() = 0);
        assert!(unsafe { Drs::open(no_unload) }.is_err());
        assert!(unsafe { Perf::open(no_unload) }.is_err());
        assert_eq!(OPEN.with(|o| *o.borrow()), 0, "Initialize was never called without a way to undo it");
    }
    unsafe extern "C" fn old_driver(id: u32) -> *mut c_void {
        if id == GET_SETTING {
            std::ptr::null_mut()
        } else {
            query(id)
        }
    }

    #[test]
    fn layout_matches_nvapi_h() {
        // sizeof(NVDRS_SETTING_V1) is 0x3020 with NVAPI's 4 byte packing.
        assert_eq!(std::mem::size_of::<Setting>(), 0x3020);
        assert_eq!(SETTING_VERSION, 0x13020);
        assert_eq!(std::mem::offset_of!(Setting, id), 4100);
        assert_eq!(std::mem::offset_of!(Setting, location), 4108);
        assert_eq!(std::mem::offset_of!(Setting, current), 8220);
    }

    #[test]
    fn base_profile_value_counts_as_inherited() {
        STORE.with(|s| s.borrow_mut().insert(INHERITED_ID, 1));
        let drs = unsafe { Drs::open(query) }.expect("opens");
        let old = drs.read(INHERITED_ID).unwrap();
        assert!(!old.existed, "a base-profile value is not on the global profile");
        let (got, found) = drs.read_found(INHERITED_ID).unwrap();
        assert!(found && got.value == 1, "but it is the value games get");
        let (_, found) = drs.read_found(0x1234_5678).unwrap();
        assert!(!found, "a setting nobody set is not found");
        drop(drs);
        STORE.with(|s| s.borrow_mut().remove(&INHERITED_ID));
    }

    #[test]
    fn read_write_restore() {
        STORE.with(|s| s.borrow_mut().insert(0x00A8_79CF, 0x6092_5292));
        {
            let drs = unsafe { Drs::open(query) }.expect("opens");
            let vsync = drs.read(0x00A8_79CF).unwrap();
            assert_eq!(
                vsync,
                Current {
                    existed: true,
                    value: 0x6092_5292
                }
            );
            let cap = drs.read(0x1083_5002).unwrap();
            assert!(!cap.existed);

            drs.write(0x00A8_79CF, 0x0841_6747).unwrap();
            drs.write(0x1083_5002, 141).unwrap();
            drs.save().unwrap();
            assert_eq!(STORE.with(|s| s.borrow()[&0x1083_5002]), 141);

            drs.restore(0x00A8_79CF, vsync).unwrap();
            drs.restore(0x1083_5002, cap).unwrap();
            drs.save().unwrap();
            assert_eq!(STORE.with(|s| s.borrow()[&0x00A8_79CF]), 0x6092_5292);
            assert!(
                STORE.with(|s| !s.borrow().contains_key(&0x1083_5002)),
                "absent setting is deleted again"
            );
            // Deleting twice is fine.
            drs.remove(0x1083_5002).unwrap();
        }
        assert_eq!(OPEN.with(|o| *o.borrow()), 0, "drop unloads NVAPI");
        assert_eq!(SAVED.with(|s| *s.borrow()), 2);
    }

    #[test]
    fn errors_are_plain_words() {
        DENY_SAVE.with(|d| *d.borrow_mut() = true);
        let drs = unsafe { Drs::open(query) }.unwrap();
        let e = drs.save().unwrap_err();
        assert!(e.contains("administrator"), "{e}");
        drop(drs);
        let e = unsafe { Drs::open(old_driver) }.err().unwrap();
        assert!(e.contains("too old"));
        assert_eq!(OPEN.with(|o| *o.borrow()), 0, "a failed open still unloads");
    }

    #[test]
    fn perf_reasons_from_every_card() {
        OPEN.with(|o| *o.borrow_mut() = 0);
        {
            let perf = unsafe { Perf::open(query) }.unwrap();
            assert_eq!(perf.gpus.len(), 2);
            assert_eq!(perf.reasons(), Some(0x2));
            assert_eq!(OPEN.with(|o| *o.borrow()), 1);
        }
        assert_eq!(OPEN.with(|o| *o.borrow()), 0, "NVAPI unloaded");
    }
}
