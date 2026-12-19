//! What is on screen. The interface (src/ui) is a pure function of it.

use multabs_core::{
    address::Engine,
    alerts::Alerts,
    catalog::Category,
    library::Library,
    settings::{Language, Provider, Settings, Theme},
    text::Texts,
    workspace::Workspace,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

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
    Library(Shelf),
    Alerts,
    Settings,
    GoTo(String),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Picked {
    pub site: Option<String>,
    pub url: String,
}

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

    OpenTab { tab: String },
    CloseTab { tab: String },
    MoveTab { tab: String, index: usize },
    NewTab { account: String },
    Go { tab: String, #[serde(default)] fields: Fields },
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
    ClearHistory,
    ShowDownload { path: String },
    OpenAlert { index: usize },

    ToggleNames,
    ToggleAssistant,
    ToggleQuiet,
    Set { change: Change },
    LookForUpdate,
    Update,
    SaveBackup,
    OpenBackup,
    SaveKey { #[serde(default)] fields: Fields },

    Ask { #[serde(default)] fields: Fields },
    IncludePage { on: bool },
    StopAnswer,
    CopyPage,
    NewChat,
}

pub type Fields = HashMap<String, String>;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Page { Panes, Favourites, History, Downloads, Alerts, Settings, GoTo }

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
}

/// What is known about a tab that is awake.
#[derive(Clone, Debug, PartialEq)]
pub struct Status {
    pub loading: bool,
    pub back: bool,
    pub forward: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Question { text: String, page: Option<String> },
    Answer { text: String, problem: Option<Problem> },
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
    pub include_page: bool,
    /// The page was just copied for the assistant's website.
    pub copied: bool,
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
}

impl State {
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
