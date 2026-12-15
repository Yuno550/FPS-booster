//! Auto-update rules: whether this build can update itself, where it asks,
//! and what it may show from the answer. The app (`src/updates.rs`) does the
//! asking and installing with Tauri's updater, which checks every download's
//! signature against the public key before anything runs.
//!
//! The only thing TweakHawk ever sends over the internet is that one request
//! for `latest.json`. Nothing about the PC goes with it.

/// Where a release build asks for the newest version, unless the build sets
/// `TWEAKHAWK_UPDATE_URL`. GitHub sends the `latest.json` file attached to
/// the newest published release (drafts and pre-releases are skipped).
pub const DEFAULT_ENDPOINT: &str = "https://github.com/Yuno550/TweakHawk/releases/latest/download/latest.json";

/// The longest release notes the app will show. GitHub's own limit is far
/// higher, so a giant file can't fill the window.
pub const MAX_NOTES: usize = 4000;

/// The public key from `updater.pub`: the first line that isn't empty and
/// isn't a `#` comment. None when there is no key yet, or the line isn't a
/// key Tauri's `signer generate` could have written (one line of base64).
/// Without a key the app says updates aren't set up and never downloads.
pub fn public_key(file: &str) -> Option<&str> {
    let line = file.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))?;
    let base64 = line.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=');
    (base64 && (40..=1000).contains(&line.len())).then_some(line)
}

/// Only an https address on github.com (or GitHub's own download host),
/// with nothing that could hide a different host in it.
pub fn endpoint_ok(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split('/').next().unwrap_or("");
    let allowed = host == "github.com" || host == "raw.githubusercontent.com" || host == "objects.githubusercontent.com";
    allowed
        && rest.len() > host.len() + 1
        && url.len() <= 300
        && url.bytes().all(|b| b.is_ascii_graphic())
        && !url.contains(['@', '\\', '?', '#'])
        && !url.contains("..")
}

/// The address to ask: the build's own one if it's allowed, else the default.
pub fn endpoint(from_build: Option<&str>) -> &str {
    match from_build.map(str::trim) {
        Some(u) if endpoint_ok(u) => u,
        _ => DEFAULT_ENDPOINT,
    }
}

/// A version the app will show and offer: digits and dots, with an optional
/// pre-release part like `-beta.2`. Anything else from the file is refused.
pub fn version_ok(v: &str) -> bool {
    let v = v.strip_prefix('v').unwrap_or(v);
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (v, None),
    };
    let parts: Vec<&str> = core.split('.').collect();
    let core_ok = parts.len() == 3 && parts.iter().all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()));
    let pre_ok = pre.is_none_or(|p| !p.is_empty() && p.len() <= 30 && p.split('.').all(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_alphanumeric())));
    core_ok && pre_ok && v.len() <= 40
}

/// One part of a version for comparing: numbers compare as numbers, words
/// as text, and a number sorts before a word (Semantic Versioning's rule).
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Ident<'a> {
    Num(u64),
    Text(&'a str),
}

fn idents(pre: &str) -> Vec<Ident<'_>> {
    pre.split('.').map(|p| p.parse::<u64>().map(Ident::Num).unwrap_or(Ident::Text(p))).collect()
}

/// True when `remote` is a newer version than `current`. 0.1.0-beta.2 is
/// newer than 0.1.0-beta.1, and 0.1.0 is newer than both. Never true for a
/// version that isn't well formed, so a bad file can't offer a "downgrade".
pub fn is_newer(current: &str, remote: &str) -> bool {
    if !version_ok(current) || !version_ok(remote) {
        return false;
    }
    let split = |v: &str| -> ([u64; 3], Option<String>) {
        let v = v.strip_prefix('v').unwrap_or(v);
        let (core, pre) = match v.split_once('-') {
            Some((c, p)) => (c, Some(p.to_string())),
            None => (v, None),
        };
        let mut n = [0u64; 3];
        for (i, p) in core.split('.').enumerate().take(3) {
            n[i] = p.parse().unwrap_or(0);
        }
        (n, pre)
    };
    let (a, ap) = split(current);
    let (b, bp) = split(remote);
    if a != b {
        return b > a;
    }
    match (ap, bp) {
        (Some(_), None) => true,
        (None, _) => false,
        (Some(x), Some(y)) => idents(&y) > idents(&x),
    }
}

/// Release notes as the app shows them: plain text, control characters
/// (other than new lines) taken out, and cut at MAX_NOTES characters on a
/// whole line where it can.
pub fn clean_notes(notes: &str) -> String {
    let text: String = notes
        .replace("\r\n", "\n")
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect();
    let text = text.trim();
    if text.chars().count() <= MAX_NOTES {
        return text.to_string();
    }
    let cut: String = text.chars().take(MAX_NOTES).collect();
    match cut.rfind('\n') {
        Some(i) if i > MAX_NOTES / 2 => format!("{}\n…", cut[..i].trim_end()),
        _ => format!("{}…", cut.trim_end()),
    }
}

/// Why an update can't start right now, or None when it can. A Windows
/// installer closes TweakHawk, so nothing may be halfway: a change or fps
/// test running, or Game mode on (its power plan and calmed apps would stay
/// as they are until you open TweakHawk again).
pub fn install_blocked(changing: bool, game_mode_on: bool) -> Option<&'static str> {
    if changing {
        Some("Wait for the change or fps test that's running to finish, then try again.")
    } else if game_mode_on {
        Some("Turn Game mode off first. The update closes TweakHawk, and Game mode's power plan and calmed apps would stay on until you open it again.")
    } else {
        None
    }
}

/// The version in the name of a folder that Tauri's updater left in the temp
/// folder, or None when the folder isn't one. The updater saves each
/// downloaded installer in `<app>-<version>-updater-<random>` and then closes
/// the app to run it, so it never gets to delete it: each update would leave
/// a few MB behind. Only folders named exactly like that are ever touched.
pub fn leftover_dir_version<'a>(name: &'a str, app: &str) -> Option<&'a str> {
    let rest = name.strip_prefix(app)?.strip_prefix('-')?;
    let (version, random) = rest.rsplit_once("-updater-")?;
    let random_ok = (1..=16).contains(&random.len()) && random.bytes().all(|b| b.is_ascii_alphanumeric());
    (!app.is_empty() && random_ok && version_ok(version)).then_some(version)
}

/// The files the updater writes in such a folder: the installer, named
/// `<app>-<version>-installer.exe` (or `.msi`). Nothing else gets deleted.
pub fn leftover_file_ok(file: &str, app: &str, version: &str) -> bool {
    let stem = format!("{app}-{version}-installer");
    file.strip_prefix(stem.as_str()).is_some_and(|ext| ext.eq_ignore_ascii_case(".exe") || ext.eq_ignore_ascii_case(".msi"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leftovers() {
        let v = leftover_dir_version("TweakHawk-0.1.0-beta.5.1-updater-a1B2c3", "TweakHawk");
        assert_eq!(v, Some("0.1.0-beta.5.1"));
        assert_eq!(leftover_dir_version("TweakHawk-0.1.0-updater-x", "TweakHawk"), Some("0.1.0"));
        // Other apps, other folders and odd names are left alone.
        assert_eq!(leftover_dir_version("OtherApp-0.1.0-updater-abc", "TweakHawk"), None);
        assert_eq!(leftover_dir_version("TweakHawkX-0.1.0-updater-abc", "TweakHawk"), None);
        assert_eq!(leftover_dir_version("TweakHawk-0.1.0-updater-", "TweakHawk"), None);
        assert_eq!(leftover_dir_version("TweakHawk-0.1.0-updater-a.b", "TweakHawk"), None);
        assert_eq!(leftover_dir_version("TweakHawk-notaversion-updater-abc", "TweakHawk"), None);
        assert_eq!(leftover_dir_version("TweakHawk-0.1.0-updater-abcdefghijklmnopq", "TweakHawk"), None);
        assert_eq!(leftover_dir_version("tmp.n8PhihTzs5", "TweakHawk"), None);
        assert_eq!(leftover_dir_version("-0.1.0-updater-abc", ""), None);

        assert!(leftover_file_ok("TweakHawk-0.1.0-beta.5.1-installer.exe", "TweakHawk", "0.1.0-beta.5.1"));
        assert!(leftover_file_ok("TweakHawk-0.1.0-installer.MSI", "TweakHawk", "0.1.0"));
        assert!(!leftover_file_ok("TweakHawk-0.1.0-installer.exe.bak", "TweakHawk", "0.1.0"));
        assert!(!leftover_file_ok("TweakHawk-0.1.1-installer.exe", "TweakHawk", "0.1.0"));
        assert!(!leftover_file_ok("notes.txt", "TweakHawk", "0.1.0"));
    }

    const KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEFCQ0RFRgpSV1RFU1RLRVk=";

    #[test]
    fn key_from_file() {
        assert_eq!(public_key(""), None);
        assert_eq!(public_key("# no key yet\n\n"), None);
        assert_eq!(public_key(&format!("# comment\n{KEY}\n")), Some(KEY));
        assert_eq!(public_key("  short  "), None);
        assert_eq!(public_key("not base64 at all, has spaces and is long enough to pass the length"), None);
        // A private key file is longer and still base64, but never this long.
        assert_eq!(public_key(&"A".repeat(1200)), None);
    }

    #[test]
    fn endpoints() {
        assert!(endpoint_ok(DEFAULT_ENDPOINT));
        assert!(endpoint_ok("https://github.com/someone/TweakHawk-releases/releases/latest/download/latest.json"));
        assert!(!endpoint_ok("http://github.com/a/b/latest.json"));
        assert!(!endpoint_ok("https://github.com.evil.example/latest.json"));
        assert!(!endpoint_ok("https://evil.example/github.com/latest.json"));
        assert!(!endpoint_ok("https://github.com@evil.example/latest.json"));
        assert!(!endpoint_ok("https://github.com/a/b/latest.json?x=1"));
        assert!(!endpoint_ok("https://github.com/a/../latest.json"));
        assert!(!endpoint_ok("https://github.com/"));
        assert!(!endpoint_ok("https://github.com/a b/latest.json"));
        assert_eq!(endpoint(None), DEFAULT_ENDPOINT);
        assert_eq!(endpoint(Some("https://evil.example/x.json")), DEFAULT_ENDPOINT);
        assert_eq!(endpoint(Some(" https://github.com/a/b/releases/latest/download/latest.json ")), "https://github.com/a/b/releases/latest/download/latest.json");
    }

    #[test]
    fn versions() {
        assert!(version_ok("0.1.0-beta.1"));
        assert!(version_ok("v1.2.3"));
        assert!(version_ok("10.0.0"));
        assert!(!version_ok("1.2"));
        assert!(!version_ok("1.2.3-"));
        assert!(!version_ok("1.2.3-beta..1"));
        assert!(!version_ok("1.2.3 <b>"));
        assert!(!version_ok("1.2.3-be ta"));
    }

    #[test]
    fn newer() {
        assert!(is_newer("0.1.0-beta.1", "0.1.0-beta.2"));
        assert!(is_newer("0.1.0-beta.2", "0.1.0-beta.10"));
        assert!(is_newer("0.1.0-beta.1", "0.1.0"));
        assert!(is_newer("0.1.0", "0.1.1"));
        assert!(is_newer("0.1.0", "0.2.0-beta.1"));
        assert!(is_newer("0.1.0-alpha.9", "0.1.0-beta.1"));
        assert!(is_newer("0.1.0-beta", "0.1.0-beta.1"));
        assert!(!is_newer("0.1.0-beta.1", "0.1.0-beta.1"));
        assert!(!is_newer("0.1.0", "0.1.0-beta.9"));
        assert!(!is_newer("0.2.0", "0.1.9"));
        assert!(!is_newer("0.1.0", "garbage"));
        // A number sorts before a word.
        assert!(is_newer("1.0.0-1", "1.0.0-rc"));
    }

    #[test]
    fn notes() {
        assert_eq!(clean_notes("  Fixed\r\nthings\u{7}  "), "Fixed\nthings");
        let long = "line\n".repeat(2000);
        let out = clean_notes(&long);
        assert!(out.chars().count() <= MAX_NOTES + 2);
        assert!(out.ends_with('…'));
    }

    #[test]
    fn blocked() {
        assert!(install_blocked(true, false).is_some());
        assert!(install_blocked(false, true).unwrap().contains("Game mode"));
        assert_eq!(install_blocked(false, false), None);
    }
}
