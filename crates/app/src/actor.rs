//! Owns the state. Everything that happens arrives here as a message, one at a time, so nothing can race.

use crate::{
    Outbox, assistant::{self, Part, Question}, blocker::Blocker, browsers, cloud::{self, Left, Place}, desktop, extensions::{self, Extension}, lock::{Answer, Code}, pictures, platform, sessions::Sessions,
    state::{Change, Chat, Chosen, Command, Done, Fields, Find, Include, Keeping, Kept, Line, NewVersion, Page, Picked, Problem, Screen, Section, Shelf, State, Step, Step1, WindowAction, can_answer},
    store::{self, Bounds, Saved}, translate::{self, Progress}, ui, updates, vault, views::Views,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use multabs_core::{
    address, alerts::{Alerts, Request}, backup::Backup, bookmarks, catalog, library::Page as Visit, settings::{Backdrop, Theme, is_shortcut, minutes}, text::{Texts, fill},
    workspace::{Account, BROWSER, GROUP_LIMIT, Group, Space, Tab, View},
};
use serde::Deserialize;
use std::{collections::HashMap, path::PathBuf, sync::Arc, sync::mpsc::{Receiver, RecvTimeoutError}, time::{Duration, Instant, SystemTime}};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, UserAttentionType, Webview, WebviewUrl, Window,
    tray::TrayIcon, webview::WebviewBuilder, window::WindowBuilder,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;
use uuid::Uuid;

const SMALLEST: (f64, f64) = (820.0, 520.0);
const SAVE_AFTER: Duration = Duration::from_millis(600);
const SAVE_SESSIONS_EVERY: Duration = Duration::from_secs(15);
const SLEEP_CHECK: Duration = Duration::from_secs(60);
const FIRST_LOOK: Duration = Duration::from_secs(12);
const LOOK_EVERY: Duration = Duration::from_secs(6 * 3600);
const ICON_LIMIT: usize = 200_000;
const CHATS: &str = "chats";
const CHAT_LIMIT: usize = 40;
const CAPTURE: &str = "capture";
/// What was changed waits this long before it goes to the automatic backup.
const KEEP_AFTER: Duration = Duration::from_secs(60);
const SITE_LIMIT: usize = 4;
/// Puts the caret where a message is written: the last field of the page.
const TALK: &str = r#"[...document.querySelectorAll('textarea, [contenteditable=""], [contenteditable="true"], [role=textbox]')]
    .filter((f) => f.offsetWidth > 40 && f.offsetHeight > 10 && !f.disabled).at(-1)?.focus()"#;
/// Puts a text in the field the user is writing in.
const INSERT: &str = include_str!("../web/insert.js");

#[derive(Clone)]
pub enum Message {
    Command(Command),
    Site { tab: String, message: SiteMessage },
    Title { tab: String, title: String },
    Loading { tab: String, loading: bool, url: String },
    OpenedBy { tab: String, url: String },
    OpenInBrowser(String),
    AssistantKey(String),
    Download { url: String, path: String },
    Downloaded { url: String, success: bool },
    Icon { account: String, icon: String },
    AlertClicked { tab: String, page_id: u32, reply: bool },
    /// The keys that show or hide the window were pressed, in any app.
    Summon,
    Focused(bool),
    /// The folders of cloud services, and the backups left there.
    Places(Vec<Place>, Vec<Left>),
    KeepIn(PathBuf),
    ImportFrom(PathBuf),
    /// WebKit is ready to refuse ads.
    #[cfg(not(windows))]
    FiltersReady,
    Captured(Option<Vec<u8>>),
    CaptureTo(PathBuf),
    /// The page of the mini window had time to open the conversation.
    Talk(String),
    Menu(String),
    Answer { turn: u64, part: AnswerPart },
    /// The text of one of the pages that go with a question.
    PageText { turn: u64, pane: usize, text: String },
    /// Whether a text found a field to go in.
    Inserted { what: Done, text: String, good: bool },
    DoneSeen,
    PageTexts { tab: String, turn: u64, texts: Vec<String> },
    Translated { tab: String, turn: u64, lines: usize, texts: HashMap<usize, String>, failed: bool },
    Searched { tab: String, found: bool },
    PageIcon { host: String, bytes: Vec<u8> },
    Backdrop(PathBuf),
    ExtensionAdded(Option<Extension>),
    Models(Vec<String>),
    UpdateFound(Box<tauri_plugin_updater::Update>),
    UpdateNone { asked: bool, reached: bool },
    UpdateProgress(u8),
    UpdateReady(Vec<u8>),
    UpdateFailed,
    MiniClosed,
    /// A sign-in window has finished.
    PopupDone(String),
    /// The process behind a web view died: the one of its page, or the whole engine.
    Crashed { view: String, age: u32, engine: bool, why: String },
    BackupTo(PathBuf),
    BackupFrom(PathBuf),
    Resized,
    Redraw,
    Raise,
    CloseWindow,
    Quit,
}

type AnswerPart = std::sync::Arc<std::sync::Mutex<Option<Part>>>;

impl Message {
    pub fn answer(turn: u64, part: Part) -> Self {
        Self::Answer { turn, part: std::sync::Arc::new(std::sync::Mutex::new(Some(part))) }
    }
}

/// What web/site.js can say. A website could forge any of it, so it is only ever about its own tab.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SiteMessage {
    Notify(Request),
    Place { url: String, back: bool, forward: bool },
    Icon { url: String },
    Focus,
    Fullscreen { on: bool },
    Key { name: String },
    /// Someone is using the page.
    Touch,
}

/// A question waiting for the text of the pages that go with it.
struct Asking {
    turn: u64,
    question: String,
    /// For the website of the assistant, not for the app itself.
    site: bool,
    /// The title and address of each page, then its text once it is there.
    pages: Vec<(String, String, Option<String>)>,
}

pub struct Actor {
    app: AppHandle,
    window: Window,
    interface: Webview,
    outbox: Outbox,
    folder: PathBuf,
    state: State,
    models: Vec<String>,
    views: Views,
    blocker: Blocker,
    sessions: Sessions,
    tray: Option<TrayIcon>,
    drawn: String,
    badge: u32,
    save_at: Option<Instant>,
    turn: u64,
    answering: Option<tauri::async_runtime::JoinHandle<()>>,
    asking: Option<Asking>,
    translating: HashMap<String, tauri::async_runtime::JoinHandle<()>>,
    clipboard: Option<arboard::Clipboard>,
    update: Option<tauri_plugin_updater::Update>,
    /// When someone last used the app.
    touched: u64,
    /// The notification that was clicked while the app was locked.
    waiting: Option<(String, u32)>,
    /// When the window stopped being the one in use.
    left_at: Option<Instant>,
    /// When the automatic backup is written.
    keep_at: Option<Instant>,
    /// Accounts whose passwords are to be erased.
    forget: Vec<String>,
    /// What to run in the interface once it shows the new state.
    then: Option<&'static str>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn field<'a>(fields: &'a Fields, name: &str) -> &'a str {
    fields.get(name).map_or("", |s| s.trim())
}

impl Actor {
    pub fn open(app: AppHandle, outbox: Outbox, folder: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        let saved = store::load(&folder);
        let texts = Texts::pick(saved.settings.language, &sys_locale::get_locale().unwrap_or_default());
        let mut bounds = saved.bounds.unwrap_or(Bounds { width: 1320.0, height: 840.0, maximized: false });
        // On a small screen the window opens as large as fits, taskbar included.
        if let Ok(Some(screen)) = app.primary_monitor() {
            let free = screen.work_area().size.to_logical::<f64>(screen.scale_factor());
            bounds.width = bounds.width.min(free.width).max(SMALLEST.0);
            bounds.height = bounds.height.min(free.height).max(SMALLEST.1);
        }
        let mut builder = WindowBuilder::new(&app, "main")
            .title("Multabs")
            .inner_size(bounds.width, bounds.height)
            .min_inner_size(SMALLEST.0, SMALLEST.1)
            .maximized(bounds.maximized)
            .theme(theme(saved.settings.theme))
            .center();
        #[cfg(target_os = "macos")]
        {
            builder = builder.title_bar_style(tauri::TitleBarStyle::Overlay).hidden_title(true);
        }
        #[cfg(not(target_os = "macos"))]
        {
            builder = builder.decorations(false);
        }
        let window = builder.build()?;
        let interface = interface(&window, &outbox)?;
        let found = extensions::open(&folder);
        let sessions = Sessions::open(&folder);
        let kept = sessions.read_private(CHATS).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let key_saved = saved.settings.provider.needs_key() && vault::read(&assistant::key_name(saved.settings.provider)).is_some();
        let state = State {
            workspace: saved.workspace.with_browser(texts.browser),
            settings: saved.settings,
            library: saved.library,
            alerts: Alerts::default(),
            status: Default::default(),
            stopped: Default::default(),
            screen: Screen::Panes,
            chat: Chat { kept, ..Default::default() },
            texts,
            width: bounds.width,
            height: bounds.height,
            mini: None,
            notice: None,
            update: None,
            fullscreen: None,
            autostart: app.autolaunch().is_enabled().unwrap_or(false),
            key_saved,
            locked: saved.code.is_some(),
            code: saved.code,
            refused: None,
            forgot: false,
            now: now(),
            offset: offset(),
            typing: None,
            find: None,
            translations: HashMap::new(),
            icons: pictures::icons(&folder),
            picture: now(),
            extensions: found.list,
            adding: false,
            chosen: Vec::new(),
            browsers: Vec::new(),
            places: Vec::new(),
            left: Vec::new(),
            keeping: saved.keep_in.map(|folder| Keeping { folder, lost: false }),
            talk: false,
        };
        let _ = std::fs::remove_file(folder.join(CAPTURE));
        let tray = desktop::tray(&app, outbox.clone(), &state).ok();
        let blocker = Blocker::default();
        if blocker.configure(&state.settings) {
            blocker.start(&folder, &app, &outbox);
        }
        let mut views = Views::new(app.clone(), window.clone(), outbox.clone(), blocker.clone(), folder.clone());
        (views.updated, views.removed) = (found.updated, found.removed);
        let mut actor = Self {
            app, window, interface, outbox, folder, state, models: Vec::new(), views, blocker, sessions, tray, drawn: String::new(), badge: 0,
            save_at: None, turn: 0, answering: None, asking: None, translating: HashMap::new(), clipboard: None, update: None,
            touched: now(), waiting: None, left_at: None, keep_at: None, forget: saved.forget, then: None,
        };
        if actor.state.workspace.accounts.len() == 1 && actor.state.workspace.tabs.is_empty() {
            actor.state.screen = Screen::Welcome(Step1::Sites);
            actor.state.browsers = browsers::find();
            actor.look_for_places();
        }
        actor.take_keys();
        actor.measure();
        actor.list_models();
        Ok(actor)
    }

    pub fn run(mut self, inbox: Receiver<Message>) {
        let (mut sessions_at, mut sleep_at) = (Instant::now() + SAVE_SESSIONS_EVERY, Instant::now() + SLEEP_CHECK);
        let mut look_at = Instant::now() + FIRST_LOOK;
        loop {
            let next = self.save_at.into_iter().chain(self.lock_at()).chain(self.keep_at).chain([sessions_at, sleep_at, look_at]).min().unwrap_or(sessions_at);
            let first = match inbox.recv_timeout(next.saturating_duration_since(Instant::now())) {
                Ok(message) => Some(message),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // Draw once for everything that arrived together.
            let mut changed = false;
            for message in first.into_iter().chain(std::iter::from_fn(|| inbox.try_recv().ok())) {
                changed = true;
                self.receive(message);
            }
            (self.state.now, self.state.offset) = (now(), offset());
            if self.lock_at().is_some_and(|at| at <= Instant::now()) {
                // A film is watched without touching anything.
                if self.state.fullscreen.is_some() || self.state.mini.is_some() {
                    self.touched = now();
                } else {
                    self.lock();
                    changed = true;
                }
            }
            let time = Instant::now();
            if self.save_at.is_some_and(|at| at <= time) {
                self.save();
            }
            if self.keep_at.is_some_and(|at| at <= time) {
                self.keep_backup();
                changed = true;
            }
            if sessions_at <= time {
                self.views.save_sessions(&mut self.sessions);
                sessions_at = Instant::now() + SAVE_SESSIONS_EVERY;
            }
            if sleep_at <= time {
                self.views.sleep(self.state.settings.sleep_after, &mut self.sessions);
                // The quiet hours may have started or ended.
                changed = true;
                sleep_at = Instant::now() + SLEEP_CHECK;
            }
            if look_at <= time {
                if self.state.settings.look_for_updates && self.state.update.is_none() {
                    updates::look(self.app.clone(), self.outbox.clone(), false);
                }
                self.refresh_extensions();
                look_at = Instant::now() + LOOK_EVERY;
            }
            if changed {
                self.views.sync(&mut self.state, &mut self.sessions);
                if !self.forget.is_empty() {
                    self.views.forget_passwords(&mut self.forget);
                }
                self.draw();
                if let Some(script) = self.then.take() {
                    let _ = self.interface.eval(script);
                }
            }
        }
    }

    fn receive(&mut self, message: Message) {
        match message {
            Message::Command(command) => {
                self.touched = now();
                // Behind the lock, only what is on the lock screen does something.
                let open = matches!(command, Command::Ready | Command::Touch | Command::Window { .. } | Command::Unlock { .. } | Command::Forgot { .. } | Command::EraseAll);
                if open || !self.state.locked {
                    self.obey(command);
                }
            }
            Message::Site { tab, message } => {
                if !self.state.locked || !matches!(message, SiteMessage::Focus | SiteMessage::Fullscreen { .. } | SiteMessage::Key { .. }) {
                    self.hear(&tab, message);
                }
            }
            Message::Title { tab, title } => {
                if let Some(tab) = self.state.workspace.tab_mut(&tab) {
                    let page = self.state.library.history.iter_mut().find(|p| p.url == tab.url && p.account_id == tab.account_id);
                    if let Some(page) = page {
                        page.title = address::bare_title(&title).to_owned();
                    }
                    tab.title = title;
                    self.save_soon();
                }
            }
            Message::Loading { tab, loading, url } => {
                if let Some(status) = self.state.status.get_mut(&tab) {
                    status.loading = loading;
                }
                // The engine may go back to the normal size with a new page.
                self.views.forget_zoom(&tab);
                if loading {
                    self.views.hide_ads(&tab, &url);
                    self.forget_translation(&tab);
                    self.state.find.take_if(|f| f.tab == tab);
                } else {
                    self.arrived(&tab, &url);
                }
            }
            Message::OpenedBy { tab, url } => {
                if let Some(account) = self.state.workspace.tab(&tab).map(|t| t.account_id.clone()) {
                    self.new_tab(&account, &url);
                }
            }
            Message::AssistantKey(name) => {
                self.touched = now();
                if name != "touch" && !self.state.locked {
                    self.pressed(&name, None);
                }
            }
            Message::OpenInBrowser(url) => self.new_tab(BROWSER, &url),
            Message::Download { url, path } => {
                self.state.library.start_download(url, path);
                self.save_soon();
            }
            Message::Downloaded { url, success } => {
                self.state.library.finish_download(&url, success);
                self.save_soon();
            }
            Message::Icon { account, icon } => {
                if let Some(account) = self.state.workspace.account_mut(&account) {
                    account.icon = Some(icon);
                    self.save_soon();
                }
            }
            Message::AlertClicked { tab, page_id, reply: true } if !self.state.locked => self.reply(&tab, page_id),
            Message::AlertClicked { tab, page_id, .. } => {
                self.raise();
                if self.state.locked {
                    self.waiting = Some((tab, page_id));
                } else {
                    self.open_alert(&tab, page_id);
                }
            }
            Message::Summon => {
                // On Linux, taking the keys takes the keyboard from the window just before they arrive here.
                let just_left = cfg!(target_os = "linux") && self.left_at.is_some_and(|at| at.elapsed() < Duration::from_millis(400));
                if !platform::in_front(&self.window) && !just_left {
                    self.raise();
                    self.focus_front();
                } else if self.tray.is_some() {
                    let _ = self.window.hide();
                } else {
                    let _ = self.window.minimize();
                }
            }
            Message::Focused(on) => self.left_at = (!on).then(Instant::now),
            Message::Places(places, left) => (self.state.places, self.state.left) = (places, left),
            Message::KeepIn(folder) => {
                self.state.keeping = Some(Keeping { folder, lost: false });
                self.keep_backup();
                self.save_soon();
            }
            Message::ImportFrom(path) => {
                let text = std::fs::read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                let found = if text.trim_start().starts_with('{') { bookmarks::from_browser(&text) } else { bookmarks::from_page(&text) };
                self.import(found);
            }
            #[cfg(not(windows))]
            Message::FiltersReady => self.views.filters += 1,
            Message::Captured(picture) => {
                let kept = picture.is_some_and(|bytes| store::write(&self.folder.join(CAPTURE), &bytes).is_ok());
                if kept {
                    self.state.picture = now().max(self.state.picture + 1);
                    self.show(Screen::Capture);
                } else {
                    self.state.notice = Some(self.state.texts.capture_failed.to_owned());
                }
            }
            Message::CaptureTo(path) => {
                let saved = std::fs::copy(self.folder.join(CAPTURE), path).is_ok();
                let t = self.state.texts;
                self.state.notice = Some(if saved { t.capture_saved } else { t.capture_failed }.to_owned());
            }
            Message::Talk(tab) => {
                if let Some(view) = self.views.get(&tab).filter(|_| self.state.talk && self.state.mini.as_ref() == Some(&tab)) {
                    let _ = view.set_focus();
                    let _ = view.eval(TALK);
                }
            }
            Message::Menu(id) => self.chosen(&id),
            Message::Answer { turn, part } => {
                if let (true, Some(part)) = (turn == self.turn, part.lock().ok().and_then(|mut p| p.take())) {
                    self.heard(part);
                }
            }
            Message::PageText { turn, pane, text } => {
                let Some(asking) = self.asking.as_mut().filter(|a| a.turn == turn) else { return };
                if let Some((_, _, place)) = asking.pages.get_mut(pane) {
                    *place = Some(text);
                }
                if asking.pages.iter().all(|(_, _, text)| text.is_some()) {
                    self.pages_read();
                }
            }
            Message::Inserted { what, text, good } => {
                let what = if good {
                    what
                } else if !self.clipboard().is_some_and(|c| c.set_text(text).is_ok()) {
                    return;
                } else if let Done::Inserted(line) = what {
                    // No field to write in: the text is at least ready to paste.
                    Done::Copied(line)
                } else {
                    Done::CopiedForChat
                };
                self.done(what);
            }
            Message::DoneSeen => self.state.chat.done = None,
            Message::PageTexts { tab, turn, texts } => {
                let Some(progress) = self.state.translations.get_mut(&tab).filter(|p| p.turn == turn) else { return };
                progress.total = texts.len();
                progress.failed = texts.is_empty();
                if !texts.is_empty() {
                    let (provider, model) = (self.state.settings.provider, self.state.settings.model.clone());
                    let language = if self.state.texts.code == "fr" { "French" } else { "English" };
                    self.translating.insert(tab.clone(), translate::start(tab, turn, &texts, provider, model, language, self.outbox.clone()));
                }
            }
            Message::Translated { tab, turn, lines, texts, failed } => {
                let Some(progress) = self.state.translations.get_mut(&tab).filter(|p| p.turn == turn) else { return };
                if failed {
                    // Asking again and again would not help, and may cost money.
                    progress.failed = true;
                    if let Some(work) = self.translating.remove(&tab) {
                        work.abort();
                    }
                } else {
                    progress.done += lines;
                }
                let texts = serde_json::to_string(&texts).expect("texts are plain data");
                self.run_in(&tab, &format!("window.__multabsTranslation?.put({texts})"));
            }
            Message::Searched { tab, found } => {
                if let Some(find) = self.state.find.as_mut().filter(|f| f.tab == tab) {
                    find.missing = !found && !find.text.is_empty();
                }
            }
            Message::PageIcon { host, bytes } => {
                if pictures::keep_icon(&self.folder, &host, &bytes) {
                    self.state.icons.insert(host);
                }
            }
            Message::Backdrop(path) => {
                if pictures::keep_backdrop(&self.folder, &path) {
                    self.state.picture = now();
                    self.change(Change::Backdrop(Backdrop::Own));
                } else {
                    self.state.notice = Some(self.state.texts.backdrop_failed.to_owned());
                }
            }
            Message::ExtensionAdded(extension) => {
                self.state.adding = false;
                let t = self.state.texts;
                self.state.notice = Some(match extension {
                    Some(extension) => {
                        self.views.add_extension(&extension);
                        let said = fill(t.extension_added, "name", &extension.name);
                        self.state.extensions.retain(|e| e.id != extension.id);
                        self.state.extensions.push(extension);
                        said
                    }
                    None => t.extension_failed.to_owned(),
                });
            }
            Message::Models(models) => self.models = models,
            Message::UpdateFound(update) => {
                self.state.update = Some(NewVersion { version: update.version.clone(), step: Step::Found });
                self.update = Some(*update);
            }
            Message::UpdateNone { asked, reached } => {
                if asked {
                    let t = self.state.texts;
                    self.state.notice = Some(if reached { t.update_none } else { t.update_unreachable }.to_owned());
                }
            }
            Message::UpdateProgress(percent) => self.update_step(Step::Downloading(percent)),
            Message::UpdateReady(file) => self.install(&file),
            Message::UpdateFailed => self.update_step(Step::Failed),
            Message::MiniClosed => (self.state.mini, self.state.talk) = (None, false),
            Message::PopupDone(label) => {
                if let Some(popup) = self.app.get_webview_window(&label) {
                    let _ = popup.destroy();
                }
            }
            Message::Crashed { view, age, engine, why } => self.crashed(&view, age, engine, &why),
            Message::BackupTo(path) => {
                let backup = Backup::of(&self.state.workspace, &self.state.library, &self.state.settings);
                let saved = std::fs::write(path, backup.to_text()).is_ok();
                self.state.notice = Some(if saved { self.state.texts.backup_saved } else { self.state.texts.backup_failed }.to_owned());
            }
            Message::BackupFrom(path) => {
                let read = std::fs::read_to_string(path).ok().and_then(|text| Backup::read(&text));
                let added = read.map(|b| b.restore(&mut self.state.workspace, &mut self.state.library, &mut self.state.settings));
                // The picture itself is not in the file.
                if self.state.settings.backdrop == Backdrop::Own && !self.folder.join("backdrop").exists() {
                    self.state.settings.backdrop = Backdrop::None;
                }
                self.apply();
                self.take_keys();
                let t = self.state.texts;
                self.state.notice = Some(added.map_or_else(|| t.backup_failed.to_owned(), |n| fill(t.backup_restored, "n", n)));
            }
            Message::Resized => self.measure(),
            Message::Redraw => self.drawn.clear(),
            Message::Raise => self.raise(),
            Message::CloseWindow if self.state.settings.background && self.tray.is_some() => {
                self.save();
                self.views.save_sessions(&mut self.sessions);
                let _ = self.window.hide();
            }
            Message::CloseWindow | Message::Quit => self.leave(),
        }
    }

    fn crashed(&mut self, view: &str, age: u32, engine: bool, why: &str) {
        let line = format!("{} {view}: {}, {why}", now(), if engine { "the engine died" } else { "the page died" });
        note!("{line}");
        store::note_crash(&self.folder, &line);
        // A page that died no longer fills the screen.
        if self.state.fullscreen.take_if(|tab| engine || view.strip_prefix("tab-") == Some(tab)).is_some() {
            let _ = self.window.set_fullscreen(false);
        }
        if view != "interface" {
            self.views.crashed(view, age, engine, &mut self.state, &mut self.sessions);
        } else if engine {
            // A new web view goes above the others, so the pages are opened again over it.
            self.views.close_all(&mut self.state, &mut self.sessions);
            let _ = self.interface.close();
            if let Ok(new) = interface(&self.window, &self.outbox) {
                self.interface = new;
                self.measure();
            }
        } else {
            let _ = self.interface.reload();
        }
    }

    /// Writes everything, then ends the app. Never takes more than a few seconds.
    fn leave(&mut self) {
        let app = self.app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(4));
            app.exit(0);
        });
        let _ = self.window.hide();
        self.save();
        self.keep_backup();
        self.views.save_sessions(&mut self.sessions);
        self.app.exit(0);
    }

    fn obey(&mut self, command: Command) {
        match command {
            Command::Ready => self.drawn.clear(),
            Command::Key { name } => self.pressed(&name, None),
            Command::Window { action } => match action {
                WindowAction::Close => drop(self.outbox.send(Message::CloseWindow)),
                WindowAction::Minimise => drop(self.window.minimize()),
                WindowAction::Zoom => drop(if self.window.is_maximized().unwrap_or(false) { self.window.unmaximize() } else { self.window.maximize() }),
            },

            Command::OpenAccount { account } => match self.state.workspace.next_tab_of(&account) {
                Some(tab) => self.open_tab(&tab),
                None => {
                    if !self.state.workspace.lists(&account) {
                        let home = self.state.workspace.spaces.iter().find(|s| s.accounts.contains(&account)).map(|s| s.id.clone());
                        self.state.workspace.enter(home.as_deref());
                    }
                    let url = self.state.workspace.account(&account).map(|a| a.url.clone());
                    if let Some(url) = url {
                        self.new_tab(&account, &url);
                    }
                }
            },
            Command::AccountMenu { account, tab } => drop(desktop::account_menu(&self.app, &self.window, &self.state, &account, tab.as_deref())),
            Command::Catalogue { category } => self.show(Screen::Add { query: String::new(), category, picked: None }),
            Command::SearchSites { fields } => {
                if let Screen::Add { query, .. } = &mut self.state.screen {
                    *query = field(&fields, "query").to_owned();
                }
            }
            Command::Pick { picked } => {
                if let Screen::Add { picked: current, .. } = &mut self.state.screen {
                    *current = picked;
                }
            }
            Command::SaveAccount { account, picked, fields } => self.save_account(account, picked, &fields),
            Command::RemoveAccount { account } => {
                if let Some(gone) = self.state.workspace.account(&account).filter(|a| !a.is_browser()).cloned() {
                    self.state.workspace.remove_account(&account);
                    self.state.library.forget_account(&account);
                    self.state.alerts.forget_account(&account);
                    self.show(Screen::Panes);
                    self.views.sync(&mut self.state, &mut self.sessions);
                    self.sessions.forget(&self.app, &gone);
                }
            }

            Command::OpenGroup { group } => {
                self.state.workspace.open_group(&group, || Uuid::new_v4().simple().to_string());
                self.show(Screen::Panes);
            }
            Command::GroupMenu { group } => drop(desktop::group_menu(&self.app, &self.window, &self.state, &group)),
            Command::NewGroup => {
                // What is on screen now is the likeliest group.
                let ws = &self.state.workspace;
                let mut picked: Vec<String> = Vec::new();
                for tab in ws.panes.iter().flatten().filter_map(|id| ws.tab(id)) {
                    if ws.panes.len() > 1 && !picked.contains(&tab.account_id) {
                        picked.push(tab.account_id.clone());
                    }
                }
                self.show(Screen::Group { id: None, picked });
            }
            Command::PickForGroup { account } => {
                if let Screen::Group { picked, .. } = &mut self.state.screen {
                    match picked.iter().position(|id| *id == account) {
                        Some(at) => drop(picked.remove(at)),
                        None if picked.len() < GROUP_LIMIT => picked.push(account),
                        None => {}
                    }
                }
            }
            Command::SaveGroup { fields } => {
                let Screen::Group { id, picked } = self.state.screen.clone() else { return };
                let name: String = field(&fields, "name").chars().take(40).collect();
                if !picked.is_empty() && !name.is_empty() {
                    let id = id.unwrap_or_else(|| Uuid::new_v4().simple().to_string());
                    self.state.workspace.save_group(Group { id, name, accounts: picked });
                    self.show(Screen::Panes);
                }
            }

            Command::WelcomeAdd { site } => {
                let count = self.state.chosen.iter().filter(|c| c.site == site).count();
                if count < SITE_LIMIT && catalog::site(&site).is_some() {
                    let at = self.state.chosen.iter().rposition(|c| c.site == site).map_or(self.state.chosen.len(), |i| i + 1);
                    let name = ui::welcome_name(&self.state, &site, count);
                    self.state.chosen.insert(at, Chosen { site, name });
                }
            }
            Command::WelcomeLess { site } => {
                if let Some(at) = self.state.chosen.iter().rposition(|c| c.site == site) {
                    self.state.chosen.remove(at);
                }
            }
            Command::WelcomeNext { fields } => {
                for (index, chosen) in self.state.chosen.iter_mut().enumerate() {
                    if let Some(name) = fields.get(&format!("name{index}")).map(|n| n.trim()).filter(|n| !n.is_empty()) {
                        chosen.name = name.chars().take(60).collect();
                    }
                }
                match self.state.screen {
                    Screen::Welcome(Step1::Sites) if !self.state.chosen.is_empty() => self.state.screen = Screen::Welcome(Step1::Names),
                    Screen::Welcome(Step1::Names) => self.state.screen = Screen::Welcome(Step1::Extras),
                    Screen::Welcome(Step1::Extras) => self.welcome_done(),
                    _ => {}
                }
            }
            Command::WelcomeBack => {
                if let Screen::Welcome(step) = &mut self.state.screen {
                    *step = if *step == Step1::Extras { Step1::Names } else { Step1::Sites };
                }
            }
            Command::WelcomeSkip => self.show(Screen::Add { query: String::new(), category: None, picked: None }),
            Command::BringBack { index } => {
                if let Some(left) = self.state.left.get(index).cloned() {
                    // The same folder goes on being used, under the name of this computer.
                    self.state.keeping = self.state.places.iter().find(|p| left.path.starts_with(&p.path)).map(|p| Keeping { folder: p.path.clone(), lost: false });
                    self.receive(Message::BackupFrom(left.path));
                    self.keep_soon();
                    self.show(Screen::Panes);
                }
            }
            Command::ImportFrom { index } => {
                let found = self.state.browsers.get(index).map(browsers::Browser::bookmarks).unwrap_or_default();
                self.import(found);
            }
            Command::ImportFile => {
                let outbox = self.outbox.clone();
                self.app.dialog().file().set_parent(&self.window).add_filter("HTML", &["html", "htm"]).pick_file(move |path| {
                    if let Some(path) = path.and_then(|p| p.into_path().ok()) {
                        let _ = outbox.send(Message::ImportFrom(path));
                    }
                });
            }

            Command::Enter { space } => {
                self.state.workspace.enter(space.as_deref());
                self.show(Screen::Panes);
                self.focus_front();
            }
            Command::SpaceMenu { space } => drop(desktop::space_menu(&self.app, &self.window, &self.state, space.as_deref())),
            Command::NewSpace => self.show(Screen::Space { id: None, picked: Vec::new() }),
            Command::PickForSpace { account } => {
                if let Screen::Space { picked, .. } = &mut self.state.screen {
                    match picked.iter().position(|id| *id == account) {
                        Some(at) => drop(picked.remove(at)),
                        None => picked.push(account),
                    }
                }
            }
            Command::SaveSpace { fields } => {
                let Screen::Space { id, picked } = self.state.screen.clone() else { return };
                let name: String = field(&fields, "name").chars().take(30).collect();
                if !name.is_empty() {
                    let id = id.unwrap_or_else(|| Uuid::new_v4().simple().to_string());
                    self.state.workspace.save_space(Space { id: id.clone(), name, color: color(&fields), accounts: picked, view: View::default() });
                    self.state.workspace.enter(Some(&id));
                    self.show(Screen::Panes);
                }
            }

            Command::OpenTab { tab } => self.open_tab(&tab),
            Command::CloseTab { tab } => {
                self.state.workspace.close(&tab);
                self.forget_translation(&tab);
                self.focus_front();
                self.save_soon();
            }
            Command::Reopen => {
                if let Some(tab) = self.state.workspace.reopen() {
                    self.open_tab(&tab);
                }
            }
            Command::MoveTab { tab, index } => {
                self.state.workspace.move_tab(&tab, index);
                self.save_soon();
            }
            Command::NewTab { account } => {
                let url = self.state.workspace.account(&account).map(|a| a.url.clone()).unwrap_or_default();
                self.new_tab(&account, &url);
            }
            Command::Suggest { tab, fields } => {
                let text = field(&fields, "address").to_owned();
                self.state.typing = (!text.is_empty() && self.state.screen == Screen::Panes).then_some((tab, text));
            }
            Command::StopSuggesting => self.state.typing = None,
            Command::Open { tab, url } => {
                self.state.typing = None;
                self.go(&tab, &url);
            }
            Command::Find { fields } => {
                let Some(find) = &mut self.state.find else { return };
                field(&fields, "text").clone_into(&mut find.text);
                find.missing = false;
                self.find(false, true);
            }
            Command::FindNext { back } => self.find(back, false),
            Command::Zoom { tab, step } => {
                if let Some(host) = self.state.workspace.tab(&tab).filter(|t| !t.url.is_empty()).map(|t| address::host(&t.url)) {
                    self.state.library.set_zoom(&host, step);
                    self.save_soon();
                }
            }
            Command::Translate { tab } => self.translate(&tab),
            Command::Capture { whole } => {
                let view = self.state.workspace.focused_tab().and_then(|t| self.views.get(&t.id)).filter(|_| self.state.screen == Screen::Panes);
                if let Some(view) = view {
                    let outbox = self.outbox.clone();
                    platform::capture(view, whole, move |picture| drop(outbox.send(Message::Captured(picture))));
                }
            }
            Command::CopyCapture => {
                if self.copy_capture() {
                    self.done(Done::PictureCopied);
                }
            }
            Command::SaveCapture => {
                let outbox = self.outbox.clone();
                let name = chrono::Local::now().format("Multabs %Y-%m-%d %H.%M.%S.png").to_string();
                self.app.dialog().file().set_parent(&self.window).set_file_name(name).add_filter("PNG", &["png"]).save_file(move |path| {
                    if let Some(path) = path.and_then(|p| p.into_path().ok()) {
                        let _ = outbox.send(Message::CaptureTo(path));
                    }
                });
            }
            Command::AskCapture => {
                let Ok(bytes) = std::fs::read(self.folder.join(CAPTURE)) else { return };
                self.state.settings.assistant_open = true;
                let site = self.state.settings.provider.site().is_some();
                if !site {
                    self.state.chat.picture = Some(STANDARD.encode(bytes).into());
                    self.state.chat.listing = false;
                } else if self.copy_capture() {
                    // Their websites take a pasted picture, and the user sees what is sent.
                    self.done(Done::PictureCopied);
                }
                self.show(Screen::Panes);
            }
            Command::DropPicture => self.state.chat.picture = None,
            Command::Go { tab, fields } => {
                self.state.typing = None;
                if let Some(url) = address::resolve(field(&fields, "address"), self.state.settings.engine) {
                    self.go(&tab, url.as_str());
                }
            }
            Command::Visit { account, url } => {
                // From the start page the page opens in place; from anywhere else, in a tab of its own.
                let here = self.state.workspace.focused_tab().filter(|t| t.url.is_empty() && t.account_id == account).map(|t| t.id.clone());
                match here {
                    Some(tab) if self.state.screen == Screen::Panes => self.go(&tab, &url),
                    _ if address::is_web(&url) => self.new_tab(&account, &url),
                    _ => {}
                }
            }
            Command::Back { tab } => self.run_in(&tab, "history.back()"),
            Command::Forward { tab } => self.run_in(&tab, "history.forward()"),
            Command::Reload { tab } => {
                if self.state.stopped.remove(&tab) {
                    return;
                }
                if let Some(view) = self.views.get(&tab) {
                    let _ = view.reload();
                }
            }
            Command::Favourite { tab } => {
                if let Some(page) = self.page_of(&tab) {
                    self.state.library.toggle_favourite(page);
                    self.save_soon();
                }
            }
            Command::Mini { tab } => {
                let there = self.state.mini.as_ref() == Some(&tab);
                (self.state.mini, self.state.talk) = ((!there).then_some(tab), false);
            }
            Command::Shield { tab } => {
                let Some(host) = self.state.workspace.tab(&tab).map(|t| address::host(&t.url)) else { return };
                let allowed = &mut self.state.settings.ads_allowed;
                match allowed.iter().position(|h| *h == host) {
                    Some(at) => drop(allowed.remove(at)),
                    None => allowed.push(host),
                }
                self.blocker.configure(&self.state.settings);
                self.save_soon();
                // Before the page loads again.
                self.views.block(&self.state);
                self.obey(Command::Reload { tab });
            }

            Command::FocusPane { pane } => {
                if pane < self.state.workspace.panes.len() {
                    self.state.workspace.focused = pane;
                    self.save_soon();
                }
            }
            Command::Panes { count } => {
                self.state.workspace.set_panes(count);
                self.show(Screen::Panes);
            }
            Command::Ratio { ratio } => {
                self.state.workspace.ratio = multabs_core::geometry::clamp_ratio(ratio);
                self.save_soon();
            }

            Command::Show { screen } => self.show(match screen {
                Page::Panes => Screen::Panes,
                Page::Favourites => Screen::Library(Shelf::Favourites, String::new()),
                Page::History => Screen::Library(Shelf::History, String::new()),
                Page::Downloads => Screen::Library(Shelf::Downloads, String::new()),
                Page::Alerts => Screen::Alerts,
                Page::Settings => Screen::Settings(Section::General),
                Page::GoTo => Screen::GoTo(String::new()),
            }),
            Command::GoTo { fields } => {
                if let Screen::GoTo(query) = &mut self.state.screen {
                    *query = field(&fields, "query").to_owned();
                }
            }
            Command::OpenFirst { fields } => {
                let first = ui::results(&self.state, field(&fields, "query")).into_iter().next();
                if let Some(result) = first {
                    self.obey(result.command);
                }
            }
            Command::SearchLibrary { fields } => {
                if let Screen::Library(_, query) = &mut self.state.screen {
                    *query = field(&fields, "query").to_owned();
                }
            }
            Command::ForgetVisit { account, url } => {
                self.state.library.forget_visit(&url, &account);
                self.save_soon();
            }
            Command::ClearHistory => {
                self.clear_history();
                self.save_soon();
            }
            Command::ShowDownload { path } => {
                // Only files this app downloaded.
                if self.state.library.downloads.iter().any(|d| d.path == path) {
                    let _ = opener::reveal(path);
                }
            }
            Command::Reply { index } => {
                if let Some((tab, page_id)) = self.state.alerts.list.get(index).map(|a| (a.tab_id.clone(), a.page_id)) {
                    self.show(Screen::Panes);
                    self.reply(&tab, page_id);
                }
            }
            Command::OpenAlert { index } => {
                if let Some((tab, page_id)) = self.state.alerts.list.get(index).map(|a| (a.tab_id.clone(), a.page_id)) {
                    self.open_alert(&tab, page_id);
                }
            }

            Command::ToggleNames => {
                self.state.settings.sidebar_open = !self.state.settings.sidebar_open;
                self.save_soon();
            }
            Command::ToggleAssistant => {
                self.state.settings.assistant_open = !self.state.settings.assistant_open;
                if self.models.is_empty() {
                    self.list_models();
                }
                self.save_soon();
            }
            Command::ToggleQuiet => self.change(Change::DoNotDisturb(!self.state.settings.do_not_disturb)),
            Command::Set { change } => self.change(change),
            Command::Configure { section } => self.show(Screen::Settings(section)),
            Command::SetAccent { fields } => {
                self.state.settings.set_accent(field(&fields, "accent"));
                self.save_soon();
            }
            Command::SetQuietHours { fields } => {
                let settings = &mut self.state.settings;
                settings.quiet_from = minutes(field(&fields, "from")).unwrap_or(settings.quiet_from);
                settings.quiet_to = minutes(field(&fields, "to")).unwrap_or(settings.quiet_to);
                self.save_soon();
            }
            Command::ChooseBackdrop => {
                let outbox = self.outbox.clone();
                self.app.dialog().file().set_parent(&self.window).add_filter("Images", &["jpg", "jpeg", "png", "webp", "gif"]).pick_file(move |path| {
                    if let Some(path) = path.and_then(|p| p.into_path().ok()) {
                        let _ = outbox.send(Message::Backdrop(path));
                    }
                });
            }
            Command::AddExtension { fields } => {
                let t = self.state.texts;
                match extensions::id_in(field(&fields, "link")) {
                    Some(id) if extensions::AVAILABLE && !self.state.adding => {
                        (self.state.adding, self.state.notice) = (true, None);
                        let (folder, outbox) = (self.folder.clone(), self.outbox.clone());
                        tauri::async_runtime::spawn(async move {
                            let _ = outbox.send(Message::ExtensionAdded(extensions::download(folder, id, false).await));
                        });
                    }
                    Some(_) => {}
                    None => self.state.notice = Some(t.extension_failed.to_owned()),
                }
            }
            Command::RemoveExtension { id } => {
                if self.state.extensions.iter().any(|e| e.id == id) {
                    self.state.extensions.retain(|e| e.id != id);
                    self.views.remove_extension(&id);
                    extensions::remove(&self.folder, &id);
                    self.state.notice = Some(self.state.texts.extension_removed.to_owned());
                }
            }
            Command::OpenExtension { id } => {
                if let Some(extension) = self.state.extensions.iter().find(|e| e.id == id) {
                    self.views.open_extension(extension, &self.state, &self.sessions);
                }
            }

            Command::Touch => {}
            Command::Lock => self.lock(),
            Command::Unlock { fields } => self.unlock(field(&fields, "code")),
            Command::Forgot { asked } => self.state.forgot = asked && self.state.locked,
            Command::EraseAll => {
                if self.state.forgot && store::erase_later(&self.folder).is_ok() {
                    // Nothing is saved on the way out: it would be there again.
                    self.app.restart();
                }
            }
            Command::SetCode { fields } => {
                let t = self.state.texts;
                if !self.code_is_right(field(&fields, "current")) {
                    return;
                }
                self.state.notice = Some(match Code::new(field(&fields, "code")) {
                    Some(code) => {
                        self.state.code = Some(code);
                        self.save();
                        t.lock_saved
                    }
                    None => t.lock_new,
                }.to_owned());
            }
            Command::RemoveCode { fields } => {
                if self.code_is_right(field(&fields, "current")) {
                    self.state.code = None;
                    self.state.notice = Some(self.state.texts.lock_removed.to_owned());
                    self.save();
                }
            }

            Command::LookForUpdate => updates::look(self.app.clone(), self.outbox.clone(), true),
            Command::Update => {
                let busy = matches!(self.state.update, Some(NewVersion { step: Step::Downloading(_), .. }));
                if let Some(update) = self.update.clone().filter(|_| !busy) {
                    self.update_step(Step::Downloading(0));
                    updates::download(update, self.outbox.clone());
                }
            }
            Command::SetShortcut { fields } => {
                let t = self.state.texts;
                let keys = field(&fields, "keys").to_owned();
                if !keys.is_empty() && !is_shortcut(&keys) {
                    self.state.notice = Some(t.shortcut_odd.to_owned());
                    return;
                }
                let before = std::mem::replace(&mut self.state.settings.shortcut, keys);
                self.state.notice = None;
                if !self.take_keys() {
                    self.state.settings.shortcut = before;
                    self.take_keys();
                    self.state.notice = Some(t.shortcut_taken.to_owned());
                }
                self.save_soon();
            }
            Command::ForgetPasswords => {
                self.forget = self.state.workspace.accounts.iter().map(|a| a.id.clone()).collect();
                self.views.forget_passwords(&mut self.forget);
                self.state.notice = Some(self.state.texts.passwords_forgotten.to_owned());
                self.save_soon();
            }
            Command::KeepBackup { index } => match index.and_then(|i| self.state.places.get(i)) {
                Some(place) => self.receive(Message::KeepIn(place.path.clone())),
                None => {
                    let outbox = self.outbox.clone();
                    self.app.dialog().file().set_parent(&self.window).pick_folder(move |path| {
                        if let Some(path) = path.and_then(|p| p.into_path().ok()) {
                            let _ = outbox.send(Message::KeepIn(path));
                        }
                    });
                }
            },
            Command::StopBackup => {
                self.state.keeping = None;
                self.save_soon();
            }
            Command::SaveBackup => {
                let outbox = self.outbox.clone();
                self.app.dialog().file().set_parent(&self.window).set_file_name("multabs-backup.json").add_filter("Multabs", &["json"]).save_file(move |path| {
                    if let Some(path) = path.and_then(|p| p.into_path().ok()) {
                        let _ = outbox.send(Message::BackupTo(path));
                    }
                });
            }
            Command::OpenBackup => {
                let outbox = self.outbox.clone();
                self.app.dialog().file().set_parent(&self.window).add_filter("Multabs", &["json"]).pick_file(move |path| {
                    if let Some(path) = path.and_then(|p| p.into_path().ok()) {
                        let _ = outbox.send(Message::BackupFrom(path));
                    }
                });
            }
            Command::SaveKey { fields } => {
                self.state.settings.model = field(&fields, "model").to_owned();
                let key = field(&fields, "key");
                if !key.is_empty() {
                    self.state.key_saved = vault::store(&assistant::key_name(self.state.settings.provider), key);
                }
                self.list_models();
                self.save_soon();
            }

            Command::Ask { fields } => {
                let include = self.state.chat.include;
                self.question(field(&fields, "question").to_owned(), include);
            }
            Command::AskFor { question } => {
                self.state.settings.assistant_open = true;
                self.show(Screen::Panes);
                if self.state.settings.provider.site().is_none() {
                    self.question(question, Include::Nothing);
                } else if let Some(url) = self.state.settings.provider.ask(&question) {
                    self.views.ask_site(url);
                } else if self.clipboard().is_some_and(|c| c.set_text(question).is_ok()) {
                    self.done(Done::CopiedForChat);
                }
            }
            Command::Quick { quick } => {
                let include = if self.state.chat.include == Include::AllPanes { Include::AllPanes } else { Include::Page };
                self.question(quick.question(self.state.texts).to_owned(), include);
            }
            Command::Include { include } => self.state.chat.include = include,
            Command::StopAnswer => self.stop_answer(),
            Command::Again => {
                let chat = &mut self.state.chat;
                if chat.answering || !matches!(chat.lines.last(), Some(Line::Answer { .. })) {
                    return;
                }
                chat.lines.pop();
                if let Some(Line::Question { text, page, picture }) = chat.lines.pop() {
                    self.turn += 1;
                    self.ask_with(text, page, picture);
                }
            }
            Command::CopyAnswer { line } => {
                if let Some(Line::Answer { text, .. }) = self.state.chat.lines.get(line).cloned()
                    && self.clipboard().is_some_and(|c| c.set_text(text).is_ok())
                {
                    self.done(Done::Copied(line));
                }
            }
            Command::InsertAnswer { line } => {
                let Some(Line::Answer { text, .. }) = self.state.chat.lines.get(line).cloned() else { return };
                let view = self.state.workspace.focused_tab().and_then(|t| self.views.get(&t.id)).cloned();
                self.insert(view, assistant::plain(&text), Done::Inserted(line));
            }
            Command::SetModel { fields } => {
                field(&fields, "model").clone_into(&mut self.state.settings.model);
                self.save_soon();
            }
            Command::NewChat => {
                self.stop_answer();
                self.state.chat.lines.clear();
                self.state.chat.listing = false;
            }
            Command::ToggleChats => self.state.chat.listing = !self.state.chat.listing,
            Command::OpenChat { id } => {
                self.stop_answer();
                let chat = &mut self.state.chat;
                if let Some(kept) = chat.kept.iter().find(|k| k.id == id) {
                    (chat.id, chat.lines, chat.listing) = (id, kept.lines.clone(), false);
                }
            }
            Command::ForgetChat { id } => {
                let chat = &mut self.state.chat;
                chat.kept.retain(|k| k.id != id);
                if chat.id == id {
                    self.stop_answer();
                    self.state.chat.lines.clear();
                }
                self.keep_chats();
            }
        }
    }

    fn hear(&mut self, tab: &str, message: SiteMessage) {
        let Some(account) = self.state.workspace.tab(tab).and_then(|t| self.state.workspace.account(&t.account_id)).cloned() else { return };
        match message {
            SiteMessage::Notify(request) => {
                let in_front = platform::in_front(&self.window);
                let silent = self.state.silent();
                let label = if account.is_browser() { account.name.clone() } else { format!("{}, {}", self.state.site_name(&account), account.name) };
                let hidden = self.state.locked.then_some(self.state.texts.new_message);
                if let Some(alert) = self.state.alerts.add(request, &account, tab, now(), silent) {
                    desktop::notify(&self.app, alert, hidden, self.state.texts.reply, &label, self.outbox.clone());
                    if !in_front {
                        let _ = self.window.request_user_attention(Some(UserAttentionType::Informational));
                    }
                }
            }
            SiteMessage::Place { url, back, forward } => {
                if let Some(status) = self.state.status.get_mut(tab) {
                    (status.back, status.forward) = (back, forward);
                }
                // A page cannot pretend to be another site: only its own address is accepted.
                let real = self.views.get(tab).and_then(|v| v.url().ok());
                let same = real.is_some_and(|r| url::Url::parse(&url).is_ok_and(|u| u.origin() == r.origin()));
                if same {
                    self.arrived(tab, &url);
                }
            }
            SiteMessage::Icon { url } => {
                if !address::is_web(&url) {
                    return;
                }
                let outbox = self.outbox.clone();
                if account.is_browser() {
                    let host = self.views.get(tab).and_then(|v| v.url().ok()).map(|u| address::host(u.as_str())).unwrap_or_default();
                    if self.state.settings.keep_history && pictures::wants_icon(&self.folder, &host) {
                        fetch(url, move |_, bytes| Message::PageIcon { host, bytes }, outbox);
                    }
                } else if account.site_id.is_none() {
                    fetch(url, move |kind, bytes| Message::Icon { account: account.id, icon: format!("data:{kind};base64,{}", STANDARD.encode(bytes)) }, outbox);
                }
            }
            SiteMessage::Touch => self.touched = now(),
            SiteMessage::Focus => {
                if let Some(pane) = self.state.workspace.pane_of(tab) {
                    self.state.workspace.focused = pane;
                }
            }
            SiteMessage::Fullscreen { on } => {
                if self.state.mini.as_deref() == Some(tab) || on == self.state.fullscreen.is_some() || on && self.state.workspace.pane_of(tab).is_none() {
                    return;
                }
                self.state.fullscreen = on.then(|| tab.to_owned());
                let _ = self.window.set_fullscreen(on);
            }
            SiteMessage::Key { name } => self.pressed(&name, Some(tab)),
        }
    }

    /// A tab is at a new address.
    fn arrived(&mut self, tab: &str, url: &str) {
        if !address::is_web(url) {
            return;
        }
        let Some(tab) = self.state.workspace.tab_mut(tab) else { return };
        let moved = tab.url != url;
        url.clone_into(&mut tab.url);
        if self.state.settings.keep_history {
            let title = address::bare_title(&tab.title).to_owned();
            let top = self.state.library.history.first().is_some_and(|p| p.url == url && p.account_id == tab.account_id);
            if !top {
                self.state.library.visit(Visit { url: url.into(), title, account_id: tab.account_id.clone(), at: now(), folder: String::new() });
            }
        }
        if moved {
            self.save_soon();
        }
    }

    fn pressed(&mut self, name: &str, from: Option<&str>) {
        let focused = self.state.workspace.focused_tab().map(|t| t.id.clone());
        match name {
            "escape" if self.state.typing.is_some() => self.state.typing = None,
            "escape" if self.state.find.is_some() => self.stop_finding(),
            "escape" => {
                self.show(Screen::Panes);
                self.focus_front();
            }
            "newTab" => self.new_tab(BROWSER, ""),
            "goTo" => self.show(Screen::GoTo(String::new())),
            "settings" => self.show(Screen::Settings(Section::General)),
            "history" => self.show(Screen::Library(Shelf::History, String::new())),
            "downloads" => self.show(Screen::Library(Shelf::Downloads, String::new())),
            "reopen" => self.obey(Command::Reopen),
            "lock" => self.lock(),
            "address" => {
                self.show(Screen::Panes);
                let _ = self.interface.set_focus();
                self.then = Some("document.querySelector('.pane.focused .address input, .pane:only-of-type .address input')?.focus()");
            }
            "find" => {
                if let Some(tab) = from.map(str::to_owned).or(focused).filter(|t| self.views.get(t).is_some()) {
                    self.show(Screen::Panes);
                    self.state.find = Some(Find { tab, ..Default::default() });
                    let _ = self.interface.set_focus();
                }
            }
            "capture" => self.obey(Command::Capture { whole: false }),
            "zoomIn" | "zoomOut" | "zoomReset" | "favourite" | "translate" => {
                if let Some(tab) = from.map(str::to_owned).or(focused) {
                    self.obey(match name {
                        "zoomIn" => Command::Zoom { tab, step: 1 },
                        "zoomOut" => Command::Zoom { tab, step: -1 },
                        "zoomReset" => Command::Zoom { tab, step: 0 },
                        "favourite" => Command::Favourite { tab },
                        _ => Command::Translate { tab },
                    });
                }
            }
            "mini" => {
                if let Some(tab) = from.map(str::to_owned).or(focused) {
                    self.obey(Command::Mini { tab });
                }
            }
            "assistant" => self.obey(Command::ToggleAssistant),
            "toggleNames" => self.obey(Command::ToggleNames),
            "closeTab" if self.state.screen != Screen::Panes => self.show(Screen::Panes),
            "closeTab" => {
                // A pinned tab is only closed from its menu.
                let tab = from.map(str::to_owned).or(focused).filter(|id| self.state.workspace.tab(id).is_some_and(|t| !t.pinned));
                if let Some(tab) = tab {
                    self.obey(Command::CloseTab { tab });
                }
            }
            "reload" => {
                if let Some(tab) = from.map(str::to_owned).or(focused) {
                    self.obey(Command::Reload { tab });
                }
            }
            "nextTab" | "previousTab" => {
                let tabs: Vec<&Tab> = self.state.workspace.strip().collect();
                if let Some(count) = Some(tabs.len()).filter(|n| *n > 0) {
                    let at = focused.and_then(|id| tabs.iter().position(|t| t.id == id)).unwrap_or(0);
                    let next = if name == "nextTab" { at + 1 } else { at + count - 1 } % count;
                    let id = tabs[next].id.clone();
                    self.open_tab(&id);
                }
            }
            _ => {
                let number = |prefix: &str| name.strip_prefix(prefix).and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=9).contains(n));
                if let Some(count) = number("panes") {
                    self.obey(Command::Panes { count });
                } else if let Some(id) = number("tab").and_then(|n| self.state.workspace.strip().nth(n - 1)).map(|t| t.id.clone()) {
                    self.open_tab(&id);
                } else if let Some(n) = number("space") {
                    let spaces = &self.state.workspace.spaces;
                    let space = if n == 1 { None } else { spaces.get(n - 2).map(|s| s.id.clone()) };
                    if n == 1 || space.is_some() {
                        self.obey(Command::Enter { space });
                    }
                }
            }
        }
    }

    fn chosen(&mut self, id: &str) {
        let mut parts = id.split(' ');
        let (action, account, tab) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default().to_owned(), parts.next().unwrap_or_default().to_owned());
        match action {
            "raise" => self.raise(),
            "quit" => self.leave(),
            "quiet-all" => self.obey(Command::ToggleQuiet),
            _ if self.state.locked => {}
            "pin" => {
                self.state.workspace.pin(&tab);
                self.save_soon();
            }
            "capture" | "capture-whole" => {
                // The menu can be that of a tab that is not in front.
                self.open_tab(&tab);
                self.views.sync(&mut self.state, &mut self.sessions);
                self.obey(Command::Capture { whole: action == "capture-whole" });
            }
            "reopen" => self.obey(Command::Reopen),
            "open-with" => {
                if let Some(url) = self.state.workspace.tab(&tab).map(|t| t.url.clone()).filter(|u| address::is_web(u)) {
                    self.new_tab(&account, &url);
                }
            }
            "enter" => self.obey(Command::Enter { space: (account != "-").then_some(account) }),
            "new-space" => self.obey(Command::NewSpace),
            "edit-space" => {
                if let Some(picked) = self.state.workspace.spaces.iter().find(|s| s.id == account).map(|s| s.accounts.clone()) {
                    self.show(Screen::Space { id: Some(account), picked });
                }
            }
            "remove-space" => {
                self.state.workspace.remove_space(&account);
                self.show(Screen::Panes);
            }
            "new-tab" => self.obey(Command::NewTab { account }),
            "edit" => self.show(Screen::Edit(account)),
            "remove" => self.show(Screen::Remove(account)),
            "close" => self.obey(Command::CloseTab { tab }),
            "mini" => self.obey(Command::Mini { tab }),
            "edit-group" => {
                if let Some(group) = self.state.workspace.groups.iter().find(|g| g.id == account) {
                    let picked = group.accounts.clone();
                    self.show(Screen::Group { id: Some(account), picked });
                }
            }
            "remove-group" => {
                self.state.workspace.groups.retain(|g| g.id != account);
                self.save_soon();
            }
            "mute" | "quiet" => {
                if let Some(account) = self.state.workspace.account_mut(&account) {
                    let switch = if action == "mute" { &mut account.muted } else { &mut account.quiet };
                    *switch = !*switch;
                    self.save_soon();
                }
            }
            _ => {}
        }
    }

    fn change(&mut self, change: Change) {
        let settings = &mut self.state.settings;
        match change {
            Change::Theme(value) => {
                settings.theme = value;
            }
            Change::Language(value) => {
                settings.language = value;
            }
            Change::Engine(value) => settings.engine = value,
            Change::Sleep(value) => settings.sleep_after = value,
            Change::Background(value) => settings.background = value,
            Change::KeepHistory(value) => {
                settings.keep_history = value;
                if !value {
                    self.clear_history();
                    self.state.chat.kept.clear();
                    self.keep_chats();
                }
            }
            Change::QuietHours(value) => settings.quiet_hours = value,
            Change::Tint(value) => settings.tint = value,
            Change::Backdrop(value) => settings.backdrop = value,
            Change::LockAfter(value) => settings.lock_after = value,
            Change::SavePasswords(value) => {
                settings.save_passwords = value;
                self.views.remember_passwords(value);
            }
            Change::DoNotDisturb(value) => settings.do_not_disturb = value,
            Change::BlockAds(value) => settings.block_ads = value,
            Change::LookForUpdates(value) => settings.look_for_updates = value,
            Change::Autostart(value) => {
                let launch = self.app.autolaunch();
                let _ = if value { launch.enable() } else { launch.disable() };
                self.state.autostart = launch.is_enabled().unwrap_or(false);
            }
            Change::Provider(value) => {
                settings.provider = value;
                settings.model.clear();
                self.stop_answer();
                self.list_models();
            }
        }
        self.apply();
    }

    /// Makes everything follow the settings.
    fn apply(&mut self) {
        let settings = &self.state.settings;
        let _ = self.window.set_theme(theme(settings.theme));
        self.state.texts = Texts::pick(settings.language, &sys_locale::get_locale().unwrap_or_default());
        self.state.key_saved = settings.provider.needs_key() && vault::read(&assistant::key_name(settings.provider)).is_some();
        if self.blocker.configure(settings) {
            self.blocker.start(&self.folder, &self.app, &self.outbox);
        }
        if let (Some(tray), Ok(menu)) = (&self.tray, desktop::tray_menu(&self.app, &self.state)) {
            let _ = tray.set_menu(Some(menu));
        }
        self.save_soon();
    }

    fn update_step(&mut self, step: Step) {
        if let Some(update) = &mut self.state.update {
            update.step = step;
        }
    }

    /// Everything is written first: on Windows the installer ends the app from inside this call.
    fn install(&mut self, file: &[u8]) {
        let Some(update) = &self.update else { return };
        // Better to refuse a bad file before closing anything.
        if let Err(error) = update.verify(file) {
            note!("update refused: {error}");
            return self.update_step(Step::Failed);
        }
        self.save();
        self.views.save_sessions(&mut self.sessions);
        match self.update.as_ref().map(|u| u.install(file)) {
            Some(Ok(())) => self.app.restart(),
            Some(Err(error)) => {
                note!("update not installed: {error}");
                self.update_step(Step::Failed);
            }
            None => {}
        }
    }

    fn list_models(&mut self) {
        self.models.clear();
        let (provider, outbox) = (self.state.settings.provider, self.outbox.clone());
        tauri::async_runtime::spawn(async move {
            let _ = outbox.send(Message::Models(assistant::models(provider).await));
        });
    }

    fn ask(&mut self, text: String, page: Option<String>) {
        let picture = self.state.chat.picture.take();
        self.ask_with(text, page, picture);
    }

    fn ask_with(&mut self, text: String, page: Option<String>, picture: Option<Arc<str>>) {
        self.state.chat.lines.push(Line::Question { text, page, picture });
        let question = Question { turn: self.turn, provider: self.state.settings.provider, model: self.state.settings.model.clone(), lines: self.state.chat.lines.clone() };
        self.state.chat.lines.push(Line::Answer { text: String::new(), problem: None });
        self.state.chat.answering = true;
        self.answering = Some(assistant::answer(question, self.outbox.clone()));
    }

    fn heard(&mut self, part: Part) {
        let Some(Line::Answer { text, problem }) = self.state.chat.lines.last_mut() else { return };
        match part {
            Part::Text(more) => text.push_str(&more),
            Part::End(end) => {
                // Nothing at all is not an answer either.
                *problem = end.or_else(|| text.trim().is_empty().then_some(Problem::Offline));
                self.state.chat.answering = false;
                self.keep_chat();
            }
        }
    }

    fn stop_answer(&mut self) {
        if let Some(task) = self.answering.take() {
            task.abort();
        }
        self.turn += 1;
        self.asking = None;
        self.state.chat.answering = false;
        if matches!(self.state.chat.lines.last(), Some(Line::Answer { text, .. }) if text.is_empty()) {
            self.state.chat.lines.truncate(self.state.chat.lines.len() - 2);
        }
    }

    fn save_account(&mut self, account: Option<String>, picked: Option<Picked>, fields: &Fields) {
        let color = color(fields);
        let name: String = field(fields, "name").chars().take(60).collect();
        if let Some(account) = account.and_then(|id| self.state.workspace.account_mut(&id)) {
            account.color = color;
            if !name.is_empty() {
                account.name = name;
            }
            return self.show(Screen::Panes);
        }
        let Some(picked) = picked else { return };
        let site = picked.site.as_deref().and_then(catalog::site);
        let Some(url) = site.map(|s| s.url.clone()).or_else(|| address::normalize(&picked.url).map(String::from)) else { return };
        let name = if name.is_empty() { ui::default_name(&self.state, &picked) } else { name };
        let id = Uuid::new_v4().to_string();
        self.state.workspace.accounts.push(Account {
            id: id.clone(), site_id: site.map(|s| s.id.clone()), url: url.clone(), name, color, icon: None, muted: false, quiet: false,
        });
        // A new account belongs where it was added.
        let here = self.state.workspace.space.clone();
        if let Some(space) = self.state.workspace.spaces.iter_mut().find(|s| Some(&s.id) == here.as_ref()) {
            space.accounts.push(id.clone());
        }
        self.new_tab(&id, &url);
    }

    fn new_tab(&mut self, account: &str, url: &str) {
        if self.state.workspace.account(account).is_some() {
            self.state.workspace.add_tab(Tab::new(Uuid::new_v4().simple().to_string(), account, url), true);
            self.show(Screen::Panes);
        }
    }

    fn go(&mut self, tab: &str, url: &str) {
        if !address::is_web(url) {
            return;
        }
        if let Some(entry) = self.state.workspace.tab_mut(tab) {
            url.clone_into(&mut entry.url);
        }
        self.state.stopped.remove(tab);
        if let (Some(view), Ok(url)) = (self.views.get(tab), url.parse()) {
            let _ = view.navigate(url);
        }
        self.save_soon();
    }

    fn open_tab(&mut self, tab: &str) {
        self.state.workspace.show(tab);
        self.show(Screen::Panes);
        if let Some(view) = self.views.get(tab) {
            let _ = view.set_focus();
        }
    }

    /// What had the keyboard may be gone or hidden, and the shortcuts with it.
    fn focus_front(&self) {
        let view = self.state.workspace.focused_tab().and_then(|t| self.views.get(&t.id));
        let _ = view.unwrap_or(&self.interface).set_focus();
    }

    fn open_alert(&mut self, tab: &str, page_id: u32) {
        if self.state.workspace.tab(tab).is_none() {
            return;
        }
        self.open_tab(tab);
        self.run_in(tab, &format!("window.__multabsClicked?.({page_id})"));
    }

    fn show(&mut self, screen: Screen) {
        if self.state.screen == Screen::Alerts && screen != Screen::Alerts {
            self.state.alerts.read_all();
        }
        // The page is hidden behind any other screen, and must not keep the keyboard.
        let typing = screen != Screen::Panes || self.state.workspace.focused_tab().is_some_and(|t| t.url.is_empty());
        self.state.notice = None;
        if self.state.screen == Screen::Capture && screen != Screen::Capture {
            let _ = std::fs::remove_file(self.folder.join(CAPTURE));
        }
        if matches!(screen, Screen::Settings(_)) {
            self.state.browsers = browsers::find();
            self.look_for_places();
            self.list_models();
        }
        self.state.screen = screen;
        (self.state.typing, self.state.find) = (None, None);
        if typing {
            let _ = self.interface.set_focus();
        }
        self.save_soon();
    }

    fn raise(&mut self) {
        let _ = self.window.show();
        let _ = self.window.unminimize();
        let _ = self.window.set_focus();
    }

    /// Asks the assistant, with the pages that go with the question.
    fn question(&mut self, question: String, include: Include) {
        // A picture alone is a question too.
        let question = if question.is_empty() && self.state.chat.picture.is_some() { self.state.texts.ask_picture.to_owned() } else { question };
        if question.is_empty() || self.state.chat.answering {
            return;
        }
        self.state.chat.listing = false;
        self.turn += 1;
        let ws = &self.state.workspace;
        let tabs: Vec<&Tab> = match include {
            Include::Nothing => Vec::new(),
            Include::Page => ws.focused_tab().into_iter().collect(),
            Include::AllPanes => ws.panes.iter().flatten().filter_map(|id| ws.tab(id)).collect(),
        };
        let script = assistant::read_script();
        let mut pages = Vec::new();
        for tab in tabs {
            let (outbox, turn, pane) = (self.outbox.clone(), self.turn, pages.len());
            let read = self.views.get(&tab.id).is_some_and(|view| {
                view.eval_with_callback(script.clone(), move |json| {
                    let _ = outbox.send(Message::PageText { turn, pane, text: serde_json::from_str(&json).unwrap_or_default() });
                }).is_ok()
            });
            if read {
                pages.push((address::bare_title(&tab.title).to_owned(), tab.url.clone(), None));
            }
        }
        let site = self.state.settings.provider.site().is_some();
        let alone = pages.is_empty();
        self.state.chat.answering = !site;
        self.asking = Some(Asking { turn: self.turn, question, site, pages });
        if alone {
            self.pages_read();
        }
    }

    /// Every page has given its text.
    fn pages_read(&mut self) {
        let Some(Asking { question, site, pages, .. }) = self.asking.take() else { return };
        let t = self.state.texts;
        let pages: Vec<String> = pages.into_iter().map(|(title, url, text)| {
            let text = text.unwrap_or_default();
            match text.strip_prefix(assistant::SELECTED) {
                Some(selected) => format!("{}\n{url}\n\n{selected}", fill(t.selection_in, "title", title)),
                None => format!("{title}\n{url}\n\n{text}"),
            }
        }).collect();
        let page = (!pages.is_empty()).then(|| pages.join("\n\n---\n\n"));
        if site {
            let text = page.map_or_else(|| question.clone(), |page| format!("{question}\n\n{page}"));
            self.insert(self.views.assistant().cloned(), text, Done::PutInChat);
        } else {
            self.ask(question, page);
        }
    }

    /// Puts a text in the field the user is writing in, or else in the clipboard.
    fn insert(&self, view: Option<Webview>, text: String, what: Done) {
        let outbox = self.outbox.clone();
        let script = format!("{}({})", INSERT.trim(), serde_json::to_string(&text).expect("text is plain data"));
        let failed = Message::Inserted { what, text: text.clone(), good: false };
        let asked = view.is_some_and(|view| {
            view.eval_with_callback(script, move |good| drop(outbox.send(Message::Inserted { what, text: text.clone(), good: good == "true" }))).is_ok()
        });
        if !asked {
            let _ = self.outbox.send(failed);
        }
    }

    fn done(&mut self, what: Done) {
        self.state.chat.done = Some(what);
        let outbox = self.outbox.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(4));
            let _ = outbox.send(Message::DoneSeen);
        });
    }

    /// Keeps the conversation, at the top of the list.
    fn keep_chat(&mut self) {
        let chat = &mut self.state.chat;
        if !self.state.settings.keep_history || chat.lines.is_empty() {
            return;
        }
        if chat.lines.len() <= 2 || !chat.kept.iter().any(|k| k.id == chat.id) {
            chat.id = chat.kept.iter().map(|k| k.id + 1).max().unwrap_or_default().max(now());
        }
        chat.kept.retain(|k| k.id != chat.id);
        chat.kept.insert(0, Kept { id: chat.id, lines: chat.lines.clone() });
        chat.kept.truncate(CHAT_LIMIT);
        self.keep_chats();
    }

    fn keep_chats(&self) {
        if let Ok(bytes) = serde_json::to_vec(&self.state.chat.kept) {
            self.sessions.write_private(CHATS, &bytes);
        }
    }

    /// Translates a page, or shows it again as it was.
    fn translate(&mut self, tab: &str) {
        if self.state.translations.get(tab).is_some_and(|p| !p.failed) {
            self.forget_translation(tab);
            return self.run_in(tab, "window.__multabsTranslation?.undo()");
        }
        let Some(url) = self.state.workspace.tab(tab).map(|t| t.url.clone()) else { return };
        if !can_answer(self.state.settings.provider, self.state.key_saved) {
            if let Some(page) = address::translated(&url, self.state.texts.code) {
                self.new_tab(BROWSER, page.as_str());
            }
            return;
        }
        self.turn += 1;
        let (outbox, turn, name) = (self.outbox.clone(), self.turn, tab.to_owned());
        let Some(view) = self.views.get(tab) else { return };
        let asked = view.eval_with_callback(translate::COLLECT, move |json| {
            let _ = outbox.send(Message::PageTexts { tab: name.clone(), turn, texts: serde_json::from_str(&json).unwrap_or_default() });
        });
        if asked.is_ok() {
            self.state.translations.insert(tab.to_owned(), Progress { turn, done: 0, total: 0, failed: false });
        }
    }

    fn forget_translation(&mut self, tab: &str) {
        self.state.translations.remove(tab);
        if let Some(work) = self.translating.remove(tab) {
            work.abort();
        }
    }

    /// Looks for the text in the page. `again` starts from the top.
    fn find(&self, back: bool, again: bool) {
        let Some(find) = &self.state.find else { return };
        let Some(view) = self.views.get(&find.tab) else { return };
        let text = serde_json::to_string(&find.text).expect("text is plain data");
        let script = format!("(() => {{ if ({again}) getSelection().removeAllRanges(); return !!{text} && window.find({text}, false, {back}, true) }})()");
        let (outbox, tab) = (self.outbox.clone(), find.tab.clone());
        let _ = view.eval_with_callback(script, move |found| drop(outbox.send(Message::Searched { tab: tab.clone(), found: found == "true" })));
    }

    fn stop_finding(&mut self) {
        if let Some(view) = self.state.find.take().and_then(|find| self.views.get(&find.tab)) {
            let _ = view.set_focus();
        }
    }

    /// Makes the accounts chosen in the welcome, and opens them.
    fn welcome_done(&mut self) {
        let chosen = std::mem::take(&mut self.state.chosen);
        // Two accounts of one site open side by side: that is what most people come for.
        let pair = chosen.windows(2).position(|w| w[0].site == w[1].site);
        let mut tabs = Vec::new();
        for Chosen { site, name } in chosen {
            let Some(site) = catalog::site(&site) else { continue };
            let used: Vec<&str> = self.state.workspace.accounts.iter().filter(|a| a.site_id.as_ref() == Some(&site.id)).map(|a| a.color.as_str()).collect();
            let color = catalog::COLORS.into_iter().find(|c| !used.contains(c)).unwrap_or(catalog::COLORS[0]).to_owned();
            let id = Uuid::new_v4().to_string();
            self.state.workspace.accounts.push(Account { id: id.clone(), site_id: Some(site.id.clone()), url: site.url.clone(), name, color, icon: None, muted: false, quiet: false });
            let tab = Tab::new(Uuid::new_v4().simple().to_string(), &id, &site.url);
            tabs.push(tab.id.clone());
            self.state.workspace.tabs.push(tab);
        }
        self.state.workspace.panes = match pair {
            Some(at) => vec![tabs.get(at).cloned(), tabs.get(at + 1).cloned()],
            None => vec![tabs.first().cloned()],
        };
        self.state.workspace.focused = 0;
        self.show(Screen::Panes);
    }

    fn import(&mut self, found: Vec<bookmarks::Bookmark>) {
        let t = self.state.texts;
        let count = self.state.library.import(found, BROWSER);
        self.state.notice = Some(if count > 0 { fill(t.imported, "n", count) } else { t.import_none.to_owned() });
        self.save_soon();
    }

    /// Some of these folders are on other disks, which can take a while to answer.
    fn look_for_places(&self) {
        let outbox = self.outbox.clone();
        std::thread::spawn(move || {
            let places = cloud::places();
            let left = cloud::left(&places);
            let _ = outbox.send(Message::Places(places, left));
        });
    }

    /// Asks the system for the keys of the settings, and gives the others back. False when another app has them.
    fn take_keys(&self) -> bool {
        let keys = self.app.global_shortcut();
        let _ = keys.unregister_all();
        let wanted = self.state.settings.shortcut.as_str();
        if wanted.is_empty() {
            return true;
        }
        let taken = keys.register(wanted);
        if let Err(error) = &taken {
            note!("{wanted} cannot be used: {error}");
        }
        taken.is_ok()
    }

    /// Opens the conversation of a notification in the mini window, which stays above the other apps.
    fn reply(&mut self, tab: &str, page_id: u32) {
        if self.state.workspace.tab(tab).is_none() {
            return;
        }
        self.run_in(tab, &format!("window.__multabsClicked?.({page_id})"));
        (self.state.mini, self.state.talk) = (Some(tab.to_owned()), true);
        // Once when the window is there, and once more for the sites that take their time.
        for wait in [900, 2200] {
            let (outbox, tab) = (self.outbox.clone(), tab.to_owned());
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(wait));
                let _ = outbox.send(Message::Talk(tab));
            });
        }
    }

    fn copy_capture(&mut self) -> bool {
        let Some(bytes) = std::fs::read(self.folder.join(CAPTURE)).ok() else { return false };
        let Ok(image) = tauri::image::Image::from_bytes(&bytes) else { return false };
        let (width, height) = (image.width() as usize, image.height() as usize);
        let data = arboard::ImageData { width, height, bytes: image.rgba().into() };
        self.clipboard().is_some_and(|c| c.set_image(data).is_ok())
    }

    fn keep_soon(&mut self) {
        if self.state.keeping.is_some() {
            self.keep_at.get_or_insert_with(|| Instant::now() + KEEP_AFTER);
        }
    }

    /// Writes the automatic backup. It is tried again later when its folder cannot be reached.
    fn keep_backup(&mut self) {
        self.keep_at = None;
        let Some(keeping) = &self.state.keeping else { return };
        let text = Backup::of(&self.state.workspace, &self.state.library, &self.state.settings).to_text();
        let kept = cloud::keep(&keeping.folder, &text);
        if let Some(keeping) = &mut self.state.keeping {
            keeping.lost = !kept;
        }
        if !kept {
            self.keep_at = Some(Instant::now() + KEEP_AFTER * 10);
        }
    }

    /// The history, and the icons that tell which sites were visited.
    fn clear_history(&mut self) {
        self.state.library.history.clear();
        let keep: Vec<&str> = self.state.library.favourites.iter().map(|p| p.url.as_str()).collect();
        pictures::forget_icons(&self.folder, &mut self.state.icons, &keep);
    }

    fn lock_at(&self) -> Option<Instant> {
        let after = u64::from(self.state.settings.lock_after) * 60;
        let on = self.state.code.is_some() && !self.state.locked && after > 0;
        // The clock keeps running while the computer sleeps, unlike an `Instant`.
        on.then(|| Instant::now() + Duration::from_secs((self.touched + after).saturating_sub(now())))
    }

    fn lock(&mut self) {
        if self.state.code.is_none() {
            return self.show(Screen::Settings(Section::Security));
        }
        if self.state.fullscreen.take().is_some() {
            let _ = self.window.set_fullscreen(false);
        }
        self.show(Screen::Panes);
        (self.state.locked, self.state.refused, self.state.forgot) = (true, None, false);
        self.views.cover(true);
        // What is typed must not go on reaching the page that was in front.
        let _ = self.interface.set_focus();
    }

    fn unlock(&mut self, typed: &str) {
        let t = self.state.texts;
        let Some(code) = &mut self.state.code else { return };
        match code.check(typed, now()) {
            Answer::Right => {
                (self.state.locked, self.state.refused) = (false, None);
                self.views.cover(false);
                self.focus_front();
                if let Some((tab, page_id)) = self.waiting.take() {
                    self.open_alert(&tab, page_id);
                }
            }
            Answer::Wrong => self.state.refused = Some(t.wrong_code),
            Answer::Wait => self.state.refused = Some(t.too_many),
        }
        // Before anything else, or closing the app would give new tries.
        self.save();
    }

    /// To change the code or turn the lock off.
    fn code_is_right(&mut self, typed: &str) -> bool {
        let t = self.state.texts;
        let refused = match self.state.code.as_mut().map(|code| code.check(typed, now())) {
            None | Some(Answer::Right) => return true,
            Some(Answer::Wrong) => t.wrong_code,
            Some(Answer::Wait) => t.too_many,
        };
        self.state.notice = Some(refused.to_owned());
        self.save();
        false
    }

    /// Downloads the new versions of the extensions, for the next start.
    fn refresh_extensions(&self) {
        let (list, folder) = (self.state.extensions.clone(), self.folder.clone());
        if list.is_empty() || !self.state.settings.look_for_updates {
            return;
        }
        tauri::async_runtime::spawn(async move {
            for extension in list {
                if extensions::outdated(&folder, &extension).await {
                    let new = extensions::download(folder.clone(), extension.id.clone(), true).await;
                    note!("{}: new version downloaded: {}", extension.name, new.is_some());
                }
            }
        });
    }

    /// Kept open: on Linux the text is gone as soon as the clipboard is closed.
    fn clipboard(&mut self) -> Option<&mut arboard::Clipboard> {
        if self.clipboard.is_none() {
            self.clipboard = arboard::Clipboard::new().ok();
        }
        self.clipboard.as_mut()
    }

    fn run_in(&self, tab: &str, script: &str) {
        if let Some(view) = self.views.get(tab) {
            let _ = view.eval(script);
        }
    }

    fn page_of(&self, tab: &str) -> Option<Visit> {
        let tab = self.state.workspace.tab(tab).filter(|t| !t.url.is_empty())?;
        let title = address::bare_title(&tab.title);
        let title = if title.is_empty() { address::host(&tab.url) } else { title.to_owned() };
        Some(Visit { url: tab.url.clone(), title, account_id: tab.account_id.clone(), at: now(), folder: String::new() })
    }

    fn measure(&mut self) {
        if let (Ok(size), Ok(scale)) = (self.window.inner_size(), self.window.scale_factor()) {
            let size = size.to_logical::<f64>(scale);
            if size.width > 0.0 && size.height > 0.0 {
                (self.state.width, self.state.height) = (size.width, size.height);
            }
            let _ = self.interface.set_bounds(tauri::Rect { position: LogicalPosition::new(0.0, 0.0).into(), size: LogicalSize::new(size.width, size.height).into() });
        }
        self.save_soon();
    }

    fn save_soon(&mut self) {
        self.save_at.get_or_insert_with(|| Instant::now() + SAVE_AFTER);
    }

    fn save(&mut self) {
        self.save_at = None;
        let maximized = self.window.is_maximized().unwrap_or(false);
        let mut bounds = Bounds { width: self.state.width, height: self.state.height, maximized };
        if maximized || self.state.fullscreen.is_some() {
            bounds = store::load(&self.folder).bounds.map_or(bounds, |b| Bounds { maximized, ..b });
        }
        let saved = Saved {
            workspace: self.state.workspace.clone(), settings: self.state.settings.clone(), library: self.state.library.clone(), bounds: Some(bounds),
            code: self.state.code.clone(),
            keep_in: self.state.keeping.as_ref().map(|k| k.folder.clone()),
            forget: self.forget.clone(),
        };
        let _ = store::save(&self.folder, &saved);
        self.keep_soon();
    }

    fn draw(&mut self) {
        let unread = ui::unread_total(&self.state.workspace.tabs);
        if unread != self.badge {
            self.badge = unread;
            desktop::badge(&self.window, unread);
        }
        let html = ui::page(&self.state, &self.models);
        if html == self.drawn {
            return;
        }
        let scheme = match self.state.settings.theme {
            Theme::System => "light dark",
            Theme::Light => "light",
            Theme::Dark => "dark",
        };
        let arguments = serde_json::json!([html, self.state.texts.code, scheme]);
        if self.interface.eval(format!("window.render?.(...{arguments})")).is_ok() {
            self.drawn = html;
        }
    }
}

/// The web view that draws everything around the pages.
fn interface(window: &Window, outbox: &Outbox) -> tauri::Result<Webview> {
    let builder = WebviewBuilder::new("interface", WebviewUrl::App("index.html".into())).initialization_script(include_str!("../web/shortcuts.js")).auto_resize();
    let webview = window.add_child(builder, LogicalPosition::new(0.0, 0.0), window.inner_size()?)?;
    let outbox = outbox.clone();
    platform::on_crash(&webview, move |engine, why| drop(outbox.send(Message::Crashed { view: "interface".into(), age: 0, engine, why })));
    Ok(webview)
}

fn theme(theme: Theme) -> Option<tauri::Theme> {
    match theme {
        Theme::System => None,
        Theme::Light => Some(tauri::Theme::Light),
        Theme::Dark => Some(tauri::Theme::Dark),
    }
}

/// Downloads the icon of a site.
fn fetch(url: String, then: impl FnOnce(String, Vec<u8>) -> Message + Send + 'static, outbox: Outbox) {
    tauri::async_runtime::spawn(async move {
        let response = reqwest::Client::new().get(url).timeout(Duration::from_secs(10)).send().await.ok()?.error_for_status().ok()?;
        let kind = response.headers().get("content-type")?.to_str().ok()?.split(';').next()?.trim().to_owned();
        let bytes = response.bytes().await.ok().filter(|b| !b.is_empty() && b.len() < ICON_LIMIT)?;
        // The type goes into the interface's HTML, so only known ones pass.
        if ["image/png", "image/x-icon", "image/vnd.microsoft.icon", "image/svg+xml", "image/jpeg", "image/webp", "image/gif"].contains(&kind.as_str()) {
            let _ = outbox.send(then(kind, bytes.to_vec()));
        }
        Some(())
    });
}

/// Seconds the local time is ahead of the universal one.
fn offset() -> i64 {
    chrono::Local::now().offset().local_minus_utc().into()
}

fn color(fields: &Fields) -> String {
    let color = field(fields, "color");
    (*catalog::COLORS.iter().find(|c| **c == color).unwrap_or(&catalog::COLORS[0])).to_owned()
}
