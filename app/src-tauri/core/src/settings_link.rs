//! Windows Settings pages TweakHawk may open for you, and nothing else.
//!
//! The screen sends a page name like "installedApps", never an address. The
//! name is looked up in this hardcoded list, so no web address, other
//! `ms-settings:` page or command can come in from the UI.

/// Every Settings page TweakHawk may open: (page name, address).
pub const PAGES: &[(&str, &str)] = &[
    // Settings > Apps > Installed apps (Apps & features on Windows 10).
    ("installedApps", "ms-settings:appsfeatures"),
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
    fn installed_apps_is_the_only_page() {
        assert_eq!(settings_uri("installedApps"), Some("ms-settings:appsfeatures"));
        assert_eq!(PAGES.len(), 1, "a new page is a deliberate change, with its own test");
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
