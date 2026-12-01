//! The backup for GPU presets and the screen refresh rate.
//!
//! It lives in its own file, %LOCALAPPDATA%\FpsBooster\gpu-backup.json, next
//! to the script's backup.json. The PowerShell script doesn't know about
//! driver settings, so mixing them into its file could confuse it.
//!
//! Same rule as backup.json: the FIRST original is kept. Apply Most fps, then
//! Balanced, then Undo, and you get the values from before FrameForge, not the
//! Most fps ones.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::gpu::{nv, AmdSetting, Change};

/// One NVIDIA setting as it was before FrameForge changed it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct NvSaved {
    pub id: u32,
    /// False when the base profile didn't hold this setting at all. Undo then
    /// deletes it again instead of writing a value.
    pub existed: bool,
    pub value: u32,
}

/// One AMD setting on one GPU.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct AmdSaved {
    /// ADLX's id for the GPU, so a PC with two AMD GPUs restores the right one.
    pub gpu: String,
    /// The card's name, so a moved id is only matched to the same card.
    /// Empty in backups from older builds.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub name: String,
    pub setting: AmdSetting,
    pub on: bool,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub value: Option<i32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct DisplaySaved {
    pub device: String,
    pub hz: u32,
    /// The monitor's name, since \\.\DISPLAY2 can be another screen after
    /// a dock or a cable change. Empty in older backups.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub monitor: String,
    /// Saved by the Fixes list's refresh fix, not by a preset, so Undo
    /// preset leaves it alone. Undo all still puts it back.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "std::ops::Not::not"))]
    pub from_fix: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub struct GpuBackup {
    #[cfg_attr(feature = "serde", serde(default))]
    pub tool: String,
    #[cfg_attr(feature = "serde", serde(default))]
    pub saved: String,
    /// The preset applied last ("maxfps", "balanced", "quality").
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub preset: Option<String>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub nvidia: Vec<NvSaved>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub amd: Vec<AmdSaved>,
    #[cfg_attr(feature = "serde", serde(default))]
    pub display: Vec<DisplaySaved>,
    /// Settings last changed by hand in the driver panel.
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub by_hand: Vec<ByHand>,
}

/// A driver setting the user changed by hand in the driver panel. A preset
/// switch leaves these alone, so it never undoes a choice made by hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
pub enum ByHand {
    Nvidia(u32),
    Amd(AmdSetting),
}

/// One step of Undo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restore {
    Nvidia(NvSaved),
    Amd(AmdSaved),
    Display(DisplaySaved),
}

impl Restore {
    /// Plain words for "couldn't restore X".
    pub fn describe(&self) -> String {
        match self {
            Restore::Nvidia(s) => format!("NVIDIA {}", nv::name(s.id)),
            Restore::Amd(s) => s.setting.name().to_string(),
            Restore::Display(d) => format!("Refresh rate of {} ({} Hz)", d.device, d.hz),
        }
    }
}

impl GpuBackup {
    pub fn new() -> GpuBackup {
        GpuBackup::default()
    }

    pub fn is_empty(&self) -> bool {
        self.nvidia.is_empty() && self.amd.is_empty() && self.display.is_empty()
    }

    /// Saves the original, unless we already have one. True when it was new.
    pub fn record_nvidia(&mut self, id: u32, existed: bool, value: u32) -> bool {
        if self.nvidia.iter().any(|s| s.id == id) {
            return false;
        }
        self.nvidia.push(NvSaved { id, existed, value });
        true
    }

    pub fn record_amd(&mut self, gpu: &str, setting: AmdSetting, on: bool, value: Option<i32>) -> bool {
        if self.amd.iter().any(|s| s.gpu == gpu && s.setting == setting) {
            return false;
        }
        self.amd.push(AmdSaved {
            gpu: gpu.into(),
            name: String::new(),
            setting,
            on,
            value,
        });
        true
    }

    pub fn record_display(&mut self, device: &str, hz: u32) -> bool {
        if self.display.iter().any(|d| d.device == device) {
            return false;
        }
        self.display.push(DisplaySaved {
            device: device.into(),
            hz,
            monitor: String::new(),
            from_fix: false,
        });
        true
    }

    /// Fills in the card's name on entries saved for that GPU id.
    pub fn name_amd_gpu(&mut self, gpu: &str, name: &str) {
        for s in self.amd.iter_mut().filter(|s| s.gpu == gpu && s.name.is_empty()) {
            s.name = name.into();
        }
    }

    /// Notes which monitor a new display entry was for, and who saved it.
    pub fn tag_display(&mut self, device: &str, monitor: &str, from_fix: bool) {
        if let Some(d) = self.display.iter_mut().find(|d| d.device == device) {
            d.monitor = monitor.into();
            d.from_fix = from_fix;
        }
    }

    /// ADLX's id for a GPU can change after a driver reinstall. `now` lists
    /// (id, name) for the AMD GPUs in the PC right now. Entries saved under an
    /// id that isn't there any more move to the GPU with the same name, but
    /// only when exactly one such GPU has nothing saved of its own. Entries
    /// with no name (older builds) move only on a PC with one AMD GPU whose
    /// backup names one GPU. Call this once, before restoring or recording.
    /// Returns each (old id, new id) it moved.
    pub fn match_moved_amd(&mut self, now: &[(String, String)]) -> Vec<(String, String)> {
        let mut moved = Vec::new();
        let mut ids: Vec<String> = Vec::new();
        for s in &self.amd {
            if !ids.contains(&s.gpu) {
                ids.push(s.gpu.clone());
            }
        }
        let one_saved = ids.len() == 1;
        for old in ids {
            if now.iter().any(|(id, _)| *id == old) {
                continue;
            }
            let free = |b: &GpuBackup, id: &str| !b.amd.iter().any(|s| s.gpu == id);
            let name = self.amd.iter().find(|s| s.gpu == old && !s.name.is_empty()).map(|s| s.name.clone());
            let to: Vec<String> = match name {
                Some(n) => now
                    .iter()
                    .filter(|(id, nm)| *nm == n && free(self, id))
                    .map(|(id, _)| id.clone())
                    .collect(),
                None if one_saved && now.len() == 1 && free(self, &now[0].0) => vec![now[0].0.clone()],
                None => vec![],
            };
            if let [to] = to.as_slice() {
                for s in self.amd.iter_mut().filter(|s| s.gpu == old) {
                    s.gpu = to.clone();
                }
                moved.push((old, to.clone()));
            }
        }
        moved
    }

    /// True when Undo preset has something it would put back: driver
    /// settings not changed by hand, or a refresh rate a preset changed.
    pub fn preset_held(&self) -> bool {
        self.nvidia.iter().any(|s| !self.is_by_hand(ByHand::Nvidia(s.id)))
            || self.amd.iter().any(|s| !self.is_by_hand(ByHand::Amd(s.setting)))
            || self.display.iter().any(|d| !d.from_fix)
    }

    /// Everything Undo should put back, driver settings first, screen last.
    /// Only what FrameForge itself could have saved (see `drop_unknown`).
    pub fn restore_steps(&self) -> Vec<Restore> {
        let mut steps: Vec<Restore> = self.nvidia.iter().filter(|s| nv::frameforge_changes(s.id)).cloned().map(Restore::Nvidia).collect();
        steps.extend(self.amd.iter().cloned().map(Restore::Amd));
        steps.extend(self.display.iter().filter(|d| display_ok(d)).cloned().map(Restore::Display));
        steps
    }

    /// Removes entries FrameForge never writes: an NVIDIA setting it doesn't
    /// change, or a screen entry that isn't a real display and refresh rate.
    /// gpu-backup.json can be edited by any program you run, and Undo runs
    /// as administrator, so those are dropped instead of put "back".
    /// Returns how many were dropped.
    pub fn drop_unknown(&mut self) -> usize {
        let before = self.nvidia.len() + self.display.len();
        self.nvidia.retain(|s| nv::frameforge_changes(s.id));
        self.display.retain(display_ok);
        before - self.nvidia.len() - self.display.len()
    }

    /// Marks a setting as changed by hand in the driver panel.
    pub fn mark_by_hand(&mut self, b: ByHand) {
        if !self.by_hand.contains(&b) {
            self.by_hand.push(b);
        }
    }

    pub fn is_by_hand(&self, b: ByHand) -> bool {
        self.by_hand.contains(&b)
    }

    /// A preset just set these, so they're the preset's again.
    pub fn taken_by_preset(&mut self, changes: &[Change]) {
        self.by_hand.retain(|b| {
            !changes.iter().any(|c| match (c, b) {
                (Change::Nvidia { id, .. }, ByHand::Nvidia(x)) => id == x,
                (Change::Amd { setting, .. }, ByHand::Amd(x)) => setting == x,
                _ => false,
            })
        });
    }

    /// Driver settings the last preset changed that the next one won't.
    /// They go back to their originals first, so switching from Most fps to
    /// Balanced doesn't leave Most fps's power setting behind.
    /// Settings changed by hand in the driver panel stay as the user set them.
    /// The refresh rate is never "stale": the top rate is right for every preset.
    pub fn stale(&self, next: &[Change]) -> Vec<Restore> {
        let mut steps = Vec::new();
        for s in self
            .nvidia
            .iter()
            .filter(|s| nv::preset_managed(s.id) && !self.is_by_hand(ByHand::Nvidia(s.id)))
        {
            let kept = next.iter().any(|c| matches!(c, Change::Nvidia { id, .. } if *id == s.id));
            if !kept {
                steps.push(Restore::Nvidia(s.clone()));
            }
        }
        for s in self
            .amd
            .iter()
            .filter(|s| s.setting.preset_managed() && !self.is_by_hand(ByHand::Amd(s.setting)))
        {
            let kept = next
                .iter()
                .any(|c| matches!(c, Change::Amd { setting, .. } if *setting == s.setting));
            if !kept {
                steps.push(Restore::Amd(s.clone()));
            }
        }
        steps
    }

    /// The saved originals for one panel setting: one for NVIDIA, one per
    /// GPU for AMD. Empty when FrameForge never changed it.
    pub fn saved_for(&self, change: &Change) -> Vec<Restore> {
        match change {
            Change::Nvidia { id, .. } => self.nvidia.iter().filter(|s| s.id == *id).cloned().map(Restore::Nvidia).collect(),
            Change::Amd { setting, .. } => self
                .amd
                .iter()
                .filter(|s| s.setting == *setting)
                .cloned()
                .map(Restore::Amd)
                .collect(),
            Change::Refresh { device, .. } => self
                .display
                .iter()
                .filter(|d| d.device == *device)
                .cloned()
                .map(Restore::Display)
                .collect(),
        }
    }

    /// Drops one entry after it was put back.
    /// A step read before `match_moved_amd`, with its GPU id changed to the
    /// one it moved to, so `forget` finds the entry under its new id.
    pub fn moved_step(step: &Restore, moved: &[(String, String)]) -> Restore {
        let mut step = step.clone();
        if let Restore::Amd(s) = &mut step {
            if let Some((_, new)) = moved.iter().find(|(old, _)| *old == s.gpu) {
                s.gpu = new.clone();
            }
        }
        step
    }

    pub fn forget(&mut self, step: &Restore) {
        match step {
            Restore::Nvidia(s) => {
                self.nvidia.retain(|x| x.id != s.id);
                self.by_hand.retain(|b| *b != ByHand::Nvidia(s.id));
            }
            Restore::Amd(s) => {
                self.amd.retain(|x| !(x.gpu == s.gpu && x.setting == s.setting));
                if !self.amd.iter().any(|x| x.setting == s.setting) {
                    self.by_hand.retain(|b| *b != ByHand::Amd(s.setting));
                }
            }
            Restore::Display(d) => self.display.retain(|x| x.device != d.device),
        }
        if self.nvidia.is_empty() && self.amd.is_empty() {
            self.preset = None;
        }
    }
}

/// A screen entry FrameForge could have saved: a \\.\DISPLAYn device and
/// a refresh rate a monitor can run at.
fn display_ok(d: &DisplaySaved) -> bool {
    let n = d.device.strip_prefix(r"\\.\DISPLAY").unwrap_or("");
    !n.is_empty() && n.len() <= 3 && n.bytes().all(|b| b.is_ascii_digit()) && (24..=1000).contains(&d.hz)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::{detect, plan, Preset};

    #[test]
    fn a_preset_switch_keeps_what_was_changed_by_hand() {
        let mut b = GpuBackup::new();
        b.record_nvidia(nv::POWER_MODE, true, 0);
        b.record_amd("1", AmdSetting::AntiLag, false, None);
        b.mark_by_hand(ByHand::Nvidia(nv::POWER_MODE));
        b.mark_by_hand(ByHand::Amd(AmdSetting::AntiLag));
        assert!(b.stale(&[]).is_empty(), "nothing changed by hand is stale");

        // A preset that sets power takes it back; a later switch may restore it.
        b.taken_by_preset(&[Change::Nvidia {
            id: nv::POWER_MODE,
            value: 1,
        }]);
        assert!(!b.is_by_hand(ByHand::Nvidia(nv::POWER_MODE)));
        assert_eq!(b.stale(&[]).len(), 1);

        // Putting a setting back clears its mark.
        b.forget(&Restore::Amd(b.amd[0].clone()));
        assert!(b.by_hand.is_empty());
    }

    #[test]
    fn a_moved_gpu_id_only_matches_the_same_card() {
        let now = |list: &[(&str, &str)]| list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        // APU plus card, APU turned off: the APU's entries don't move to the card.
        let mut b = GpuBackup::new();
        b.record_amd("10", AmdSetting::AntiLag, false, None);
        b.name_amd_gpu("10", "AMD Radeon RX 7800 XT");
        b.record_amd("20", AmdSetting::AntiLag, true, None);
        b.name_amd_gpu("20", "AMD Radeon(TM) Graphics");
        b.match_moved_amd(&now(&[("10", "AMD Radeon RX 7800 XT")]));
        assert_eq!(b.amd[1].gpu, "20");
        // Driver reinstall: same card, new id.
        b.match_moved_amd(&now(&[("11", "AMD Radeon RX 7800 XT"), ("21", "AMD Radeon(TM) Graphics")]));
        assert_eq!((b.amd[0].gpu.as_str(), b.amd[1].gpu.as_str()), ("11", "21"));
        // A different card in the slot gets nothing.
        let mut b = GpuBackup::new();
        b.record_amd("10", AmdSetting::Chill, false, None);
        b.name_amd_gpu("10", "AMD Radeon RX 6600");
        b.match_moved_amd(&now(&[("12", "AMD Radeon RX 7600")]));
        assert_eq!(b.amd[0].gpu, "10");
        // Older backups with no name: only one GPU on each side.
        let mut b = GpuBackup::new();
        b.record_amd("0", AmdSetting::Chill, false, None);
        b.match_moved_amd(&now(&[("list-0", "AMD Radeon RX 580")]));
        assert_eq!(b.amd[0].gpu, "list-0");
        // A new id that already has its own entries is left alone.
        let mut b = GpuBackup::new();
        b.record_amd("1", AmdSetting::Chill, false, None);
        b.record_amd("2", AmdSetting::Boost, false, None);
        b.match_moved_amd(&now(&[("2", "x")]));
        assert_eq!(b.amd[0].gpu, "1");
    }

    #[test]
    fn undo_preset_holds_only_what_it_would_put_back() {
        let mut b = GpuBackup::new();
        b.record_display("D1", 60);
        b.tag_display("D1", "Dell", true);
        b.record_nvidia(nv::SHADER_CACHE_SIZE, true, 0);
        b.mark_by_hand(ByHand::Nvidia(nv::SHADER_CACHE_SIZE));
        assert!(!b.preset_held(), "a refresh fix and a hand change aren't the preset's");
        b.record_amd("1", AmdSetting::AntiLag, false, None);
        assert!(b.preset_held());
    }

    #[test]
    fn keeps_first_original() {
        let mut b = GpuBackup::new();
        assert!(b.record_nvidia(nv::VSYNC, true, nv::VSYNC_APP));
        assert!(!b.record_nvidia(nv::VSYNC, true, nv::VSYNC_OFF));
        assert_eq!(b.nvidia[0].value, nv::VSYNC_APP);
        assert!(b.record_amd("1", AmdSetting::AntiLag, false, None));
        assert!(b.record_amd("2", AmdSetting::AntiLag, true, None), "second GPU is its own entry");
        assert!(!b.record_amd("1", AmdSetting::AntiLag, true, None));
        assert!(b.record_display("\\\\.\\DISPLAY1", 60));
        assert!(!b.record_display("\\\\.\\DISPLAY1", 144));
        assert_eq!(b.restore_steps().len(), 4);
    }

    #[test]
    fn put_back_after_a_gpu_id_change_clears_the_entry() {
        let mut b = GpuBackup::new();
        b.record_amd("old", AmdSetting::AntiLag, false, None);
        b.name_amd_gpu("old", "Radeon RX 7800 XT");
        // Read before the ids are matched, as the driver panel does.
        let step = b.restore_steps().remove(0);
        let moved = b.match_moved_amd(&[("new".into(), "Radeon RX 7800 XT".into())]);
        assert_eq!(moved, vec![("old".to_string(), "new".to_string())]);
        b.forget(&step);
        assert_eq!(b.amd.len(), 1, "the old step no longer matches");
        b.forget(&GpuBackup::moved_step(&step, &moved));
        assert!(b.amd.is_empty(), "the moved step does");
    }

    #[test]
    fn undo_writes_only_what_frameforge_changes() {
        let mut b = GpuBackup::new();
        b.record_nvidia(nv::VSYNC, true, nv::VSYNC_APP);
        b.record_nvidia(nv::THREADED, true, nv::THREADED_AUTO);
        // Planted: a driver setting FrameForge never touches, and screens
        // that aren't a display or a real refresh rate.
        b.record_nvidia(0x1234_5678, true, 1);
        b.record_display("\\\\.\\DISPLAY1", 144);
        b.record_display("\\\\.\\DISPLAY2", 0);
        b.record_display("C:\\x", 60);
        assert_eq!(b.restore_steps().len(), 3, "VSync, Threaded, DISPLAY1");
        assert_eq!(b.drop_unknown(), 3);
        assert_eq!(b.nvidia.len(), 2);
        assert_eq!(b.display.len(), 1);
        assert_eq!(b.drop_unknown(), 0);
    }

    #[test]
    fn switching_presets_restores_what_the_new_one_skips() {
        let gpu = detect("NVIDIA GeForce RTX 3070");
        let mut b = GpuBackup::new();
        // Most fps changed power, low latency, textures, vsync, cap, refresh.
        for c in plan(Preset::MaxFps, &gpu, None).changes {
            if let Change::Nvidia { id, .. } = c {
                b.record_nvidia(id, false, 0);
            }
        }
        b.record_display("\\\\.\\DISPLAY1", 60);
        let quality = plan(Preset::Quality, &gpu, None).changes;
        let stale: Vec<u32> = b
            .stale(&quality)
            .iter()
            .map(|s| match s {
                Restore::Nvidia(n) => n.id,
                _ => panic!("display is never stale"),
            })
            .collect();
        assert!(stale.contains(&nv::POWER_MODE));
        assert!(stale.contains(&nv::FRAME_CAP), "Quality has no cap without a refresh rate");
        assert!(!stale.contains(&nv::VSYNC));
    }

    #[test]
    fn forget_clears_preset_when_drivers_are_back() {
        let mut b = GpuBackup::new();
        b.preset = Some("balanced".into());
        b.record_nvidia(nv::VSYNC, true, 1);
        b.record_display("D1", 60);
        b.forget(&Restore::Nvidia(b.nvidia[0].clone()));
        assert_eq!(b.preset, None);
        assert!(!b.is_empty(), "the screen entry is still there");
        b.forget(&Restore::Display(b.display[0].clone()));
        assert!(b.is_empty());
    }

    #[test]
    fn panel_only_settings_survive_a_preset_switch() {
        let gpu = detect("NVIDIA GeForce RTX 3070");
        let mut b = GpuBackup::new();
        b.record_nvidia(nv::SHADER_CACHE_SIZE, false, 0);
        b.record_nvidia(nv::POWER_MODE, false, 0);
        b.record_amd("1", AmdSetting::EnhancedSync, false, None);
        let stale = b.stale(&plan(Preset::Quality, &gpu, None).changes);
        assert_eq!(
            stale,
            vec![Restore::Nvidia(b.nvidia[1].clone())],
            "only the preset's power setting goes back"
        );
        let saved = b.saved_for(&Change::Nvidia {
            id: nv::SHADER_CACHE_SIZE,
            value: 1,
        });
        assert_eq!(saved.len(), 1);
        assert!(b.saved_for(&Change::Nvidia { id: nv::VSYNC, value: 1 }).is_empty());
        assert_eq!(
            b.saved_for(&Change::Amd {
                setting: AmdSetting::EnhancedSync,
                on: true,
                value: None
            })
            .len(),
            1
        );
    }
}
