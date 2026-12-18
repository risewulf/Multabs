//! The websites on screen: one web view for each awake tab, each in the storage of its account.

use crate::{Outbox, actor::Message, platform, sessions::Sessions, state::{Screen, State}};
use multabs_core::geometry::{ASSISTANT_BAR, PANE_BAR, Rect};
use std::{collections::HashMap, sync::atomic::{AtomicU32, Ordering}, time::{Duration, Instant}};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Url, Webview, WebviewUrl, WebviewWindowBuilder, Window,
    webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse, WebviewBuilder},
};

const SITE_SCRIPT: &str = concat!(
    "(() => {\n", include_str!("../web/shortcuts.js"),
    // The website must not find it, but the script below still needs it.
    "\nconst shortcut = window.shortcut\ndelete window.shortcut\n",
    include_str!("../web/site.js"), "\n})()",
);
/// Storage of the assistant's websites, apart from every account.
const ASSISTANT_PROFILE: &str = "assistant";

struct Live {
    webview: Webview,
    account: String,
    muted: bool,
    place: Option<Rect>,
    hidden_since: Option<Instant>,
}

struct Assistant {
    webview: Webview,
    site: &'static str,
    place: Option<Rect>,
}

pub struct Views {
    app: AppHandle,
    window: Window,
    outbox: Outbox,
    live: HashMap<String, Live>,
    assistant: Option<Assistant>,
}

impl Views {
    pub fn new(app: AppHandle, window: Window, outbox: Outbox) -> Self {
        Self { app, window, outbox, live: HashMap::new(), assistant: None }
    }

    pub fn get(&self, tab: &str) -> Option<&Webview> {
        self.live.get(tab).map(|l| &l.webview)
    }

    /// Makes the web views match the state: create, place, show, hide and close.
    pub fn sync(&mut self, state: &mut State, sessions: &mut Sessions) {
        let closed: Vec<String> = self.live.keys().filter(|id| state.workspace.tab(id).is_none_or(|t| t.url.is_empty())).cloned().collect();
        for tab in closed {
            self.close(&tab, sessions);
        }

        let mut places: HashMap<String, Rect> = HashMap::new();
        let full = Rect { x: 0.0, y: 0.0, width: state.width, height: state.height };
        if let Some(tab) = &state.fullscreen {
            places.insert(tab.clone(), full);
        } else if state.screen == Screen::Panes {
            let shown = state.workspace.panes.iter().zip(state.layout().panes());
            places.extend(shown.filter_map(|(tab, rect)| Some((tab.clone()?, rect.below(PANE_BAR)))));
        }
        for tab in places.keys() {
            if !self.live.contains_key(tab) && self.create(tab, state, sessions).is_none() {
                continue;
            }
        }
        for (id, live) in &mut self.live {
            let place = places.get(id).copied();
            if place != live.place {
                move_to(&live.webview, live.place, place);
                live.place = place;
            }
            live.hidden_since = if place.is_some() { None } else { live.hidden_since.or_else(|| Some(Instant::now())) };
            let muted = state.workspace.account(&live.account).is_some_and(|a| a.muted);
            if muted != live.muted {
                platform::set_muted(&live.webview, muted);
                live.muted = muted;
            }
        }
        self.sync_assistant(state, sessions);
        state.status.retain(|id, _| self.live.contains_key(id));
    }

    fn create(&mut self, id: &str, state: &mut State, sessions: &mut Sessions) -> Option<()> {
        let tab = state.workspace.tab(id)?;
        let url = Url::parse(&tab.url).ok()?;
        let account = tab.account_id.clone();
        let keeper = sessions.restore(&self.window, &account);
        let builder = WebviewBuilder::new(format!("tab-{id}"), WebviewUrl::External(url)).initialization_script(SITE_SCRIPT);
        let builder = self.follow(sessions.isolate(builder, &account), id);
        let hidden = (LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0));
        let webview = self.window.add_child(builder, hidden.0, hidden.1);
        if let Some(keeper) = keeper {
            let _ = keeper.close();
        }
        let webview = webview.ok()?;
        self.live.insert(id.to_owned(), Live { webview, account, muted: false, place: None, hidden_since: None });
        state.status.insert(id.to_owned(), crate::state::Status { loading: true, back: false, forward: false });
        Some(())
    }

    fn close(&mut self, tab: &str, sessions: &mut Sessions) {
        let Some(live) = self.live.remove(tab) else { return };
        if !self.live.values().any(|other| other.account == live.account) {
            sessions.release(&live.account, &live.webview);
        }
        let _ = live.webview.close();
    }

    /// What every website of a tab can do, and what it tells the app.
    fn follow(&self, builder: WebviewBuilder<tauri::Wry>, tab: &str) -> WebviewBuilder<tauri::Wry> {
        let say = |tab: &str| {
            let (outbox, tab) = (self.outbox.clone(), tab.to_owned());
            move |make: &dyn Fn(String) -> Message| {
                let _ = outbox.send(make(tab.clone()));
            }
        };
        let (title, load, opened, files) = (say(tab), say(tab), say(tab), self.outbox.clone());
        self.popups(builder, move |url| opened(&|tab| Message::OpenedBy { tab, url: url.clone() }))
            .on_document_title_changed(move |_, text| title(&|tab| Message::Title { tab, title: text.clone() }))
            .on_page_load(move |_, page| {
                let loading = page.event() == PageLoadEvent::Started;
                let url = page.url().to_string();
                load(&|tab| Message::Loading { tab, loading, url: url.clone() });
            })
            .on_permission_request(|_, kind| match kind {
                // The browser's own question is shown for the camera, the microphone, the position…
                PermissionKind::Notifications => PermissionResponse::Allow,
                _ => PermissionResponse::Default,
            })
            .on_download(move |webview, event| {
                match event {
                    DownloadEvent::Requested { url, destination } => {
                        let paths = tauri::Manager::path(&webview);
                        // Some Linux systems name no download folder.
                        let folder = paths.download_dir().or_else(|_| paths.home_dir().map(|h| h.join("Downloads"))).unwrap_or_else(|_| std::env::temp_dir());
                        let _ = std::fs::create_dir_all(&folder);
                        let name = destination.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        *destination = folder.join(multabs_core::library::free_name(&name, |n| folder.join(n).exists()));
                        let _ = files.send(Message::Download { url: url.to_string(), path: destination.display().to_string() });
                    }
                    DownloadEvent::Finished { url, success, .. } => {
                        let _ = files.send(Message::Downloaded { url: url.to_string(), success });
                    }
                    _ => {}
                }
                true
            })
    }

    /// Sign-in popups open as windows that share the page's storage. Other links go to `tab`.
    fn popups(&self, builder: WebviewBuilder<tauri::Wry>, tab: impl Fn(String) + Send + 'static) -> WebviewBuilder<tauri::Wry> {
        let app = self.app.clone();
        builder
        .on_new_window(move |url, features| {
            // A window with a size is a sign-in popup and must stay one; anything else is a tab.
            if features.size().is_none() && features.position().is_none() {
                if matches!(url.scheme(), "http" | "https") {
                    tab(url.to_string());
                }
                return NewWindowResponse::Deny;
            }
            static COUNT: AtomicU32 = AtomicU32::new(0);
            let label = format!("popup-{}", COUNT.fetch_add(1, Ordering::Relaxed));
            let blank = WebviewUrl::External(Url::parse("about:blank").expect("valid"));
            let popup = WebviewWindowBuilder::new(&app, label, blank)
                .window_features(features)
                .title(url.host_str().unwrap_or("Multabs"))
                .on_document_title_changed(|window, title| {
                    let _ = window.set_title(&title);
                })
                .build();
            popup.map_or(NewWindowResponse::Deny, |window| NewWindowResponse::Create { window })
        })
    }

    fn sync_assistant(&mut self, state: &State, sessions: &mut Sessions) {
        let Some(site) = state.settings.provider.site() else {
            if let Some(assistant) = self.assistant.take() {
                sessions.release(ASSISTANT_PROFILE, &assistant.webview);
                let _ = assistant.webview.close();
            }
            return;
        };
        let place = state.layout().assistant().filter(|_| state.fullscreen.is_none()).map(|r| r.below(ASSISTANT_BAR).above(ASSISTANT_BAR));
        if self.assistant.is_none() && place.is_some() {
            let keeper = sessions.restore(&self.window, ASSISTANT_PROFILE);
            let outbox = self.outbox.clone();
            let url = WebviewUrl::External(Url::parse(site).expect("checked by a test"));
            let builder = sessions.isolate(WebviewBuilder::new("assistant", url), ASSISTANT_PROFILE);
            let builder = self.popups(builder, move |url| drop(outbox.send(Message::OpenInBrowser(url))));
            let webview = self.window.add_child(builder, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0));
            if let Some(keeper) = keeper {
                let _ = keeper.close();
            }
            self.assistant = webview.ok().map(|webview| Assistant { webview, site, place: None });
        }
        let Some(assistant) = &mut self.assistant else { return };
        if assistant.site != site {
            let _ = assistant.webview.navigate(Url::parse(site).expect("checked by a test"));
            assistant.site = site;
        }
        if assistant.place != place {
            move_to(&assistant.webview, assistant.place, place);
            assistant.place = place;
        }
    }

    /// Writes the sessions of the accounts in use to disk.
    pub fn save_sessions(&self, sessions: &mut Sessions) {
        let mut done: Vec<&str> = Vec::new();
        for live in self.live.values() {
            if !done.contains(&live.account.as_str()) {
                sessions.save(&live.account, &live.webview);
                done.push(&live.account);
            }
        }
        if let Some(assistant) = &self.assistant {
            sessions.save(ASSISTANT_PROFILE, &assistant.webview);
        }
    }

    /// Unloads the tabs nobody has looked at for a while. Returns true if one was.
    pub fn sleep(&mut self, minutes: u32, sessions: &mut Sessions) -> bool {
        if minutes == 0 {
            return false;
        }
        let limit = Duration::from_secs(u64::from(minutes) * 60);
        let tired: Vec<String> =
            self.live.iter().filter(|(_, live)| live.hidden_since.is_some_and(|t| t.elapsed() > limit)).map(|(id, _)| id.clone()).collect();
        for tab in &tired {
            self.close(tab, sessions);
        }
        !tired.is_empty()
    }
}

fn move_to(webview: &Webview, from: Option<Rect>, to: Option<Rect>) {
    let Some(rect) = to else {
        let _ = webview.hide();
        return;
    };
    let _ = webview.set_bounds(tauri::Rect {
        position: LogicalPosition::new(rect.x, rect.y).into(),
        size: LogicalSize::new(rect.width.max(1.0), rect.height.max(1.0)).into(),
    });
    if from.is_none() {
        let _ = webview.show();
    }
}
