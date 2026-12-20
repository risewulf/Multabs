//! Where the other browsers of this computer keep their bookmarks.

use multabs_core::bookmarks::{self, Bookmark};
use std::{fs, path::PathBuf};

#[derive(Clone, Debug, PartialEq)]
pub struct Browser {
    pub name: &'static str,
    /// One file for each of its users.
    files: Vec<PathBuf>,
}

const KNOWN: [(&str, &str, &str, &str); 6] = [
    ("Chrome", "Google/Chrome/User Data", "Google/Chrome", "google-chrome"),
    ("Edge", "Microsoft/Edge/User Data", "Microsoft Edge", "microsoft-edge"),
    ("Brave", "BraveSoftware/Brave-Browser/User Data", "BraveSoftware/Brave-Browser", "BraveSoftware/Brave-Browser"),
    ("Vivaldi", "Vivaldi/User Data", "Vivaldi", "vivaldi"),
    ("Opera", "Opera Software/Opera Stable", "com.operasoftware.Opera", "opera"),
    ("Chromium", "Chromium/User Data", "Chromium", "chromium"),
];

/// The browsers that have bookmarks here. Nothing in their files is read until the user chooses one.
pub fn find() -> Vec<Browser> {
    let Some(home) = std::env::home_dir() else { return Vec::new() };
    let base = |windows: &str, mac: &str, linux: &str, name: &str| {
        if cfg!(windows) {
            let folder = if name == "Opera" { "APPDATA" } else { "LOCALAPPDATA" };
            std::env::var_os(folder).map(|f| PathBuf::from(f).join(windows))
        } else if cfg!(target_os = "macos") {
            Some(home.join("Library/Application Support").join(mac))
        } else {
            Some(home.join(".config").join(linux))
        }
    };
    KNOWN.iter().filter_map(|(name, windows, mac, linux)| {
        let files = files(&base(windows, mac, linux, name)?);
        (!files.is_empty()).then_some(Browser { name, files })
    }).collect()
}

fn files(base: &PathBuf) -> Vec<PathBuf> {
    let users = fs::read_dir(base).into_iter().flatten().flatten().map(|f| f.path());
    let mut files: Vec<PathBuf> = users
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n == "Default" || n.starts_with("Profile ")))
        .chain([base.clone()])
        .map(|p| p.join("Bookmarks"))
        .filter(|p| p.is_file())
        .collect();
    files.sort();
    files
}

impl Browser {
    pub fn bookmarks(&self) -> Vec<Bookmark> {
        self.files.iter().filter_map(|f| fs::read_to_string(f).ok()).flat_map(|text| bookmarks::from_browser(&text)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bookmarks_of_every_user_are_found() {
        let base = std::env::temp_dir().join(format!("multabs-browser-{}", std::process::id()));
        for (user, site) in [("Default", "a"), ("Profile 2", "b"), ("System Profile", "c")] {
            fs::create_dir_all(base.join(user)).unwrap();
            let file = format!(r#"{{"roots":{{"bookmark_bar":{{"children":[{{"name":"{site}","url":"https://{site}.example/"}}]}}}}}}"#);
            fs::write(base.join(user).join("Bookmarks"), file).unwrap();
        }
        let browser = Browser { name: "Chrome", files: files(&base) };
        assert_eq!(browser.bookmarks().iter().map(|b| b.title.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        fs::remove_dir_all(base).unwrap();
    }
}
