//! Reading and writing the Windows registry, with the `winreg` crate.
//!
//! Paths use the script's style, `HKCU:\Software\...`, everywhere, so the
//! backup file stays the same as the PowerShell version.
//! Every write goes through `set_with_backup`, which saves the original first.
//! Every write and delete is read back, so "done" means Windows kept it.

use frameforge_core::backup::{Backup, RegData};
use frameforge_core::parse::{split_reg_path, Hive};
use winreg::enums::{RegType, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, HKEY_USERS};
use winreg::{RegKey, RegValue};

use super::files;

fn hive_key(hive: Hive) -> RegKey {
    match hive {
        Hive::CurrentUser => RegKey::predef(HKEY_CURRENT_USER),
        Hive::LocalMachine => RegKey::predef(HKEY_LOCAL_MACHINE),
        Hive::Users => RegKey::predef(HKEY_USERS),
    }
}

/// Opens a key for reading. None if it doesn't exist (that's normal).
fn open(path: &str) -> Option<RegKey> {
    let (hive, sub) = split_reg_path(path)?;
    hive_key(hive).open_subkey(sub).ok()
}

/// Windows' type number for a winreg type, and back.
fn type_code(t: &RegType) -> u32 {
    use RegType::*;
    match t {
        REG_SZ => 1,
        REG_EXPAND_SZ => 2,
        REG_BINARY => 3,
        REG_DWORD => 4,
        REG_MULTI_SZ => 7,
        REG_QWORD => 11,
        _ => 0, // a type we never use
    }
}

fn reg_type(code: u32) -> RegType {
    use RegType::*;
    match code {
        1 => REG_SZ,
        2 => REG_EXPAND_SZ,
        4 => REG_DWORD,
        7 => REG_MULTI_SZ,
        11 => REG_QWORD,
        _ => REG_BINARY,
    }
}

/// Why Windows wouldn't let us read a value, if it didn't. A missing key or
/// value is normal (Windows uses its default), so that gives None.
pub fn read_error(path: &str, name: &str) -> Option<String> {
    let (hive, sub) = split_reg_path(path)?;
    let describe = |e: std::io::Error| {
        if e.kind() == std::io::ErrorKind::PermissionDenied {
            "Windows said access denied".to_string()
        } else {
            e.to_string()
        }
    };
    let key = match hive_key(hive).open_subkey(sub) {
        Ok(k) => k,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => return Some(describe(e)),
    };
    match key.get_raw_value(name) {
        Ok(_) => None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(describe(e)),
    }
}

/// Reads one value with its type. None if the key or value is missing.
pub fn read(path: &str, name: &str) -> Option<RegData> {
    let raw = open(path)?.get_raw_value(name).ok()?;
    RegData::from_raw(type_code(&raw.vtype), &raw.bytes)
}

pub fn read_u32(path: &str, name: &str) -> Option<u32> {
    read(path, name)?.as_u32()
}

pub fn read_text(path: &str, name: &str) -> Option<String> {
    read(path, name)?.as_text().map(str::to_string)
}

/// Every value in a key as (name, text). Used for the startup "Run" lists.
pub fn values_as_text(path: &str) -> Vec<(String, String)> {
    let Some(key) = open(path) else { return vec![] };
    key.enum_values()
        .flatten()
        .filter(|(name, _)| !name.is_empty())
        .map(|(name, raw)| {
            let text = RegData::from_raw(type_code(&raw.vtype), &raw.bytes)
                .and_then(|d| d.as_text().map(str::to_string))
                .unwrap_or_default();
            (name, text)
        })
        .collect()
}

/// The names of a key's subkeys. None if the key can't be opened.
pub fn subkey_names(path: &str) -> Option<Vec<String>> {
    Some(open(path)?.enum_keys().flatten().collect())
}

/// Raw bytes, for Task Manager's startup on/off switch.
pub fn read_bytes(path: &str, name: &str) -> Option<Vec<u8>> {
    match read(path, name)? {
        RegData::Binary(b) => Some(b),
        _ => None,
    }
}

/// Writes a value, creating the key only if it's missing.
/// (We never recreate an existing key, because that could wipe it.)
fn write(path: &str, name: &str, data: &RegData) -> Result<(), String> {
    let (hive, sub) = split_reg_path(path).ok_or("unknown registry path")?;
    // Ask only for what the write needs. Plain create_subkey asks for full
    // access, which a policy key can refuse even when setting a value is allowed.
    let (key, _) = hive_key(hive)
        .create_subkey_with_flags(sub, winreg::enums::KEY_QUERY_VALUE | winreg::enums::KEY_SET_VALUE)
        .map_err(|e| friendly(path, e))?;
    let (code, bytes) = data.to_raw();
    key.set_raw_value(
        name,
        &RegValue {
            bytes,
            vtype: reg_type(code),
        },
    )
    .map_err(|e| friendly(path, e))
}

/// Writes a value, then reads it back. Only a value Windows really kept
/// counts as done, so the app never says a change worked when it didn't.
fn write_checked(path: &str, name: &str, data: &RegData) -> Result<(), String> {
    write(path, name, data)?;
    match read(path, name) {
        Some(now) if &now == data => Ok(()),
        _ => Err(format!("Windows didn't keep the new value for {path}\\{name}")),
    }
}

/// Removes a value, then checks it's really gone. Already gone counts as success.
pub fn delete(path: &str, name: &str) -> Result<(), String> {
    delete_unchecked(path, name)?;
    if read(path, name).is_some() {
        return Err(format!("Windows didn't remove {path}\\{name}"));
    }
    Ok(())
}

fn delete_unchecked(path: &str, name: &str) -> Result<(), String> {
    let (hive, sub) = split_reg_path(path).ok_or("unknown registry path")?;
    let key = match hive_key(hive).open_subkey_with_flags(sub, winreg::enums::KEY_WRITE) {
        Ok(key) => key,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(friendly(path, e)),
    };
    match key.delete_value(name) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(friendly(path, e)),
    }
}

/// Restores a value from the backup (used by Undo), and checks it's back.
pub fn restore(path: &str, name: &str, data: &RegData) -> Result<(), String> {
    write_checked(path, name, data)
}

/// The one way fixes change the registry: remember the original, save the
/// backup file to disk, and only then make the change.
pub fn set_with_backup(backup: &mut Backup, path: &str, name: &str, data: RegData) -> Result<(), String> {
    // A value Windows won't let us read would be saved as "wasn't there",
    // and Undo would then delete it. Nothing changes then.
    if let Some(why) = read_error(path, name) {
        return Err(format!("{path}\\{name}: {why} when reading it first, so it was left alone."));
    }
    let current = read(path, name);
    // A value of a type we can't store would be saved as "wasn't there", and
    // Undo would then delete it. Leave such a value alone instead.
    if current.is_none() && open(path).is_some_and(|k| k.get_raw_value(name).is_ok()) {
        return Err(format!("{path}\\{name} holds a kind of value TweakHawk can't back up, so it was left alone."));
    }
    if backup.record_registry(path, name, current.as_ref()) {
        files::save_backup(backup)?;
    }
    write_checked(path, name, &data)
}

fn friendly(path: &str, e: std::io::Error) -> String {
    if e.kind() == std::io::ErrorKind::PermissionDenied {
        format!("Windows said no to changing {path}. Try running TweakHawk as administrator.")
    } else {
        format!("Could not change {path}: {e}")
    }
}
