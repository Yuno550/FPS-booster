//! What kind of computer this is (desktop, laptop or gaming laptop) and
//! whether it has a graphics card at all. The scan's advice depends on both:
//! a laptop on battery, or a desktop with the screen plugged into the
//! motherboard, loses far more fps than any registry setting.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::gpu::{detect, Vendor};
use crate::model::GpuReading;

/// The three kinds of computer the advice is split by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum DeviceKind {
    Desktop,
    Laptop,
    /// A laptop with its own NVIDIA, AMD or Intel Arc graphics chip.
    GamingLaptop,
}

impl DeviceKind {
    pub fn label(self) -> &'static str {
        match self {
            DeviceKind::Desktop => "Desktop PC",
            DeviceKind::Laptop => "Laptop",
            DeviceKind::GamingLaptop => "Gaming laptop",
        }
    }
    pub fn is_portable(self) -> bool {
        self != DeviceKind::Desktop
    }
}

/// Is the PC plugged in? From Windows' GetSystemPowerStatus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PowerSource {
    pub on_battery: bool,
    /// 0 to 100, None if Windows doesn't know.
    pub percent: Option<u8>,
    /// Windows' battery saver (energy saver on Windows 11) is on.
    pub saver_on: bool,
}

/// What Windows tells us about the case and battery.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeviceReading {
    /// SMBIOS chassis types from Win32_SystemEnclosure, like 3 (desktop) or 10 (notebook).
    pub chassis_types: Vec<u32>,
    /// Win32_Battery lists at least one battery.
    pub has_battery: bool,
    /// None when Windows wouldn't say (or on a desktop with no battery).
    pub power: Option<PowerSource>,
}

/// SMBIOS chassis types that mean "you can carry it": portable, laptop,
/// notebook, hand held, sub notebook, tablet, convertible, detachable.
const PORTABLE: [u32; 8] = [8, 9, 10, 11, 14, 30, 31, 32];
/// Types that mean "it sits on a desk": desktop, low profile, pizza box,
/// mini tower, tower, all in one, space-saving, lunch box, main server chassis,
/// rack mount, sealed-case PC, mini PC, stick PC.
const DESKTOP: [u32; 13] = [3, 4, 5, 6, 7, 13, 15, 16, 17, 23, 24, 35, 36];

/// True for laptops. The case type decides first, because a desktop with a
/// UPS plugged in by USB also lists a battery.
pub fn is_portable(reading: &DeviceReading) -> bool {
    if reading.chassis_types.iter().any(|c| PORTABLE.contains(c)) {
        return true;
    }
    if reading.chassis_types.iter().any(|c| DESKTOP.contains(c)) {
        return false;
    }
    reading.has_battery
}

/// True only when the case type itself says desktop (and nothing says
/// laptop). Stricter than `!is_portable`: a PC that lists no case type and
/// no battery isn't counted, so a fix that's only for desktops never lands
/// on a laptop that reports its case badly.
pub fn is_known_desktop(reading: &DeviceReading) -> bool {
    !reading.chassis_types.iter().any(|c| PORTABLE.contains(c)) && reading.chassis_types.iter().any(|c| DESKTOP.contains(c))
}

/// True for a separate graphics chip: any NVIDIA GeForce or RTX, AMD Radeon RX
/// or Pro, Intel Arc A or B series. Built-in graphics (Intel UHD, Iris Xe,
/// Arc on Core Ultra, AMD Radeon Graphics or 780M) don't count.
pub fn is_dedicated(name: &str) -> bool {
    let caps = detect(name);
    match caps.vendor {
        Vendor::Nvidia | Vendor::Amd | Vendor::Intel => !caps.integrated,
        Vendor::Other => false,
    }
}

/// True for graphics built into the CPU that we recognise: Intel UHD, Iris,
/// Arc on Core Ultra, AMD Radeon Graphics or 780M. Not "Microsoft Basic
/// Display Adapter" (a missing driver) or a virtual screen from a streaming app.
pub fn is_built_in(name: &str) -> bool {
    let caps = detect(name);
    caps.integrated && caps.vendor != Vendor::Other
}

/// The PC has no graphics card, only built-in graphics. False when the GPUs
/// couldn't be read, or when one has no driver (it might be a card).
pub fn only_built_in(gpus: &[GpuReading]) -> bool {
    dedicated_gpu(gpus).is_none()
        && gpus.iter().any(|g| is_built_in(&g.name))
        && !gpus.iter().any(|g| g.name.contains("Basic Display") || g.name.contains("Basic Render"))
}

/// Both built-in graphics and a graphics card, like most gaming laptops.
/// Windows picks one of the two for each app, and sometimes picks the
/// slow one for a game.
pub fn has_two_gpus(gpus: &[GpuReading]) -> bool {
    dedicated_gpu(gpus).is_some() && gpus.iter().any(|g| is_built_in(&g.name))
}

/// A pretend graphics adapter: a virtual machine's (Hyper-V, VMware,
/// VirtualBox), a remote desktop's, or a streaming app's virtual screen.
/// Games can't run on it, so it's never picked as the main GPU.
pub fn is_virtual(name: &str) -> bool {
    let l = name.to_lowercase();
    ["hyper-v", "virtual", "vmware", "vbox", "virtualbox", "parallels", "qxl", "red hat", "remote display", "citrix", "spacedesk"]
        .iter()
        .any(|w| l.contains(w))
}

/// An all-in-one PC: the screen is built in, so there's no cable to move.
pub fn is_all_in_one(reading: &DeviceReading) -> bool {
    reading.chassis_types.contains(&13)
}

/// The separate graphics chip, if there is one.
pub fn dedicated_gpu(gpus: &[GpuReading]) -> Option<&GpuReading> {
    gpus.iter().find(|g| is_dedicated(&g.name))
}

pub fn kind(reading: &DeviceReading, gpus: &[GpuReading]) -> DeviceKind {
    match (is_portable(reading), dedicated_gpu(gpus).is_some()) {
        (false, _) => DeviceKind::Desktop,
        (true, true) => DeviceKind::GamingLaptop,
        (true, false) => DeviceKind::Laptop,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(name: &str) -> GpuReading {
        GpuReading {
            name: name.into(),
            driver_version: String::new(),
            driver_date: None,
        }
    }

    fn reading(chassis: &[u32], battery: bool) -> DeviceReading {
        DeviceReading {
            chassis_types: chassis.to_vec(),
            has_battery: battery,
            power: None,
        }
    }

    #[test]
    fn case_type_wins_over_battery() {
        assert!(is_portable(&reading(&[10], false)), "notebook");
        assert!(is_portable(&reading(&[31], true)), "convertible");
        assert!(!is_portable(&reading(&[3], true)), "desktop with a UPS is still a desktop");
        assert!(is_portable(&reading(&[], true)), "unknown case: go by the battery");
        assert!(is_portable(&reading(&[2], true)), "type 2 means unknown");
        assert!(!is_portable(&reading(&[1], false)));
    }

    #[test]
    fn dedicated_or_built_in() {
        for name in [
            "NVIDIA GeForce RTX 4060 Laptop GPU",
            "NVIDIA GeForce GTX 1650",
            "NVIDIA GeForce MX450",
            "AMD Radeon RX 7600S",
            "AMD Radeon RX 6700 XT",
            "Intel(R) Arc(TM) A770 Graphics",
            "Intel(R) Arc(TM) B580 Graphics",
            "Intel(R) Arc(TM) B570 Graphics",
            "Intel(R) Arc(TM) A370M Graphics",
            "Intel(R) Arc(TM) Pro B50 Graphics",
        ] {
            assert!(is_dedicated(name), "{name}");
        }
        for name in [
            "Intel(R) UHD Graphics 620",
            "Intel(R) Iris(R) Xe Graphics",
            "Intel(R) Arc(TM) Graphics",
            "Intel(R) Arc(TM) 140V GPU (16GB)",
            "Intel(R) Arc(TM) 140T GPU (16GB)",
            "Intel(R) Arc(TM) B370 Graphics",
            "Intel(R) Arc(TM) B390 Graphics",
            "AMD Radeon(TM) Graphics",
            "AMD Radeon 780M Graphics",
            "Microsoft Basic Display Adapter",
        ] {
            assert!(!is_dedicated(name), "{name}");
        }
    }

    #[test]
    fn built_in_only() {
        assert!(only_built_in(&[gpu("Intel(R) Iris(R) Xe Graphics")]));
        assert!(only_built_in(&[gpu("Parsec Virtual Display Adapter"), gpu("AMD Radeon(TM) Graphics")]));
        assert!(!only_built_in(&[gpu("Microsoft Basic Display Adapter")]), "missing driver, could be a card");
        assert!(!only_built_in(&[gpu("Intel(R) UHD Graphics 770"), gpu("Microsoft Basic Display Adapter")]));
        assert!(!only_built_in(&[gpu("Intel(R) UHD Graphics"), gpu("NVIDIA GeForce RTX 4060")]));
        assert!(!only_built_in(&[]));
        assert!(!is_built_in("Parsec Virtual Display Adapter"));
        for v in ["Microsoft Hyper-V Video", "VMware SVGA 3D", "VirtualBox Graphics Adapter (WDDM)", "Microsoft Remote Display Adapter", "Red Hat QXL controller"] {
            assert!(is_virtual(v), "{v}");
        }
        for real in ["NVIDIA GeForce RTX 4070", "Intel(R) UHD Graphics 620", "AMD Radeon(TM) Graphics", "Microsoft Basic Display Adapter"] {
            assert!(!is_virtual(real), "{real}");
        }
    }

    #[test]
    fn three_kinds() {
        let rtx = [gpu("Intel(R) UHD Graphics"), gpu("NVIDIA GeForce RTX 4070 Laptop GPU")];
        let igpu = [gpu("Intel(R) Iris(R) Xe Graphics")];
        assert_eq!(kind(&reading(&[3], false), &rtx), DeviceKind::Desktop);
        assert_eq!(kind(&reading(&[3], false), &igpu), DeviceKind::Desktop);
        assert_eq!(kind(&reading(&[10], true), &rtx), DeviceKind::GamingLaptop);
        assert_eq!(kind(&reading(&[10], true), &igpu), DeviceKind::Laptop);
    }
    #[test]
    fn only_a_desktop_case_counts_as_a_known_desktop() {
        assert!(is_known_desktop(&reading(&[3], false)));
        assert!(is_known_desktop(&reading(&[35], true)), "a desktop with a UPS");
        assert!(!is_known_desktop(&reading(&[10], false)));
        assert!(!is_known_desktop(&reading(&[3, 10], false)), "anything that says laptop wins");
        assert!(!is_known_desktop(&reading(&[], false)), "no case type: not known");
        assert!(!is_known_desktop(&reading(&[2], false)), "Unknown");
    }

}
