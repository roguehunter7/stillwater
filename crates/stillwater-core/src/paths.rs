//! Per-platform data locations for saves and screenshots.
//!
//! Stillwater targets Linux, macOS, and Windows. Save files and F12
//! screenshots live in the platform's user-data directory, never in the
//! current working directory (which is not writable when a desktop app is
//! launched from Finder or a Start-menu shortcut).

use std::ffi::OsString;
use std::path::PathBuf;

/// The app's data directory:
///
/// - Linux/BSD: `$XDG_DATA_HOME/stillwater` or `~/.local/share/stillwater`
/// - macOS: `~/Library/Application Support/stillwater`
/// - Windows: `%APPDATA%\stillwater` (fallback `%LOCALAPPDATA%\stillwater`)
/// - Fallback: `./stillwater`
pub fn data_dir() -> PathBuf {
    data_dir_from(|key| std::env::var_os(key))
}

fn data_dir_from(get: impl Fn(&str) -> Option<OsString>) -> PathBuf {
    let non_empty = |key: &str| get(key).filter(|value| !value.is_empty());

    #[cfg(target_os = "windows")]
    {
        let base = non_empty("APPDATA")
            .map(PathBuf::from)
            .or_else(|| non_empty("LOCALAPPDATA").map(PathBuf::from))
            .or_else(|| {
                non_empty("USERPROFILE")
                    .map(|home| PathBuf::from(home).join("AppData").join("Roaming"))
            });
        return base
            .unwrap_or_else(|| PathBuf::from("."))
            .join("stillwater");
    }

    #[cfg(target_os = "macos")]
    {
        let base = non_empty("HOME").map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
        });
        return base
            .unwrap_or_else(|| PathBuf::from("."))
            .join("stillwater");
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let base = non_empty("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| {
                non_empty("HOME").map(|home| PathBuf::from(home).join(".local").join("share"))
            })
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("stillwater")
    }
}

/// Where the save lives. `STILLWATER_SAVE` overrides it for tests and dev.
pub fn default_save_path() -> PathBuf {
    if let Some(custom) = std::env::var_os("STILLWATER_SAVE").filter(|value| !value.is_empty()) {
        return PathBuf::from(custom);
    }
    data_dir().join("save.json")
}

/// Where F12 screenshots go. `STILLWATER_SCREENSHOT_DIR` overrides it.
pub fn default_screenshot_dir() -> PathBuf {
    if let Some(custom) =
        std::env::var_os("STILLWATER_SCREENSHOT_DIR").filter(|value| !value.is_empty())
    {
        return PathBuf::from(custom);
    }
    data_dir().join("screenshots")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |key| {
            pairs
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| OsString::from(value))
        }
    }

    #[test]
    fn data_dir_follows_platform_conventions() {
        #[cfg(target_os = "windows")]
        {
            let appdata = r"C:\Users\me\AppData\Roaming";
            assert_eq!(
                data_dir_from(fake_env(&[("APPDATA", appdata)])),
                PathBuf::from(appdata).join("stillwater")
            );
            let local = r"C:\Users\me\AppData\Local";
            assert_eq!(
                data_dir_from(fake_env(&[("LOCALAPPDATA", local)])),
                PathBuf::from(local).join("stillwater")
            );
            let profile = r"C:\Users\me";
            assert_eq!(
                data_dir_from(fake_env(&[("USERPROFILE", profile)])),
                PathBuf::from(profile)
                    .join("AppData")
                    .join("Roaming")
                    .join("stillwater")
            );
            assert_eq!(
                data_dir_from(fake_env(&[])),
                PathBuf::from(".").join("stillwater")
            );
        }
        #[cfg(target_os = "macos")]
        {
            let home = "/Users/me";
            assert_eq!(
                data_dir_from(fake_env(&[("HOME", home)])),
                PathBuf::from(home)
                    .join("Library")
                    .join("Application Support")
                    .join("stillwater")
            );
            assert_eq!(
                data_dir_from(fake_env(&[])),
                PathBuf::from(".").join("stillwater")
            );
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let xdg = "/tmp/xdg";
            assert_eq!(
                data_dir_from(fake_env(&[("XDG_DATA_HOME", xdg)])),
                PathBuf::from(xdg).join("stillwater")
            );
            let home = "/home/me";
            assert_eq!(
                data_dir_from(fake_env(&[("HOME", home)])),
                PathBuf::from(home)
                    .join(".local")
                    .join("share")
                    .join("stillwater")
            );
            assert_eq!(
                data_dir_from(fake_env(&[])),
                PathBuf::from(".").join("stillwater")
            );
        }
    }

    #[test]
    fn default_locations_have_stable_names() {
        let save = default_save_path();
        assert_eq!(save.file_name().unwrap(), "save.json");
        let shots = default_screenshot_dir();
        assert_eq!(shots.file_name().unwrap(), "screenshots");
        assert!(save.parent().is_some());
        assert!(shots.parent().is_some());
    }
}
