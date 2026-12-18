//! Accounts, tabs and panes, and the rules for moving between them.

use crate::geometry::clamp_ratio;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// The account that is simply the web browser. It is always there.
pub const BROWSER: &str = "browser";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    /// Catalogue entry, or `None` for an address the user typed.
    #[serde(default)]
    pub site_id: Option<String>,
    pub url: String,
    pub name: String,
    pub color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default)]
    pub muted: bool,
    /// Notifications are on unless the user turned them off for this account.
    #[serde(default)]
    pub quiet: bool,
}

impl Account {
    pub fn is_browser(&self) -> bool {
        self.id == BROWSER
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub id: String,
    pub account_id: String,
    /// Empty while the tab shows the start page.
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub title: String,
}

/// Accounts that open together, side by side.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// From one to four accounts, in the order of their panes.
    pub accounts: Vec<String>,
}

pub const GROUP_LIMIT: usize = 4;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub accounts: Vec<Account>,
    pub tabs: Vec<Tab>,
    #[serde(default)]
    pub groups: Vec<Group>,
    /// One entry per pane on screen: the tab it shows, or nothing.
    pub panes: Vec<Option<String>>,
    pub focused: usize,
    /// Width share of the left pane when two are open.
    pub ratio: f64,
}

impl Default for Workspace {
    fn default() -> Self {
        Self { accounts: Vec::new(), tabs: Vec::new(), groups: Vec::new(), panes: vec![None], focused: 0, ratio: 0.5 }
    }
}

impl Workspace {
    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.iter().find(|a| a.id == id)
    }

    pub fn account_mut(&mut self, id: &str) -> Option<&mut Account> {
        self.accounts.iter_mut().find(|a| a.id == id)
    }

    pub fn tab(&self, id: &str) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn tab_mut(&mut self, id: &str) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn focused_tab(&self) -> Option<&Tab> {
        self.panes.get(self.focused)?.as_deref().and_then(|id| self.tab(id))
    }

    pub fn pane_of(&self, tab: &str) -> Option<usize> {
        self.panes.iter().position(|p| p.as_deref() == Some(tab))
    }

    /// Focuses the pane a tab is already in, otherwise shows it in the focused pane.
    pub fn show(&mut self, tab: &str) {
        if self.tab(tab).is_none() {
            return;
        }
        match self.pane_of(tab) {
            Some(pane) => self.focused = pane,
            None => self.panes[self.focused] = Some(tab.to_owned()),
        }
    }

    /// Adds a tab right after the current one.
    pub fn add_tab(&mut self, tab: Tab, show: bool) {
        let current = self.focused_tab().map(|t| t.id.clone());
        let at = current.and_then(|id| self.tabs.iter().position(|t| t.id == id)).map_or(self.tabs.len(), |i| i + 1);
        let id = tab.id.clone();
        self.tabs.insert(at, tab);
        if show {
            self.show(&id);
        }
    }

    /// Closes a tab and gives its pane to the nearest tab that is not on screen yet.
    pub fn close(&mut self, tab: &str) {
        let Some(index) = self.tabs.iter().position(|t| t.id == tab) else { return };
        let next = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, t)| t.id != tab && self.pane_of(&t.id).is_none())
            .min_by_key(|(i, _)| i.abs_diff(index))
            .map(|(_, t)| t.id.clone());
        if let Some(pane) = self.pane_of(tab) {
            self.panes[pane] = next;
        }
        self.tabs.remove(index);
    }

    pub fn move_tab(&mut self, tab: &str, index: usize) {
        let Some(from) = self.tabs.iter().position(|t| t.id == tab) else { return };
        let tab = self.tabs.remove(from);
        self.tabs.insert(index.min(self.tabs.len()), tab);
    }

    pub fn set_panes(&mut self, count: usize) {
        let count = count.clamp(1, 4);
        if count > self.panes.len() {
            let mut hidden = self.tabs.iter().map(|t| t.id.clone()).filter(|id| self.pane_of(id).is_none()).collect::<Vec<_>>().into_iter();
            self.panes.resize_with(count, || hidden.next());
            return;
        }
        // Keep what the user is looking at, then the panes that show something, in their order.
        let mut keep: Vec<usize> = (0..self.panes.len()).collect();
        keep.sort_by_key(|&i| if i == self.focused { 0 } else if self.panes[i].is_some() { 1 } else { 2 });
        keep.truncate(count);
        keep.sort_unstable();
        self.focused = keep.iter().position(|&i| i == self.focused).unwrap_or(0);
        self.panes = keep.into_iter().map(|i| self.panes[i].take()).collect();
    }

    /// Goes to an account: its tab on screen, or its first one. Again, and it goes through its tabs.
    pub fn next_tab_of(&self, account: &str) -> Option<String> {
        let mine: Vec<&Tab> = self.tabs.iter().filter(|t| t.account_id == account).collect();
        let current = self.focused_tab().and_then(|t| mine.iter().position(|m| m.id == t.id));
        let next = match current {
            Some(i) => mine.get((i + 1) % mine.len()),
            None => mine.iter().find(|t| self.pane_of(&t.id).is_some()).or(mine.first()),
        };
        next.map(|t| t.id.clone())
    }

    pub fn remove_account(&mut self, account: &str) {
        let tabs: Vec<String> = self.tabs.iter().filter(|t| t.account_id == account).map(|t| t.id.clone()).collect();
        for tab in tabs {
            self.close(&tab);
        }
        self.accounts.retain(|a| a.id != account);
        self.prune_groups();
    }

    fn prune_groups(&mut self) {
        let known: HashSet<&str> = self.accounts.iter().map(|a| a.id.as_str()).collect();
        for group in &mut self.groups {
            let mut seen = HashSet::new();
            group.accounts.retain(|id| known.contains(id.as_str()) && seen.insert(id.clone()));
            group.accounts.truncate(GROUP_LIMIT);
        }
        self.groups.retain(|g| !g.accounts.is_empty() && !g.name.is_empty());
    }

    /// Saves a group, new or not. Accounts that do not exist are left out.
    pub fn save_group(&mut self, group: Group) {
        match self.groups.iter_mut().find(|g| g.id == group.id) {
            Some(known) => *known = group,
            None => self.groups.push(group),
        }
        self.prune_groups();
    }

    /// Shows the accounts of a group side by side, each in a tab it already has or in a new one.
    pub fn open_group(&mut self, group: &str, mut new_id: impl FnMut() -> String) {
        let Some(group) = self.groups.iter().find(|g| g.id == group).cloned() else { return };
        let panes: Vec<Option<String>> = group
            .accounts
            .iter()
            .filter_map(|id| {
                let account = self.account(id)?;
                let mine = || self.tabs.iter().filter(|t| t.account_id == *id);
                if let Some(tab) = mine().find(|t| self.pane_of(&t.id).is_some()).or_else(|| mine().next()) {
                    return Some(Some(tab.id.clone()));
                }
                let tab = Tab { id: new_id(), account_id: id.clone(), url: account.url.clone(), title: String::new() };
                let id = tab.id.clone();
                self.tabs.push(tab);
                Some(Some(id))
            })
            .collect();
        if !panes.is_empty() {
            (self.panes, self.focused) = (panes, 0);
        }
    }

    /// Makes sure the browser account exists, first in the list.
    pub fn with_browser(mut self, name: &str) -> Self {
        if self.account(BROWSER).is_none() {
            self.accounts.insert(0, Account {
                id: BROWSER.into(), site_id: None, url: String::new(), name: name.into(), color: "#8E99A8".into(),
                icon: None, muted: false, quiet: false,
            });
        }
        self
    }

    /// Repairs what was read from disk, so a damaged file can never block the app.
    pub fn repaired(mut self) -> Self {
        let mut seen = HashSet::new();
        self.accounts.retain(|a| !a.id.is_empty() && !a.name.is_empty() && seen.insert(a.id.clone()));
        let accounts: HashSet<&str> = self.accounts.iter().map(|a| a.id.as_str()).collect();
        let mut tabs = HashSet::new();
        self.tabs.retain(|t| accounts.contains(t.account_id.as_str()) && !t.id.is_empty() && tabs.insert(t.id.clone()));
        self.panes.truncate(4);
        for pane in &mut self.panes {
            if pane.as_ref().is_some_and(|id| !tabs.remove(id)) {
                *pane = None;
            }
        }
        if self.panes.is_empty() {
            self.panes.push(self.tabs.first().map(|t| t.id.clone()));
        }
        if self.focused >= self.panes.len() {
            self.focused = 0;
        }
        self.ratio = clamp_ratio(self.ratio);
        self.prune_groups();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str) -> Account {
        Account { id: id.into(), site_id: Some("discord".into()), url: "https://discord.com/app".into(), name: id.into(), color: "#FF5C38".into(), icon: None, muted: false, quiet: false }
    }
    fn tab(id: &str, account: &str) -> Tab {
        Tab { id: id.into(), account_id: account.into(), url: "https://discord.com/app".into(), title: String::new() }
    }
    fn make(tabs: &str, panes: &[&str], focused: usize) -> Workspace {
        Workspace {
            accounts: vec![account("a"), account("b")],
            tabs: tabs.chars().map(|c| tab(&c.to_string(), "a")).collect(),
            groups: Vec::new(),
            panes: panes.iter().map(|p| (!p.is_empty()).then(|| (*p).to_owned())).collect(),
            focused,
            ratio: 0.5,
        }
    }
    fn order(ws: &Workspace) -> String {
        ws.tabs.iter().map(|t| t.id.as_str()).collect()
    }
    fn panes(ws: &Workspace) -> Vec<&str> {
        ws.panes.iter().map(|p| p.as_deref().unwrap_or("")).collect()
    }

    #[test]
    fn a_tab_on_screen_is_focused_and_a_hidden_one_takes_the_focused_pane() {
        let mut ws = make("123", &["1", "2"], 0);
        ws.show("2");
        assert_eq!((panes(&ws), ws.focused), (vec!["1", "2"], 1));
        ws.show("3");
        assert_eq!(panes(&ws), ["1", "3"]);
    }

    #[test]
    fn a_new_tab_opens_after_the_current_one() {
        let mut ws = make("12", &["1"], 0);
        ws.add_tab(tab("3", "a"), false);
        assert_eq!((order(&ws).as_str(), panes(&ws)), ("132", vec!["1"]));
        ws.add_tab(tab("4", "a"), true);
        assert_eq!((order(&ws).as_str(), panes(&ws)), ("1432", vec!["4"]));
    }

    #[test]
    fn closing_gives_the_pane_to_the_nearest_hidden_tab() {
        for (tabs, before, close, after) in [("1234", vec!["3", "4"], "3", vec!["2", "4"]), ("12", vec!["1", "2"], "1", vec!["", "2"]), ("1", vec!["1"], "1", vec![""])] {
            let mut ws = make(tabs, &before, 0);
            ws.close(close);
            assert_eq!(panes(&ws), after);
        }
    }

    #[test]
    fn tabs_move_and_stay_in_the_strip() {
        let mut ws = make("123", &["1"], 0);
        ws.move_tab("1", 2);
        assert_eq!(order(&ws), "231");
        ws.move_tab("2", 99);
        assert_eq!(order(&ws), "312");
    }

    #[test]
    fn more_panes_pick_up_hidden_tabs_and_fewer_keep_the_focused_one() {
        let mut ws = make("123", &["2"], 0);
        ws.set_panes(4);
        assert_eq!(panes(&ws), ["2", "1", "3", ""]);
        ws.focused = 2;
        ws.set_panes(1);
        assert_eq!((panes(&ws), ws.focused), (vec!["3"], 0));
        let mut ws = make("12", &["", "1", "", "2"], 3);
        ws.set_panes(2);
        assert_eq!((panes(&ws), ws.focused), (vec!["1", "2"], 1));
    }

    #[test]
    fn choosing_an_account_again_goes_through_its_tabs() {
        let mut ws = make("123", &["1"], 0);
        ws.tabs[1].account_id = "b".into();
        assert_eq!(ws.next_tab_of("a").as_deref(), Some("3"));
        assert_eq!(ws.next_tab_of("b").as_deref(), Some("2"));
        assert_eq!(ws.next_tab_of("gone"), None);
    }

    #[test]
    fn removing_an_account_closes_only_its_tabs() {
        let mut ws = make("123", &["1", "2"], 0);
        ws.tabs[1].account_id = "b".into();
        ws.remove_account("a");
        assert_eq!((order(&ws).as_str(), panes(&ws), ws.accounts.len()), ("2", vec!["", "2"], 1));
    }

    fn group(id: &str, accounts: &[&str]) -> Group {
        Group { id: id.into(), name: "Gaming".into(), accounts: accounts.iter().map(|a| (*a).to_owned()).collect() }
    }

    #[test]
    fn a_group_opens_side_by_side_with_the_tabs_it_has() {
        let mut ws = make("12", &["2"], 0);
        ws.save_group(group("g", &["b", "a", "gone", "a"]));
        assert_eq!(ws.groups[0].accounts, ["b", "a"]);
        ws.open_group("g", || "new".into());
        assert_eq!((panes(&ws), order(&ws).as_str(), ws.focused), (vec!["new", "2"], "12new", 0));
        ws.open_group("g", || unreachable!("every account has a tab now"));
        assert_eq!(panes(&ws), ["new", "2"]);
        ws.open_group("missing", || unreachable!());
        assert_eq!(panes(&ws), ["new", "2"]);
    }

    #[test]
    fn groups_follow_their_accounts() {
        let mut ws = make("1", &["1"], 0);
        ws.save_group(group("g", &["a", "b"]));
        ws.save_group(group("h", &["a"]));
        ws.save_group(Group { name: "Work".into(), ..group("g", &["b", "a"]) });
        assert_eq!((ws.groups.len(), ws.groups[0].name.as_str()), (2, "Work"));
        ws.remove_account("a");
        assert_eq!(ws.groups.iter().map(|g| (g.id.as_str(), g.accounts.len())).collect::<Vec<_>>(), [("g", 1)]);
    }

    #[test]
    fn a_damaged_workspace_is_repaired() {
        let mut ws = make("11", &["1", "1", "9", "", "1"], 9);
        ws.tabs.push(tab("5", "gone"));
        ws.ratio = 50.0;
        let ws = ws.repaired();
        assert_eq!((order(&ws).as_str(), panes(&ws), ws.focused, ws.ratio), ("1", vec!["1", "", "", ""], 0, 0.75));
    }

    #[test]
    fn version_0_1_files_still_open() {
        let saved = r##"{"accounts":[{"id":"x","siteId":"github","url":"https://github.com/login","name":"Work","color":"#4C8DFF"}],
            "tabs":[{"id":"t","accountId":"x","url":"https://github.com/","title":"GitHub"}],"panes":["t",null],"focused":0,"ratio":0.4}"##;
        let ws = serde_json::from_str::<Workspace>(saved).unwrap().repaired().with_browser("Browser");
        assert_eq!((ws.accounts[0].id.as_str(), ws.accounts[1].site_id.as_deref(), panes(&ws)), (BROWSER, Some("github"), vec!["t", ""]));
    }
}
