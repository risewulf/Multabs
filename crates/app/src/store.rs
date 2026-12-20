//! The file that remembers accounts, tabs, settings, favourites and history. Never passwords or sessions.

use multabs_core::{library::Library, settings::Settings, workspace::Workspace};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::{Path, PathBuf}};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub workspace: Workspace,
    pub settings: Settings,
    pub library: Library,
    pub bounds: Option<Bounds>,
    pub code: Option<crate::lock::Code>,
    /// Where the backup keeps itself up to date. Not a setting: another computer has other folders.
    pub keep_in: Option<PathBuf>,
    /// Accounts whose passwords are still to be erased: the engine only does it for those that are open.
    pub forget: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub maximized: bool,
}

const NAME: &str = "multabs.json";
const ERASE: &str = "erase-everything";
/// What holds something of the user. Nothing else is ever erased.
const OURS: [&str; 11] = [NAME, "capture", "multabs.broken.json", "sessions", "web", "icons", "chats", "backdrop", "extensions", "crashes.txt", "EBWebView"];

/// Writes a file in full or not at all, readable by its owner only.
pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    io::Write::write_all(&mut options.open(&temporary)?, bytes)?;
    fs::rename(temporary, path)
}

/// Keeps the reason of the last crashes, to find out later what made them. It never leaves this computer.
pub fn note_crash(folder: &Path, line: &str) {
    let path = folder.join("crashes.txt");
    let before = fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<&str> = before.lines().rev().take(99).collect();
    lines.reverse();
    lines.push(line);
    let _ = write(&path, (lines.join("\n") + "\n").as_bytes());
}

pub fn load(folder: &Path) -> Saved {
    let path = folder.join(NAME);
    let (text, ours) = match fs::read_to_string(&path) {
        Ok(text) => (text, true),
        // First start: take over the accounts of version 0.1, which kept them elsewhere.
        Err(_) => match previous().and_then(|p| fs::read_to_string(p).ok()) {
            Some(text) => (text, false),
            None => return Saved::default(),
        },
    };
    let saved = serde_json::from_str::<Saved>(&text).unwrap_or_else(|_| {
        if ours {
            // Keep the unreadable file: it lists the user's accounts.
            let _ = fs::rename(&path, folder.join("multabs.broken.json"));
        }
        Saved::default()
    });
    Saved { workspace: saved.workspace.repaired(), settings: saved.settings.repaired(), library: saved.library.repaired(), ..saved }
}

/// Asks for everything to be erased when the app opens again: only then has the engine let go of its files.
pub fn erase_later(folder: &Path) -> io::Result<()> {
    write(&folder.join(ERASE), b"")
}

/// Erases everything if it was asked. The engine of the last time may need a moment to end.
pub fn erase_now(folder: &Path) {
    if !folder.join(ERASE).exists() {
        return;
    }
    for _ in 0..40 {
        let mut left = false;
        for path in OURS.map(|name| folder.join(name)).iter().filter(|p| p.exists()) {
            left |= if path.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }.is_err();
        }
        if !left {
            let _ = fs::remove_file(folder.join(ERASE));
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

fn previous() -> Option<PathBuf> {
    if std::env::var_os("MULTABS_DATA").is_some() {
        return None;
    }
    let base = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support")
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".config")
    };
    Some(base.join("Multabs").join(NAME))
}

pub fn save(folder: &Path, saved: &Saved) -> io::Result<()> {
    write(&folder.join(NAME), &serde_json::to_vec(saved)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_erased_only_when_asked() {
        let folder = std::env::temp_dir().join(format!("multabs-erase-{}", std::process::id()));
        fs::create_dir_all(folder.join("web/profile")).unwrap();
        fs::write(folder.join(NAME), "{}").unwrap();
        fs::write(folder.join("letter.txt"), "not ours").unwrap();
        erase_now(&folder);
        assert!(folder.join(NAME).exists());
        erase_later(&folder).unwrap();
        erase_now(&folder);
        assert_eq!(fs::read_dir(&folder).unwrap().map(|f| f.unwrap().file_name()).collect::<Vec<_>>(), ["letter.txt"]);
        let _ = fs::remove_dir_all(folder);
    }
}
