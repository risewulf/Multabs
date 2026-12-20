//! The pictures of the interface that live in files: the background the user chose, the icons of sites and
//! of extensions. They are served to the interface only, through an address of its own.

use crate::store;
use multabs_core::address;
use std::{collections::HashSet, fs, path::{Path, PathBuf}, time::Duration};
use tauri::{Manager, UriSchemeContext, http::{Request, Response}};

pub const SCHEME: &str = "multabs";
const BASE: &str = if cfg!(windows) { "http://multabs.localhost/" } else { "multabs://localhost/" };
const LARGEST_BACKDROP: u64 = 25_000_000;
const LARGEST_ICON: usize = 200_000;
const ICON_AGE: Duration = Duration::from_secs(14 * 24 * 3600);

/// Where the app keeps its files.
pub struct Folder(pub PathBuf);

pub fn backdrop_address(version: u64) -> String {
    format!("{BASE}backdrop?{version}")
}

pub fn capture_address(version: u64) -> String {
    format!("{BASE}capture?{version}")
}

pub fn icon_address(host: &str) -> String {
    format!("{BASE}icon/{host}")
}

pub fn extension_address(id: &str) -> String {
    format!("{BASE}extension/{id}")
}

pub fn serve(context: UriSchemeContext<'_, tauri::Wry>, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let nothing = || Response::builder().status(404).body(Vec::new()).expect("a plain response");
    // Websites must not learn what the user has.
    if context.webview_label() != "interface" {
        return nothing();
    }
    let folder = &context.app_handle().state::<Folder>().0;
    let path = request.uri().path().trim_start_matches('/');
    let file = match path.split_once('/') {
        None if path == "backdrop" || path == "capture" => folder.join(path),
        Some(("icon", host)) if plain(host) => icon_file(folder, host),
        Some(("extension", id)) if plain(id) => match crate::extensions::icon(folder, id) {
            Some(file) => file,
            None => return nothing(),
        },
        _ => return nothing(),
    };
    let Ok(bytes) = fs::read(file) else { return nothing() };
    match kind(&bytes) {
        Some(kind) => Response::builder().header("content-type", kind).header("cache-control", "max-age=3600").body(bytes).expect("a plain response"),
        None => nothing(),
    }
}

/// A name that is safe in a path and in an address.
fn plain(name: &str) -> bool {
    !name.is_empty() && name.len() < 254 && !name.contains("..") && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
}

/// What a file is, by its first bytes. Only pictures pass.
fn kind(bytes: &[u8]) -> Option<&'static str> {
    let start = |mark: &[u8]| bytes.starts_with(mark);
    Some(match bytes {
        _ if start(b"\x89PNG") => "image/png",
        _ if start(b"\xff\xd8\xff") => "image/jpeg",
        _ if start(b"GIF8") => "image/gif",
        _ if start(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") => "image/webp",
        _ if start(b"\0\0\x01\0") => "image/x-icon",
        // An SVG shown as a picture runs no script and loads nothing.
        _ if bytes.len() < LARGEST_ICON && String::from_utf8_lossy(&bytes[..bytes.len().min(600)]).contains("<svg") => "image/svg+xml",
        _ => return None,
    })
}

/// Copies the user's picture next to the settings.
pub fn keep_backdrop(folder: &Path, from: &Path) -> bool {
    let small = fs::metadata(from).is_ok_and(|m| m.len() <= LARGEST_BACKDROP);
    let bytes = if small { fs::read(from).unwrap_or_default() } else { Vec::new() };
    kind(&bytes).is_some_and(|k| k != "image/svg+xml" && k != "image/x-icon") && store::write(&folder.join("backdrop"), &bytes).is_ok()
}

fn icon_file(folder: &Path, host: &str) -> PathBuf {
    // The start of the name avoids those Windows keeps for itself, such as "con".
    folder.join("icons").join(format!("icon-{host}"))
}

/// The sites whose icon is known.
pub fn icons(folder: &Path) -> HashSet<String> {
    let files = fs::read_dir(folder.join("icons")).into_iter().flatten().flatten();
    files.filter_map(|f| f.file_name().to_str()?.strip_prefix("icon-").map(str::to_owned)).filter(|h| plain(h)).collect()
}

pub fn wants_icon(folder: &Path, host: &str) -> bool {
    let fresh = fs::metadata(icon_file(folder, host)).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|age| age < ICON_AGE));
    plain(host) && !fresh
}

pub fn keep_icon(folder: &Path, host: &str, bytes: &[u8]) -> bool {
    let good = plain(host) && bytes.len() < LARGEST_ICON && kind(bytes).is_some();
    good && fs::create_dir_all(folder.join("icons")).is_ok() && store::write(&icon_file(folder, host), bytes).is_ok()
}

/// The icons say which sites were visited, so they go with the history.
pub fn forget_icons(folder: &Path, icons: &mut HashSet<String>, keep: &[&str]) {
    icons.retain(|host| {
        let kept = keep.iter().any(|url| address::host(url) == *host);
        if !kept {
            let _ = fs::remove_file(icon_file(folder, host));
        }
        kept
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pictures_with_plain_names_are_served() {
        assert!(plain("doc.rust-lang.org") && !plain("../../etc") && !plain("a/b") && !plain("") && !plain("a..b") && !plain("é"));
        assert_eq!(kind(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(kind(b"<?xml version=\"1.0\"?><svg xmlns=\"x\">"), Some("image/svg+xml"));
        assert_eq!((kind(b"<!doctype html><script>"), kind(b""), kind(b"RIFF")), (None, None, None));
    }

    #[test]
    fn icons_go_with_the_history() {
        let folder = std::env::temp_dir().join(format!("multabs-icons-{}", std::process::id()));
        assert!(wants_icon(&folder, "a.com") && keep_icon(&folder, "a.com", b"GIF89a") && keep_icon(&folder, "b.com", b"GIF89a"));
        assert!(!keep_icon(&folder, "c.com", b"<html>") && !wants_icon(&folder, "a.com"));
        let mut known = icons(&folder);
        assert_eq!(known.len(), 2);
        forget_icons(&folder, &mut known, &["https://www.b.com/page"]);
        assert_eq!((known.len(), icons(&folder).contains("b.com")), (1, true));
        let _ = fs::remove_dir_all(folder);
    }
}
