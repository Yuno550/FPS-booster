//! AMD driver settings through ADLX, AMD's own SDK for "AMD Software:
//! Adrenalin Edition" settings (GPUOpen). It ships inside the AMD driver as
//! amdadlx64.dll, so there's nothing extra to install.
//!
//! ADLX hands out "interfaces": a pointer to an object whose first field
//! points to a table of functions (a vtable). We call function number N in
//! that table. The numbers below are the order of the functions in the
//! ADLX 2.0 headers (ISystem.h, I3DSettings.h, IPerformanceMonitoring.h),
//! counted from 0.
//!
//! Like nvapi.rs, this file makes no Windows calls itself. `open` gets the
//! two DLL functions from the caller, so the tests can use a fake driver.

use std::ffi::{c_char, c_void, CStr};

type Obj = *mut c_void;

pub type Initialize = unsafe extern "C" fn(u64, *mut Obj) -> i32;
pub type Terminate = unsafe extern "C" fn() -> i32;
/// ADLXQueryFullVersion: the ADLX version inside the installed driver.
pub type QueryFullVersion = unsafe extern "C" fn(*mut u64) -> i32;

/// The ADLX version these vtable numbers come from: 2.0.0.125.
/// ADLX_MAKE_FULL_VER = major << 48 | minor << 32 | release << 16 | build.
pub const SDK_VERSION: u64 = (2 << 48) | 125;

/// The version to ask ADLX for. A driver refuses a version newer than its
/// own ADLX, so ask for the older of the two. Every function used here has
/// been in ADLX since 1.0, and ADLX only ever adds to the end of a table.
pub fn version_to_ask(driver: Option<u64>) -> u64 {
    match driver {
        Some(v) if v > 0 && v < SDK_VERSION => v,
        _ => SDK_VERSION,
    }
}

// ADLX_RESULT values.
const OK: i32 = 0;
const ALREADY_ENABLED: i32 = 1;
const ALREADY_INITIALIZED: i32 = 2;
const BAD_VER: i32 = 5;
const NOT_SUPPORTED: i32 = 12;

// Shared by every interface.
const RELEASE: usize = 1;
// IADLXSystem
const SYSTEM_GET_GPUS: usize = 1;
const SYSTEM_GET_3D_SETTINGS: usize = 7;
const SYSTEM_GET_PERFORMANCE_MONITORING: usize = 9;
// IADLXPerformanceMonitoringServices (after Acquire, Release, QueryInterface)
const PERF_GET_CURRENT_GPU_METRICS: usize = 18;
const PERF_GET_SUPPORTED_GPU_METRICS: usize = 21;
// IADLXGPUMetricsSupport
const SUPPORTS_HOTSPOT: usize = 7;
// IADLXGPUMetrics
const METRICS_HOTSPOT: usize = 8;
// IADLXGPUList
const LIST_SIZE: usize = 3;
const LIST_AT: usize = 11;
// IADLXGPU
const GPU_NAME: usize = 7;
const GPU_UNIQUE_ID: usize = 18;
// Every 3D setting starts with these two.
const IS_SUPPORTED: usize = 3;
const IS_ENABLED: usize = 4;

fn ok(code: i32) -> bool {
    matches!(code, OK | ALREADY_ENABLED | ALREADY_INITIALIZED)
}

fn check(code: i32, what: &str) -> Result<(), String> {
    if ok(code) {
        Ok(())
    } else if code == BAD_VER {
        Err("your AMD driver is too old for FrameForge's presets. Update AMD Software, then try again".into())
    } else {
        Err(format!("AMD Software said no to {what} (code {code})"))
    }
}

/// Function `index` of `obj`'s table.
///
/// Safety: `obj` must be a live ADLX interface and `T` the C signature of
/// that function in the ADLX headers.
unsafe fn method<T: Copy>(obj: Obj, index: usize) -> T {
    let table = *(obj as *const *const usize);
    let f = *table.add(index);
    std::mem::transmute_copy::<usize, T>(&f)
}

unsafe fn release(obj: Obj) {
    if !obj.is_null() {
        let f: unsafe extern "system" fn(Obj) -> i32 = method(obj, RELEASE);
        f(obj);
    }
}

/// An interface we got from ADLX. Released when dropped.
struct Owned(Obj);

impl Drop for Owned {
    fn drop(&mut self) {
        unsafe { release(self.0) }
    }
}

/// The settings FrameForge's AMD presets and driver panel touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    AntiLag,
    Chill,
    Boost,
    /// Wait for Vertical Refresh.
    VSync,
    /// Frame Rate Target Control.
    FrameCap,
    Sharpening,
    EnhancedSync,
}

impl Feature {
    /// Which IADLX3DSettingsServices function hands out this setting.
    fn getter(self) -> usize {
        match self {
            Feature::AntiLag => 3,
            Feature::Chill => 4,
            Feature::Boost => 5,
            Feature::Sharpening => 6,
            Feature::EnhancedSync => 7,
            Feature::VSync => 8,
            Feature::FrameCap => 9,
        }
    }

    /// The setting's own SetEnabled, where it has one.
    fn set_enabled(self) -> Option<usize> {
        match self {
            Feature::AntiLag | Feature::EnhancedSync => Some(5),
            Feature::Chill => Some(8),
            Feature::Boost | Feature::Sharpening | Feature::FrameCap => Some(7),
            Feature::VSync => None, // V-Sync has modes instead
        }
    }
}

// IADLX3DWaitForVerticalRefresh
const VSYNC_GET_MODE: usize = 5;
const VSYNC_SET_MODE: usize = 6;
// IADLX3DFrameRateTargetControl: IsSupported, IsEnabled, GetFPS,
// GetFPSRange, SetEnabled, SetFPS (value before range, like Boost and
// Sharpening; only Chill puts its range first). Both getters write into a
// buffer the size of a range, so a mix-up could never write past it.
const CAP_GET_FPS: usize = 5;
const CAP_GET_RANGE: usize = 6;
const CAP_SET_FPS: usize = 8;

#[repr(C)]
#[derive(Default)]
struct IntRange {
    min: i32,
    max: i32,
    step: i32,
}

/// A setting's state: on or off, plus the V-Sync mode or the fps cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct State {
    pub on: bool,
    pub value: Option<i32>,
}

pub struct Gpu {
    obj: Owned,
    /// ADLX's id for it, as text for the backup file.
    pub id: String,
    /// The card's name, kept for tests and future messages.
    #[allow(dead_code)]
    pub name: String,
}

/// ADLX, started. Dropping it shuts ADLX down again.
pub struct Adlx {
    system: Obj,
    settings: Option<Owned>,
    terminate: Terminate,
}

impl Adlx {
    /// Safety: `init` and `terminate` must be amdadlx64.dll's ADLXInitialize
    /// and ADLXTerminate (or test fakes that follow the same rules).
    pub unsafe fn open(init: Initialize, terminate: Terminate, query: Option<QueryFullVersion>) -> Result<Adlx, String> {
        let driver = query.and_then(|q| {
            let mut v = 0u64;
            ok(q(&mut v)).then_some(v)
        });
        let mut system: Obj = std::ptr::null_mut();
        check(init(version_to_ask(driver), &mut system), "starting")?;
        if system.is_null() {
            terminate();
            return Err("AMD Software didn't start".into());
        }
        let mut adlx = Adlx {
            system,
            settings: None,
            terminate,
        };
        let get: unsafe extern "system" fn(Obj, *mut Obj) -> i32 = method(system, SYSTEM_GET_3D_SETTINGS);
        let mut services: Obj = std::ptr::null_mut();
        let code = get(system, &mut services);
        // Owned first, so an object that comes with an error is still released.
        let services = Owned(services);
        check(code, "opening 3D settings")?;
        if services.0.is_null() {
            return Err("AMD Software has no 3D settings".into());
        }
        adlx.settings = Some(services);
        Ok(adlx)
    }

    /// Every AMD GPU ADLX can see.
    pub fn gpus(&self) -> Result<Vec<Gpu>, String> {
        unsafe {
            let get: unsafe extern "system" fn(Obj, *mut Obj) -> i32 = method(self.system, SYSTEM_GET_GPUS);
            let mut list: Obj = std::ptr::null_mut();
            check(get(self.system, &mut list), "listing GPUs")?;
            let list = Owned(list);
            let size: unsafe extern "system" fn(Obj) -> u32 = method(list.0, LIST_SIZE);
            let at: unsafe extern "system" fn(Obj, u32, *mut Obj) -> i32 = method(list.0, LIST_AT);
            let mut out = Vec::new();
            for i in 0..size(list.0) {
                let mut gpu: Obj = std::ptr::null_mut();
                if !ok(at(list.0, i, &mut gpu)) || gpu.is_null() {
                    continue;
                }
                let gpu = Owned(gpu);
                let name_fn: unsafe extern "system" fn(Obj, *mut *const c_char) -> i32 = method(gpu.0, GPU_NAME);
                let mut name: *const c_char = std::ptr::null();
                let name = if ok(name_fn(gpu.0, &mut name)) && !name.is_null() {
                    CStr::from_ptr(name).to_string_lossy().into_owned()
                } else {
                    "AMD GPU".into()
                };
                let id_fn: unsafe extern "system" fn(Obj, *mut i32) -> i32 = method(gpu.0, GPU_UNIQUE_ID);
                let mut id = 0i32;
                // A made-up id can't clash with a real one, which is a plain number.
                let id = if ok(id_fn(gpu.0, &mut id)) {
                    id.to_string()
                } else {
                    format!("list-{i}")
                };
                out.push(Gpu { obj: gpu, id, name });
            }
            Ok(out)
        }
    }

    /// The interface for one setting on one GPU, or None if the GPU or driver
    /// doesn't have it.
    unsafe fn feature(&self, gpu: &Gpu, f: Feature) -> Result<Option<Owned>, String> {
        let services = self.settings.as_ref().expect("opened in open()").0;
        let get: unsafe extern "system" fn(Obj, Obj, *mut Obj) -> i32 = method(services, f.getter());
        let mut obj: Obj = std::ptr::null_mut();
        let code = get(services, gpu.obj.0, &mut obj);
        if obj.is_null() {
            return if code == NOT_SUPPORTED || ok(code) {
                Ok(None)
            } else {
                Err(format!("AMD Software said no (code {code})"))
            };
        }
        let obj = Owned(obj); // released even if the next line fails
        if code == NOT_SUPPORTED {
            return Ok(None);
        }
        check(code, "reading a setting")?;
        let supported: unsafe extern "system" fn(Obj, *mut u8) -> i32 = method(obj.0, IS_SUPPORTED);
        let mut yes = 0u8;
        if !ok(supported(obj.0, &mut yes)) || yes == 0 {
            return Ok(None);
        }
        Ok(Some(obj))
    }

    /// Reads one setting. None = not supported on this GPU.
    pub fn read(&self, gpu: &Gpu, f: Feature) -> Result<Option<State>, String> {
        unsafe {
            let Some(obj) = self.feature(gpu, f)? else { return Ok(None) };
            let enabled: unsafe extern "system" fn(Obj, *mut u8) -> i32 = method(obj.0, IS_ENABLED);
            let mut on = 0u8;
            check(enabled(obj.0, &mut on), f.name())?;
            let value = match f {
                Feature::VSync => {
                    let get: unsafe extern "system" fn(Obj, *mut i32) -> i32 = method(obj.0, VSYNC_GET_MODE);
                    let mut mode = 0;
                    check(get(obj.0, &mut mode), f.name())?;
                    Some(mode)
                }
                Feature::FrameCap => {
                    let get: unsafe extern "system" fn(Obj, *mut IntRange) -> i32 = method(obj.0, CAP_GET_FPS);
                    let mut fps = IntRange::default();
                    check(get(obj.0, &mut fps), f.name())?;
                    Some(fps.min)
                }
                _ => None,
            };
            Ok(Some(State { on: on != 0, value }))
        }
    }

    /// Changes one setting. Returns false when the GPU doesn't support it,
    /// so the caller can say so instead of failing the whole preset.
    pub fn write(&self, gpu: &Gpu, f: Feature, state: State) -> Result<bool, String> {
        unsafe {
            let Some(obj) = self.feature(gpu, f)? else { return Ok(false) };
            if f == Feature::VSync {
                let mode = state.value.unwrap_or(1);
                let set: unsafe extern "system" fn(Obj, i32) -> i32 = method(obj.0, VSYNC_SET_MODE);
                check(set(obj.0, mode), f.name())?;
                return Ok(true);
            }
            // The fps is written even when the cap goes off, so Undo brings
            // back the number the user had, not just the switch.
            if f == Feature::FrameCap {
                if let Some(fps) = state.value {
                    // Keep the cap inside what this driver accepts.
                    let range_fn: unsafe extern "system" fn(Obj, *mut IntRange) -> i32 = method(obj.0, CAP_GET_RANGE);
                    let mut range = IntRange::default();
                    let fps = if ok(range_fn(obj.0, &mut range)) && range.max > range.min {
                        fps.clamp(range.min, range.max)
                    } else {
                        fps
                    };
                    let set: unsafe extern "system" fn(Obj, i32) -> i32 = method(obj.0, CAP_SET_FPS);
                    check(set(obj.0, fps), f.name())?;
                }
            }
            let index = f.set_enabled().expect("only V-Sync has none");
            let set: unsafe extern "system" fn(Obj, u8) -> i32 = method(obj.0, index);
            check(set(obj.0, state.on as u8), f.name())?;
            Ok(true)
        }
    }
}

/// AMD's performance monitoring, opened once for a run of readings.
pub struct Monitor(Owned);

impl Adlx {
    /// Opens AMD's performance monitoring. Only reads.
    pub fn monitor(&self) -> Result<Monitor, String> {
        unsafe {
            let get: unsafe extern "system" fn(Obj, *mut Obj) -> i32 = method(self.system, SYSTEM_GET_PERFORMANCE_MONITORING);
            let mut services: Obj = std::ptr::null_mut();
            let code = get(self.system, &mut services);
            if services.is_null() {
                return Err(format!("AMD Software has no performance readings (code {code})"));
            }
            let services = Owned(services);
            check(code, "opening performance readings")?;
            Ok(Monitor(services))
        }
    }

    /// The card's hotspot temperature in °C right now. None when this card
    /// doesn't report one.
    pub fn hotspot(&self, monitor: &Monitor, gpu: &Gpu) -> Option<f64> {
        unsafe {
            let services = monitor.0 .0;
            let supported_fn: unsafe extern "system" fn(Obj, Obj, *mut Obj) -> i32 = method(services, PERF_GET_SUPPORTED_GPU_METRICS);
            let mut support: Obj = std::ptr::null_mut();
            let code = supported_fn(services, gpu.obj.0, &mut support);
            if support.is_null() {
                return None;
            }
            let support = Owned(support);
            if !ok(code) {
                return None;
            }
            let has: unsafe extern "system" fn(Obj, *mut u8) -> i32 = method(support.0, SUPPORTS_HOTSPOT);
            let mut yes = 0u8;
            if !ok(has(support.0, &mut yes)) || yes == 0 {
                return None;
            }
            let current: unsafe extern "system" fn(Obj, Obj, *mut Obj) -> i32 = method(services, PERF_GET_CURRENT_GPU_METRICS);
            let mut metrics: Obj = std::ptr::null_mut();
            let code = current(services, gpu.obj.0, &mut metrics);
            if metrics.is_null() {
                return None;
            }
            let metrics = Owned(metrics);
            if !ok(code) {
                return None;
            }
            let read: unsafe extern "system" fn(Obj, *mut f64) -> i32 = method(metrics.0, METRICS_HOTSPOT);
            let mut c = 0f64;
            (ok(read(metrics.0, &mut c)) && c.is_finite() && c > 0.0 && c < 150.0).then_some(c)
        }
    }
}

impl Feature {
    fn name(self) -> &'static str {
        match self {
            Feature::AntiLag => "Anti-Lag",
            Feature::Chill => "Chill",
            Feature::Boost => "Boost",
            Feature::VSync => "Wait for Vertical Refresh",
            Feature::FrameCap => "Frame Rate Target Control",
            Feature::Sharpening => "Image Sharpening",
            Feature::EnhancedSync => "Enhanced Sync",
        }
    }
}

impl Drop for Adlx {
    fn drop(&mut self) {
        // Release what we hold before ADLX shuts down.
        self.settings = None;
        unsafe {
            (self.terminate)();
        }
    }
}

#[cfg(test)]
mod tests {
    //! A fake ADLX with one GPU: tables of plain functions laid out in the
    //! same order as the real headers.
    use super::*;
    use std::cell::RefCell;

    #[repr(C)]
    struct Fake {
        table: *const usize,
        /// Which setting this object is, for the shared functions.
        feature: Option<Feature>,
    }

    #[derive(Default, Clone, Copy)]
    struct Store {
        anti_lag: bool,
        chill: bool,
        boost: bool,
        sharpening: bool,
        enhanced_sync: bool,
        vsync_mode: i32,
        cap_on: bool,
        cap_fps: i32,
        boost_supported_off: bool,
        live: i32,
        terminated: bool,
    }

    thread_local! {
        static STORE: RefCell<Store> = RefCell::new(Store { vsync_mode: 1, cap_fps: 60, ..Default::default() });
    }

    fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
        STORE.with(|s| f(&mut s.borrow_mut()))
    }

    fn leak_table(fns: Vec<usize>) -> *const usize {
        Box::leak(fns.into_boxed_slice()).as_ptr()
    }

    fn new_obj(table: *const usize, feature: Option<Feature>) -> Obj {
        with(|s| s.live += 1);
        Box::into_raw(Box::new(Fake { table, feature })) as Obj
    }

    unsafe extern "system" fn acquire(_: Obj) -> i32 {
        1
    }
    unsafe extern "system" fn rel(o: Obj) -> i32 {
        drop(Box::from_raw(o as *mut Fake));
        with(|s| s.live -= 1);
        0
    }
    unsafe extern "system" fn qi(_: Obj, _: *const u16, _: *mut Obj) -> i32 {
        NOT_SUPPORTED
    }
    unsafe extern "system" fn nothing() -> i32 {
        NOT_SUPPORTED
    }

    fn feature_of(o: Obj) -> Feature {
        unsafe { (*(o as *mut Fake)).feature.unwrap() }
    }

    unsafe extern "system" fn is_supported(o: Obj, out: *mut u8) -> i32 {
        let f = feature_of(o);
        *out = !(f == Feature::Boost && with(|s| s.boost_supported_off)) as u8;
        OK
    }
    unsafe extern "system" fn is_enabled(o: Obj, out: *mut u8) -> i32 {
        *out = with(|s| match feature_of(o) {
            Feature::AntiLag => s.anti_lag,
            Feature::Chill => s.chill,
            Feature::Boost => s.boost,
            Feature::Sharpening => s.sharpening,
            Feature::EnhancedSync => s.enhanced_sync,
            Feature::VSync => s.vsync_mode >= 2,
            Feature::FrameCap => s.cap_on,
        }) as u8;
        OK
    }
    unsafe extern "system" fn set_enabled(o: Obj, on: u8) -> i32 {
        let on = on != 0;
        with(|s| match feature_of(o) {
            Feature::AntiLag => s.anti_lag = on,
            Feature::Chill => s.chill = on,
            Feature::Boost => s.boost = on,
            Feature::Sharpening => s.sharpening = on,
            Feature::EnhancedSync => s.enhanced_sync = on,
            Feature::FrameCap => s.cap_on = on,
            Feature::VSync => unreachable!(),
        });
        OK
    }
    unsafe extern "system" fn get_int(o: Obj, out: *mut i32) -> i32 {
        *out = with(|s| if feature_of(o) == Feature::VSync { s.vsync_mode } else { s.cap_fps });
        OK
    }
    unsafe extern "system" fn set_mode(_: Obj, v: i32) -> i32 {
        with(|s| s.vsync_mode = v);
        OK
    }
    unsafe extern "system" fn set_fps(_: Obj, v: i32) -> i32 {
        with(|s| s.cap_fps = v);
        OK
    }
    unsafe extern "system" fn range(_: Obj, r: *mut IntRange) -> i32 {
        *r = IntRange {
            min: 30,
            max: 300,
            step: 1,
        };
        OK
    }

    fn base() -> Vec<usize> {
        vec![acquire as *const () as usize, rel as *const () as usize, qi as *const () as usize]
    }

    fn feature_table(f: Feature) -> *const usize {
        let n = nothing as *const () as usize;
        let mut t = base();
        t.push(is_supported as *const () as usize); // 3
        t.push(is_enabled as *const () as usize); // 4
        let set = set_enabled as *const () as usize;
        let int = get_int as *const () as usize;
        match f {
            Feature::AntiLag | Feature::EnhancedSync => t.push(set),           // 5
            Feature::Chill => t.extend([n, n, n, set, n, n]),                  // 5..10, SetEnabled at 8
            Feature::Boost | Feature::Sharpening => t.extend([n, n, set, n]),  // SetEnabled at 7
            Feature::VSync => t.extend([int, set_mode as *const () as usize]), // GetMode 5, SetMode 6
            Feature::FrameCap => t.extend([int, range as *const () as usize, set, set_fps as *const () as usize]),
        }
        leak_table(t)
    }

    unsafe fn get_feature(_: Obj, _gpu: Obj, out: *mut Obj, f: Feature) -> i32 {
        *out = new_obj(feature_table(f), Some(f));
        OK
    }
    macro_rules! getter {
        ($name:ident, $f:expr) => {
            unsafe extern "system" fn $name(s: Obj, g: Obj, out: *mut Obj) -> i32 {
                get_feature(s, g, out, $f)
            }
        };
    }
    getter!(get_anti_lag, Feature::AntiLag);
    getter!(get_chill, Feature::Chill);
    getter!(get_boost, Feature::Boost);
    getter!(get_sharp, Feature::Sharpening);
    getter!(get_vsync, Feature::VSync);
    getter!(get_cap, Feature::FrameCap);
    getter!(get_esync, Feature::EnhancedSync);

    unsafe extern "system" fn gpu_name(_: Obj, out: *mut *const c_char) -> i32 {
        *out = c"AMD Radeon RX 7800 XT".as_ptr();
        OK
    }
    unsafe extern "system" fn gpu_id(_: Obj, out: *mut i32) -> i32 {
        *out = 7;
        OK
    }
    unsafe extern "system" fn list_size(_: Obj) -> u32 {
        1
    }
    unsafe extern "system" fn list_at(_: Obj, _: u32, out: *mut Obj) -> i32 {
        let n = nothing as *const () as usize;
        let mut t = base();
        t.extend([n, n, n, n]); // 3..6
        t.push(gpu_name as *const () as usize); // 7
        t.extend(std::iter::repeat_n(n, 10)); // 8..17
        t.push(gpu_id as *const () as usize); // 18
        *out = new_obj(leak_table(t), None);
        OK
    }
    unsafe extern "system" fn get_gpus(_: Obj, out: *mut Obj) -> i32 {
        let n = nothing as *const () as usize;
        let mut t = base();
        t.extend([list_size as *const () as usize, n, n, n, n, n, n, n]); // 3..10
        t.push(list_at as *const () as usize); // 11
        *out = new_obj(leak_table(t), None);
        OK
    }
    unsafe extern "system" fn get_services(_: Obj, out: *mut Obj) -> i32 {
        let mut t = base();
        t.extend([
            get_anti_lag as *const () as usize,
            get_chill as *const () as usize,
            get_boost as *const () as usize,
            get_sharp as *const () as usize,
            get_esync as *const () as usize,
            get_vsync as *const () as usize,
            get_cap as *const () as usize,
        ]);
        *out = new_obj(leak_table(t), None);
        OK
    }
    unsafe extern "system" fn supports_hotspot(_: Obj, out: *mut u8) -> i32 {
        *out = 1;
        OK
    }
    unsafe extern "system" fn hotspot_now(_: Obj, out: *mut f64) -> i32 {
        *out = 91.5;
        OK
    }
    unsafe extern "system" fn supported_metrics(_: Obj, _gpu: Obj, out: *mut Obj) -> i32 {
        let n = nothing as *const () as usize;
        let mut t = base();
        t.extend([n, n, n, n]); // 3..6
        t.push(supports_hotspot as *const () as usize); // 7
        *out = new_obj(leak_table(t), None);
        OK
    }
    unsafe extern "system" fn current_metrics(_: Obj, _gpu: Obj, out: *mut Obj) -> i32 {
        let n = nothing as *const () as usize;
        let mut t = base();
        t.extend([n, n, n, n, n]); // 3..7
        t.push(hotspot_now as *const () as usize); // 8
        *out = new_obj(leak_table(t), None);
        OK
    }
    unsafe extern "system" fn get_perf(_: Obj, out: *mut Obj) -> i32 {
        let n = nothing as *const () as usize;
        let mut t = base();
        t.extend(std::iter::repeat_n(n, 15)); // 3..17
        t.push(current_metrics as *const () as usize); // 18
        t.extend([n, n]); // 19, 20
        t.push(supported_metrics as *const () as usize); // 21
        *out = new_obj(leak_table(t), None);
        OK
    }
    unsafe extern "C" fn init(version: u64, out: *mut Obj) -> i32 {
        assert!(version == SDK_VERSION || version == OLDER, "asked for {version:x}");
        let n = nothing as *const () as usize;
        // IADLXSystem has no Acquire/Release: GetGPUs is at 1,
        // Get3DSettingsServices at 7, GetPerformanceMonitoringServices at 9.
        let t = vec![
            n,
            get_gpus as *const () as usize,
            n,
            n,
            n,
            n,
            n,
            get_services as *const () as usize,
            n,
            get_perf as *const () as usize,
        ];
        // The system object is never released, so don't count it.
        *out = Box::into_raw(Box::new(Fake {
            table: leak_table(t),
            feature: None,
        })) as Obj;
        OK
    }
    /// A driver whose 3D settings come back with an error and an object.
    unsafe extern "system" fn get_services_failing(sys: Obj, out: *mut Obj) -> i32 {
        get_services(sys, out);
        6
    }
    unsafe extern "C" fn init_failing_services(_: u64, out: *mut Obj) -> i32 {
        let n = nothing as *const () as usize;
        let mut t = vec![n; 10];
        t[7] = get_services_failing as *const () as usize;
        *out = Box::into_raw(Box::new(Fake {
            table: leak_table(t),
            feature: None,
        })) as Obj;
        OK
    }
    unsafe extern "C" fn terminate() -> i32 {
        with(|s| s.terminated = true);
        OK
    }
    unsafe extern "C" fn old_driver(_: u64, _: *mut Obj) -> i32 {
        BAD_VER
    }
    /// A driver with ADLX 1.4.0.0 inside.
    const OLDER: u64 = (1 << 48) | (4 << 32);
    unsafe extern "C" fn query_older(v: *mut u64) -> i32 {
        *v = OLDER;
        OK
    }

    #[test]
    fn apply_and_undo_like_a_preset() {
        {
            let adlx = unsafe { Adlx::open(init, terminate, None) }.unwrap();
            let gpus = adlx.gpus().unwrap();
            assert_eq!(gpus.len(), 1);
            assert_eq!(gpus[0].name, "AMD Radeon RX 7800 XT");
            assert_eq!(gpus[0].id, "7");
            let g = &gpus[0];

            let before_al = adlx.read(g, Feature::AntiLag).unwrap().unwrap();
            let before_vs = adlx.read(g, Feature::VSync).unwrap().unwrap();
            let before_cap = adlx.read(g, Feature::FrameCap).unwrap().unwrap();
            assert_eq!(before_vs.value, Some(1));
            assert_eq!(
                before_cap,
                State {
                    on: false,
                    value: Some(60)
                }
            );

            assert!(adlx.write(g, Feature::AntiLag, State { on: true, value: None }).unwrap());
            assert!(adlx.write(g, Feature::Chill, State { on: false, value: None }).unwrap());
            assert!(adlx.write(g, Feature::VSync, State { on: false, value: Some(0) }).unwrap());
            assert!(adlx
                .write(
                    g,
                    Feature::FrameCap,
                    State {
                        on: true,
                        value: Some(1000)
                    }
                )
                .unwrap());
            let s = with(|s| *s);
            assert!(s.anti_lag && !s.chill && s.cap_on);
            assert_eq!(s.vsync_mode, 0);
            assert_eq!(s.cap_fps, 300, "cap kept inside the driver's range");

            adlx.write(g, Feature::AntiLag, before_al).unwrap();
            adlx.write(g, Feature::VSync, before_vs).unwrap();
            adlx.write(g, Feature::FrameCap, before_cap).unwrap();
            let s = with(|s| *s);
            assert!(!s.anti_lag && !s.cap_on);
            assert_eq!(s.vsync_mode, 1);
            assert_eq!(s.cap_fps, 60, "the old fps comes back with the switch");

            // Enhanced Sync sits at its own place in the table (getter 7).
            assert!(adlx.write(g, Feature::EnhancedSync, State { on: true, value: None }).unwrap());
            assert!(with(|s| s.enhanced_sync));
            assert_eq!(adlx.read(g, Feature::EnhancedSync).unwrap(), Some(State { on: true, value: None }));

            with(|s| s.boost_supported_off = true);
            assert_eq!(adlx.read(g, Feature::Boost).unwrap(), None);
            assert!(!adlx.write(g, Feature::Boost, State { on: true, value: None }).unwrap());
        }
        let s = with(|s| *s);
        assert_eq!(s.live, 0, "every interface was released");
        assert!(s.terminated);
    }

    #[test]
    fn asks_an_older_driver_for_its_own_version() {
        assert_eq!(version_to_ask(None), SDK_VERSION);
        assert_eq!(version_to_ask(Some(0)), SDK_VERSION);
        assert_eq!(version_to_ask(Some(OLDER)), OLDER);
        assert_eq!(version_to_ask(Some(SDK_VERSION + 5)), SDK_VERSION);
        // `init` checks it was asked for OLDER or SDK_VERSION.
        let adlx = unsafe { Adlx::open(init, terminate, Some(query_older)) }.unwrap();
        drop(adlx);
    }

    /// Regression: an object that came with an error was never released.
    #[test]
    fn failed_open_releases_and_shuts_down() {
        with(|s| {
            s.live = 0;
            s.terminated = false;
        });
        assert!(unsafe { Adlx::open(init_failing_services, terminate, None) }.is_err());
        assert_eq!(with(|s| s.live), 0, "the 3D settings object was released");
        assert!(with(|s| s.terminated), "ADLX was shut down");
    }

    #[test]
    fn old_driver_says_update() {
        let e = unsafe { Adlx::open(old_driver, terminate, None) }.err().unwrap();
        assert!(e.contains("too old"), "{e}");
    }

    #[test]
    fn hotspot_reading_releases_everything() {
        {
            let adlx = unsafe { Adlx::open(init, terminate, None) }.unwrap();
            let gpus = adlx.gpus().unwrap();
            let monitor = adlx.monitor().unwrap();
            assert_eq!(adlx.hotspot(&monitor, &gpus[0]), Some(91.5));
            assert_eq!(adlx.hotspot(&monitor, &gpus[0]), Some(91.5));
        }
        assert_eq!(with(|s| s.live), 0, "every interface was released");
    }
}
