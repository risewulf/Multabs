//! The websites on screen: one web view for each awake tab, each in the storage of its account.

use crate::{Outbox, actor::Message, blocker::Blocker, platform, sessions::Sessions, state::{Screen, State}};
use multabs_core::geometry::{ASSISTANT_BAR, PANE_BAR, Rect};
use std::{collections::HashMap, sync::atomic::{AtomicU32, Ordering}, time::{Duration, Instant}};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, Url, Webview, WebviewUrl, WebviewWindowBuilder, Window, window::WindowBuilder,
    webview::{DownloadEvent, NewWindowResponse, PageLoadEvent, PermissionKind, PermissionResponse, WebviewBuilder},
};

const SITE_SCRIPT: &str = concat!(
    "(() => {\n", include_str!("../web/shortcuts.js"),
    // The website must not find it, but the script below still needs it.
    "\nconst shortcut = window.shortcut\ndelete window.shortcut\n",
    include_str!("../web/site.js"), "\n})()",
);
/// The assistant's websites only get the shortcuts: they are not a tab.
const ASSISTANT_SCRIPT: &str = concat!(
    "(() => {\nif (window !== window.top) return\n", include_str!("../web/shortcuts.js"),
    "\nconst shortcut = window.shortcut\ndelete window.shortcut\n",
    r#"addEventListener('keydown', (event) => {
      const name = event.isTrusted && shortcut(event)
      if (!name) return
      event.preventDefault()
      event.stopImmediatePropagation()
      window.__TAURI_INTERNALS__?.invoke('site_message', { message: { kind: 'key', name } }).catch(() => {})
    }, true)"#, "\n})()",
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

const MINI: (f64, f64) = (480.0, 270.0);
/// In the mini window the video fills everything. Its parents must not trap it, so they lose what would.
const MINI_ON: &str = r#"(() => {
  const size = (v) => v.clientWidth * v.clientHeight
  const video = [...document.querySelectorAll('video')].sort((a, b) => size(b) - size(a))[0]
  if (!video || size(video) < 20000) return
  const sheet = new CSSStyleSheet()
  sheet.replaceSync(`
    html, body { overflow: hidden !important; background: #000 !important }
    body * { visibility: hidden !important; transform: none !important; filter: none !important; perspective: none !important;
      contain: none !important; container-type: normal !important; will-change: auto !important; backdrop-filter: none !important }
    video[data-multabs-mini] { visibility: visible !important; position: fixed !important; inset: 0 !important; z-index: 2147483647 !important;
      width: 100vw !important; height: 100vh !important; max-width: none !important; max-height: none !important; margin: 0 !important;
      object-fit: contain !important; background: #000 !important }`)
  video.dataset.multabsMini = ''
  document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet]
  Object.defineProperty(window, '__multabsMini', { configurable: true, value: () => {
    delete video.dataset.multabsMini
    document.adoptedStyleSheets = document.adoptedStyleSheets.filter((s) => s !== sheet)
    delete window.__multabsMini
  } })
})()"#;
const MINI_OFF: &str = "window.__multabsMini?.()";

struct Mini {
    tab: String,
    window: Window,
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
    mini: Option<Mini>,
    blocker: Blocker,
    /// Goes up each time the engine dies, so that what the dead pages still say is ignored.
    age: u32,
    crashes: Vec<(String, Instant)>,
    /// Tabs to open again even if nobody looks at them: they were awake, and may have something to say.
    wake: Vec<String>,
}

/// More crashes than this in a minute, and the page waits for the user.
const PATIENCE: usize = 3;

impl Views {
    pub fn new(app: AppHandle, window: Window, outbox: Outbox, blocker: Blocker) -> Self {
        Self { app, window, outbox, live: HashMap::new(), assistant: None, mini: None, blocker, age: 0, crashes: Vec::new(), wake: Vec::new() }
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

        self.sync_mini(state, sessions);
        let mut places: HashMap<String, Rect> = HashMap::new();
        let full = Rect { x: 0.0, y: 0.0, width: state.width, height: state.height };
        if let Some(tab) = &state.fullscreen {
            places.insert(tab.clone(), full);
        } else if state.screen == Screen::Panes {
            let shown = state.workspace.panes.iter().zip(state.layout().panes());
            places.extend(shown.filter_map(|(tab, rect)| Some((tab.clone()?, rect.below(PANE_BAR)))));
        }
        if let Some(mini) = &self.mini {
            let size = mini.window.inner_size().unwrap_or_default().to_logical::<f64>(mini.window.scale_factor().unwrap_or(1.0));
            places.insert(mini.tab.clone(), Rect { x: 0.0, y: 0.0, width: size.width, height: size.height });
        }
        let wake = std::mem::take(&mut self.wake);
        for tab in places.keys().chain(&wake) {
            let wanted = state.workspace.tab(tab).is_some_and(|t| !t.url.is_empty()) && !state.stopped.contains(tab);
            if wanted && !self.live.contains_key(tab) && self.create(tab, state, sessions).is_none() {
                state.stopped.insert(tab.clone());
            }
        }
        for live in wake.iter().filter(|tab| !places.contains_key(*tab)).filter_map(|tab| self.live.get(tab)) {
            let _ = live.webview.hide();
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
        state.stopped.retain(|id| state.workspace.tab(id).is_some());
    }

    /// Brings back what died. A page that keeps dying is left alone until the user reloads it.
    pub fn crashed(&mut self, view: &str, age: u32, engine: bool, state: &mut State, sessions: &mut Sessions) {
        if age != self.age {
            return;
        }
        let what = if engine { "engine" } else { view };
        self.crashes.retain(|(_, at)| at.elapsed() < Duration::from_secs(60));
        self.crashes.push((what.to_owned(), Instant::now()));
        let often = self.crashes.iter().filter(|(name, _)| name == what).count() > PATIENCE;
        if engine {
            // Every page lived in it. The next sync opens them again.
            self.age += 1;
            for (tab, live) in self.live.drain() {
                let _ = live.webview.close();
                self.wake.push(tab);
            }
            if let Some(assistant) = self.assistant.take() {
                let _ = assistant.webview.close();
            }
            for (_, popup) in self.app.webview_windows().into_iter().filter(|(label, _)| label.starts_with("popup-")) {
                let _ = popup.destroy();
            }
            sessions.lost(None);
            state.mini = None;
            if often {
                state.stopped.extend(state.workspace.tabs.iter().filter(|t| !t.url.is_empty()).map(|t| t.id.clone()));
            }
        } else if let Some(tab) = view.strip_prefix("tab-") {
            if often {
                self.close(tab, sessions);
                state.mini.take_if(|mini| mini == tab);
                state.stopped.insert(tab.to_owned());
            } else if let Some(live) = self.live.get(tab) {
                let _ = live.webview.reload();
            }
        } else if let Some(assistant) = self.assistant.as_ref().filter(|_| !often) {
            let _ = assistant.webview.reload();
        }
    }

    /// Closes every page. The next sync opens them again.
    pub fn close_all(&mut self, state: &mut State, sessions: &mut Sessions) {
        state.mini = None;
        self.sync_mini(state, sessions);
        for tab in self.live.keys().cloned().collect::<Vec<_>>() {
            self.close(&tab, sessions);
            self.wake.push(tab);
        }
        if let Some(assistant) = self.assistant.take() {
            sessions.release(ASSISTANT_PROFILE, &assistant.webview);
            let _ = assistant.webview.close();
        }
    }

    /// The system does not always say that a web view could not be made; one without a place was not.
    fn made(&self, webview: tauri::Result<Webview>) -> Option<Webview> {
        let webview = webview.ok()?;
        if let Err(error) = webview.bounds() {
            note!("{} was not made: {error}", webview.label());
            let _ = webview.close();
            return None;
        }
        let (outbox, view, age) = (self.outbox.clone(), webview.label().to_owned(), self.age);
        platform::on_crash(&webview, move |engine, why| drop(outbox.send(Message::Crashed { view: view.clone(), age, engine, why })));
        Some(webview)
    }

    fn create(&mut self, id: &str, state: &mut State, sessions: &mut Sessions) -> Option<()> {
        let tab = state.workspace.tab(id)?;
        let url = Url::parse(&tab.url).ok()?;
        let account = tab.account_id.clone();
        let keeper = sessions.restore(&self.window, &account);
        let builder = WebviewBuilder::new(format!("tab-{id}"), WebviewUrl::External(url)).initialization_script(SITE_SCRIPT);
        let builder = self.follow(sessions.isolate(builder, &account), id, &account);
        let hidden = (LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0));
        let webview = self.made(self.window.add_child(builder, hidden.0, hidden.1));
        if let Some(keeper) = keeper {
            let _ = keeper.close();
        }
        let Some(webview) = webview else {
            // The next try puts the saved session back again.
            if !self.live.values().any(|other| other.account == account) {
                sessions.lost(Some(&account));
            }
            return None;
        };
        #[cfg(windows)]
        {
            let blocker = self.blocker.clone();
            let _ = webview.with_webview(move |view| {
                let asked = crate::refuse::refuse_requests(&view.controller(), &view.environment(), move |url, page, kind| blocker.refuses(url, page, kind));
                if let Err(error) = asked {
                    note!("ads cannot be blocked: {error}");
                }
            });
        }
        self.live.insert(id.to_owned(), Live { webview, account, muted: false, place: None, hidden_since: None });
        state.status.insert(id.to_owned(), crate::state::Status { loading: true, back: false, forward: false });
        Some(())
    }

    /// Hides what ads leave behind on a page.
    pub fn hide_ads(&self, tab: &str, page: &str) {
        let hidden = self.blocker.hidden(page);
        if let Some(live) = self.live.get(tab).filter(|_| !hidden.is_empty()) {
            let _ = live.webview.eval(crate::blocker::style_script(&crate::blocker::hiding_css(&hidden)));
        }
    }

    /// Moves a page to the mini window or back. The page is the same one, so a video keeps playing.
    fn sync_mini(&mut self, state: &mut State, sessions: &mut Sessions) {
        state.mini = state.mini.take().filter(|id| state.workspace.tab(id).is_some_and(|t| !t.url.is_empty()));
        if self.mini.as_ref().map(|m| &m.tab) == state.mini.as_ref() {
            return;
        }
        if let Some(mini) = self.mini.take() {
            if let Some(live) = self.live.get_mut(&mini.tab) {
                let _ = live.webview.eval(MINI_OFF);
                let _ = live.webview.hide();
                if let Err(error) = live.webview.reparent(&self.window) {
                    note!("the page could not come back: {error}");
                }
                live.place = None;
            }
            let _ = mini.window.destroy();
        }
        let Some(tab) = state.mini.clone() else { return };
        if !self.live.contains_key(&tab) && self.create(&tab, state, sessions).is_none() {
            state.mini = None;
            return;
        }
        let title = state.workspace.tab(&tab).map_or_else(String::new, |t| multabs_core::address::bare_title(&t.title).to_owned());
        let window = WindowBuilder::new(&self.app, "mini")
            .title(if title.is_empty() { "Multabs" } else { &title })
            .inner_size(MINI.0, MINI.1)
            .min_inner_size(240.0, 135.0)
            .always_on_top(true)
            .skip_taskbar(true)
            .theme(self.window.theme().ok())
            .build();
        let moved = window.and_then(|window| {
            // In the corner, where it covers the least.
            if let Ok(Some(screen)) = self.window.current_monitor() {
                let (area, scale, size) = (screen.work_area(), screen.scale_factor(), window.outer_size()?);
                // Some systems do not know the size of a window that is not on screen yet.
                let (width, height) = (size.width.max((MINI.0 * scale) as u32), size.height.max((MINI.1 * scale) as u32));
                let edge = (16.0 * scale) as i32;
                let x = area.position.x + area.size.width as i32 - width as i32 - edge;
                let y = area.position.y + area.size.height as i32 - height as i32 - edge;
                window.set_position(PhysicalPosition::new(x, y))?;
            }
            if let Some(live) = self.live.get_mut(&tab) {
                live.webview.reparent(&window)?;
                live.webview.show()?;
                live.place = None;
                let _ = live.webview.eval(MINI_ON);
            }
            Ok(window)
        });
        match moved {
            Ok(window) => self.mini = Some(Mini { tab, window }),
            Err(error) => {
                note!("no mini window: {error}");
                state.mini = None;
            }
        }
    }

    fn close(&mut self, tab: &str, sessions: &mut Sessions) {
        let Some(live) = self.live.remove(tab) else { return };
        if !self.live.values().any(|other| other.account == live.account) {
            sessions.release(&live.account, &live.webview);
        }
        let _ = live.webview.close();
    }

    /// What every website of a tab can do, and what it tells the app.
    fn follow(&self, builder: WebviewBuilder<tauri::Wry>, tab: &str, account: &str) -> WebviewBuilder<tauri::Wry> {
        let say = |tab: &str| {
            let (outbox, tab) = (self.outbox.clone(), tab.to_owned());
            move |make: &dyn Fn(String) -> Message| {
                let _ = outbox.send(make(tab.clone()));
            }
        };
        let (title, load, opened, files) = (say(tab), say(tab), say(tab), self.outbox.clone());
        self.popups(builder, account, move |url| opened(&|tab| Message::OpenedBy { tab, url: url.clone() }))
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
    fn popups(&self, builder: WebviewBuilder<tauri::Wry>, account: &str, tab: impl Fn(String) + Send + 'static) -> WebviewBuilder<tauri::Wry> {
        let (app, outbox, profile) = (self.app.clone(), self.outbox.clone(), crate::sessions::profile(account));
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
            let popup = WebviewWindowBuilder::new(&app, &label, blank)
                .window_features(features)
                .title(url.host_str().unwrap_or("Multabs"))
                .on_document_title_changed(|window, title| {
                    let _ = window.set_title(&title);
                });
            // Windows only links a popup to its page when both use the same storage. Elsewhere it always does.
            let popup = if cfg!(windows) { popup.profile_identifier(profile) } else { popup };
            let Ok(window) = popup.build() else { return NewWindowResponse::Deny };
            let outbox = outbox.clone();
            platform::on_closed(&window, move || drop(outbox.send(Message::PopupDone(label.clone()))));
            NewWindowResponse::Create { window }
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
            let builder = sessions.isolate(WebviewBuilder::new("assistant", url).initialization_script(ASSISTANT_SCRIPT), ASSISTANT_PROFILE);
            let builder = self.popups(builder, ASSISTANT_PROFILE, move |url| drop(outbox.send(Message::OpenInBrowser(url))));
            let webview = self.made(self.window.add_child(builder, LogicalPosition::new(0.0, 0.0), LogicalSize::new(1.0, 1.0)));
            if let Some(keeper) = keeper {
                let _ = keeper.close();
            }
            self.assistant = webview.map(|webview| Assistant { webview, site, place: None });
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
