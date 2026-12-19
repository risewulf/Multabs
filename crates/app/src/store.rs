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
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub maximized: bool,
}

const NAME: &str = "multabs.json";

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
    Saved { workspace: saved.workspace.repaired(), library: saved.library.repaired(), ..saved }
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
