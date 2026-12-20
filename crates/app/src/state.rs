//! What is on screen. The interface (src/ui) is a pure function of it.

use multabs_core::{
    address::Engine,
    alerts::Alerts,
    catalog::Category,
    library::Library,
    settings::{Backdrop, Language, Provider, Settings, Theme},
    text::Texts,
    workspace::Workspace,
};
use crate::{browsers::Browser, cloud::{Left, Place}, extensions::Extension, lock::Code, translate::Progress};
use serde::{Deserialize, Serialize};
use std::{collections::{HashMap, HashSet}, path::PathBuf, sync::Arc};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Screen {
    #[default]
    Panes,
    /// The catalogue, then the form for the site that was picked.
    Add { query: String, category: Option<Category>, picked: Option<Picked> },
    Edit(String),
    Remove(String),
    /// A group being made or changed. The accounts are in the order of their panes.
    Group { id: Option<String>, picked: Vec<String> },
    /// A space being made or changed.
    Space { id: Option<String>, picked: Vec<String> },
    /// A shelf, and what is searched in it.
    Library(Shelf, String),
    Alerts,
    Settings(Section),
    GoTo(String),
    /// The first time: which sites, what to call the accounts, and the rest.
    Welcome(Step1),
    /// The picture of a page that was just taken.
    Capture,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step1 { #[default] Sites, Names, Extras }

/// An account chosen in the welcome, not made yet.
#[derive(Clone, Debug, PartialEq)]
pub struct Chosen {
    pub site: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picked {
    pub site: Option<String>,
    pub url: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Section { #[default] General, Look, Browsing, Security, Assistant }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shelf {
    #[default]
    Favourites,
    History,
    Downloads,
}

/// Everything the interface can ask for. It travels as JSON in the page and comes back on a click.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Command {
    Ready,
    Key { name: String },
    Window { action: WindowAction },

    OpenAccount { account: String },
    AccountMenu { account: String, tab: Option<String> },
    Catalogue { category: Option<Category> },
    SearchSites { #[serde(default)] fields: Fields },
    Pick { picked: Option<Picked> },
    SaveAccount { account: Option<String>, picked: Option<Picked>, #[serde(default)] fields: Fields },
    RemoveAccount { account: String },

    OpenGroup { group: String },
    GroupMenu { group: String },
    NewGroup,
    PickForGroup { account: String },
    SaveGroup { #[serde(default)] fields: Fields },

    WelcomeAdd { site: String },
    WelcomeLess { site: String },
    WelcomeNext { #[serde(default)] fields: Fields },
    WelcomeBack,
    WelcomeSkip,
    /// A backup found in the folder of a cloud service.
    BringBack { index: usize },
    ImportFrom { index: usize },
    ImportFile,

    /// A space, or all the accounts.
    Enter { space: Option<String> },
    /// The menu of one space, or the list of them all.
    SpaceMenu { space: Option<String> },
    NewSpace,
    PickForSpace { account: String },
    SaveSpace { #[serde(default)] fields: Fields },

    OpenTab { tab: String },
    CloseTab { tab: String },
    MoveTab { tab: String, index: usize },
    NewTab { account: String },
    Reopen,
    Go { tab: String, #[serde(default)] fields: Fields },
    /// What is being typed in the address bar.
    Suggest { tab: String, #[serde(default)] fields: Fields },
    StopSuggesting,
    /// Opens an address in a tab that exists.
    Open { tab: String, url: String },
    Find { #[serde(default)] fields: Fields },
    FindNext { back: bool },
    /// Larger, smaller, or back to normal with 0.
    Zoom { tab: String, step: i8 },
    Translate { tab: String },
    Capture { whole: bool },
    CopyCapture,
    SaveCapture,
    AskCapture,
    DropPicture,
    Visit { account: String, url: String },
    Back { tab: String },
    Forward { tab: String },
    Reload { tab: String },
    Favourite { tab: String },
    /// Into the mini window, or back from it.
    Mini { tab: String },
    /// Ads on or off for the site of a tab.
    Shield { tab: String },

    FocusPane { pane: usize },
    Panes { count: usize },
    Ratio { ratio: f64 },

    Show { screen: Page },
    GoTo { #[serde(default)] fields: Fields },
    OpenFirst { #[serde(default)] fields: Fields },
    SearchLibrary { #[serde(default)] fields: Fields },
    ForgetVisit { account: String, url: String },
    ClearHistory,
    ShowDownload { path: String },
    OpenAlert { index: usize },
    /// Opens the conversation in the mini window.
    Reply { index: usize },

    ToggleNames,
    ToggleAssistant,
    ToggleQuiet,
    Set { change: Change },
    Configure { section: Section },
    SetAccent { #[serde(default)] fields: Fields },
    SetQuietHours { #[serde(default)] fields: Fields },
    ChooseBackdrop,
    AddExtension { #[serde(default)] fields: Fields },
    RemoveExtension { id: String },
    OpenExtension { id: String },

    /// Someone is there.
    Touch,
    Lock,
    Unlock { #[serde(default)] fields: Fields },
    Forgot { asked: bool },
    EraseAll,
    SetCode { #[serde(default)] fields: Fields },
    RemoveCode { #[serde(default)] fields: Fields },

    LookForUpdate,
    Update,
    SetShortcut { #[serde(default)] fields: Fields },
    ForgetPasswords,
    /// Keeps the backup in one of the folders found, or in another one to choose.
    KeepBackup { index: Option<usize> },
    StopBackup,
    SaveBackup,
    OpenBackup,
    SaveKey { #[serde(default)] fields: Fields },

    Ask { #[serde(default)] fields: Fields },
    /// Opens the assistant on a question, from anywhere.
    AskFor { question: String },
    /// A ready question about the page in front.
    Quick { quick: Quick },
    Include { include: Include },
    StopAnswer,
    Again,
    CopyAnswer { line: usize },
    InsertAnswer { line: usize },
    SetModel { #[serde(default)] fields: Fields },
    NewChat,
    ToggleChats,
    OpenChat { id: u64 },
    ForgetChat { id: u64 },
}

pub type Fields = HashMap<String, String>;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Page { Panes, Favourites, History, Downloads, Alerts, Settings, GoTo }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Quick { Summary, Explain, Todo, Reply }

impl Quick {
    pub const ALL: [Self; 4] = [Self::Summary, Self::Explain, Self::Todo, Self::Reply];

    pub fn name(self, t: &Texts) -> &'static str {
        match self { Self::Summary => t.quick_summary, Self::Explain => t.quick_explain, Self::Todo => t.quick_todo, Self::Reply => t.quick_reply }
    }

    pub fn question(self, t: &Texts) -> &'static str {
        match self { Self::Summary => t.ask_summary, Self::Explain => t.ask_explain, Self::Todo => t.ask_todo, Self::Reply => t.ask_reply }
    }
}

/// What goes with a question.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Include { #[default] Nothing, Page, AllPanes }

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowAction { Close, Minimise, Zoom }

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Theme(Theme),
    Language(Language),
    Engine(Engine),
    Sleep(u32),
    Background(bool),
    KeepHistory(bool),
    DoNotDisturb(bool),
    BlockAds(bool),
    LookForUpdates(bool),
    Autostart(bool),
    Provider(Provider),
    QuietHours(bool),
    Tint(bool),
    Backdrop(Backdrop),
    LockAfter(u32),
    SavePasswords(bool),
}

/// What is known about a tab that is awake.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub loading: bool,
    pub back: bool,
    pub forward: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Line {
    /// The picture is the base64 of a PNG file. It is not kept with the conversation.
    Question { text: String, page: Option<String>, #[serde(skip)] picture: Option<Arc<str>> },
    Answer { text: String, #[serde(skip)] problem: Option<Problem> },
}

/// A conversation that is kept. The text of the pages goes with it, so it can go on later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub id: u64,
    pub lines: Vec<Line>,
}

impl Kept {
    pub fn title(&self) -> &str {
        self.lines.iter().find_map(|l| if let Line::Question { text, .. } = l { Some(text.as_str()) } else { None }).unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NewVersion {
    pub version: String,
    pub step: Step,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step { Found, Downloading(u8), Failed }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem { Key, Limit, Model, Offline, Refused, Cut }

#[derive(Debug, Default)]
pub struct Chat {
    pub lines: Vec<Line>,
    pub answering: bool,
    pub include: Include,
    /// A picture that goes with the next question.
    pub picture: Option<Arc<str>>,
    /// What was just done, shown for a moment: the answer that was copied or put in the page, or the bar of a website.
    pub done: Option<Done>,
    /// When this conversation started, which names it.
    pub id: u64,
    /// The conversations kept, newest first.
    pub kept: Vec<Kept>,
    pub listing: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done { Copied(usize), Inserted(usize), PutInChat, CopiedForChat, PictureCopied }

/// The backup that keeps itself up to date.
#[derive(Clone, Debug, PartialEq)]
pub struct Keeping {
    pub folder: PathBuf,
    pub lost: bool,
}

/// Looking for a text in the page in front.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Find {
    pub tab: String,
    pub text: String,
    pub missing: bool,
}

pub struct State {
    pub workspace: Workspace,
    pub settings: Settings,
    pub library: Library,
    pub alerts: Alerts,
    pub status: HashMap<String, Status>,
    /// Tabs whose page could not be opened or keeps crashing. They wait for the user to reload them.
    pub stopped: HashSet<String>,
    pub screen: Screen,
    pub chat: Chat,
    pub texts: &'static Texts,
    pub width: f64,
    pub height: f64,
    /// The tab shown in the mini window.
    pub mini: Option<String>,
    /// What the last backup, restore or search for an update did.
    pub notice: Option<String>,
    pub update: Option<NewVersion>,
    /// The tab whose video fills the screen.
    pub fullscreen: Option<String>,
    pub autostart: bool,
    pub key_saved: bool,

    pub code: Option<Code>,
    pub locked: bool,
    /// What the lock screen says about the last code.
    pub refused: Option<&'static str>,
    /// The user forgot the code and is asked whether to erase everything.
    pub forgot: bool,
    /// Seconds since 1970, and how many of them the time here is ahead.
    pub now: u64,
    pub offset: i64,
    /// The tab whose address is being typed, and the text.
    pub typing: Option<(String, String)>,
    pub find: Option<Find>,
    pub translations: HashMap<String, Progress>,
    /// Sites whose icon is in a file.
    pub icons: HashSet<String>,
    /// Changes with the user's picture, so the new one is loaded.
    pub picture: u64,
    pub extensions: Vec<Extension>,
    pub adding: bool,
    pub chosen: Vec<Chosen>,
    /// The other browsers of this computer.
    pub browsers: Vec<Browser>,
    /// The folders that follow the user, and the backups left there.
    pub places: Vec<Place>,
    pub left: Vec<Left>,
    pub keeping: Option<Keeping>,
    /// The mini window shows a conversation to reply to, not a video.
    pub talk: bool,
}

/// An answer can come from the app itself, not only on a website.
pub fn can_answer(provider: Provider, key_saved: bool) -> bool {
    provider.site().is_none() && (!provider.needs_key() || key_saved)
}

impl State {
    pub fn minute(&self) -> u16 {
        ((self.now as i64 + self.offset).rem_euclid(24 * 3600) / 60) as u16
    }

    /// Whether notifications stay in the list for now.
    pub fn silent(&self) -> bool {
        self.settings.silent(self.minute())
    }

    pub fn layout(&self) -> multabs_core::geometry::Layout {
        multabs_core::geometry::Layout {
            width: self.width,
            height: self.height,
            panes: self.workspace.panes.len(),
            ratio: self.workspace.ratio,
            sidebar_open: self.settings.sidebar_open,
            assistant_open: self.settings.assistant_open,
        }
    }

    /// The name to show for the site of an account.
    pub fn site_name(&self, account: &multabs_core::workspace::Account) -> String {
        match account.site_id.as_deref().and_then(multabs_core::catalog::site) {
            Some(site) => site.name.clone(),
            None if account.is_browser() => self.texts.browser.to_owned(),
            None => multabs_core::address::host(&account.url),
        }
    }
}
