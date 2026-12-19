//! Owns the state. Everything that happens arrives here as a message, one at a time, so nothing can race.

use crate::{
    Outbox, assistant::{self, Part, Question}, blocker::Blocker, desktop, platform, sessions::Sessions,
    state::{Change, Chat, Command, Fields, Line, NewVersion, Page, Picked, Problem, Screen, Shelf, State, Step, WindowAction},
    store::{self, Bounds, Saved}, ui, updates, vault, views::Views,
};
use base64::Engine as _;
use multabs_core::{
    address, alerts::{Alerts, Request}, backup::Backup, catalog, library::Page as Visit, settings::Theme, text::{Texts, fill},
    workspace::{Account, BROWSER, GROUP_LIMIT, Group, Tab},
};
use serde::Deserialize;
use std::{path::PathBuf, sync::mpsc::{Receiver, RecvTimeoutError}, time::{Duration, Instant, SystemTime}};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, UserAttentionType, Webview, WebviewUrl, Window,
    tray::TrayIcon, webview::WebviewBuilder, window::WindowBuilder,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use uuid::Uuid;

const SMALLEST: (f64, f64) = (820.0, 520.0);
const SAVE_AFTER: Duration = Duration::from_millis(600);
const SAVE_SESSIONS_EVERY: Duration = Duration::from_secs(15);
const SLEEP_CHECK: Duration = Duration::from_secs(60);
const FIRST_LOOK: Duration = Duration::from_secs(12);
const LOOK_EVERY: Duration = Duration::from_secs(6 * 3600);
const ICON_LIMIT: usize = 200_000;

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
    AlertClicked { tab: String, page_id: u32 },
    Menu(String),
    Answer { turn: u64, part: AnswerPart },
    PageText { turn: u64, text: String },
    /// The page in front, for the clipboard.
    PageCopy(String),
    CopySeen,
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
    /// A question waiting for the text of the page.
    asking: Option<(u64, String)>,
    clipboard: Option<arboard::Clipboard>,
    update: Option<tauri_plugin_updater::Update>,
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
        let key_saved = saved.settings.provider.needs_key() && vault::read(&assistant::key_name(saved.settings.provider)).is_some();
        let state = State {
            workspace: saved.workspace.with_browser(texts.browser),
            settings: saved.settings,
            library: saved.library,
            alerts: Alerts::default(),
            status: Default::default(),
            stopped: Default::default(),
            screen: Screen::Panes,
            chat: Chat::default(),
            texts,
            width: bounds.width,
            height: bounds.height,
            mini: None,
            notice: None,
            update: None,
            fullscreen: None,
            autostart: app.autolaunch().is_enabled().unwrap_or(false),
            key_saved,
        };
        let tray = desktop::tray(&app, outbox.clone(), &state).ok();
        let blocker = Blocker::default();
        if blocker.configure(&state.settings) {
            blocker.start(&folder);
        }
        let views = Views::new(app.clone(), window.clone(), outbox.clone(), blocker.clone());
        let sessions = Sessions::open(&folder);
        let mut actor = Self {
            app, window, interface, outbox, folder, state, models: Vec::new(), views, blocker, sessions, tray, drawn: String::new(), badge: 0,
            save_at: None, turn: 0, answering: None, asking: None, clipboard: None, update: None,
        };
        if actor.state.workspace.accounts.len() == 1 && actor.state.workspace.tabs.is_empty() {
            actor.state.screen = Screen::Add { query: String::new(), category: None, picked: None };
        }
        actor.measure();
        Ok(actor)
    }

    pub fn run(mut self, inbox: Receiver<Message>) {
        let (mut sessions_at, mut sleep_at) = (Instant::now() + SAVE_SESSIONS_EVERY, Instant::now() + SLEEP_CHECK);
        let mut look_at = Instant::now() + FIRST_LOOK;
        loop {
            let next = self.save_at.into_iter().chain([sessions_at, sleep_at, look_at]).min().unwrap_or(sessions_at);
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
            let time = Instant::now();
            if self.save_at.is_some_and(|at| at <= time) {
                self.save();
            }
            if sessions_at <= time {
                self.views.save_sessions(&mut self.sessions);
                sessions_at = Instant::now() + SAVE_SESSIONS_EVERY;
            }
            if sleep_at <= time {
                changed |= self.views.sleep(self.state.settings.sleep_after, &mut self.sessions);
                sleep_at = Instant::now() + SLEEP_CHECK;
            }
            if look_at <= time {
                if self.state.settings.look_for_updates && self.state.update.is_none() {
                    updates::look(self.app.clone(), self.outbox.clone(), false);
                }
                look_at = Instant::now() + LOOK_EVERY;
            }
            if changed {
                self.views.sync(&mut self.state, &mut self.sessions);
                self.draw();
            }
        }
    }

    fn receive(&mut self, message: Message) {
        match message {
            Message::Command(command) => self.obey(command),
            Message::Site { tab, message } => self.hear(&tab, message),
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
                if loading {
                    self.views.hide_ads(&tab, &url);
                } else {
                    self.arrived(&tab, &url);
                }
            }
            Message::OpenedBy { tab, url } => {
                if let Some(account) = self.state.workspace.tab(&tab).map(|t| t.account_id.clone()) {
                    self.new_tab(&account, &url);
                }
            }
            Message::AssistantKey(name) => self.pressed(&name, None),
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
            Message::AlertClicked { tab, page_id } => {
                self.raise();
                self.open_alert(&tab, page_id);
            }
            Message::Menu(id) => self.chosen(&id),
            Message::Answer { turn, part } => {
                if let (true, Some(part)) = (turn == self.turn, part.lock().ok().and_then(|mut p| p.take())) {
                    self.heard(part);
                }
            }
            Message::PageText { turn, text } => {
                if let Some((_, question)) = self.asking.take_if(|(t, _)| *t == turn) {
                    let page = self.state.workspace.focused_tab().map(|t| format!("{}\n{}\n\n{text}", t.title, t.url));
                    self.ask(question, page);
                }
            }
            Message::PageCopy(text) => {
                let page = self.state.workspace.focused_tab().map(|t| format!("{}\n{}\n\n{text}", address::bare_title(&t.title), t.url));
                let copied = page.is_some_and(|page| self.clipboard().is_some_and(|c| c.set_text(page).is_ok()));
                self.state.chat.copied = copied;
                let outbox = self.outbox.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_secs(4));
                    let _ = outbox.send(Message::CopySeen);
                });
            }
            Message::CopySeen => self.state.chat.copied = false,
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
            Message::MiniClosed => self.state.mini = None,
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
                self.apply();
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

            Command::OpenTab { tab } => self.open_tab(&tab),
            Command::CloseTab { tab } => {
                self.state.workspace.close(&tab);
                self.save_soon();
            }
            Command::MoveTab { tab, index } => {
                self.state.workspace.move_tab(&tab, index);
                self.save_soon();
            }
            Command::NewTab { account } => {
                let url = self.state.workspace.account(&account).map(|a| a.url.clone()).unwrap_or_default();
                self.new_tab(&account, &url);
            }
            Command::Go { tab, fields } => {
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
                self.state.mini = (!there).then_some(tab);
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
                Page::Favourites => Screen::Library(Shelf::Favourites),
                Page::History => Screen::Library(Shelf::History),
                Page::Downloads => Screen::Library(Shelf::Downloads),
                Page::Alerts => Screen::Alerts,
                Page::Settings => Screen::Settings,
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
            Command::ClearHistory => {
                self.state.library.history.clear();
                self.save_soon();
            }
            Command::ShowDownload { path } => {
                // Only files this app downloaded.
                if self.state.library.downloads.iter().any(|d| d.path == path) {
                    let _ = opener::reveal(path);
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
                self.save_soon();
            }
            Command::ToggleQuiet => self.change(Change::DoNotDisturb(!self.state.settings.do_not_disturb)),
            Command::Set { change } => self.change(change),
            Command::LookForUpdate => updates::look(self.app.clone(), self.outbox.clone(), true),
            Command::Update => {
                let busy = matches!(self.state.update, Some(NewVersion { step: Step::Downloading(_), .. }));
                if let Some(update) = self.update.clone().filter(|_| !busy) {
                    self.update_step(Step::Downloading(0));
                    updates::download(update, self.outbox.clone());
                }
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
                let question = field(&fields, "question").to_owned();
                if question.is_empty() || self.state.chat.answering {
                    return;
                }
                self.turn += 1;
                let (outbox, turn) = (self.outbox.clone(), self.turn);
                let reading = self.state.chat.include_page && self.read_page(move |text| drop(outbox.send(Message::PageText { turn, text })));
                if reading {
                    self.state.chat.answering = true;
                    self.asking = Some((turn, question));
                } else {
                    self.ask(question, None);
                }
            }
            Command::CopyPage => {
                let outbox = self.outbox.clone();
                self.read_page(move |text| drop(outbox.send(Message::PageCopy(text))));
            }
            Command::IncludePage { on } => self.state.chat.include_page = on,
            Command::StopAnswer => self.stop_answer(),
            Command::NewChat => {
                self.stop_answer();
                self.state.chat.lines.clear();
            }
        }
    }

    fn hear(&mut self, tab: &str, message: SiteMessage) {
        let Some(account) = self.state.workspace.tab(tab).and_then(|t| self.state.workspace.account(&t.account_id)).cloned() else { return };
        match message {
            SiteMessage::Notify(request) => {
                let in_front = self.window.is_focused().unwrap_or(false);
                let label = if account.is_browser() { account.name.clone() } else { format!("{}, {}", self.state.site_name(&account), account.name) };
                if let Some(alert) = self.state.alerts.add(request, &account, tab, now(), &self.state.settings) {
                    desktop::notify(&self.app, alert, &label, self.outbox.clone());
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
                if account.site_id.is_none() && !account.is_browser() && address::is_web(&url) {
                    fetch_icon(account.id, url, self.outbox.clone());
                }
            }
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
                self.state.library.visit(Visit { url: url.into(), title, account_id: tab.account_id.clone(), at: now() });
            }
        }
        if moved {
            self.save_soon();
        }
    }

    fn pressed(&mut self, name: &str, from: Option<&str>) {
        let focused = self.state.workspace.focused_tab().map(|t| t.id.clone());
        match name {
            "escape" => self.show(Screen::Panes),
            "newTab" => self.new_tab(BROWSER, ""),
            "goTo" => self.show(Screen::GoTo(String::new())),
            "settings" => self.show(Screen::Settings),
            "mini" => {
                if let Some(tab) = from.map(str::to_owned).or(focused) {
                    self.obey(Command::Mini { tab });
                }
            }
            "assistant" => self.obey(Command::ToggleAssistant),
            "toggleNames" => self.obey(Command::ToggleNames),
            "closeTab" if self.state.screen != Screen::Panes => self.show(Screen::Panes),
            "closeTab" => {
                if let Some(tab) = from.map(str::to_owned).or(focused) {
                    self.obey(Command::CloseTab { tab });
                }
            }
            "reload" => {
                if let Some(tab) = from.map(str::to_owned).or(focused) {
                    self.obey(Command::Reload { tab });
                }
            }
            "nextTab" | "previousTab" => {
                let tabs = &self.state.workspace.tabs;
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
                } else if let Some(id) = number("tab").and_then(|n| self.state.workspace.tabs.get(n - 1)).map(|t| t.id.clone()) {
                    self.open_tab(&id);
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
                    self.state.library.history.clear();
                }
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
            self.blocker.start(&self.folder);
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
        self.state.chat.lines.push(Line::Question { text, page });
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
        let color = field(fields, "color");
        let color = catalog::COLORS.iter().find(|c| **c == color).unwrap_or(&catalog::COLORS[0]).to_string();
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
        self.new_tab(&id, &url);
    }

    fn new_tab(&mut self, account: &str, url: &str) {
        if self.state.workspace.account(account).is_some() {
            let tab = Tab { id: Uuid::new_v4().simple().to_string(), account_id: account.into(), url: url.into(), title: String::new() };
            self.state.workspace.add_tab(tab, true);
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
        let typing = matches!(screen, Screen::GoTo(_) | Screen::Add { .. } | Screen::Edit(_) | Screen::Group { .. })
            || screen == Screen::Panes && self.state.workspace.focused_tab().is_some_and(|t| t.url.is_empty());
        self.state.notice = None;
        if screen == Screen::Settings {
            self.list_models();
        }
        self.state.screen = screen;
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

    /// Reads the text of the page in front. Returns false when there is none.
    fn read_page(&self, then: impl Fn(String) + Send + 'static) -> bool {
        let Some(view) = self.state.workspace.focused_tab().and_then(|t| self.views.get(&t.id)) else { return false };
        let script = format!("(document.body?.innerText ?? '').slice(0, {})", assistant::PAGE_LIMIT);
        view.eval_with_callback(script, move |json| then(serde_json::from_str(&json).unwrap_or_default())).is_ok()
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
        Some(Visit { url: tab.url.clone(), title, account_id: tab.account_id.clone(), at: now() })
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
        let saved = Saved { workspace: self.state.workspace.clone(), settings: self.state.settings.clone(), library: self.state.library.clone(), bounds: Some(bounds) };
        let _ = store::save(&self.folder, &saved);
    }

    fn draw(&mut self) {
        let unread = ui::unread_total(&self.state);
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

fn fetch_icon(account: String, url: String, outbox: Outbox) {
    tauri::async_runtime::spawn(async move {
        let response = reqwest::Client::new().get(url).timeout(Duration::from_secs(10)).send().await.ok()?.error_for_status().ok()?;
        let kind = response.headers().get("content-type")?.to_str().ok()?.split(';').next()?.trim().to_owned();
        let bytes = response.bytes().await.ok().filter(|b| !b.is_empty() && b.len() < ICON_LIMIT)?;
        // The type goes into the interface's HTML, so only known ones pass.
        if ["image/png", "image/x-icon", "image/vnd.microsoft.icon", "image/svg+xml", "image/jpeg", "image/webp", "image/gif"].contains(&kind.as_str()) {
            let icon = format!("data:{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes));
            let _ = outbox.send(Message::Icon { account, icon });
        }
        Some(())
    });
}
