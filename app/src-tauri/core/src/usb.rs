//! The USB port finder: which port your mouse and keyboard are in, and
//! whether a better one is free.
//!
//! What Windows can tell (and this reads):
//! - Which USB controller each device hangs off, and who made it (Intel or
//!   AMD on the motherboard, or an extra chip like ASMedia).
//! - Whether a hub sits in between (a monitor's USB ports, a desk hub, a
//!   keyboard with a USB port on it, or a hub chip inside the case).
//! - The port number on that hub, and the speed the device is running at.
//! - How often the device asks to be read (its polling rate), from the
//!   device's own description of itself.
//! - What else shares the same controller, like a webcam or a USB drive.
//!
//! What Windows can't tell:
//! - Which hole on the case is which. It knows "port 3 on the Intel
//!   controller", not "top left on the back". So the app shows where the
//!   device is now; move it, press Refresh, and the badge updates.
//! - The real delay from a click to the screen. That needs a camera or a
//!   special tester. Ports on the same controller with no hub are as fast
//!   as each other.
//!
//! The rules here are plain and kept honest: a hub adds a step and shares
//! its bandwidth, and a webcam or drive on the same controller competes
//! with your mouse for it. Neither is a big deal on its own, so the badge
//! only says "Move it" for a hub and "Good" for the rest. A keyboard's own
//! hub (for the USB port on it) isn't counted, and a hub chip inside the PC
//! is only "Good": on many laptops every port goes through one.
//!
//! None of this calls Windows. The app hands over a flat list of device
//! nodes (what Device Manager shows under "Devices by connection") and this
//! works out the rest, so it's tested anywhere.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

/// The speed a USB device runs at right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Speed {
    /// 1.5 Mbps, USB 1.0. Old or cheap mice and keyboards.
    Low,
    /// 12 Mbps, USB 1.1. Most gaming mice and keyboards, even at 1000 Hz.
    Full,
    /// 480 Mbps, USB 2.0. Mice and keyboards that poll faster than 1000 Hz.
    High,
    /// 5 Gbps or more, USB 3.
    Super,
}

impl Speed {
    /// Windows' number for it (USB_DEVICE_SPEED in usbspec.h).
    pub fn from_windows(n: u8) -> Option<Speed> {
        match n {
            0 => Some(Speed::Low),
            1 => Some(Speed::Full),
            2 => Some(Speed::High),
            3 => Some(Speed::Super),
            _ => None,
        }
    }
}

/// One device node, as Windows lists it. Only reads, nothing judged yet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Node {
    /// Windows' instance id, like `USB\VID_046D&PID_C08B\6D8A3B7E3135`.
    pub id: String,
    /// The node it's plugged into, by id. None at the top of the tree.
    pub parent: Option<String>,
    /// The driver's service name, like `USBXHCI`, `USBHUB3`, `mouhid`.
    pub service: String,
    /// Device Manager's group, like `Mouse`, `Keyboard`, `Camera`, `USB`.
    pub class: String,
    /// The friendly name or description Windows shows.
    pub name: String,
    /// The name the device reports about itself, like "G502 HERO Gaming Mouse".
    pub bus_name: String,
    /// Its port number on the hub it's plugged into (USB devices only).
    pub port: Option<u32>,
    /// Filled in by the app for USB devices, by asking their hub.
    pub speed: Option<Speed>,
    /// How often it asks to be read, in milliseconds. Filled in like speed.
    pub poll_ms: Option<f64>,
    /// Whether Windows says it can be unplugged (the "removable" capability,
    /// set from the port it's on). Built-in parts, like a laptop's own
    /// keyboard or a hub chip inside a PC or a keyboard, say false. None when
    /// Windows doesn't say.
    pub removable: Option<bool>,
}

/// Who made a USB controller.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum Maker {
    /// Part of the Intel chipset or CPU.
    Intel,
    /// Part of the AMD chipset or CPU.
    Amd,
    /// An extra chip the motherboard or a card adds, like ASMedia.
    Extra(String),
    /// Couldn't tell.
    Unknown,
}

impl Maker {
    fn from_controller_id(id: &str) -> Maker {
        let up = id.to_ascii_uppercase();
        let Some(at) = up.find("VEN_") else { return Maker::Unknown };
        let vendor = up.get(at + 4..at + 8).unwrap_or("");
        match vendor {
            "8086" => Maker::Intel,
            "1022" => Maker::Amd,
            "1B21" => Maker::Extra("ASMedia".into()),
            "1106" => Maker::Extra("VIA".into()),
            "1912" => Maker::Extra("Renesas".into()),
            "1B6F" => Maker::Extra("Etron".into()),
            "1B73" => Maker::Extra("Fresco Logic".into()),
            "10DE" => Maker::Extra("NVIDIA".into()),
            _ => Maker::Unknown,
        }
    }

    fn is_main(&self) -> bool {
        matches!(self, Maker::Intel | Maker::Amd)
    }

    fn label(&self) -> String {
        match self {
            Maker::Intel => "Intel".into(),
            Maker::Amd => "AMD".into(),
            Maker::Extra(name) => format!("{name} (extra chip)"),
            Maker::Unknown => "Unknown maker".into(),
        }
    }
}

/// The badge next to a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
pub enum Verdict {
    /// Straight into a port on the main controller, nothing busy beside it.
    Best,
    /// Fine, with a small thing that could be better.
    Good,
    /// Through a hub: move it to a port on the PC itself.
    Move,
    /// Not on USB (Bluetooth or the old round PS/2 plug), so there's no port to pick.
    NotUsb,
}

/// One USB controller on the PC, and what's on it.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Controller {
    /// A short label for it, like "Controller 1".
    pub label: String,
    pub name: String,
    pub maker: String,
    pub main: bool,
    /// Names of the devices plugged into it.
    pub devices: Vec<String>,
    /// The busy ones among them (webcam, drive...), in plain words.
    pub busy: Vec<String>,
}

/// One mouse, keyboard or wireless receiver.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct Device {
    /// The USB node's id, so the screen can tell devices apart between refreshes.
    pub id: String,
    /// Maker and model ids (USB\\VID_xxxx&PID_xxxx), the same in every port.
    /// Most mice have no serial number, so Windows gives them a new `id` in a
    /// new port; this is how the screen still knows it's the same one.
    pub model: String,
    /// Where it is, exactly: every hub and controller above it and the port
    /// number, by their ids. Two hubs can share a name, so names won't do.
    pub place: String,
    pub name: String,
    pub mouse: bool,
    pub keyboard: bool,
    pub wireless: bool,
    /// The controller's label from `UsbReport::controllers`, when it's on USB.
    pub controller: Option<String>,
    pub port: Option<u32>,
    /// Hubs between it and the PC, closest to the device first. A keyboard's
    /// own built-in hub is left out.
    pub hubs: Vec<String>,
    pub speed: Option<Speed>,
    /// How many times a second it asks to be read.
    pub poll_hz: Option<u32>,
    pub verdict: Verdict,
    /// Why it got that badge, one plain sentence each.
    pub reasons: Vec<String>,
    /// What to do, if anything.
    pub tip: Option<String>,
    /// A heads-up for a 4000 or 8000 Hz mouse on a CPU with few threads.
    /// Advice only: TweakHawk can't change the mouse's rate.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub fast_poll_note: Option<String>,
}

/// Polling rates from here up keep the CPU busy reading the mouse.
pub const FAST_POLL_HZ: u32 = 4000;
/// CPUs with this many threads or fewer get the heads-up.
pub const FEW_THREADS: u32 = 12;

/// Adds the heads-up to each mouse that polls at 4000 Hz or more when the
/// CPU has `threads` threads or fewer. `threads` 0 = unknown: no note.
pub fn note_fast_polling(report: &mut UsbReport, threads: u32) {
    if threads == 0 || threads > FEW_THREADS {
        return;
    }
    for d in report.devices.iter_mut().filter(|d| d.mouse) {
        if let Some(hz) = d.poll_hz.filter(|hz| *hz >= FAST_POLL_HZ) {
            d.fast_poll_note = Some(format!(
                "At {hz} Hz your CPU reads the mouse {hz} times a second. On a CPU with {threads} threads that can cost fps in busy games. If games stutter, try 1000 or 2000 Hz in the mouse's own app and compare."
            ));
        }
    }
}

/// Everything the USB screen shows.
#[derive(Debug, Clone, PartialEq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct UsbReport {
    pub devices: Vec<Device>,
    pub controllers: Vec<Controller>,
    /// The hubs your mice, keyboards and receivers are on, and whether
    /// Windows may turn each off to save power (see `hub_power`). Empty
    /// until the app fills it in.
    #[cfg_attr(feature = "serde", serde(default))]
    pub hub_power: Vec<HubPower>,
}

fn lower(s: &str) -> String {
    s.to_ascii_lowercase()
}

fn is_root_hub(n: &Node) -> bool {
    lower(&n.id).starts_with("usb\\root_hub")
}

/// A USB hub, the root hub inside a controller included.
pub fn is_hub(n: &Node) -> bool {
    if is_root_hub(n) {
        return true;
    }
    let service = lower(&n.service);
    matches!(
        service.as_str(),
        "usbhub" | "usbhub3" | "iusb3hub" | "amdhub3" | "nusb3hub" | "asmthub3"
    ) || (lower(&n.class) == "usb" && lower(&n.name).contains("hub") && !lower(&n.name).contains("controller"))
}

/// A mouse or keyboard part, as Device Manager groups them.
fn is_input(n: &Node) -> bool {
    n.class.eq_ignore_ascii_case("Mouse") || n.class.eq_ignore_ascii_case("Keyboard")
}

fn is_usb_node(n: &Node) -> bool {
    lower(&n.id).starts_with("usb\\")
}

/// The name to show for a device: what it calls itself, else what Windows calls it.
fn display_name(n: &Node) -> String {
    let own = n.bus_name.trim();
    if !own.is_empty() {
        return own.to_string();
    }
    n.name.trim().to_string()
}

const WIRELESS_WORDS: [&str; 8] = ["receiver", "wireless", "dongle", "lightspeed", "unifying", "2.4g", "nano", "bolt"];

fn sounds_wireless(names: &[&str]) -> bool {
    names.iter().any(|n| {
        let n = lower(n);
        WIRELESS_WORDS.iter().any(|w| n.contains(w))
    })
}

/// Where a mouse or keyboard part sits inside its USB device, from ids like
/// `HID\VID_1532&PID_0084&MI_01&COL02\...`: (interface, collection). No MI_
/// means the device's only interface, no COL its only collection: both 0.
fn part_rank(id: &str) -> (u32, u32) {
    let id = lower(id);
    let after = |tag: &str| -> u32 {
        id.find(tag)
            .and_then(|at| id.get(at + tag.len()..at + tag.len() + 2))
            .and_then(|digits| u32::from_str_radix(digits, 16).ok())
            .unwrap_or(0)
    };
    (after("&mi_"), after("&col"))
}

/// Mouse, keyboard or both, for a USB device, from all its mouse and
/// keyboard parts: (is a mouse, rank from `part_rank`) each.
///
/// A gaming keyboard often has a mouse part for its macro keys, and a gaming
/// mouse a keyboard part for its extra buttons. So when a wired device has
/// both, its own name decides if it says "mouse" or "keyboard", and else its
/// first part (interface 0, the one a PC's BIOS uses at startup) does. A
/// keyboard first is a keyboard; a mouse first is a mouse with extra keys.
/// A wireless receiver keeps both: one receiver often serves a mouse and a
/// keyboard together.
fn kind_of(name: &str, parts: &[(bool, (u32, u32))], wireless: bool) -> (bool, bool) {
    let mouse = parts.iter().any(|p| p.0);
    let keyboard = parts.iter().any(|p| !p.0);
    if !(mouse && keyboard) || wireless {
        return (mouse, keyboard);
    }
    let name = lower(name);
    let says_keyboard = name.contains("keyboard") || name.contains("keypad");
    let says_mouse = name.contains("mouse");
    let is_mouse = if says_keyboard != says_mouse {
        says_mouse
    } else {
        parts.iter().min_by_key(|p| p.1).is_none_or(|p| p.0)
    };
    (is_mouse, true)
}

struct Tree<'a> {
    nodes: &'a [Node],
}

impl<'a> Tree<'a> {
    fn get(&self, id: &str) -> Option<&'a Node> {
        self.nodes.iter().find(|n| n.id.eq_ignore_ascii_case(id))
    }

    fn parent(&self, n: &Node) -> Option<&'a Node> {
        self.get(n.parent.as_deref()?)
    }

    /// Walks up from a node, itself first. Stops on a loop.
    fn up(&self, n: &'a Node) -> Vec<&'a Node> {
        let mut out = vec![n];
        let mut at = n;
        while let Some(p) = self.parent(at) {
            if out.iter().any(|seen| seen.id.eq_ignore_ascii_case(&p.id)) || out.len() > 64 {
                break;
            }
            out.push(p);
            at = p;
        }
        out
    }

    fn children(&self, n: &Node) -> impl Iterator<Item = &'a Node> + '_ {
        let id = n.id.clone();
        self.nodes
            .iter()
            .filter(move |c| c.parent.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(&id)))
    }

    /// Everything under a node (not the node itself).
    fn below(&self, n: &'a Node) -> Vec<&'a Node> {
        let mut out = Vec::new();
        let mut todo: Vec<&Node> = self.children(n).collect();
        while let Some(c) = todo.pop() {
            if out.len() > 512 || out.iter().any(|seen: &&Node| seen.id.eq_ignore_ascii_case(&c.id)) {
                continue;
            }
            out.push(c);
            todo.extend(self.children(c));
        }
        out
    }

    /// The physical USB device a node belongs to: the last USB node before
    /// the first hub, walking up.
    fn physical(&self, n: &'a Node) -> Option<&'a Node> {
        let chain = self.up(n);
        let mut last_usb = None;
        for node in chain {
            if is_hub(node) {
                return last_usb;
            }
            if is_usb_node(node) {
                last_usb = Some(node);
            }
        }
        None
    }

    /// The controller over a hub chain: the parent of the root hub.
    fn controller_of(&self, n: &'a Node) -> Option<&'a Node> {
        let root = self.up(n).into_iter().find(|x| is_root_hub(x))?;
        self.parent(root)
    }
}

/// What a busy device is, in plain words, if it's busy.
fn busy_kind(dev: &Node, below: &[&Node]) -> Option<&'static str> {
    // A Bluetooth radio lists a "network" under it (Personal Area Network)
    // that's idle on nearly every PC, so the radio never counts as busy.
    if dev.class.eq_ignore_ascii_case("Bluetooth") || lower(&dev.service) == "bthusb" {
        return None;
    }
    let all: Vec<&Node> = std::iter::once(dev).chain(below.iter().copied()).collect();
    let has = |class: &str| all.iter().any(|n| n.class.eq_ignore_ascii_case(class));
    let named = |words: &[&str]| {
        all.iter().any(|n| {
            let text = lower(&format!("{} {}", n.name, n.bus_name));
            words.iter().any(|w| text.contains(w))
        })
    };
    if named(&["capture", "elgato", "cam link", "hd60"]) {
        Some("capture card")
    } else if has("Camera") || has("Image") {
        Some("webcam")
    } else if has("DiskDrive") || lower(&dev.service) == "usbstor" || lower(&dev.service) == "uaspstor" {
        Some("USB drive")
    } else if has("Net") {
        Some("USB network adapter")
    } else if named(&["oculus", "quest", "vive", "index hmd", "valve index"]) {
        Some("VR headset")
    } else {
        None
    }
}

/// Polls per second from the interval a device asks for.
fn poll_hz(ms: f64) -> Option<u32> {
    (ms.is_finite() && ms > 0.0).then(|| (1000.0 / ms).round() as u32)
}

fn speed_words(s: Speed) -> &'static str {
    match s {
        Speed::Low => "USB 1.0 speed",
        Speed::Full => "USB 1.1 speed",
        Speed::High => "USB 2.0 speed",
        Speed::Super => "USB 3 speed",
    }
}

/// Turns the device list into the USB screen: every mouse, keyboard and
/// wireless receiver, the controllers, and a badge for each device.
pub fn report(nodes: &[Node]) -> UsbReport {
    let tree = Tree { nodes };

    // Controllers, in the order Windows lists them.
    let mut controller_nodes: Vec<&Node> = Vec::new();
    for root in nodes.iter().filter(|n| is_root_hub(n)) {
        if let Some(c) = tree.parent(root) {
            if !controller_nodes.iter().any(|x| x.id.eq_ignore_ascii_case(&c.id)) {
                controller_nodes.push(c);
            }
        }
    }
    let label_of = |c: &Node| -> String {
        let i = controller_nodes.iter().position(|x| x.id.eq_ignore_ascii_case(&c.id)).unwrap_or(0);
        format!("Controller {}", i + 1)
    };

    // Every physical USB device straight under a hub, with its controller.
    let physical: Vec<&Node> = nodes
        .iter()
        .filter(|n| is_usb_node(n) && !is_hub(n) && tree.parent(n).is_some_and(is_hub))
        .collect();

    let mut controllers: Vec<Controller> = controller_nodes
        .iter()
        .map(|c| {
            let maker = Maker::from_controller_id(&c.id);
            Controller {
                label: label_of(c),
                name: display_name(c),
                maker: maker.label(),
                main: maker.is_main(),
                devices: Vec::new(),
                busy: Vec::new(),
            }
        })
        .collect();
    for dev in &physical {
        let Some(c) = tree.controller_of(dev) else { continue };
        let label = label_of(c);
        let Some(slot) = controllers.iter_mut().find(|x| x.label == label) else {
            continue;
        };
        slot.devices.push(display_name(dev));
        if let Some(kind) = busy_kind(dev, &tree.below(dev)) {
            slot.busy.push(format!("{} ({kind})", display_name(dev)));
        }
    }
    let has_main_controller = controllers.iter().any(|c| c.main);
    let has_quiet_main = controllers.iter().any(|c| c.main && c.busy.is_empty());

    // Mice and keyboards, grouped by the physical device they belong to.
    let mut devices: Vec<Device> = Vec::new();
    for input in nodes.iter().filter(|n| is_input(n)) {
        let is_mouse = input.class.eq_ignore_ascii_case("Mouse");
        let chain = tree.up(input);
        let ids: Vec<String> = chain.iter().map(|n| lower(&n.id)).collect();
        // Bluetooth first: the radio is often a USB device itself (most
        // desktop and laptop radios are), so a Bluetooth mouse has USB above it.
        let bluetooth = ids.iter().any(|id| {
            id.starts_with("bthenum") || id.starts_with("bthledevice") || id.starts_with("bthle\\") || id.starts_with("bthhfenum")
        }) || chain.iter().skip(1).any(|n| lower(&n.service).starts_with("bth"));
        let on_usb = !bluetooth && chain.iter().any(|n| is_usb_node(n));
        if !on_usb {
            // Bluetooth or PS/2 still count; virtual ones (remote desktop,
            // virtual machines) don't.
            let ps2 = ids.iter().any(|id| id.starts_with("acpi\\pnp03") || id.starts_with("acpi\\pnp0f"))
                || matches!(lower(&input.service).as_str(), "i8042prt");
            if !(bluetooth || ps2) {
                continue;
            }
            // One Bluetooth device: the highest Bluetooth node that's still its
            // own (BTHENUM\... or BTHLE\Dev_...), not the radio's shared
            // BTH\MS_BTHLE root, which every device on the radio sits under.
            let top = chain
                .iter()
                .take_while(|n| !lower(&n.id).starts_with("bth\\") && !lower(&n.id).starts_with("usb\\"))
                .filter(|n| lower(&n.id).starts_with("bth"))
                .last()
                .copied()
                .unwrap_or(input);
            let key = if bluetooth { top.id.clone() } else { input.id.clone() };
            if let Some(d) = devices.iter_mut().find(|d| d.id.eq_ignore_ascii_case(&key)) {
                d.mouse |= is_mouse;
                d.keyboard |= !is_mouse;
                continue;
            }
            let name = if bluetooth { display_name(top) } else { display_name(input) };
            devices.push(Device {
                model: key.clone(),
                place: key.clone(),
                id: key,
                name: if name.is_empty() { "Bluetooth device".into() } else { name },
                mouse: is_mouse,
                keyboard: !is_mouse,
                wireless: bluetooth,
                controller: None,
                port: None,
                hubs: Vec::new(),
                speed: None,
                poll_hz: None,
                verdict: Verdict::NotUsb,
                reasons: vec![if bluetooth {
                    "Connected by Bluetooth, so it doesn't use a USB port.".into()
                } else {
                    "Plugged into the round PS/2 port, not USB.".into()
                }],
                tip: None,
                fast_poll_note: None,
            });
            continue;
        }

        let Some(dev) = tree.physical(input) else { continue };
        // The first part found brings in the whole device, all parts at once.
        if devices.iter().any(|d| d.id.eq_ignore_ascii_case(&dev.id)) {
            continue;
        }
        let parts: Vec<(bool, (u32, u32))> = nodes
            .iter()
            .filter(|n| is_input(n) && tree.physical(n).is_some_and(|p| p.id.eq_ignore_ascii_case(&dev.id)))
            .map(|n| (n.class.eq_ignore_ascii_case("Mouse"), part_rank(&n.id)))
            .collect();

        let up = tree.up(dev);
        let on_the_way: Vec<&Node> = up
            .iter()
            .skip(1)
            .take_while(|n| !is_root_hub(n))
            .filter(|n| is_hub(n))
            .copied()
            .collect();
        let controller = tree.controller_of(dev);
        let maker = controller.map(|c| Maker::from_controller_id(&c.id)).unwrap_or(Maker::Unknown);
        let label = controller.map(&label_of);
        let busy: Vec<String> = label
            .as_ref()
            .and_then(|l| controllers.iter().find(|c| &c.label == l))
            .map(|c| c.busy.clone())
            .unwrap_or_default();
        let name = display_name(dev);
        let below = tree.below(dev);
        let names: Vec<&str> = std::iter::once(name.as_str())
            .chain(below.iter().map(|n| n.bus_name.as_str()))
            .chain(below.iter().map(|n| n.name.as_str()))
            .collect();
        let wireless = sounds_wireless(&names);
        let (mouse, keyboard) = kind_of(&name, &parts, wireless);
        let path = hub_path(&tree, dev, &on_the_way, keyboard && !mouse);

        let place = {
            let above: Vec<&str> = up.iter().skip(1).map(|n| n.id.as_str()).collect();
            format!("{}#{}", above.join("|"), dev.port.map_or(String::new(), |p| p.to_string()))
        };
        devices.push(Device {
            id: dev.id.clone(),
            model: model_of(&dev.id),
            place,
            name: if name.is_empty() { "USB device".into() } else { name },
            mouse,
            keyboard,
            wireless,
            controller: label,
            port: dev.port,
            hubs: path.external.iter().chain(&path.internal).cloned().collect(),
            speed: dev.speed,
            poll_hz: dev.poll_ms.and_then(poll_hz),
            verdict: Verdict::Best,
            reasons: Vec::new(),
            tip: None,
            fast_poll_note: None,
        });
        let d = devices.last_mut().expect("just pushed");
        judge(d, &path, &maker, &busy, has_main_controller, has_quiet_main);
    }

    // Mice first, then keyboards, then by name, so the list stays put.
    devices.sort_by(|a, b| b.mouse.cmp(&a.mouse).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    UsbReport { devices, controllers, hub_power: Vec::new() }
}

/// The hubs between a device and its controller, sorted by what they mean.
#[derive(Debug, Default)]
struct HubPath {
    /// The device is part of the PC itself (a laptop's own keyboard): it and
    /// every hub above it say they can't be unplugged.
    built_in: bool,
    /// The device's own hub, inside it, like a keyboard with a USB port on it.
    own: Option<String>,
    /// Hubs inside the PC: a hub chip on the motherboard or in a laptop.
    internal: Vec<String>,
    /// Hubs you can unplug or avoid: a desk hub, a monitor's USB ports.
    external: Vec<String>,
}

/// The maker's id in a USB id, like `046d` in `USB\VID_046D&PID_C08B\...`.
fn vendor(id: &str) -> Option<String> {
    let id = lower(id);
    let at = id.find("vid_")?;
    id.get(at + 4..at + 8).map(str::to_string)
}

/// True when the hub right above a keyboard is part of the keyboard itself,
/// like one with a USB port on it. Only keyboards: a hub above a mouse is
/// nearly always a real one.
///
/// The surest sign: the hub can be unplugged but the keyboard can't be
/// unplugged from the hub, so they're wired inside the same box. When
/// Windows doesn't say, the other devices on the hub decide: each must be
/// the keyboard maker's too and only a plain extra part (its lights, say),
/// not a mouse, keyboard, webcam or headset. Then either of two signs
/// counts: the hub has the keyboard maker's id, or there is such a part on
/// it. A hub with just the keyboard on it and another maker's id could be a
/// desk hub, so it still counts as a hub.
///
/// The maker's id alone isn't enough: a Dell keyboard on a Dell monitor's
/// hub, or a Lenovo one on a Lenovo dock, shares it too. A webcam or another
/// maker's device beside the keyboard shows it's a real hub.
fn own_hub(tree: &Tree, hub: &Node, dev: &Node, keyboard: bool) -> bool {
    if !keyboard || is_root_hub(hub) || !tree.parent(dev).is_some_and(|p| p.id.eq_ignore_ascii_case(&hub.id)) {
        return false;
    }
    if hub.removable == Some(true) && dev.removable == Some(false) {
        return true;
    }
    let Some(maker) = vendor(&dev.id) else {
        return false;
    };
    let others: Vec<&Node> = tree
        .children(hub)
        .filter(|c| is_usb_node(c) && !is_hub(c) && !c.id.eq_ignore_ascii_case(&dev.id))
        .collect();
    let plain = |n: &Node| n.class.is_empty() || n.class.eq_ignore_ascii_case("USB") || n.class.eq_ignore_ascii_case("HIDClass");
    let only_its_own_parts = others.iter().all(|c| {
        vendor(&c.id).as_deref() == Some(maker.as_str()) && plain(c) && tree.below(c).into_iter().all(|n| plain(n) && !is_input(n))
    });
    if !only_its_own_parts {
        return false;
    }
    vendor(&hub.id).as_deref() == Some(maker.as_str()) || !others.is_empty()
}

/// Sorts the hubs above a device (closest first, root hub left out).
/// `keyboard` is true for a keyboard that isn't also a mouse.
///
/// Built in needs a keyboard too: some PCs wrongly say a back port can't be
/// unplugged, and a mouse in one shouldn't lose its advice for that. For the
/// same reason a keyboard straight in a port of the controller only counts
/// as built in when another device on that controller says it can be
/// unplugged, which shows the PC tells its ports apart.
fn hub_path(tree: &Tree, dev: &Node, hubs: &[&Node], keyboard: bool) -> HubPath {
    let ports_told_apart = || {
        tree.parent(dev).is_some_and(|root| {
            tree.children(root)
                .any(|c| is_usb_node(c) && !c.id.eq_ignore_ascii_case(&dev.id) && c.removable == Some(true))
        })
    };
    let mut path = HubPath {
        built_in: keyboard
            && dev.removable == Some(false)
            && hubs.iter().all(|h| h.removable == Some(false))
            && (!hubs.is_empty() || ports_told_apart()),
        ..HubPath::default()
    };
    if path.built_in {
        return path;
    }
    for (i, hub) in hubs.iter().enumerate() {
        if i == 0 && own_hub(tree, hub, dev, keyboard) {
            path.own = Some(display_name(hub));
        } else if hub.removable == Some(false) {
            path.internal.push(display_name(hub));
        } else {
            path.external.push(display_name(hub));
        }
    }
    path
}

fn judge(d: &mut Device, path: &HubPath, maker: &Maker, busy: &[String], has_main: bool, has_quiet_main: bool) {
    let what = match (d.mouse, d.keyboard) {
        (true, true) => "it",
        (true, false) => "your mouse",
        _ => "your keyboard",
    };
    let mut reasons = Vec::new();
    let mut verdict = Verdict::Best;
    let mut tip = None;

    if path.built_in {
        // Nothing to move: only say how it runs.
        reasons.push("It's built into this PC, so there's no port to move it to.".into());
        if let Some(s) = d.speed {
            reasons.push(format!("It runs at {}.", speed_words(s)));
        }
        if let Some(hz) = d.poll_hz {
            reasons.push(format!("It asks to be read {hz} times a second ({hz} Hz)."));
        }
        d.verdict = verdict;
        d.reasons = reasons;
        d.tip = tip;
        return;
    }

    if let Some(first) = path.external.first() {
        verdict = Verdict::Move;
        let more = if d.hubs.len() > 1 {
            format!(" and {} more", d.hubs.len() - 1)
        } else {
            String::new()
        };
        reasons.push(format!(
            "It goes through a hub ({first}{more}), which adds a step and shares its bandwidth."
        ));
        tip = Some(format!(
            "Plug {what} straight into a port on the back of the PC, then press Refresh."
        ));
    } else if let Some(first) = path.internal.first() {
        // A hub chip inside the PC: some of its ports are wired this way,
        // and on many laptops all of them are. Worth a try, not a must.
        verdict = Verdict::Good;
        reasons.push(format!(
            "It goes through a hub inside the PC ({first}). Some ports are wired that way; others may skip it."
        ));
        tip = Some(format!(
            "Try {what} in another port on the PC and press Refresh. If every port shows this hub, that's how the PC is built, and it's fine."
        ));
    } else {
        reasons.push("It's plugged straight into the PC, with no hub in between.".into());
    }
    if let Some(own) = &path.own {
        reasons.push(format!(
            "The hub Windows shows above it ({own}) is part of the device itself, for its own USB port, so it doesn't count."
        ));
    }

    if !maker.is_main() && has_main {
        if verdict == Verdict::Best {
            verdict = Verdict::Good;
        }
        let chip = match maker {
            Maker::Extra(n) => format!("an extra {n} chip"),
            _ => "a controller TweakHawk doesn't know".into(),
        };
        reasons.push(format!("That port is run by {chip}, not your Intel or AMD controller."));
        tip.get_or_insert_with(|| format!("Most PCs have both kinds of port on the back. Try {what} in another one and press Refresh to see if it's on the main controller."));
    } else if maker.is_main() {
        reasons.push(format!("That port is run by your {} controller.", maker.label()));
    }

    if !busy.is_empty() {
        if verdict == Verdict::Best {
            verdict = Verdict::Good;
        }
        reasons.push(format!("It shares its controller with {}.", join_words(busy)));
        if has_quiet_main {
            tip.get_or_insert_with(|| {
                "Another controller has nothing busy on it. Moving the busy device or this one there keeps them apart.".into()
            });
        }
    }

    if let Some(s) = d.speed {
        let normal = matches!(s, Speed::Low | Speed::Full | Speed::High);
        reasons.push(if normal {
            format!(
                "It runs at {}, which is normal for a {}.",
                speed_words(s),
                if d.mouse { "mouse" } else { "keyboard" }
            )
        } else {
            format!("It runs at {}.", speed_words(s))
        });
    }
    if let Some(hz) = d.poll_hz {
        reasons.push(format!("It asks to be read {hz} times a second ({hz} Hz)."));
        if d.mouse && hz < 500 && tip.is_none() {
            tip = Some("If this is a gaming mouse, its own app can usually raise the rate to 1000 Hz.".into());
        }
    }
    if d.wireless && tip.is_none() {
        tip = Some("Wireless receivers can pick up noise from USB 3 devices right next to them. A short USB extension that puts the receiver near the mouse helps.".into());
    }

    d.verdict = verdict;
    d.reasons = reasons;
    d.tip = tip;
}

/// USB\\VID_046D&PID_C08B\\5&1A2B&0&3 -> usb\\vid_046d&pid_c08b: the part that
/// stays the same when the device moves to another port.
fn model_of(id: &str) -> String {
    let id = lower(id);
    match id.rfind('\\') {
        Some(at) if at > 0 => id[..at].to_string(),
        _ => id,
    }
}

fn join_words(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// Reads Windows' answer to IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX
/// (USB_NODE_CONNECTION_INFORMATION_EX, packed with no padding): the speed
/// and the fastest interval the device's interrupt IN endpoints ask for, in
/// milliseconds. Offsets:
///   0  ConnectionIndex u32
///   4  DeviceDescriptor (18 bytes)
///   22 CurrentConfigurationValue u8
///   23 Speed u8
///   24 DeviceIsHub u8
///   25 DeviceAddress u16
///   27 NumberOfOpenPipes u32
///   31 ConnectionStatus u32 (1 = connected)
///   35 PipeList: 11 bytes each, the 7-byte endpoint descriptor then a u32
pub fn parse_connection(b: &[u8]) -> Option<(Speed, Option<f64>)> {
    const HEAD: usize = 35;
    const PIPE: usize = 11;
    if b.len() < HEAD {
        return None;
    }
    let u32_at = |at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    if u32_at(31) != 1 {
        return None; // nothing connected on that port
    }
    let speed = Speed::from_windows(b[23])?;
    let pipes = (u32_at(27) as usize).min(32);
    let mut fastest: Option<f64> = None;
    for i in 0..pipes {
        let at = HEAD + i * PIPE;
        let Some(ep) = b.get(at..at + 7) else { break };
        let (address, attributes, interval) = (ep[2], ep[3], ep[6]);
        let interrupt_in = attributes & 0x03 == 0x03 && address & 0x80 != 0;
        if !interrupt_in || interval == 0 {
            continue;
        }
        let ms = match speed {
            // bInterval is in whole milliseconds here, but Windows (and every
            // xHCI controller) rounds it down to a power of two: 10 runs
            // every 8 ms (125 Hz), 3 every 2 ms. `interval` is at least 1.
            Speed::Low | Speed::Full => f64::from(1u32 << (7 - interval.leading_zeros())),
            // 2^(interval-1) steps of 125 microseconds.
            Speed::High | Speed::Super => 0.125 * f64::from(1u32 << (interval.min(16) - 1)),
        };
        fastest = Some(fastest.map_or(ms, |f: f64| f.min(ms)));
    }
    Some((speed, fastest))
}

// ---------------------------------------------------------------------------
// Hub power saving: Device Manager's "Allow the computer to turn off this
// device to save power" box on the hubs a mouse, keyboard or receiver is on
// ---------------------------------------------------------------------------

/// Where the hub power setting is read from, for "How we checked".
/// Device Manager's Power Management tab reads and writes this box through
/// the MSPower_DeviceEnable WMI class, which is what TweakHawk uses too.
/// https://learn.microsoft.com/en-us/windows-hardware/drivers/kernel/wmi-and-the-power-management-tab
pub const HUB_POWER_SOURCE: &str =
    "Read from Device Manager's Power Management setting for each hub (root\\wmi MSPower_DeviceEnable)";

/// One row of Windows' MSPower_DeviceEnable list (namespace root\wmi): the
/// "Allow the computer to turn off this device to save power" box of one
/// device. `instance` is the device's instance id with `_0` (or another
/// number) on the end. Only read here.
#[derive(Debug, Clone, PartialEq)]
pub struct PowerRow {
    pub instance: String,
    /// Some(true) = ticked: Windows may turn the device off.
    pub enable: Option<bool>,
}

/// One hub a mouse, keyboard or wireless receiver is on, and its power box.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct HubPower {
    /// The hub's instance id, like `USB\ROOT_HUB30\4&1A2B3C&0&0`.
    pub id: String,
    /// The name Device Manager shows, with its controller so two root hubs
    /// with the same name can be told apart.
    pub name: String,
    /// The controller's label from `UsbReport::controllers`.
    pub controller: Option<String>,
    /// The root hub inside the controller.
    pub root: bool,
    /// Names of the mice, keyboards and receivers on it.
    pub holds: Vec<String>,
    /// Their `Device::id`s, so the screen can show the line on each card.
    pub device_ids: Vec<String>,
    /// The MSPower_DeviceEnable row that matched: what the fix changes.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub instance: Option<String>,
    /// On = the box is ticked, so Windows may turn the hub off.
    pub state: crate::model::SettingState,
    /// How we checked.
    pub source: String,
}

impl HubPower {
    pub fn is_on(&self) -> bool {
        self.state == crate::model::SettingState::On
    }
}

/// The device id inside an MSPower_DeviceEnable InstanceName: the name
/// without its `_0` ending. None when it doesn't end in `_` and a number.
pub fn instance_device(instance: &str) -> Option<&str> {
    let at = instance.rfind('_')?;
    let (id, tail) = (&instance[..at], &instance[at + 1..]);
    (!id.is_empty() && !tail.is_empty() && tail.len() <= 3 && tail.bytes().all(|b| b.is_ascii_digit())).then_some(id)
}

/// The shape of a hub's InstanceName that the fix and Undo may ever touch:
/// `USB\ROOT_HUB...` or `USB\VID_xxxx&PID_xxxx...`, plain characters only
/// (letters, digits, `\`, `&`, `_`, `.`, `-`), and the `_0` ending. The
/// backup file can be edited by any program, so this is checked before
/// Undo writes anything. A shape alone doesn't make it a hub: Undo also
/// needs the live device tree to show a hub with that id (`live_hub`).
pub fn hub_instance_ok(instance: &str) -> bool {
    if instance.is_empty() || instance.len() > 200 {
        return false;
    }
    let plain = instance.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'\\' | b'&' | b'_' | b'.' | b'-'));
    let Some(id) = instance_device(instance) else { return false };
    let up = id.to_ascii_uppercase();
    let parts: Vec<&str> = up.split('\\').collect();
    let shape = parts.len() == 3
        && parts[0] == "USB"
        && !parts[2].is_empty()
        && (parts[1].starts_with("ROOT_HUB") || (parts[1].starts_with("VID_") && parts[1].contains("&PID_")));
    plain && shape
}

/// The hub an Undo entry points at, from the device tree as it is now:
/// it must have the allowed shape and Windows must list it as a USB hub.
/// Anything else (a mouse, a drive, a device that isn't plugged in) is
/// refused with a reason, and nothing is written.
pub fn live_hub<'a>(instance: &str, nodes: &'a [Node]) -> Result<&'a Node, &'static str> {
    if !hub_instance_ok(instance) {
        return Err("the saved entry isn't a USB hub TweakHawk changes, so it was left alone");
    }
    let id = instance_device(instance).unwrap_or_default();
    match nodes.iter().find(|n| n.id.eq_ignore_ascii_case(id)) {
        Some(n) if is_hub(n) && is_usb_node(n) => Ok(n),
        Some(_) => Err("Windows doesn't list that device as a USB hub, so it was left alone"),
        None => Err("that hub isn't plugged in right now. Plug it back in and run Undo again"),
    }
}

/// Every hub between each USB mouse, keyboard or receiver on the USB
/// screen and its controller, root hub included, closest first, each once.
/// A keyboard's own built-in hub counts too: devices behind a hub go off
/// with it. Bluetooth and PS/2 devices have no USB hub, so none.
pub fn input_hubs(nodes: &[Node], report: &UsbReport) -> Vec<HubPower> {
    let tree = Tree { nodes };
    let mut out: Vec<HubPower> = Vec::new();
    for d in report.devices.iter().filter(|d| d.verdict != Verdict::NotUsb) {
        let Some(dev) = tree.get(&d.id) else { continue };
        for hub in tree.up(dev).into_iter().skip(1).filter(|n| is_hub(n) && is_usb_node(n)) {
            match out.iter_mut().find(|h| h.id.eq_ignore_ascii_case(&hub.id)) {
                Some(h) => {
                    if !h.device_ids.iter().any(|i| i.eq_ignore_ascii_case(&d.id)) {
                        h.device_ids.push(d.id.clone());
                        h.holds.push(d.name.clone());
                    }
                }
                None => {
                    let shown = if hub.name.trim().is_empty() { display_name(hub) } else { hub.name.trim().to_string() };
                    let shown = if shown.is_empty() { "USB hub".to_string() } else { shown };
                    let name = match &d.controller {
                        Some(c) => format!("{shown} on {c}"),
                        None => shown,
                    };
                    out.push(HubPower {
                        id: hub.id.clone(),
                        name,
                        controller: d.controller.clone(),
                        root: is_root_hub(hub),
                        holds: vec![d.name.clone()],
                        device_ids: vec![d.id.clone()],
                        instance: None,
                        state: crate::model::SettingState::Unknown { reason: "Not read yet".into() },
                        source: HUB_POWER_SOURCE.into(),
                    });
                }
            }
            if is_root_hub(hub) {
                break;
            }
        }
    }
    out
}

/// Fills in each hub's power box from Windows' MSPower_DeviceEnable rows.
/// `rows` is Err with Windows' reason when the list couldn't be read. A
/// hub with no row, or no clear answer, is Unknown: never guessed Off.
pub fn hub_power(mut hubs: Vec<HubPower>, rows: Result<&[PowerRow], &str>) -> Vec<HubPower> {
    use crate::model::SettingState;
    for h in &mut hubs {
        h.source = HUB_POWER_SOURCE.into();
        h.instance = None;
        h.state = match rows {
            Err(why) => SettingState::Unknown { reason: format!("Couldn't verify: {why}") },
            Ok(rows) => {
                let found: Vec<&PowerRow> = rows
                    .iter()
                    .filter(|r| instance_device(&r.instance).is_some_and(|id| id.eq_ignore_ascii_case(&h.id)))
                    .collect();
                match found.as_slice() {
                    [] => SettingState::Unknown { reason: "Couldn't verify: Windows lists no power setting for this hub".into() },
                    [row] => {
                        h.instance = Some(row.instance.clone());
                        match row.enable {
                            Some(true) => SettingState::On,
                            Some(false) => SettingState::Off,
                            None => SettingState::Unknown { reason: "Couldn't verify: Windows gave no answer for this hub".into() },
                        }
                    }
                    _ => SettingState::Unknown { reason: "Couldn't verify: Windows lists this hub's power setting more than once".into() },
                }
            }
        };
    }
    hubs
}

/// The hubs the optional fix may change: power saving on, a matched row,
/// and the allowed shape.
pub fn hub_fix_targets(hubs: &[HubPower]) -> Vec<HubPower> {
    hubs.iter()
        .filter(|h| h.is_on() && h.instance.as_deref().is_some_and(hub_instance_ok))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, parent: Option<&str>, service: &str, class: &str, name: &str) -> Node {
        Node {
            id: id.into(),
            parent: parent.map(Into::into),
            service: service.into(),
            class: class.into(),
            name: name.into(),
            ..Node::default()
        }
    }

    const INTEL: &str = r"PCI\VEN_8086&DEV_7AE0&SUBSYS_7D251462&REV_11\3&11583659&0&A0";
    const ASM: &str = r"PCI\VEN_1B21&DEV_3242&SUBSYS_86751043&REV_00\4&2C3E5A1F&0&0008";

    /// A gaming PC: an Intel controller with a mouse straight in and a
    /// keyboard through a monitor's hub, and an ASMedia controller with a webcam.
    fn sample() -> Vec<Node> {
        let mut mouse = node(
            r"USB\VID_046D&PID_C08B\0001",
            Some(r"USB\ROOT_HUB30\4&1"),
            "usbccgp",
            "USB",
            "USB Composite Device",
        );
        mouse.bus_name = "G502 HERO Gaming Mouse".into();
        mouse.port = Some(3);
        mouse.speed = Some(Speed::Full);
        mouse.poll_ms = Some(1.0);
        let mut kb = node(
            r"USB\VID_1532&PID_0084\0002",
            Some(r"USB\VID_05E3&PID_0610\HUB"),
            "usbccgp",
            "USB",
            "USB Composite Device",
        );
        kb.bus_name = "Razer Huntsman".into();
        kb.port = Some(1);
        let mut hub = node(
            r"USB\VID_05E3&PID_0610\HUB",
            Some(r"USB\ROOT_HUB30\4&1"),
            "USBHUB3",
            "USB",
            "Generic USB Hub",
        );
        hub.bus_name = "USB2.1 Hub".into();
        let mut cam = node(
            r"USB\VID_046D&PID_085E\CAM",
            Some(r"USB\ROOT_HUB30\5&2"),
            "usbccgp",
            "USB",
            "USB Composite Device",
        );
        cam.bus_name = "Logitech BRIO".into();
        vec![
            node(INTEL, None, "USBXHCI", "USB", "Intel(R) USB 3.20 eXtensible Host Controller"),
            node(r"USB\ROOT_HUB30\4&1", Some(INTEL), "USBHUB3", "USB", "USB Root Hub (USB 3.0)"),
            mouse,
            node(
                r"USB\VID_046D&PID_C08B&MI_00\IF0",
                Some(r"USB\VID_046D&PID_C08B\0001"),
                "HidUsb",
                "HIDClass",
                "USB Input Device",
            ),
            node(
                r"HID\VID_046D&PID_C08B&MI_00\M",
                Some(r"USB\VID_046D&PID_C08B&MI_00\IF0"),
                "mouhid",
                "Mouse",
                "HID-compliant mouse",
            ),
            // The G502's macro keys show up as a keyboard too. Same device.
            node(
                r"USB\VID_046D&PID_C08B&MI_01\IF1",
                Some(r"USB\VID_046D&PID_C08B\0001"),
                "HidUsb",
                "HIDClass",
                "USB Input Device",
            ),
            node(
                r"HID\VID_046D&PID_C08B&MI_01\K",
                Some(r"USB\VID_046D&PID_C08B&MI_01\IF1"),
                "kbdhid",
                "Keyboard",
                "HID Keyboard Device",
            ),
            hub,
            kb,
            node(
                r"USB\VID_1532&PID_0084&MI_00\IF0",
                Some(r"USB\VID_1532&PID_0084\0002"),
                "HidUsb",
                "HIDClass",
                "USB Input Device",
            ),
            node(
                r"HID\VID_1532&PID_0084&MI_00\K",
                Some(r"USB\VID_1532&PID_0084&MI_00\IF0"),
                "kbdhid",
                "Keyboard",
                "HID Keyboard Device",
            ),
            node(ASM, None, "USBXHCI", "USB", "ASMedia USB 3.20 eXtensible Host Controller"),
            node(r"USB\ROOT_HUB30\5&2", Some(ASM), "USBHUB3", "USB", "USB Root Hub (USB 3.0)"),
            cam,
            node(
                r"USB\VID_046D&PID_085E&MI_00\V",
                Some(r"USB\VID_046D&PID_085E\CAM"),
                "usbvideo",
                "Camera",
                "Logitech BRIO",
            ),
            // Remote desktop's mouse: not real, never listed.
            node(
                r"TS_INPT\TS_MOU\1&2",
                Some(r"ROOT\RDP_MOU\0000"),
                "TerminPT",
                "Mouse",
                "Terminal Server Mouse Driver",
            ),
            node(r"ROOT\RDP_MOU\0000", None, "", "System", "Remote Desktop Mouse"),
        ]
    }

    #[test]
    fn finds_each_device_once() {
        let r = report(&sample());
        let names: Vec<&str> = r.devices.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["G502 HERO Gaming Mouse", "Razer Huntsman"]);
        let mouse = &r.devices[0];
        assert!(mouse.mouse && mouse.keyboard, "the macro keys merge into the mouse");
        assert_eq!(r.controllers.len(), 2);
    }

    /// A gaming keyboard on its own: the keys on interface 0, and a mouse
    /// part on interface 2 for its macro keys.
    fn gaming_keyboard(name: &str, keyboard_first: bool) -> Vec<Node> {
        let mut nodes: Vec<Node> = sample().into_iter().filter(|n| !n.id.contains("VID_1532")).collect();
        let mut kb = node(
            r"USB\VID_1532&PID_0226\0003",
            Some(r"USB\ROOT_HUB30\4&1"),
            "usbccgp",
            "USB",
            "USB Composite Device",
        );
        kb.bus_name = name.into();
        kb.port = Some(5);
        nodes.push(kb);
        let (first, second) = if keyboard_first {
            ("Keyboard", "Mouse")
        } else {
            ("Mouse", "Keyboard")
        };
        for (mi, class) in [("00", first), ("02", second)] {
            let usb = format!(r"USB\VID_1532&PID_0226&MI_{mi}\IF{mi}");
            nodes.push(node(
                &usb,
                Some(r"USB\VID_1532&PID_0226\0003"),
                "HidUsb",
                "HIDClass",
                "USB Input Device",
            ));
            let service = if class == "Mouse" { "mouhid" } else { "kbdhid" };
            nodes.push(node(
                &format!(r"HID\VID_1532&PID_0226&MI_{mi}\X{mi}"),
                Some(&usb),
                service,
                class,
                "HID device",
            ));
        }
        nodes
    }

    #[test]
    fn a_keyboard_with_a_macro_mouse_part_is_a_keyboard() {
        let r = report(&gaming_keyboard("Razer Huntsman V2", true));
        let kb = r.devices.iter().find(|d| d.name == "Razer Huntsman V2").unwrap();
        assert!(kb.keyboard && !kb.mouse, "keys on interface 0: a keyboard");
        // Its own name wins over the order of its parts.
        let r = report(&gaming_keyboard("BlackWidow Gaming Keyboard", false));
        let kb = r.devices.iter().find(|d| d.name == "BlackWidow Gaming Keyboard").unwrap();
        assert!(kb.keyboard && !kb.mouse);
        // A mouse part first, and no word in the name: a mouse with extra keys.
        let r = report(&gaming_keyboard("Naga", false));
        let d = r.devices.iter().find(|d| d.name == "Naga").unwrap();
        assert!(d.mouse && d.keyboard);
        // A receiver keeps both, as one often serves a mouse and a keyboard.
        let r = report(&gaming_keyboard("Unifying Receiver", true));
        let d = r.devices.iter().find(|d| d.name == "Unifying Receiver").unwrap();
        assert!(d.mouse && d.keyboard && d.wireless);
    }

    #[test]
    fn parts_rank_by_interface_then_collection() {
        assert_eq!(part_rank(r"HID\VID_1532&PID_0226&MI_02&Col03\7&1"), (2, 3));
        assert_eq!(part_rank(r"HID\VID_046D&PID_C08B\7&1"), (0, 0));
        assert_eq!(part_rank(r"HID\VID_046D&PID_C08B&MI_0A\7&1"), (10, 0));
    }

    #[test]
    fn straight_into_intel_is_best() {
        let r = report(&sample());
        let mouse = &r.devices[0];
        assert_eq!(mouse.verdict, Verdict::Best);
        assert_eq!(mouse.controller.as_deref(), Some("Controller 1"));
        assert_eq!(mouse.port, Some(3));
        assert_eq!(mouse.poll_hz, Some(1000));
        assert!(mouse.hubs.is_empty());
        assert!(mouse.tip.is_none());
        assert!(mouse.reasons.iter().any(|r| r.contains("Intel controller")));
    }

    #[test]
    fn through_a_hub_says_move() {
        let r = report(&sample());
        let kb = &r.devices[1];
        assert_eq!(kb.verdict, Verdict::Move);
        assert_eq!(kb.hubs, ["USB2.1 Hub"]);
        assert!(kb.tip.as_deref().unwrap().contains("straight into a port"));
    }

    /// The sample's keyboard, moved under a hub with `hub_id`.
    fn keyboard_under(hub_id: &str) -> Vec<Node> {
        let mut nodes = sample();
        for n in nodes.iter_mut() {
            if n.id == r"USB\VID_05E3&PID_0610\HUB" {
                n.id = hub_id.into();
            }
            if n.parent.as_deref() == Some(r"USB\VID_05E3&PID_0610\HUB") {
                n.parent = Some(hub_id.into());
            }
        }
        nodes
    }

    fn add_device(nodes: &mut Vec<Node>, id: &str, parent: &str, bus_name: &str, part_class: &str) {
        let mut d = node(id, Some(parent), "usbccgp", "USB", "USB Composite Device");
        d.bus_name = bus_name.into();
        d.port = Some(2);
        nodes.push(d);
        let iface = format!(r"{id}&MI_00\IF0");
        nodes.push(node(&iface, Some(id), "HidUsb", "HIDClass", "USB Input Device"));
        let service = match part_class {
            "Mouse" => "mouhid",
            "Keyboard" => "kbdhid",
            _ => "",
        };
        nodes.push(node(&format!(r"{id}&MI_00\PART"), Some(&iface), service, part_class, "HID device"));
    }

    fn find<'a>(r: &'a UsbReport, name: &str) -> &'a Device {
        r.devices.iter().find(|d| d.name == name).unwrap()
    }

    #[test]
    fn a_keyboards_own_hub_doesnt_count() {
        // The hub has the keyboard maker's id: it's the keyboard's USB port.
        let mut nodes = keyboard_under(r"USB\VID_1532&PID_0F04\HUB");
        let r = report(&nodes);
        let kb = find(&r, "Razer Huntsman");
        assert_eq!(kb.verdict, Verdict::Best);
        assert!(kb.hubs.is_empty());
        assert!(
            kb.reasons.iter().any(|x| x.contains("part of the device itself")),
            "{:?}",
            kb.reasons
        );
        // A mouse plugged into that keyboard's port does go through a hub.
        add_device(
            &mut nodes,
            r"USB\VID_1038&PID_1836\M2",
            r"USB\VID_1532&PID_0F04\HUB",
            "Rival 3",
            "Mouse",
        );
        let r = report(&nodes);
        assert_eq!(find(&r, "Rival 3").verdict, Verdict::Move);
        // With another maker's mouse beside it, the maker's id alone can't
        // tell the keyboard's own port from a monitor's hub, so it counts as a hub...
        assert_eq!(find(&r, "Razer Huntsman").verdict, Verdict::Move);
        // ...unless Windows says the keyboard is wired inside the hub.
        for n in nodes.iter_mut() {
            match n.id.as_str() {
                r"USB\VID_1532&PID_0F04\HUB" => n.removable = Some(true),
                r"USB\VID_1532&PID_0084\0002" => n.removable = Some(false),
                _ => {}
            }
        }
        let r = report(&nodes);
        assert_eq!(find(&r, "Razer Huntsman").verdict, Verdict::Best);
        assert_eq!(find(&r, "Rival 3").verdict, Verdict::Move);
    }

    #[test]
    fn a_monitor_hub_from_the_keyboards_maker_still_counts() {
        // A Dell KB216 on a Dell monitor's hub, with a Logitech webcam beside it.
        let mut nodes: Vec<Node> = sample().into_iter().filter(|n| !n.id.contains("VID_1532")).collect();
        for n in nodes.iter_mut() {
            if n.id == r"USB\VID_05E3&PID_0610\HUB" {
                n.id = r"USB\VID_413C&PID_B06E\HUB".into();
                n.bus_name = "Dell U2723QE Hub".into();
            }
        }
        add_device(
            &mut nodes,
            r"USB\VID_413C&PID_2113\KB",
            r"USB\VID_413C&PID_B06E\HUB",
            "Dell KB216",
            "Keyboard",
        );
        let alone = report(&nodes);
        // On its own, the shared maker's id still reads as the keyboard's own hub.
        assert_eq!(find(&alone, "Dell KB216").verdict, Verdict::Best);
        let mut cam = node(
            r"USB\VID_046D&PID_085B\C925",
            Some(r"USB\VID_413C&PID_B06E\HUB"),
            "usbccgp",
            "USB",
            "USB Composite Device",
        );
        cam.port = Some(3);
        nodes.push(cam);
        nodes.push(node(
            r"USB\VID_046D&PID_085B&MI_00\V",
            Some(r"USB\VID_046D&PID_085B\C925"),
            "usbvideo",
            "Camera",
            "C925e",
        ));
        let r = report(&nodes);
        let kb = find(&r, "Dell KB216");
        assert_eq!(kb.verdict, Verdict::Move, "{:?}", kb.reasons);
        assert_eq!(kb.hubs, ["Dell U2723QE Hub"]);
        assert!(!kb.reasons.iter().any(|x| x.contains("part of the device itself")));
        assert!(!kb.reasons.iter().any(|x| x.contains("straight into")), "{:?}", kb.reasons);
        // The same maker's webcam beside it is just as much a sign of a real hub.
        for n in nodes.iter_mut() {
            n.id = n.id.replace("VID_046D&PID_085B", "VID_413C&PID_C015");
            n.parent = n.parent.as_ref().map(|p| p.replace("VID_046D&PID_085B", "VID_413C&PID_C015"));
        }
        assert_eq!(find(&report(&nodes), "Dell KB216").verdict, Verdict::Move);
    }

    #[test]
    fn a_keyboard_straight_in_a_port_needs_more_than_one_flag_to_be_built_in() {
        // A desk keyboard straight in a back port that the PC wrongly calls
        // built in, with nothing else on that controller saying it unplugs.
        let mut nodes = sample();
        for n in nodes.iter_mut() {
            if n.id == r"USB\VID_1532&PID_0084\0002" {
                n.parent = Some(r"USB\ROOT_HUB30\4&1".into());
                n.removable = Some(false);
            }
        }
        let kb = find(&report(&nodes), "Razer Huntsman").clone();
        assert!(!kb.reasons[0].contains("built into"), "{:?}", kb.reasons);
        assert_eq!(kb.verdict, Verdict::Best);
        // A laptop's own keyboard on a root port, beside a mouse in a port
        // that says it unplugs: the PC tells its ports apart, so it's built in.
        nodes.iter_mut().find(|n| n.id == r"USB\VID_046D&PID_C08B\0001").unwrap().removable = Some(true);
        let r = report(&nodes);
        assert!(find(&r, "Razer Huntsman").reasons[0].contains("built into this PC"));
        assert!(!find(&r, "G502 HERO Gaming Mouse").reasons[0].contains("built into"));
    }

    #[test]
    fn a_plain_hub_with_the_keyboards_own_parts_is_its_own() {
        // A generic hub chip inside the keyboard, with its lights beside it.
        let mut nodes = sample();
        let mut lights = node(
            r"USB\VID_1532&PID_0F1F\LED",
            Some(r"USB\VID_05E3&PID_0610\HUB"),
            "HidUsb",
            "HIDClass",
            "USB Input Device",
        );
        lights.port = Some(2);
        nodes.push(lights);
        nodes.push(node(
            r"HID\VID_1532&PID_0F1F\7&LED",
            Some(r"USB\VID_1532&PID_0F1F\LED"),
            "",
            "HIDClass",
            "HID-compliant vendor-defined device",
        ));
        let r = report(&nodes);
        assert_eq!(find(&r, "Razer Huntsman").verdict, Verdict::Best);
    }

    #[test]
    fn a_desk_hub_with_one_makers_devices_still_counts() {
        // A Logitech keyboard and mouse on a monitor's hub: two real devices.
        let mut nodes: Vec<Node> = sample().into_iter().filter(|n| !n.id.contains("VID_1532")).collect();
        add_device(
            &mut nodes,
            r"USB\VID_046D&PID_C33F\K",
            r"USB\VID_05E3&PID_0610\HUB",
            "G815",
            "Keyboard",
        );
        add_device(
            &mut nodes,
            r"USB\VID_046D&PID_C092\M",
            r"USB\VID_05E3&PID_0610\HUB",
            "G203",
            "Mouse",
        );
        let r = report(&nodes);
        assert_eq!(find(&r, "G815").verdict, Verdict::Move);
        assert_eq!(find(&r, "G203").verdict, Verdict::Move);
        // Or the keyboard beside the same maker's webcam.
        let mut nodes: Vec<Node> = sample().into_iter().filter(|n| !n.id.contains("VID_1532")).collect();
        add_device(
            &mut nodes,
            r"USB\VID_046D&PID_C33F\K",
            r"USB\VID_05E3&PID_0610\HUB",
            "G815",
            "Keyboard",
        );
        let mut cam = node(
            r"USB\VID_046D&PID_082D\C920",
            Some(r"USB\VID_05E3&PID_0610\HUB"),
            "usbccgp",
            "USB",
            "USB Composite Device",
        );
        cam.port = Some(3);
        nodes.push(cam);
        nodes.push(node(
            r"USB\VID_046D&PID_082D&MI_00\V",
            Some(r"USB\VID_046D&PID_082D\C920"),
            "usbvideo",
            "Camera",
            "C920",
        ));
        assert_eq!(find(&report(&nodes), "G815").verdict, Verdict::Move);
    }

    #[test]
    fn windows_saying_built_in_decides() {
        // A keyboard wired inside its own hub: the hub unplugs, the keyboard doesn't.
        let mut nodes = sample();
        for n in nodes.iter_mut() {
            match n.id.as_str() {
                r"USB\VID_05E3&PID_0610\HUB" => n.removable = Some(true),
                r"USB\VID_1532&PID_0084\0002" => n.removable = Some(false),
                _ => {}
            }
        }
        assert_eq!(find(&report(&nodes), "Razer Huntsman").verdict, Verdict::Best);

        // A laptop: its own keyboard and a hub chip inside, both can't be
        // unplugged, and a mouse in a side port behind that hub.
        let mut nodes = sample();
        for n in nodes.iter_mut() {
            match n.id.as_str() {
                r"USB\VID_05E3&PID_0610\HUB" | r"USB\VID_1532&PID_0084\0002" => n.removable = Some(false),
                _ => {}
            }
        }
        add_device(
            &mut nodes,
            r"USB\VID_1038&PID_1836\M2",
            r"USB\VID_05E3&PID_0610\HUB",
            "Rival 3",
            "Mouse",
        );
        nodes.iter_mut().find(|n| n.id == r"USB\VID_1038&PID_1836\M2").unwrap().removable = Some(true);
        let r = report(&nodes);
        let kb = find(&r, "Razer Huntsman");
        assert_eq!(kb.verdict, Verdict::Best);
        assert!(kb.reasons[0].contains("built into this PC"));
        assert!(kb.tip.is_none());
        let mouse = find(&r, "Rival 3");
        assert_eq!(mouse.verdict, Verdict::Good, "a hub inside the PC is worth a try, not a must");
        assert_eq!(mouse.hubs, ["USB2.1 Hub"]);
        assert!(mouse.tip.as_deref().unwrap().contains("another port"));

        // A mouse in a back port a PC wrongly calls built in keeps its advice.
        let mut nodes = sample();
        nodes.iter_mut().find(|n| n.id == r"USB\VID_046D&PID_C08B\0001").unwrap().removable = Some(false);
        let r = report(&nodes);
        assert!(!find(&r, "G502 HERO Gaming Mouse").reasons[0].contains("built into"));
    }

    #[test]
    fn controllers_name_their_busy_devices() {
        let r = report(&sample());
        let asm = &r.controllers[1];
        assert!(!asm.main);
        assert_eq!(asm.maker, "ASMedia (extra chip)");
        assert_eq!(asm.busy, ["Logitech BRIO (webcam)"]);
        assert!(r.controllers[0].busy.is_empty());
        assert_eq!(r.controllers[0].devices, ["G502 HERO Gaming Mouse", "Razer Huntsman"]);
    }

    #[test]
    fn extra_chip_and_busy_neighbour_make_it_good() {
        let mut nodes = sample();
        // Move the mouse onto the ASMedia controller, beside the webcam.
        let m = nodes.iter_mut().find(|n| n.id == r"USB\VID_046D&PID_C08B\0001").unwrap();
        m.parent = Some(r"USB\ROOT_HUB30\5&2".into());
        let r = report(&nodes);
        let mouse = &r.devices[0];
        assert_eq!(mouse.verdict, Verdict::Good);
        assert!(mouse.reasons.iter().any(|r| r.contains("extra ASMedia chip")));
        assert!(mouse.reasons.iter().any(|r| r.contains("Logitech BRIO (webcam)")));
        assert!(mouse.tip.is_some());
    }

    #[test]
    fn slow_polling_gets_a_tip() {
        let mut nodes = sample();
        nodes.iter_mut().find(|n| n.id == r"USB\VID_046D&PID_C08B\0001").unwrap().poll_ms = Some(8.0);
        let r = report(&nodes);
        assert_eq!(r.devices[0].poll_hz, Some(125));
        assert!(r.devices[0].tip.as_deref().unwrap().contains("1000 Hz"));
    }

    #[test]
    fn fast_mouse_on_few_threads_gets_a_note() {
        let mut r = UsbReport::default();
        let mk = |hz, mouse| Device {
            id: String::new(),
            model: String::new(),
            place: String::new(),
            name: "Mouse".into(),
            mouse,
            keyboard: !mouse,
            wireless: false,
            controller: None,
            port: None,
            hubs: vec![],
            speed: None,
            poll_hz: Some(hz),
            verdict: Verdict::Best,
            reasons: vec![],
            tip: None,
            fast_poll_note: None,
        };
        r.devices = vec![mk(8000, true), mk(1000, true), mk(8000, false)];
        let mut big = r.clone();
        note_fast_polling(&mut r, 8);
        assert!(r.devices[0].fast_poll_note.as_deref().unwrap().contains("8 threads"));
        assert!(r.devices[1].fast_poll_note.is_none(), "1000 Hz is fine");
        assert!(r.devices[2].fast_poll_note.is_none(), "keyboards aren't mice");
        note_fast_polling(&mut big, 24);
        assert!(big.devices[0].fast_poll_note.is_none(), "plenty of threads");
        note_fast_polling(&mut big, 0);
        assert!(big.devices[0].fast_poll_note.is_none(), "unknown CPU");
    }

    #[test]
    fn wireless_receiver_gets_the_noise_tip() {
        let mut nodes = sample();
        nodes.iter_mut().find(|n| n.id == r"USB\VID_046D&PID_C08B\0001").unwrap().bus_name = "USB Receiver".into();
        let r = report(&nodes);
        let d = r.devices.iter().find(|d| d.name == "USB Receiver").unwrap();
        assert!(d.wireless);
        assert!(d.tip.as_deref().unwrap().contains("extension"));
    }

    #[test]
    fn bluetooth_and_ps2_have_no_port() {
        let mut nodes = sample();
        nodes.push(node(
            r"BTHENUM\{00001124}_VID&0002046D_PID&B023\7&BT",
            None,
            "HidBth",
            "HIDClass",
            "MX Master 3",
        ));
        nodes.push(node(
            r"HID\{00001124}_VID&0002046D_PID&B023\8&M",
            Some(r"BTHENUM\{00001124}_VID&0002046D_PID&B023\7&BT"),
            "mouhid",
            "Mouse",
            "HID-compliant mouse",
        ));
        nodes.push(node(r"ACPI\PNP0303\4&PS2", None, "i8042prt", "Keyboard", "Standard PS/2 Keyboard"));
        let r = report(&nodes);
        let bt = r.devices.iter().find(|d| d.name == "MX Master 3").unwrap();
        assert_eq!(bt.verdict, Verdict::NotUsb);
        assert!(bt.wireless);
        let ps2 = r.devices.iter().find(|d| d.name == "Standard PS/2 Keyboard").unwrap();
        assert_eq!(ps2.verdict, Verdict::NotUsb);
        assert!(!r.devices.iter().any(|d| d.name.contains("Terminal")));
    }

    /// A Bluetooth radio is a USB device itself on most PCs. Mice and
    /// keyboards on it are still Bluetooth: no port, one card each.
    #[test]
    fn bluetooth_on_a_usb_radio_stays_bluetooth() {
        let mut nodes = sample();
        let mut radio = node(
            r"USB\VID_8087&PID_0029\5&RADIO",
            Some(r"USB\ROOT_HUB30\4&1"),
            "BTHUSB",
            "Bluetooth",
            "Intel Wireless Bluetooth",
        );
        radio.port = Some(14);
        nodes.push(radio);
        nodes.push(node(
            r"BTH\MS_BTHLE\6&LE",
            Some(r"USB\VID_8087&PID_0029\5&RADIO"),
            "BthLEEnum",
            "Bluetooth",
            "Microsoft Bluetooth LE Enumerator",
        ));
        nodes.push(node(
            r"BTH\MS_BTHPAN\6&PAN",
            Some(r"USB\VID_8087&PID_0029\5&RADIO"),
            "BthPan",
            "Net",
            "Bluetooth Device (Personal Area Network)",
        ));
        for (dev, name, class, hid) in [
            ("AAAA", "MX Keys", "Keyboard", "kbdhid"),
            ("BBBB", "MX Anywhere 3", "Mouse", "mouhid"),
        ] {
            let top = format!(r"BTHLE\DEV_{dev}\7&{dev}");
            nodes.push(node(&top, Some(r"BTH\MS_BTHLE\6&LE"), "BthLEEnum", "Bluetooth", name));
            let hog = format!(r"BTHLEDEVICE\{{00001812}}_DEV_{dev}\8&{dev}");
            nodes.push(node(
                &hog,
                Some(&top),
                "HidBthLE",
                "HIDClass",
                "Bluetooth Low Energy GATT compliant HID device",
            ));
            nodes.push(node(
                &format!(r"HID\{{00001812}}_DEV_{dev}\9&{dev}"),
                Some(&hog),
                hid,
                class,
                "HID device",
            ));
        }
        let r = report(&nodes);
        let keys = r
            .devices
            .iter()
            .find(|d| d.name == "MX Keys")
            .expect("the keyboard has its own card");
        let mouse = r
            .devices
            .iter()
            .find(|d| d.name == "MX Anywhere 3")
            .expect("the mouse has its own card");
        for d in [keys, mouse] {
            assert_eq!(d.verdict, Verdict::NotUsb);
            assert!(d.wireless);
        }
        assert!(keys.keyboard && !keys.mouse && mouse.mouse && !mouse.keyboard);
        assert!(
            !r.devices.iter().any(|d| d.name.contains("Intel Wireless")),
            "the radio isn't a mouse or keyboard"
        );
        let intel = r
            .controllers
            .iter()
            .find(|c| c.devices.iter().any(|d| d.contains("Intel Wireless")))
            .unwrap();
        assert!(
            !intel.busy.iter().any(|b| b.contains("Intel Wireless")),
            "an idle Bluetooth radio isn't busy"
        );
    }

    /// Most mice have no serial number, so Windows names them by port. The
    /// model stays the same across ports, and the place changes even when two
    /// hubs share a name.
    #[test]
    fn model_and_place_follow_a_move() {
        let r = report(&sample());
        let mouse = r.devices.iter().find(|d| d.mouse).unwrap();
        assert_eq!(mouse.model, r"usb\vid_046d&pid_c08b");
        let hub = |id: &str| {
            let mut h = node(id, Some(r"USB\ROOT_HUB30\4&1"), "USBHUB3", "USB", "Generic USB Hub");
            h.port = Some(1);
            h
        };
        let on = |hub_id: &str, mouse_id: &str| {
            let mut nodes = sample();
            nodes.retain(|n| !n.id.starts_with(r"USB\VID_046D"));
            nodes.push(hub(r"USB\VID_05E3&PID_0610\HUB_A"));
            nodes.push(hub(r"USB\VID_05E3&PID_0610\HUB_B"));
            let mut m = node(mouse_id, Some(hub_id), "HidUsb", "HIDClass", "USB Input Device");
            m.bus_name = "G502".into();
            m.port = Some(2);
            nodes.push(m);
            nodes.push(node(
                r"HID\VID_046D&PID_C08B\M",
                Some(mouse_id),
                "mouhid",
                "Mouse",
                "HID-compliant mouse",
            ));
            report(&nodes).devices.into_iter().find(|d| d.name == "G502").unwrap()
        };
        let a = on(r"USB\VID_05E3&PID_0610\HUB_A", r"USB\VID_046D&PID_C08B\6&A&0&2");
        let b = on(r"USB\VID_05E3&PID_0610\HUB_B", r"USB\VID_046D&PID_C08B\6&B&0&2");
        assert_eq!(a.hubs, b.hubs, "same hub names");
        assert_eq!(a.port, b.port);
        assert_ne!(a.place, b.place, "but a different place");
        assert_eq!(a.model, b.model);
    }

    #[test]
    fn empty_pc_and_loops_are_safe() {
        assert_eq!(report(&[]), UsbReport::default());
        let a = node(r"USB\A", Some(r"USB\B"), "", "Mouse", "a");
        let b = node(r"USB\B", Some(r"USB\A"), "", "USB", "b");
        let r = report(&[a, b]);
        assert!(r.devices.is_empty());
    }

    fn connection(speed: u8, status: u32, pipes: &[(u8, u8, u8)]) -> Vec<u8> {
        let mut b = vec![0u8; 35];
        b[23] = speed;
        b[27..31].copy_from_slice(&(pipes.len() as u32).to_le_bytes());
        b[31..35].copy_from_slice(&status.to_le_bytes());
        for &(addr, attr, interval) in pipes {
            b.extend_from_slice(&[7, 5, addr, attr, 8, 0, interval, 0, 0, 0, 0]);
        }
        b
    }

    #[test]
    fn reads_speed_and_polling() {
        // Full speed, interrupt IN every 1 ms, plus an OUT pipe that's ignored.
        let b = connection(1, 1, &[(0x81, 0x03, 1), (0x02, 0x03, 1)]);
        assert_eq!(parse_connection(&b), Some((Speed::Full, Some(1.0))));
        // High speed 8000 Hz mouse: interval 1 = 125 microseconds.
        let b = connection(2, 1, &[(0x81, 0x03, 1)]);
        assert_eq!(parse_connection(&b), Some((Speed::High, Some(0.125))));
        // Keyboard at 125 Hz on two endpoints: the faster one counts.
        let b = connection(1, 1, &[(0x81, 0x03, 8), (0x82, 0x03, 4)]);
        assert_eq!(parse_connection(&b), Some((Speed::Full, Some(4.0))));
        // Nothing connected, cut short, or an unknown speed.
        assert_eq!(parse_connection(&connection(1, 0, &[])), None);
        assert_eq!(parse_connection(&[0u8; 20]), None);
        assert_eq!(parse_connection(&connection(9, 1, &[])), None);
        // Low and full speed round down to a power of two, like Windows does.
        let b = connection(1, 1, &[(0x81, 0x03, 10)]);
        assert_eq!(parse_connection(&b), Some((Speed::Full, Some(8.0))), "10 ms runs at 8 ms, 125 Hz");
        let b = connection(0, 1, &[(0x81, 0x03, 3)]);
        assert_eq!(parse_connection(&b), Some((Speed::Low, Some(2.0))));
        let b = connection(1, 1, &[(0x81, 0x03, 255)]);
        assert_eq!(parse_connection(&b), Some((Speed::Full, Some(128.0))));
        assert_eq!(poll_hz(8.0), Some(125));
        // A pipe count bigger than the buffer stops at the end.
        let mut b = connection(1, 1, &[(0x81, 0x03, 2)]);
        b[27..31].copy_from_slice(&50u32.to_le_bytes());
        assert_eq!(parse_connection(&b), Some((Speed::Full, Some(2.0))));
    }

    // --- Hub power saving -------------------------------------------------

    fn rows(list: &[(&str, Option<bool>)]) -> Vec<PowerRow> {
        list.iter().map(|(i, e)| PowerRow { instance: (*i).into(), enable: *e }).collect()
    }

    #[test]
    fn hub_matching_finds_every_hub_above_each_input_device_once() {
        let nodes = sample();
        let rep = report(&nodes);
        let hubs = input_hubs(&nodes, &rep);
        let ids: Vec<&str> = hubs.iter().map(|h| h.id.as_str()).collect();
        // The mouse is straight in the root hub; the keyboard goes through
        // the monitor's hub, then the same root hub. The webcam's root hub
        // holds no mouse or keyboard, so it isn't here.
        assert_eq!(ids, [r"USB\ROOT_HUB30\4&1", r"USB\VID_05E3&PID_0610\HUB"]);
        assert_eq!(hubs[0].name, "USB Root Hub (USB 3.0) on Controller 1");
        assert_eq!(hubs[1].name, "Generic USB Hub on Controller 1");
        assert!(hubs[0].root && !hubs[1].root);
        assert_eq!(hubs[0].holds, ["G502 HERO Gaming Mouse", "Razer Huntsman"]);
        assert_eq!(hubs[1].holds, ["Razer Huntsman"]);
        assert_eq!(hubs[1].device_ids, [r"USB\VID_1532&PID_0084\0002"]);
        assert!(hubs.iter().all(|h| matches!(h.state, crate::model::SettingState::Unknown { .. }) && h.instance.is_none()));
    }

    #[test]
    fn bluetooth_and_ps2_devices_have_no_hub() {
        let nodes = vec![
            node(INTEL, None, "USBXHCI", "USB", "Intel(R) USB 3.20 eXtensible Host Controller"),
            node(r"USB\ROOT_HUB30\4&1", Some(INTEL), "USBHUB3", "USB", "USB Root Hub (USB 3.0)"),
            node(r"USB\VID_8087&PID_0026\R", Some(r"USB\ROOT_HUB30\4&1"), "BTHUSB", "Bluetooth", "Intel(R) Wireless Bluetooth(R)"),
            node(r"BTHENUM\{00001124}_VID&0002046D\8&X", Some(r"USB\VID_8087&PID_0026\R"), "HidBth", "HIDClass", "Bluetooth mouse"),
            node(r"HID\{00001124}_VID&0002046D\9&Y", Some(r"BTHENUM\{00001124}_VID&0002046D\8&X"), "mouhid", "Mouse", "HID-compliant mouse"),
            node(r"ACPI\PNP0303\4&Z", None, "i8042prt", "Keyboard", "Standard PS/2 Keyboard"),
        ];
        let rep = report(&nodes);
        assert_eq!(rep.devices.len(), 2);
        assert!(input_hubs(&nodes, &rep).is_empty());
    }

    #[test]
    fn hub_power_reads_each_hub_from_its_own_row() {
        let nodes = sample();
        let rep = report(&nodes);
        let list = rows(&[
            (r"usb\root_hub30\4&1_0", Some(true)),
            (r"USB\VID_05E3&PID_0610\HUB_0", Some(false)),
            (r"USB\ROOT_HUB30\5&2_0", Some(true)),
            (r"USB\VID_046D&PID_C08B\0001_0", Some(true)),
        ]);
        let hubs = hub_power(input_hubs(&nodes, &rep), Ok(&list));
        use crate::model::SettingState;
        assert_eq!(hubs[0].state, SettingState::On);
        assert_eq!(hubs[0].instance.as_deref(), Some(r"usb\root_hub30\4&1_0"));
        assert_eq!(hubs[1].state, SettingState::Off);
        assert_eq!(hubs[0].source, HUB_POWER_SOURCE);
        // Only hubs that are on, with a matched row, are the fix's.
        let t = hub_fix_targets(&hubs);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].id, r"USB\ROOT_HUB30\4&1");

        // No row, no answer, two rows, or a list Windows wouldn't give: Unknown, never Off.
        let none = hub_power(input_hubs(&nodes, &rep), Ok(&[]));
        assert!(none.iter().all(|h| matches!(&h.state, SettingState::Unknown { reason } if reason.contains("no power setting"))));
        let blank = rows(&[(r"USB\ROOT_HUB30\4&1_0", None)]);
        assert!(matches!(&hub_power(input_hubs(&nodes, &rep), Ok(&blank))[0].state, SettingState::Unknown { .. }));
        let twice = rows(&[(r"USB\ROOT_HUB30\4&1_0", Some(true)), (r"USB\ROOT_HUB30\4&1_1", Some(true))]);
        let h = hub_power(input_hubs(&nodes, &rep), Ok(&twice));
        assert!(matches!(&h[0].state, SettingState::Unknown { reason } if reason.contains("more than once")));
        assert!(hub_fix_targets(&h).is_empty());
        let denied = hub_power(input_hubs(&nodes, &rep), Err("access denied"));
        assert!(denied.iter().all(|h| matches!(&h.state, SettingState::Unknown { reason } if reason == "Couldn't verify: access denied")));
        // A row whose name only starts the same isn't this hub's.
        let longer = rows(&[(r"USB\ROOT_HUB30\4&10_0", Some(true))]);
        assert!(matches!(hub_power(input_hubs(&nodes, &rep), Ok(&longer))[0].state, SettingState::Unknown { .. }));
    }

    #[test]
    fn instance_names_have_a_strict_shape() {
        assert_eq!(instance_device(r"USB\ROOT_HUB30\4&1A2B&0&0_0"), Some(r"USB\ROOT_HUB30\4&1A2B&0&0"));
        assert_eq!(instance_device(r"USB\ROOT_HUB30\4&1"), None);
        assert_eq!(instance_device("_0"), None);
        for ok in [r"USB\ROOT_HUB30\4&1A2B3C&0&0_0", r"USB\ROOT_HUB\3&2&0_0", r"USB\VID_05E3&PID_0610\5&2B7C&0&5_0", r"usb\vid_05e3&pid_0610\abc.1-2_12"] {
            assert!(hub_instance_ok(ok), "{ok}");
        }
        let long = format!(r"USB\ROOT_HUB30\{}_0", "A".repeat(200));
        for bad in [
            "",
            r"USB\ROOT_HUB30\4&1",                      // no _0 ending
            r"HID\VID_046D&PID_C08B\7&1_0",             // not USB
            r"ACPI\PNP0303\4&1_0",                      // not USB
            r"PCI\VEN_8086&DEV_7AE0\3&1_0",             // the controller
            r"USB\ROOT_HUB30\*_0",                      // wildcard
            r"USB\ROOT_HUB30\4&1' or 1=1_0",            // quotes and spaces
            r"USB\ROOT_HUB30\..\..\4&1_0",               // more than three parts
            r"HKLM\SYSTEM\CurrentControlSet\Enum\USB_0", // a registry key
            r"USB\VID_05E3\HUB_0",                      // no product id
            r"USB\ROOT_HUB30\_0",
            long.as_str(),
        ] {
            assert!(!hub_instance_ok(bad), "{bad}");
        }
    }

    #[test]
    fn undo_only_touches_a_usb_hub_windows_lists_now() {
        let nodes = sample();
        assert_eq!(live_hub(r"USB\ROOT_HUB30\4&1_0", &nodes).map(|n| n.id.as_str()), Ok(r"USB\ROOT_HUB30\4&1"));
        assert!(live_hub(r"usb\vid_05e3&pid_0610\hub_0", &nodes).is_ok());
        // The mouse has a hub's shape (VID and PID) but isn't a hub.
        assert_eq!(live_hub(r"USB\VID_046D&PID_C08B\0001_0", &nodes), Err("Windows doesn't list that device as a USB hub, so it was left alone"));
        assert!(live_hub(r"USB\ROOT_HUB30\9&9_0", &nodes).unwrap_err().contains("isn't plugged in"));
        assert!(live_hub(r"HID\VID_046D&PID_C08B&MI_00\M_0", &nodes).unwrap_err().contains("isn't a USB hub"));
    }
}
