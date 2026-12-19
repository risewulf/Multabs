//! Browser extensions from the Chrome Web Store. Each one is unpacked in a folder of its own, and the
//! Windows engine loads it in every account. The other systems have no such engine.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{fs, io::{Cursor, Read}, path::{Path, PathBuf}, time::Duration};

pub const AVAILABLE: bool = cfg!(windows);
pub const STORE: &str = "https://chromewebstore.google.com/category/extensions";
const REMOVED: &str = "removed.txt";
const LARGEST_FILE: u64 = 150_000_000;
const LARGEST_FOLDER: u64 = 600_000_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Extension {
    pub id: String,
    pub name: String,
    pub version: String,
    /// The small page its button opens, or else its settings.
    pub page: Option<String>,
    pub icon: bool,
}

/// What is on this computer when the app opens.
#[derive(Debug, Default)]
pub struct Found {
    pub list: Vec<Extension>,
    /// Those that just got a new version.
    pub updated: Vec<String>,
    /// Those that were taken away. An account that was not open then may still have them.
    pub removed: Vec<String>,
}

fn root(folder: &Path) -> PathBuf {
    folder.join("extensions")
}

pub fn place(folder: &Path, id: &str) -> PathBuf {
    root(folder).join(id)
}

/// Where a new version waits for the next start: the engine is reading the current one.
fn waiting(folder: &Path, id: &str) -> PathBuf {
    root(folder).join(format!("{id}.new"))
}

pub fn open(folder: &Path) -> Found {
    if !AVAILABLE {
        return Found::default();
    }
    let names = || fs::read_dir(root(folder)).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok());
    let mut updated = Vec::new();
    for id in names().filter_map(|n| n.strip_suffix(".new").map(str::to_owned)).collect::<Vec<_>>() {
        let (new, current) = (waiting(folder, &id), place(folder, &id));
        // Removed in the meantime, or cut short.
        let wanted = current.exists() && read(&new, &id).is_some();
        if wanted && fs::remove_dir_all(&current).is_ok() && fs::rename(&new, &current).is_ok() {
            updated.push(id);
        } else {
            let _ = fs::remove_dir_all(&new);
        }
    }
    let mut list = Vec::new();
    for id in names().filter(|n| id_in(n).is_some_and(|id| id == *n)) {
        match read(&place(folder, &id), &id) {
            Some(extension) => list.push(extension),
            // What is left of one that was taken away.
            None => drop(fs::remove_dir_all(place(folder, &id))),
        }
    }
    list.sort_by_key(|e| e.name.to_lowercase());
    let removed = fs::read_to_string(root(folder).join(REMOVED)).unwrap_or_default();
    let removed = removed.lines().filter(|id| !list.iter().any(|e| e.id == *id)).map(str::to_owned).collect();
    Found { list, updated, removed }
}

/// Takes an extension away for good. The engine may still be reading some of its files: without its
/// manifest, the rest goes at the next start.
pub fn remove(folder: &Path, id: &str) {
    let mut removed: Vec<String> = fs::read_to_string(root(folder).join(REMOVED)).unwrap_or_default().lines().map(str::to_owned).collect();
    if !removed.iter().any(|known| known == id) {
        removed.push(id.to_owned());
    }
    let _ = fs::write(root(folder).join(REMOVED), removed.join("\n"));
    let _ = fs::remove_file(place(folder, id).join("manifest.json"));
    let _ = fs::remove_dir_all(place(folder, id));
    let _ = fs::remove_dir_all(waiting(folder, id));
}

fn manifest(folder: &Path) -> Option<Value> {
    let text = fs::read_to_string(folder.join("manifest.json")).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn read(folder: &Path, id: &str) -> Option<Extension> {
    let manifest = manifest(folder)?;
    let text = |value: &Value| value.as_str().map(str::to_owned);
    let name = text(&manifest["name"])?;
    let name = match name.strip_prefix("__MSG_").and_then(|n| n.strip_suffix("__")) {
        Some(key) => message(folder, manifest["default_locale"].as_str()?, key).unwrap_or_else(|| id.to_owned()),
        None => name,
    };
    let page = [&manifest["action"]["default_popup"], &manifest["browser_action"]["default_popup"], &manifest["options_ui"]["page"], &manifest["options_page"]]
        .into_iter().filter_map(text).map(|p| p.trim_start_matches('/').to_owned()).find(|p| !p.is_empty());
    Some(Extension { id: id.to_owned(), name: name.chars().take(60).collect(), version: text(&manifest["version"])?, page, icon: icon_of(folder).is_some() })
}

/// Names can be in the files of each language, whose keys ignore case.
fn message(folder: &Path, language: &str, key: &str) -> Option<String> {
    if !language.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    let text = fs::read_to_string(folder.join("_locales").join(language).join("messages.json")).ok()?;
    let all: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    all.as_object()?.iter().find(|(name, _)| name.eq_ignore_ascii_case(key))?.1["message"].as_str().map(str::to_owned)
}

/// The file of the icon nearest to what the interface shows.
pub fn icon(folder: &Path, id: &str) -> Option<PathBuf> {
    icon_of(&place(folder, id))
}

fn icon_of(place: &Path) -> Option<PathBuf> {
    let manifest = manifest(place)?;
    let mut icons: Vec<(u32, &str)> = manifest["icons"].as_object()?.iter().filter_map(|(size, file)| Some((size.parse().ok()?, file.as_str()?))).collect();
    icons.sort_by_key(|(size, _)| size.abs_diff(48));
    let file = place.join(icons.first()?.1.trim_start_matches('/')).canonicalize().ok()?;
    file.starts_with(place.canonicalize().ok()?).then_some(file)
}

/// The name of an extension in a link to its page: 32 letters from a to p.
pub fn id_in(link: &str) -> Option<String> {
    link.split(|c: char| !c.is_ascii_alphanumeric()).find(|part| part.len() == 32 && part.bytes().all(|b| (b'a'..=b'p').contains(&b))).map(str::to_owned)
}

fn address(kind: &str, id: &str) -> String {
    format!("https://clients2.google.com/service/update2/crx?response={kind}&prodversion=140.0.0.0&acceptformat=crx3&x=id%3D{id}%26v%3D0.0.0.1%26uc")
}

/// Downloads an extension and unpacks it, in its place or, for an update, next to it.
pub async fn download(folder: PathBuf, id: String, update: bool) -> Option<Extension> {
    let request = reqwest::Client::new().get(address("redirect", &id)).timeout(Duration::from_secs(240));
    let response = request.send().await.ok()?.error_for_status().ok()?;
    if response.content_length().is_some_and(|n| n > LARGEST_FILE) {
        return None;
    }
    let bytes = response.bytes().await.ok().filter(|b| b.len() as u64 <= LARGEST_FILE)?;
    let to = if update { waiting(&folder, &id) } else { place(&folder, &id) };
    tauri::async_runtime::spawn_blocking(move || {
        let _ = fs::remove_dir_all(&to);
        let unpacked = unpack(&bytes, &id, &to).and_then(|()| read(&to, &id));
        if unpacked.is_none() {
            let _ = fs::remove_dir_all(&to);
        }
        unpacked
    }).await.ok()?
}

/// Whether the store has another version, that is not already waiting for the next start.
pub async fn outdated(folder: &Path, extension: &Extension) -> bool {
    if waiting(folder, &extension.id).exists() {
        return false;
    }
    let request = reqwest::Client::new().get(address("updatecheck", &extension.id)).timeout(Duration::from_secs(20));
    let Ok(answer) = request.send().await else { return false };
    let text = answer.text().await.unwrap_or_default();
    newest(&text).is_some_and(|version| version != extension.version)
}

/// The version in `<updatecheck … version="1.2.3"/>`.
fn newest(answer: &str) -> Option<&str> {
    let check = answer.split("<updatecheck").nth(1)?.split('>').next()?;
    check.split(" version=\"").nth(1)?.split('"').next().filter(|v| !v.is_empty())
}

/// A CRX file is a signed header, then a zip. The key in the header is written in the manifest, so the
/// extension keeps the name it has everywhere, which its own servers may ask for.
fn unpack(file: &[u8], id: &str, to: &Path) -> Option<()> {
    let number = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?) as usize);
    if !file.starts_with(b"Cr24") || number(4)? != 3 {
        return None;
    }
    let (header, zip) = file.get(12..)?.split_at_checked(number(8)?)?;
    let key = keys(header).into_iter().find(|key| name_of(key) == id)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(zip)).ok()?;
    let mut total = 0;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index).ok()?;
        let name = entry.enclosed_name()?;
        // The engine refuses folders with such names, except the languages.
        let top = name.components().next()?.as_os_str().to_str()?.to_owned();
        if top.starts_with('_') && top != "_locales" {
            continue;
        }
        let path = to.join(&name);
        if entry.is_dir() {
            fs::create_dir_all(&path).ok()?;
            continue;
        }
        fs::create_dir_all(path.parent()?).ok()?;
        let mut bytes = Vec::new();
        total += (&mut entry).take(LARGEST_FOLDER - total).read_to_end(&mut bytes).ok()? as u64;
        if total >= LARGEST_FOLDER {
            return None;
        }
        fs::write(path, bytes).ok()?;
    }
    let mut manifest = manifest(to)?;
    manifest["key"] = STANDARD.encode(key).into();
    fs::write(to.join("manifest.json"), serde_json::to_vec(&manifest).ok()?).ok()
}

/// The first half of the key's fingerprint, with letters from a to p for its digits.
fn name_of(key: &[u8]) -> String {
    Sha256::digest(key)[..16].iter().flat_map(|b| [b >> 4, b & 15]).map(|digit| (b'a' + digit) as char).collect()
}

/// The public keys of a header: field 1 of its fields 2 and 3.
fn keys(header: &[u8]) -> Vec<&[u8]> {
    fields(header).into_iter().filter(|(n, _)| matches!(n, 2 | 3)).flat_map(|(_, proof)| fields(proof)).filter(|(n, _)| *n == 1).map(|(_, key)| key).collect()
}

/// The fields of a protocol buffer that hold bytes, which is all a header has.
fn fields(mut bytes: &[u8]) -> Vec<(u64, &[u8])> {
    fn number(bytes: &mut &[u8]) -> Option<u64> {
        let mut value = 0;
        for shift in (0..64).step_by(7) {
            let (first, rest) = bytes.split_first()?;
            *bytes = rest;
            value |= u64::from(first & 127) << shift;
            if first & 128 == 0 {
                return Some(value);
            }
        }
        None
    }
    let mut found = Vec::new();
    while let (Some(tag), Some(length)) = (number(&mut bytes), number(&mut bytes)) {
        let Some((field, rest)) = usize::try_from(length).ok().and_then(|n| bytes.split_at_checked(n)).filter(|_| tag & 7 == 2) else { break };
        found.push((tag >> 3, field));
        bytes = rest;
    }
    found
}

/// The button of an extension opens its page in a small window, which it takes for the page in front. This
/// shows it the page the user is really looking at.
pub fn page_in_front(url: &str) -> String {
    format!(r#"(() => {{
      const front = {}
      const tabs = globalThis.chrome?.tabs
      if (!front || !tabs?.query) return
      const query = tabs.query.bind(tabs)
      const real = async (wanted = {{}}) => {{
        if (!wanted.active) return query(wanted)
        const all = await query({{}})
        const found = all.filter((tab) => tab.url === front)
        return found.length ? found.slice(0, 1) : query(wanted)
      }}
      tabs.query = (wanted, done) => {{
        const answer = real(wanted)
        if (typeof done !== 'function') return answer
        answer.then(done)
      }}
    }})()"#, serde_json::to_string(url).expect("text is plain data"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn links_name_an_extension() {
        let id = "nngceckbapebfimnlniiiahkandclblb";
        for link in [id, &format!("https://chromewebstore.google.com/detail/bitwarden-password-manage/{id}?hl=fr"), &format!("chrome.google.com/webstore/detail/x/{id}/reviews")] {
            assert_eq!(id_in(link).as_deref(), Some(id));
        }
        assert_eq!(id_in("https://example.com/zzzceckbapebfimnlniiiahkandclblb"), None);
        assert_eq!(id_in(""), None);
    }

    fn field(number: u8, bytes: &[u8]) -> Vec<u8> {
        let length = bytes.len();
        [&[number << 3 | 2, (length & 127) as u8 | 128, (length >> 7) as u8], bytes].concat()
    }

    fn crx(key: &[u8], files: &[(&str, &str)]) -> Vec<u8> {
        let header = [field(2, &[field(1, b"another key"), field(2, b"signature")].concat()), field(3, &field(1, key))].concat();
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(text.as_bytes()).unwrap();
        }
        let zip = zip.finish().unwrap().into_inner();
        [b"Cr24".as_slice(), &3u32.to_le_bytes(), &(header.len() as u32).to_le_bytes(), &header, &zip].concat()
    }

    #[test]
    fn a_file_of_the_store_is_unpacked_with_its_own_name() {
        let folder = std::env::temp_dir().join(format!("multabs-extension-{}", std::process::id()));
        let key = b"the key of the author, longer than one hundred and twenty eight letters, as the real ones are, so that its length needs two bytes in the header";
        let id = name_of(key);
        let file = crx(key, &[
            ("manifest.json", r#"{"name":"__MSG_appName__","default_locale":"en","version":"1.2","action":{"default_popup":"/popup.html"},"icons":{"16":"a.png","48":"img/b.png"}}"#),
            ("_locales/en/messages.json", r#"{"APPNAME":{"message":"Notes"}}"#), ("_metadata/verified_contents.json", "{}"), ("img/b.png", "x"),
        ]);
        let to = place(&folder, &id);
        unpack(&file, &id, &to).unwrap();
        assert_eq!(read(&to, &id), Some(Extension { id: id.clone(), name: "Notes".into(), version: "1.2".into(), page: Some("popup.html".into()), icon: true }));
        assert_eq!(manifest(&to).unwrap()["key"], STANDARD.encode(key));
        assert!(!to.join("_metadata").exists() && icon(&folder, &id).is_some_and(|i| i.ends_with("b.png")));
        assert!(unpack(&file, "nngceckbapebfimnlniiiahkandclblb", &to).is_none());
        assert!(unpack(&file[..40], &id, &to).is_none() && unpack(b"<html>", &id, &to).is_none());
        let out = crx(key, &[("../outside.txt", "x"), ("manifest.json", "{}")]);
        assert!(unpack(&out, &id, &to).is_none() && !folder.join("extensions/outside.txt").exists());
        let _ = fs::remove_dir_all(folder);
    }

    /// Needs the network: `cargo test -- --ignored store`.
    #[test]
    #[ignore]
    fn the_store_still_gives_extensions() {
        let folder = std::env::temp_dir().join(format!("multabs-store-{}", std::process::id()));
        let id = "eimadpbcbfnmbkopoojfekhnkhdbieeh";
        let extension = tauri::async_runtime::block_on(download(folder.clone(), id.into(), false)).unwrap();
        assert_eq!((extension.name.as_str(), extension.page.is_some()), ("Dark Reader", true));
        assert!(!tauri::async_runtime::block_on(outdated(&folder, &extension)));
        assert!(tauri::async_runtime::block_on(outdated(&folder, &Extension { version: "1.0".into(), ..extension })));
        assert!(icon(&folder, id).is_some());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn the_store_says_the_newest_version() {
        let answer = r#"<?xml version="1.0"?><gupdate><app appid="x" status="ok"><updatecheck codebase="https://a/b.crx" fp="" version="2025.1.3" status="ok"/></app></gupdate>"#;
        assert_eq!(newest(answer), Some("2025.1.3"));
        assert_eq!(newest(r#"<app appid="x" status="error-unknownApplication"/>"#), None);
        assert_eq!(newest(r#"<updatecheck status="noupdate"/>"#), None);
    }
}
