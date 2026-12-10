//! Game drives: where Steam, Epic and the Xbox app keep your games, whether
//! each of those drives is a hard drive (HDD) or an SSD, and whether it still
//! has room for game updates.
//!
//! The Windows side reads the launchers' own lists (Steam's
//! libraryfolders.vdf, Epic's .item manifests, the Xbox app's .GamingRoot
//! file at the top of a drive) and each drive's type and free space. This file
//! reads the lists and judges the drives. Everything here only reads: no game
//! is moved, and no launcher setting is changed.

use crate::model::{Check, MediaType, Status};

/// The biggest list file read, in bytes. A real one is a few KB.
pub const MAX_LIST_BYTES: usize = 1 << 20;
/// At most this many library folders are kept from one list.
pub const MAX_LIBRARIES: usize = 64;
/// Windows' classic path limit.
pub const MAX_PATH_CHARS: usize = 260;
/// A game drive with less free room than this counts as tight, in GB.
pub const TIGHT_GB: u64 = 20;
/// Or with less than this share free, in percent.
pub const TIGHT_PCT: u64 = 10;
/// Points off for games on a hard drive.
pub const HDD_PENALTY: u32 = 4;
/// Points off for a game drive that's nearly full.
pub const SPACE_PENALTY: u32 = 3;

/// One folder a launcher keeps games in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    /// "Steam", "Epic" or "Xbox".
    pub store: String,
    pub path: String,
    /// Games the list says are in it. 0 when the list doesn't say.
    pub games: u32,
}

/// One drive that holds games, as the Windows side measured it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryDrive {
    /// Like "D:".
    pub drive: String,
    /// The launchers with games on it, in the order first seen.
    pub stores: Vec<String>,
    pub games: u32,
    pub media: MediaType,
    pub free_bytes: Option<u64>,
    pub size_bytes: Option<u64>,
    /// Some(true) when the drive is connected over NVMe, Some(false) for
    /// any other connection, None when Windows didn't say.
    pub nvme: Option<bool>,
}

/// "D:" for a path like "D:\SteamLibrary", in capitals. None for anything
/// that isn't a plain drive path (network shares, relative paths).
pub fn drive_of(path: &str) -> Option<String> {
    let b = path.as_bytes();
    if b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') {
        Some(format!("{}:", (b[0] as char).to_ascii_uppercase()))
    } else {
        None
    }
}

/// A path is kept only when it's a plain drive path of a sane length with no
/// control characters in it.
fn sane_path(p: &str) -> bool {
    p.chars().count() <= MAX_PATH_CHARS && !p.chars().any(char::is_control) && drive_of(p).is_some()
}

/// A piece of a Valve KeyValues (.vdf) file.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Token {
    Text(String),
    Open,
    Close,
}

/// The quoted strings and braces of a .vdf file. Inside a string, \\ is a
/// backslash and \" a quote. None when the text is broken.
pub(crate) fn vdf_tokens(text: &str) -> Option<Vec<Token>> {
    vdf_tokens_capped(text, 4096)
}

/// Like `vdf_tokens`, with a different longest string. Steam's
/// localconfig.vdf keeps long JSON text in some values, so the overlay
/// check allows more than the library list does.
pub(crate) fn vdf_tokens_capped(text: &str, max_string: usize) -> Option<Vec<Token>> {
    let mut out = Vec::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                let mut s = String::new();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            '\\' => s.push('\\'),
                            '"' => s.push('"'),
                            'n' => s.push('\n'),
                            't' => s.push('\t'),
                            other => {
                                s.push('\\');
                                s.push(other);
                            }
                        },
                        other => s.push(other),
                    }
                    if s.len() > max_string {
                        return None;
                    }
                }
                out.push(Token::Text(s));
            }
            '{' => out.push(Token::Open),
            '}' => out.push(Token::Close),
            '/' if chars.peek() == Some(&'/') => {
                // A comment runs to the end of the line.
                for c in chars.by_ref() {
                    if c == '\n' {
                        break;
                    }
                }
            }
            c if c.is_whitespace() => {}
            _ => return None,
        }
    }
    Some(out)
}

/// Steam's library folders from libraryfolders.vdf, with how many games each
/// one lists. A library with no games is left out: Steam keeps its own
/// folder in the list even when every game is somewhere else. Broken or
/// oversized text gives an empty list.
pub fn steam_libraries(vdf: &str) -> Vec<Library> {
    if vdf.len() > MAX_LIST_BYTES {
        return Vec::new();
    }
    let Some(tokens) = vdf_tokens(vdf) else { return Vec::new() };
    // Walk the tree: depth 1 is "libraryfolders", depth 2 each library,
    // depth 3 a library's "apps" block.
    let mut out: Vec<Library> = Vec::new();
    let mut depth = 0usize;
    let mut current: Option<usize> = None;
    let mut in_apps = false;
    let mut i = 0;
    while i < tokens.len() {
        match (&tokens[i], tokens.get(i + 1)) {
            (Token::Open, _) => {
                depth += 1;
                i += 1;
            }
            (Token::Close, _) => {
                if depth == 0 {
                    return Vec::new();
                }
                depth -= 1;
                if depth < 3 {
                    in_apps = false;
                }
                if depth < 2 {
                    current = None;
                }
                i += 1;
            }
            // A key with a value.
            (Token::Text(key), Some(Token::Text(value))) => {
                if depth == 2 && key.eq_ignore_ascii_case("path") && sane_path(value) && out.len() < MAX_LIBRARIES {
                    out.push(Library {
                        store: "Steam".into(),
                        path: value.clone(),
                        games: 0,
                    });
                    current = Some(out.len() - 1);
                } else if depth == 3 && in_apps {
                    if let Some(c) = current {
                        out[c].games = out[c].games.saturating_add(1);
                    }
                }
                i += 2;
            }
            // A key that opens a block.
            (Token::Text(key), Some(Token::Open)) => {
                if depth == 2 && key.eq_ignore_ascii_case("apps") {
                    in_apps = true;
                }
                i += 1;
            }
            _ => return Vec::new(),
        }
    }
    if depth != 0 {
        return Vec::new();
    }
    out.retain(|l| l.games > 0);
    out
}

/// A JSON string starting right after its opening quote, with its escapes
/// read. None when it's broken.
fn json_string(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if hex.len() != 4 {
                        return None;
                    }
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                // \n, \t and the rest would only make a path we don't keep.
                _ => return None,
            },
            c => out.push(c),
        }
        if out.len() > 4096 {
            return None;
        }
    }
}

/// The game folder in one Epic Games Launcher manifest (.item, JSON): its
/// "InstallLocation". None when the text is oversized, broken or the path
/// isn't a plain drive path.
pub fn epic_install(item: &str) -> Option<String> {
    if item.len() > MAX_LIST_BYTES {
        return None;
    }
    let at = item.find("\"InstallLocation\"")?;
    let rest = item[at + "\"InstallLocation\"".len()..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let path = json_string(rest.strip_prefix('"')?)?;
    sane_path(&path).then_some(path)
}

/// The libraries grouped by drive, before the drives are measured: each
/// drive once, with its launchers and games added up.
pub fn by_drive(libraries: &[Library]) -> Vec<LibraryDrive> {
    let mut out: Vec<LibraryDrive> = Vec::new();
    for l in libraries {
        let Some(drive) = drive_of(&l.path) else { continue };
        let d = match out.iter_mut().position(|d| d.drive == drive) {
            Some(i) => &mut out[i],
            None => {
                out.push(LibraryDrive {
                    drive,
                    stores: Vec::new(),
                    games: 0,
                    media: MediaType::Unknown,
                    free_bytes: None,
                    size_bytes: None,
                    nvme: None,
                });
                out.last_mut().expect("just pushed")
            }
        };
        if !d.stores.contains(&l.store) {
            d.stores.push(l.store.clone());
        }
        d.games = d.games.saturating_add(l.games);
    }
    out.sort_by(|a, b| a.drive.cmp(&b.drive));
    out
}

fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// "D: (Steam, 12 games)".
fn label(d: &LibraryDrive) -> String {
    let games = match d.games {
        0 => String::new(),
        1 => ", 1 game".into(),
        n => format!(", {n} games"),
    };
    format!("{} ({}{games})", d.drive, d.stores.join(" and "))
}

fn gb(bytes: u64) -> u64 {
    bytes / 1_073_741_824
}

/// The rows for Game drives and Game drive space. `windows_drive` (like
/// "C:") is left out of the space row: Disk space already covers it. No
/// rows when no launcher keeps games on this PC.
pub fn checks(drives: &[LibraryDrive], windows_drive: &str) -> Vec<Check> {
    let mut out = Vec::new();
    if drives.is_empty() {
        return out;
    }
    let hdd: Vec<String> = drives.iter().filter(|d| d.media == MediaType::Hdd).map(label).collect();
    let ssd: Vec<String> = drives
        .iter()
        .filter(|d| d.media == MediaType::Ssd)
        .map(|d| d.drive.clone())
        .collect();
    if !hdd.is_empty() {
        out.push(Check::new(
            "Game drives",
            Status::Warn,
            format!("On a hard drive (HDD): {}", and_list(&hdd)),
            HDD_PENALTY,
            "Hard drives load slowly and can stutter in big open-world games. Move the games you play most to an SSD: Steam, Epic and the Xbox app each have a Move option for a game. TweakHawk doesn't move games",
        ));
    } else if !ssd.is_empty() {
        out.push(Check::new(
            "Game drives",
            Status::Good,
            format!("Your games are on SSDs: {}", and_list(&ssd)),
            0,
            "",
        ));
    }

    let windows_drive = windows_drive.trim().to_ascii_uppercase();
    let measured: Vec<(&LibraryDrive, u64, u64)> = drives
        .iter()
        .filter(|d| d.drive != windows_drive)
        .filter_map(|d| match (d.free_bytes, d.size_bytes) {
            (Some(f), Some(s)) if s > 0 && f <= s => Some((d, f, s)),
            _ => None,
        })
        .collect();
    let tight: Vec<String> = measured
        .iter()
        .filter(|(_, f, s)| gb(*f) < TIGHT_GB || f.saturating_mul(100) / s < TIGHT_PCT)
        .map(|(d, f, s)| format!("{} has {} GB free ({}%)", d.drive, gb(*f), f.saturating_mul(100) / s))
        .collect();
    if !tight.is_empty() {
        out.push(Check::new(
            "Game drive space",
            Status::Warn,
            and_list(&tight),
            SPACE_PENALTY,
            "Game updates need free room to download and unpack, sometimes as much as the game itself. Uninstall games you finished, or move some to another drive",
        ));
    } else if !measured.is_empty() {
        let room: Vec<String> = measured.iter().map(|(d, f, _)| format!("{} {} GB free", d.drive, gb(*f))).collect();
        out.push(Check::new(
            "Game drive space",
            Status::Good,
            format!("Room for updates: {}", and_list(&room)),
            0,
            "",
        ));
    }
    out
}

/// One line for the Game drives row on DirectStorage, which lets the few
/// games built for it load faster from an NVMe SSD. Its full storage path
/// needs Windows 11. None when no game drive's connection is known. Info
/// only: it never changes the score, and it's about loading, not fps.
pub fn directstorage_line(drives: &[LibraryDrive], windows_11: bool) -> Option<String> {
    let nvme: Vec<String> = drives.iter().filter(|d| d.nvme == Some(true)).map(|d| d.drive.clone()).collect();
    let other_ssd: Vec<String> = drives
        .iter()
        .filter(|d| d.nvme == Some(false) && d.media == MediaType::Ssd)
        .map(|d| d.drive.clone())
        .collect();
    if !nvme.is_empty() {
        Some(if windows_11 {
            format!(
                "DirectStorage: ready on {} (NVMe SSD on Windows 11). Only the few games built for it use it, and it speeds up loading, not fps.",
                and_list(&nvme)
            )
        } else {
            format!(
                "DirectStorage: {} is NVMe, but its full speed-up needs Windows 11. Games that use it still run on Windows 10.",
                and_list(&nvme)
            )
        })
    } else if !other_ssd.is_empty() {
        Some(format!(
            "DirectStorage: loads fastest from an NVMe SSD. Games that use it still run on {}.",
            and_list(&other_ssd)
        ))
    } else {
        None
    }
}

/// An SSD with less than this share free counts as nearly full, in percent.
pub const SSD_HEADROOM_PCT: u64 = 15;

/// The SSD headroom row: every SSD that holds Windows (`windows`: its drive,
/// free and total bytes, only when it's an SSD) or games, with less than
/// 15% free. Read only, no points (Disk space already scores the Windows
/// drive). None when no SSD could be measured.
pub fn ssd_headroom(windows: Option<(&str, u64, u64)>, drives: &[LibraryDrive]) -> Option<Check> {
    let mut seen: Vec<(String, u64, u64)> = Vec::new();
    if let Some((d, f, s)) = windows {
        seen.push((d.trim().to_ascii_uppercase(), f, s));
    }
    for d in drives.iter().filter(|d| d.media == MediaType::Ssd) {
        if let (Some(f), Some(s)) = (d.free_bytes, d.size_bytes) {
            if !seen.iter().any(|(x, _, _)| *x == d.drive) {
                seen.push((d.drive.clone(), f, s));
            }
        }
    }
    let measured: Vec<(String, u64, u64)> = seen.into_iter().filter(|(_, f, s)| *s > 0 && f <= s).collect();
    if measured.is_empty() {
        return None;
    }
    let tight: Vec<String> = measured
        .iter()
        .filter(|(_, f, s)| f.saturating_mul(100) / s < SSD_HEADROOM_PCT)
        .map(|(d, f, s)| format!("{d} has {}% free ({} GB)", f.saturating_mul(100) / s, gb(*f)))
        .collect();
    Some(if tight.is_empty() {
        Check::new("SSD headroom", Status::Good, "Your SSDs with Windows or games have at least 15% free", 0, "")
    } else {
        Check::new(
            "SSD headroom",
            Status::Warn,
            format!("Nearly full: {}", and_list(&tight)),
            0,
            "A nearly full SSD has fewer free blocks to write to, so it slows down, and games that stream textures and levels from it while you play can stutter. Keep at least 15% free: uninstall games you finished, clean up in Fixes, or move some games to another drive",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directstorage_is_one_honest_line() {
        let mut d = ssd("D:", 500, 1000);
        assert_eq!(directstorage_line(std::slice::from_ref(&d), true), None, "no line when the connection is unknown");
        d.nvme = Some(true);
        let line = directstorage_line(std::slice::from_ref(&d), true).unwrap();
        assert!(line.contains("ready on D:") && line.contains("not fps"));
        let w10 = directstorage_line(std::slice::from_ref(&d), false).unwrap();
        assert!(w10.contains("needs Windows 11") && !w10.contains("ready"));
        d.nvme = Some(false);
        assert!(directstorage_line(std::slice::from_ref(&d), true).unwrap().contains("still run on D:"));
        d.media = MediaType::Hdd;
        assert_eq!(directstorage_line(std::slice::from_ref(&d), true), None, "the hard drive row already says to move games");
    }

    fn ssd(drive: &str, free_gb: u64, size_gb: u64) -> LibraryDrive {
        LibraryDrive {
            drive: drive.into(),
            stores: vec!["Steam".into()],
            games: 1,
            media: MediaType::Ssd,
            free_bytes: Some(free_gb << 30),
            size_bytes: Some(size_gb << 30),
            nvme: None,
        }
    }

    #[test]
    fn ssd_headroom_flags_each_ssd_under_15_percent_once() {
        let g = 1u64 << 30;
        let c = ssd_headroom(Some(("c:", 40 * g, 500 * g)), &[ssd("C:", 40, 500), ssd("D:", 300, 1000)]).unwrap();
        assert_eq!(c.status, Status::Warn);
        assert_eq!(c.detail, "Nearly full: C: has 8% free (40 GB)");
        assert_eq!(c.penalty, 0, "read only, no points");
        let ok = ssd_headroom(None, &[ssd("D:", 300, 1000)]).unwrap();
        assert_eq!(ok.status, Status::Good);
        let mut hdd = ssd("E:", 1, 1000);
        hdd.media = MediaType::Hdd;
        assert!(ssd_headroom(None, &[hdd]).is_none(), "hard drives aren't SSDs");
        let both = ssd_headroom(Some(("C:", 10 * g, 100 * g)), &[ssd("D:", 50, 1000)]).unwrap();
        assert!(both.detail.contains("C: has 10% free") && both.detail.contains("D: has 5% free"), "{}", both.detail);
        assert!(c.tip.as_deref().is_some_and(|t| t.contains("stutter")));
    }

    const VDF: &str = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Program Files (x86)\\Steam"
		"label"		""
		"contentid"		"1234"
		"totalsize"		"0"
		"apps"
		{
			"228980"		"229814206"
			"730"		"35000000000"
		}
	}
	"1"
	{
		"path"		"D:\\SteamLibrary"
		"label"		"Games \"big\""
		"apps"
		{
			"1091500"		"70000000000"
		}
	}
	// a comment
	"2"
	{
		"path"		"\\\\nas\\games"
		"apps"
		{
		}
	}
}
"#;

    #[test]
    fn reads_steams_library_list() {
        let l = steam_libraries(VDF);
        assert_eq!(l.len(), 2, "the network share is left out: {l:?}");
        assert_eq!(l[0].path, r"C:\Program Files (x86)\Steam");
        assert_eq!(l[0].games, 2);
        assert_eq!(l[1].path, r"D:\SteamLibrary");
        assert_eq!(l[1].games, 1);
        assert!(l.iter().all(|x| x.store == "Steam"));
    }

    #[test]
    fn an_empty_steam_folder_is_not_a_game_drive() {
        let vdf = r#""libraryfolders"
{
	"0" { "path" "D:\\Steam" "apps" { } }
	"1" { "path" "E:\\Games" "apps" { "730" "1" } }
}"#;
        let l = steam_libraries(vdf);
        assert_eq!(l.len(), 1, "{l:?}");
        assert_eq!(l[0].path, r"E:\Games");
        let mut d = by_drive(&l);
        assert_eq!(d.iter().map(|x| x.drive.as_str()).collect::<Vec<_>>(), vec!["E:"], "D: never gets measured");
        d[0].media = MediaType::Ssd;
        assert!(!checks(&d, "C:").iter().any(|c| c.status == Status::Warn), "no hard drive warning");
    }

    #[test]
    fn broken_or_huge_steam_lists_give_nothing() {
        assert!(steam_libraries("").is_empty());
        assert!(
            steam_libraries(r#""libraryfolders" { "0" { "path" "D:\\x" "#).is_empty(),
            "unclosed"
        );
        assert!(steam_libraries(r#""a" } }"#).is_empty(), "too many closing braces");
        assert!(
            steam_libraries(r#""libraryfolders" { "0" { "path" "D:\\x" } } junk"#).is_empty(),
            "stray text"
        );
        assert!(steam_libraries(&" ".repeat(MAX_LIST_BYTES + 1)).is_empty());
        let long = format!(r#""libraryfolders" {{ "0" {{ "path" "D:\\{}" }} }}"#, "a".repeat(300));
        assert!(steam_libraries(&long).is_empty(), "path over 260 characters");
        let ctl = "\"libraryfolders\" { \"0\" { \"path\" \"D:\\\\a\u{7}b\" } }";
        assert!(steam_libraries(ctl).is_empty(), "control character");
        // A "path" outside a library entry isn't one.
        assert!(steam_libraries(r#""path" "D:\\x""#).is_empty());
    }

    #[test]
    fn caps_how_many_libraries_are_kept() {
        let mut v = String::from("\"libraryfolders\" {\n");
        for i in 0..100 {
            v.push_str(&format!("\"{i}\" {{ \"path\" \"E:\\\\L{i}\" \"apps\" {{ \"1\" \"1\" }} }}\n"));
        }
        v.push('}');
        assert_eq!(steam_libraries(&v).len(), MAX_LIBRARIES);
    }

    #[test]
    fn reads_an_epic_manifest() {
        let item =
            r#"{ "FormatVersion": 0, "DisplayName": "Fortnite", "InstallLocation": "E:\\Epic Games\\Fortnite", "AppName": "Fortnite" }"#;
        assert_eq!(epic_install(item).as_deref(), Some(r"E:\Epic Games\Fortnite"));
        assert_eq!(
            epic_install(r#"{"InstallLocation":"F:/Games/\u0041"}"#).as_deref(),
            Some("F:/Games/A")
        );
        assert_eq!(epic_install(r#"{"InstallLocation": "relative\\path"}"#), None);
        assert_eq!(epic_install(r#"{"InstallLocation": "E:\\a\nb"}"#), None, "odd escapes refused");
        assert_eq!(epic_install(r#"{"InstallLocation": "E:\\unclosed"#), None);
        assert_eq!(epic_install(r#"{"DisplayName": "x"}"#), None);
    }

    #[test]
    fn groups_libraries_by_drive() {
        let libs = vec![
            Library {
                store: "Steam".into(),
                path: r"D:\SteamLibrary".into(),
                games: 3,
            },
            Library {
                store: "Epic".into(),
                path: r"d:\Epic Games\Fortnite".into(),
                games: 1,
            },
            Library {
                store: "Steam".into(),
                path: r"C:\Program Files (x86)\Steam".into(),
                games: 2,
            },
            Library {
                store: "Steam".into(),
                path: r"D:\Second".into(),
                games: 1,
            },
            Library {
                store: "Xbox".into(),
                path: r"\\nas\x".into(),
                games: 0,
            },
        ];
        let d = by_drive(&libs);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].drive, "C:");
        assert_eq!(d[1].drive, "D:");
        assert_eq!(d[1].stores, vec!["Steam".to_string(), "Epic".to_string()]);
        assert_eq!(d[1].games, 5);
    }

    fn drive(letter: &str, media: MediaType, free_gb: u64, size_gb: u64) -> LibraryDrive {
        LibraryDrive {
            drive: letter.into(),
            stores: vec!["Steam".into()],
            games: 12,
            media,
            free_bytes: Some(free_gb << 30),
            size_bytes: Some(size_gb << 30),
            nvme: None,
        }
    }

    #[test]
    fn games_on_a_hard_drive_are_a_warning() {
        let c = checks(
            &[drive("C:", MediaType::Ssd, 200, 500), drive("D:", MediaType::Hdd, 900, 2000)],
            "C:",
        );
        let g = c.iter().find(|x| x.area == "Game drives").unwrap();
        assert_eq!(g.status, Status::Warn);
        assert_eq!(g.penalty, HDD_PENALTY);
        assert_eq!(g.detail, "On a hard drive (HDD): D: (Steam, 12 games)");
        assert!(g.tip.as_deref().unwrap().contains("doesn't move games"));
        let s = c.iter().find(|x| x.area == "Game drive space").unwrap();
        assert_eq!(s.status, Status::Good);
        assert_eq!(
            s.detail, "Room for updates: D: 900 GB free",
            "the Windows drive is left to Disk space"
        );
    }

    #[test]
    fn ssds_with_room_are_good_and_unknown_drives_say_nothing() {
        let c = checks(
            &[drive("D:", MediaType::Ssd, 300, 1000), drive("E:", MediaType::Ssd, 400, 1000)],
            "C:",
        );
        assert_eq!(c[0].detail, "Your games are on SSDs: D: and E:");
        assert_eq!(c[0].status, Status::Good);
        assert!(checks(&[], "C:").is_empty());
        let unknown = LibraryDrive {
            media: MediaType::Unknown,
            free_bytes: None,
            size_bytes: None,
            nvme: None,
            ..drive("F:", MediaType::Unknown, 0, 0)
        };
        assert!(checks(&[unknown], "C:").is_empty(), "no type, no size: no rows");
    }

    #[test]
    fn a_nearly_full_game_drive_is_a_warning() {
        let c = checks(
            &[drive("D:", MediaType::Ssd, 15, 1000), drive("E:", MediaType::Ssd, 60, 1000)],
            "c:",
        );
        let s = c.iter().find(|x| x.area == "Game drive space").unwrap();
        assert_eq!(s.status, Status::Warn);
        assert_eq!(s.penalty, SPACE_PENALTY);
        assert_eq!(
            s.detail, "D: has 15 GB free (1%) and E: has 60 GB free (6%)",
            "under 20 GB, or under a tenth free"
        );
        let c = checks(&[drive("D:", MediaType::Ssd, 150, 1000)], "C:");
        assert_eq!(
            c.iter().find(|x| x.area == "Game drive space").unwrap().status,
            Status::Good,
            "15% and 150 GB is room"
        );
        let bad = LibraryDrive {
            free_bytes: Some(10),
            size_bytes: Some(5),
            nvme: None,
            ..drive("D:", MediaType::Ssd, 0, 0)
        };
        assert!(
            !checks(&[bad], "C:").iter().any(|x| x.area == "Game drive space"),
            "free over size is a bad reading"
        );
    }
}
