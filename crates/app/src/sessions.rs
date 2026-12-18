//! Keeps every account signed in across restarts.
//!
//! The web engines forget cookies that have no expiry date when the app closes, and many sites use
//! those to sign people in. An encrypted copy is kept for each account and put back before its first page.

use crate::{platform, vault::Safe};
use multabs_core::workspace::{Account, BROWSER};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, fs, path::PathBuf, time::Duration};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Url, Webview, WebviewUrl, Window, webview::WebviewBuilder};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SessionCookie {
    pub name: String,
    pub value: String,
    /// With its leading dot when the cookie is also for the subdomains.
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    /// "strict", "lax" or "none".
    pub same_site: Option<String>,
}

pub struct Sessions {
    folder: PathBuf,
    safe: Safe,
    restored: HashSet<String>,
    written: HashMap<String, Vec<SessionCookie>>,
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
        builder.profile_identifier(profile(account)).data_directory(folder)
    }

    /// Puts the saved cookies back. To call before the first page of an account in this run.
    pub fn restore(&mut self, window: &Window, account: &str) {
        if !self.restored.insert(account.to_owned()) {
            return;
        }
        let saved = fs::read(self.file(account)).ok().and_then(|b| self.safe.unlock(&b));
        let Some(cookies) = saved.and_then(|b| serde_json::from_slice::<Vec<SessionCookie>>(&b).ok()).filter(|c| !c.is_empty()) else { return };
        // Cookies can only be set through a web view of the account, so a hidden one does it.
        let blank = WebviewUrl::External(Url::parse("about:blank").expect("valid"));
        let builder = self.isolate(WebviewBuilder::new(format!("restore-{}", Uuid::new_v4().simple()), blank), account);
        let Ok(helper) = window.add_child(builder, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0)) else { return };
        let _ = helper.hide();
        platform::set_cookies(&helper, &cookies);
        let _ = helper.close();
        self.written.insert(account.to_owned(), cookies);
    }

    /// Saves the cookies that would not survive on their own. Writes only when something changed.
    pub fn save(&mut self, account: &str, webview: &Webview) {
        let Some(mut cookies) = platform::session_cookies(webview) else { return };
        cookies.sort();
        if self.written.get(account) == Some(&cookies) {
            return;
        }
        let sealed = serde_json::to_vec(&cookies).ok().and_then(|b| self.safe.lock(&b));
        if sealed.is_some_and(|b| crate::store::write(&self.file(account), &b).is_ok()) {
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
