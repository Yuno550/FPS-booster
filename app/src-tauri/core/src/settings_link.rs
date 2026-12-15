//! Windows Settings pages TweakHawk may open for you, and nothing else.
//!
//! The screen sends a page name like "installedApps", never an address. The
//! name is looked up in this hardcoded list, so no web address, other
//! `ms-settings:` page or command can come in from the UI.

/// Every Settings page TweakHawk may open: (page name, address).
pub const PAGES: &[(&str, &str)] = &[
    // Settings > Apps > Installed apps (Apps & features on Windows 10).
    ("installedApps", "ms-settings:appsfeatures"),
    // Settings > System > Power & battery: power mode, screen and sleep times.
    ("powerSleep", "ms-settings:powersleep"),
    // Settings > System > Power & battery > Battery saver (Energy saver).
    ("batterySaver", "ms-settings:batterysaver"),
    // Settings > System > Display > Graphics: which graphics chip each game uses.
    ("graphics", "ms-settings:display-advancedgraphics"),
    // Settings > System > Storage > Storage Sense.
    ("storageSense", "ms-settings:storagepolicies"),
    // Settings > System > Display (click Advanced display on Windows 11 for
    // refresh rate and optional Dynamic refresh rate).
    ("displayAdvanced", "ms-settings:display-advanced"),
];

/// The address for a page name, only when the name is on the list, exactly.
pub fn settings_uri(page: &str) -> Option<&'static str> {
    PAGES.iter().find(|(name, _)| *name == page).map(|(_, uri)| *uri)
}

/// Shown when the name isn't on the list.
pub const UNKNOWN_PAGE: &str = "TweakHawk only opens the Windows Settings pages it knows.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listed_pages_and_no_others() {
        assert_eq!(settings_uri("installedApps"), Some("ms-settings:appsfeatures"));
        assert_eq!(settings_uri("powerSleep"), Some("ms-settings:powersleep"));
        assert_eq!(settings_uri("batterySaver"), Some("ms-settings:batterysaver"));
        assert_eq!(settings_uri("graphics"), Some("ms-settings:display-advancedgraphics"));
        assert_eq!(settings_uri("storageSense"), Some("ms-settings:storagepolicies"));
        assert_eq!(settings_uri("displayAdvanced"), Some("ms-settings:display-advanced"));
        assert_eq!(PAGES.len(), 6, "a new page is a deliberate change, with its own test");
    }

    #[test]
    fn no_page_changes_anything_by_itself() {
        // Each one only shows a page. Pages that act when they open (like
        // Windows Update's check, or a reset) never belong on the list.
        for (_, uri) in PAGES {
            for word in ["update", "reset", "recovery", "uninstall", "delete"] {
                assert!(!uri.contains(word), "{uri}");
            }
        }
        let names: Vec<&str> = PAGES.iter().map(|(n, _)| *n).collect();
        let mut unique = names.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(names.len(), unique.len());
    }

    #[test]
    fn every_listed_address_is_a_plain_settings_page() {
        for (_, uri) in PAGES {
            let page = uri.strip_prefix("ms-settings:").expect("only ms-settings: addresses");
            assert!(!page.is_empty() && page.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'), "{uri}");
        }
    }

    #[test]
    fn anything_else_is_refused() {
        for bad in [
            "",
            "installedapps",
            "InstalledApps",
            " installedApps",
            "installedApps ",
            "installedApps\0",
            "ms-settings:appsfeatures",
            "ms-settings:powersleep",
            "powersleep",
            "PowerSleep",
            "graphics ",
            "storageSense\0",
            "ms-settings:windowsupdate",
            "ms-settings:",
            "https://example.com",
            "file:///C:/Windows/System32/cmd.exe",
            "cmd.exe /c calc",
            "installedApps & calc",
            "installedApps\" calc",
            "..\\installedApps",
            "C:\\Windows\\explorer.exe",
        ] {
            assert_eq!(settings_uri(bad), None, "{bad:?}");
        }
    }
}
