//! A backup that keeps itself up to date in the folder of OneDrive, Google Drive, Dropbox or iCloud, which
//! takes it to the other computers. Multabs only writes a file: the sending is theirs.

use std::{fs, path::{Path, PathBuf}};

const FOLDER: &str = "Multabs";

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: &'static str,
    pub path: PathBuf,
}

/// A backup another computer, or this one, left in such a folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Left {
    pub place: &'static str,
    pub computer: String,
    pub path: PathBuf,
}

/// The folders that exist here. Can take a moment when a disk is far away.
pub fn places() -> Vec<Place> {
    let mut found: Vec<Place> = Vec::new();
    let mut add = |name, path: PathBuf| {
        if path.is_dir() && !found.iter().any(|p| p.path == path) {
            found.push(Place { name, path });
        }
    };
    let home = std::env::home_dir().unwrap_or_default();
    for variable in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Some(path) = std::env::var_os(variable) {
            add("OneDrive", path.into());
        }
    }
    let drives = ["My Drive", "Mon Drive"];
    if cfg!(windows) {
        for letter in 'D'..='Z' {
            drives.iter().for_each(|name| add("Google Drive", PathBuf::from(format!("{letter}:\\{name}"))));
        }
        add("iCloud", home.join("iCloudDrive"));
    }
    if cfg!(target_os = "macos") {
        for folder in fs::read_dir(home.join("Library/CloudStorage")).into_iter().flatten().flatten() {
            let name = folder.file_name().to_string_lossy().into_owned();
            if name.starts_with("GoogleDrive") {
                drives.iter().for_each(|drive| add("Google Drive", folder.path().join(drive)));
            } else if name.starts_with("OneDrive") {
                add("OneDrive", folder.path());
            } else if name.starts_with("Dropbox") {
                add("Dropbox", folder.path());
            }
        }
        add("iCloud", home.join("Library/Mobile Documents/com~apple~CloudDocs"));
    }
    drives.iter().chain(&["Google Drive"]).for_each(|name| add("Google Drive", home.join(name)));
    add("Dropbox", home.join("Dropbox"));
    add("OneDrive", home.join("OneDrive"));
    found
}

/// The name of this computer, to tell its backup from those of the others.
fn computer() -> String {
    let name = gethostname::gethostname().to_string_lossy().into_owned();
    let name: String = name.trim_end_matches(".local").chars().filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' ')).take(40).collect();
    if name.trim().is_empty() { "computer".into() } else { name.trim().to_owned() }
}

pub fn file(folder: &Path) -> PathBuf {
    folder.join(FOLDER).join(format!("{}.json", computer()))
}

/// Writes the backup, if it changed. Each computer has its own file, so none erases that of another.
pub fn keep(folder: &Path, text: &str) -> bool {
    let path = file(folder);
    // A folder that is gone must not be made again next to where it was.
    if !folder.is_dir() || fs::create_dir_all(folder.join(FOLDER)).is_err() {
        return false;
    }
    fs::read_to_string(&path).is_ok_and(|there| there == text) || crate::store::write(&path, text.as_bytes()).is_ok()
}

/// The backups in these folders, the newest first.
pub fn left(places: &[Place]) -> Vec<Left> {
    let mut found: Vec<(std::time::SystemTime, Left)> = Vec::new();
    for place in places {
        for file in fs::read_dir(place.path.join(FOLDER)).into_iter().flatten().flatten() {
            let path = file.path();
            let computer = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let good = path.extension().is_some_and(|e| e == "json") && fs::read_to_string(&path).is_ok_and(|text| multabs_core::backup::Backup::read(&text).is_some());
            if let (true, Ok(at)) = (good, file.metadata().and_then(|m| m.modified())) {
                found.push((at, Left { place: place.name, computer, path }));
            }
        }
    }
    found.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
    found.into_iter().map(|(_, left)| left).take(4).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_backup_is_kept_and_found_again() {
        let folder = std::env::temp_dir().join(format!("multabs-cloud-{}", std::process::id()));
        assert!(!keep(&folder, "{}") && !folder.exists(), "a folder that is gone is not made again");
        fs::create_dir_all(&folder).unwrap();
        let place = [Place { name: "OneDrive", path: folder.clone() }];
        let text = multabs_core::backup::Backup::of(&Default::default(), &Default::default(), &Default::default()).to_text();
        assert!(left(&place).is_empty() && keep(&folder, &text) && keep(&folder, &text));
        fs::write(folder.join("Multabs/other.json"), "not a backup").unwrap();
        assert_eq!(left(&place), [Left { place: "OneDrive", computer: computer(), path: file(&folder) }]);
        fs::remove_dir_all(folder).unwrap();
    }
}
