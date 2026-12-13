//! Reads Windows Storage Sense registry settings (strictly read-only via
//! `winreg::RegKey::open_subkey`, which opens with `KEY_READ` only).
//!
//! Keys read:
//! - `HKLM\SOFTWARE\Policies\Microsoft\Windows\StorageSense` (`AllowStorageSenseGlobal`)
//! - `HKCU\Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy`
//!   (`01`, `04`, `08`, `32`, `256`, `512`, `2048`)

use frameforge_core::storage_sense::{interpret, StorageSenseCard, StorageSenseRaw};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

const POLICY_SUBKEY: &str = r"SOFTWARE\Policies\Microsoft\Windows\StorageSense";
const USER_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy";

fn read_dword(key: &RegKey, name: &str) -> Option<u32> {
    key.get_value::<u32, _>(name).ok()
}

/// Reads Windows Storage Sense settings and returns a plain-word status card.
/// Strictly read-only.
pub fn card() -> StorageSenseCard {
    let mut raw = StorageSenseRaw::default();

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    if let Ok(policy) = hklm.open_subkey(POLICY_SUBKEY) {
        raw.policy_global = read_dword(&policy, "AllowStorageSenseGlobal");
    }

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    match hkcu.open_subkey(USER_SUBKEY) {
        Ok(user) => {
            raw.enabled = read_dword(&user, "01");
            raw.clean_temp = read_dword(&user, "04");
            raw.clean_recycle = read_dword(&user, "08");
            raw.clean_downloads = read_dword(&user, "32");
            raw.recycle_days = read_dword(&user, "256");
            raw.downloads_days = read_dword(&user, "512");
            raw.cadence_days = read_dword(&user, "2048");
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Key does not exist yet: Storage Sense hasn't saved a user choice.
        }
        Err(e) => {
            raw.read_error = Some(e.to_string());
        }
    }

    interpret(&raw)
}
