//! The backup for GPU presets and the screen refresh rate.
//!
//! It lives in its own file, %LOCALAPPDATA%\FpsBooster\gpu-backup.json, next
//! to the script's backup.json. The PowerShell script doesn't know about
//! driver settings, so mixing them into its file could confuse it.
//!
//! Same rule as backup.json: the FIRST original is kept. Apply Max FPS, then
//! Balanced, then Undo, and you get the values from before FrameForge, not the
//! Max FPS ones.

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
        self.display.push(DisplaySaved { device: device.into(), hz });
        true
    }

    /// Everything Undo should put back, driver settings first, screen last.
    pub fn restore_steps(&self) -> Vec<Restore> {
        let mut steps: Vec<Restore> = self.nvidia.iter().cloned().map(Restore::Nvidia).collect();
        steps.extend(self.amd.iter().cloned().map(Restore::Amd));
        steps.extend(self.display.iter().cloned().map(Restore::Display));
        steps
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
    /// They go back to their originals first, so switching from Max FPS to
    /// Balanced doesn't leave Max FPS's power setting behind.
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
    fn switching_presets_restores_what_the_new_one_skips() {
        let gpu = detect("NVIDIA GeForce RTX 3070");
        let mut b = GpuBackup::new();
        // Max FPS changed power, low latency, textures, vsync, cap, refresh.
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
