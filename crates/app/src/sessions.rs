//! Keeps every account signed in across restarts.
//!
//! The web engines forget cookies that have no expiry date when the app closes, and many sites use
//! those to sign people in. They also write the others to disk late, so a crash or a forced shutdown
//! loses them. An encrypted copy is kept for each account, and what is missing is put back before its
//! first page.

use crate::{platform, vault::Safe};
use multabs_core::workspace::{Account, BROWSER};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, fs, path::PathBuf, time::Duration};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Url, Webview, WebviewUrl, WebviewWindowBuilder, Window, webview::WebviewBuilder};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SavedCookie {
    pub name: String,
    pub value: String,
    /// With its leading dot when the cookie is also for the subdomains.
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    /// "strict", "lax" or "none".
    pub same_site: Option<String>,
    /// Seconds since 1970, or nothing for a cookie that ends with the session.
    #[serde(default)]
    pub expires: Option<i64>,
}

impl SavedCookie {
    /// Two cookies with the same name, domain and path are one cookie.
    fn same(&self, other: &Self) -> bool {
        (&self.name, &self.domain, &self.path) == (&other.name, &other.domain, &other.path)
    }
}

/// The saved cookies to put back: still valid, and not already known to the engine, which is always right.
fn missing(saved: Vec<SavedCookie>, known: &[SavedCookie], now: i64) -> Vec<SavedCookie> {
    saved.into_iter().filter(|c| c.expires.is_none_or(|e| e > now) && !known.iter().any(|k| k.same(c))).collect()
}

pub struct Sessions {
    folder: PathBuf,
    safe: Safe,
    restored: HashSet<String>,
    written: HashMap<String, Vec<SavedCookie>>,
}

/// The 16 bytes that name the private storage of an account.
pub fn profile(account: &str) -> [u8; 16] {
    Uuid::parse_str(account).unwrap_or_else(|_| Uuid::new_v5(&Uuid::NAMESPACE_OID, account.as_bytes())).into_bytes()
}

impl Sessions {
    pub fn open(data: &std::path::Path) -> Self {
        let folder = data.join("sessions");
        let _ = fs::create_dir_all(&folder);
        Self { safe: Safe::open(&folder), folder, restored: HashSet::new(), written: HashMap::new() }
    }

    fn file(&self, account: &str) -> PathBuf {
        self.folder.join(Uuid::from_bytes(profile(account)).simple().to_string())
    }

    /// Storage of its own for each account, so two accounts of one site never meet.
    pub fn isolate(&self, builder: WebviewBuilder<tauri::Wry>, account: &str) -> WebviewBuilder<tauri::Wry> {
        let name = Uuid::from_bytes(profile(account)).simple().to_string();
        let web = self.folder.with_file_name("web");
        // Windows and macOS separate profiles inside one folder; Linux needs a folder for each.
        let folder = if cfg!(target_os = "linux") { web.join(name) } else { web };
        builder.profile_identifier(profile(account)).data_directory(folder).browser_extensions_enabled(crate::extensions::AVAILABLE)
    }

    /// The same storage, for a window of its own.
    pub fn isolate_window<'a>(&self, builder: WebviewWindowBuilder<'a, tauri::Wry, AppHandle>, account: &str) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
        builder.profile_identifier(profile(account)).data_directory(self.folder.with_file_name("web")).browser_extensions_enabled(crate::extensions::AVAILABLE)
    }

    /// Encrypts a file that is as private as the sessions.
    pub fn write_private(&self, name: &str, bytes: &[u8]) -> bool {
        self.safe.lock(bytes).is_some_and(|b| crate::store::write(&self.folder.with_file_name(name), &b).is_ok())
    }

    pub fn read_private(&self, name: &str) -> Option<Vec<u8>> {
        self.safe.unlock(&fs::read(self.folder.with_file_name(name)).ok()?)
    }

    /// Puts the saved cookies back. To call before opening a page of an account.
    ///
    /// Returns the hidden web view that did it. Windows forgets the cookies of a session as soon as the
    /// last web view of an account closes, so it must stay open until the page has its own.
    #[must_use]
    pub fn restore(&mut self, window: &Window, account: &str) -> Option<Webview> {
        if !self.restored.insert(account.to_owned()) {
            return None;
        }
        let saved = fs::read(self.file(account)).ok().and_then(|b| self.safe.unlock(&b));
        note!("account {account}: saved cookies readable: {}", saved.is_some());
        let cookies = saved.and_then(|b| serde_json::from_slice::<Vec<SavedCookie>>(&b).ok()).filter(|c| !c.is_empty())?;
        // Cookies can only be set through a web view of the account, so a hidden one does it.
        let blank = WebviewUrl::External(Url::parse("about:blank").expect("valid"));
        let builder = self.isolate(WebviewBuilder::new(format!("restore-{}", Uuid::new_v4().simple()), blank), account);
        let Ok(helper) = window.add_child(builder, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0)) else { return None };
        let _ = helper.hide();
        let known = platform::cookies(&helper).unwrap_or_default();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
        let wanted = missing(cookies, &known, now);
        platform::set_cookies(&helper, &wanted);
        // Reading them back waits for the engine to have them, so the first page is sent with them.
        let after = platform::cookies(&helper);
        note!("account {account}: {} cookies known, {} put back, {:?} now", known.len(), wanted.len(), after.as_ref().map(Vec::len));
        Some(helper)
    }

    /// To call before the last web view of an account closes: what it knows is saved, then put back
    /// when the account is opened again.
    pub fn release(&mut self, account: &str, last: &Webview) {
        self.save(account, last);
        self.restored.remove(account);
    }

    /// To call when the last web view of an account died, or of every account with `None`: the next one
    /// starts again from what was saved.
    pub fn lost(&mut self, account: Option<&str>) {
        self.restored.retain(|restored| account.is_some_and(|a| a != restored));
    }

    /// Saves the cookies of an account. Writes only when something changed.
    pub fn save(&mut self, account: &str, webview: &Webview) {
        let Some(mut cookies) = platform::cookies(webview) else {
            return note!("account {account}: the cookies could not be read");
        };
        cookies.sort();
        if self.written.get(account) == Some(&cookies) {
            return;
        }
        let sealed = serde_json::to_vec(&cookies).ok().and_then(|b| self.safe.lock(&b));
        let kept = sealed.is_some_and(|b| crate::store::write(&self.file(account), &b).is_ok());
        note!("account {account}: {} cookies, saved: {kept}", cookies.len());
        if kept {
            self.written.insert(account.to_owned(), cookies);
        }
    }

    /// Erases everything an account left on this computer.
    pub fn forget(&mut self, app: &AppHandle, account: &Account) {
        if account.id == BROWSER {
            return;
        }
        let _ = fs::remove_file(self.file(&account.id));
        self.written.remove(&account.id);
        self.restored.remove(&account.id);
        let id = profile(&account.id);
        #[cfg(target_os = "linux")]
        let (folder, _) = (self.folder.with_file_name("web").join(Uuid::from_bytes(id).simple().to_string()), app);
        #[cfg(not(target_os = "linux"))]
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            // The web views were just closed, and the engine needs a moment to let go of the files.
            for _ in 0..10 {
                tokio_sleep(Duration::from_millis(500)).await;
                #[cfg(target_os = "linux")]
                let gone = !folder.exists() || fs::remove_dir_all(&folder).is_ok();
                #[cfg(not(target_os = "linux"))]
                let gone = app.remove_profile(id).await.is_ok();
                if gone {
                    break;
                }
            }
        });
    }
}

async fn tokio_sleep(time: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(time)).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cookie(name: &str, value: &str, expires: Option<i64>) -> SavedCookie {
        SavedCookie {
            name: name.into(), value: value.into(), domain: ".example.com".into(), path: "/".into(), secure: true, http_only: true,
            same_site: None, expires,
        }
    }

    #[test]
    fn only_valid_cookies_the_engine_lost_are_put_back() {
        let saved = vec![cookie("session", "old", None), cookie("lasting", "1", Some(200)), cookie("expired", "1", Some(50)), cookie("kept", "old", None)];
        let back = missing(saved, &[cookie("kept", "new", Some(300))], 100);
        assert_eq!(back.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["session", "lasting"]);
    }

    #[test]
    fn accounts_never_share_a_profile() {
        let ids = ["browser", "assistant", "a", "b", "11111111-1111-4111-8111-111111111111"].map(profile);
        assert!(ids.iter().enumerate().all(|(i, a)| ids[i + 1..].iter().all(|b| a != b)));
        assert_eq!(profile("a"), profile("a"));
    }
}
