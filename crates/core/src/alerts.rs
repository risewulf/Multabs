//! Notifications: which ones interrupt, and the list of the recent ones.

use crate::{settings::Settings, workspace::Account};
use serde::{Deserialize, Serialize};

const LIMIT: usize = 60;
const TITLE: usize = 120;
const BODY: usize = 400;

/// What a page asks to show. It comes from a website, so nothing in it is trusted.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Request {
    /// The page's own number for it, to tell it about the click.
    pub id: u32,
    pub title: String,
    pub body: String,
    pub tag: String,
    pub silent: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Alert {
    pub page_id: u32,
    pub account_id: String,
    pub tab_id: String,
    pub title: String,
    pub body: String,
    pub tag: String,
    pub at: u64,
    pub read: bool,
}

#[derive(Debug, Default)]
pub struct Alerts {
    /// Newest first.
    pub list: Vec<Alert>,
}

fn clean(text: &str, limit: usize) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).take(limit).collect::<String>().trim().to_owned()
}

impl Alerts {
    /// Records a request. Returns it when it should also interrupt the user.
    pub fn add(&mut self, request: Request, account: &Account, tab_id: &str, at: u64, settings: &Settings) -> Option<&Alert> {
        let title = clean(&request.title, TITLE);
        if title.is_empty() || account.quiet {
            return None;
        }
        // A site updates a notification by sending it again with the same tag.
        if !request.tag.is_empty() {
            self.list.retain(|a| a.tag != request.tag || a.account_id != account.id);
        }
        self.list.insert(0, Alert {
            page_id: request.id, account_id: account.id.clone(), tab_id: tab_id.into(), title, body: clean(&request.body, BODY),
            tag: request.tag, at, read: false,
        });
        self.list.truncate(LIMIT);
        (!settings.do_not_disturb).then(|| &self.list[0])
    }

    pub fn unread(&self) -> usize {
        self.list.iter().filter(|a| !a.read).count()
    }

    pub fn read_all(&mut self) {
        self.list.iter_mut().for_each(|a| a.read = true);
    }

    pub fn forget_account(&mut self, account: &str) {
        self.list.retain(|a| a.account_id != account);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Workspace;

    fn account(quiet: bool) -> Account {
        let mut account = Workspace::default().with_browser("Discord").accounts.remove(0);
        account.quiet = quiet;
        account
    }
    fn request(title: &str, tag: &str) -> Request {
        Request { title: title.into(), tag: tag.into(), body: "Hello\nthere".into(), ..Default::default() }
    }

    #[test]
    fn do_not_disturb_keeps_the_list_but_does_not_interrupt() {
        let (mut alerts, mut settings) = (Alerts::default(), Settings::default());
        assert_eq!(alerts.add(request("Kero", ""), &account(false), "t", 1, &settings).unwrap().body, "Hello there");
        settings.do_not_disturb = true;
        assert!(alerts.add(request("Vex", ""), &account(false), "t", 2, &settings).is_none());
        assert_eq!((alerts.unread(), alerts.list[0].title.as_str()), (2, "Vex"));
        alerts.read_all();
        assert_eq!(alerts.unread(), 0);
    }

    #[test]
    fn quiet_accounts_and_empty_requests_are_ignored() {
        let mut alerts = Alerts::default();
        assert!(alerts.add(request("Kero", ""), &account(true), "t", 1, &Settings::default()).is_none());
        assert!(alerts.add(request(" \n", ""), &account(false), "t", 1, &Settings::default()).is_none());
        assert!(alerts.list.is_empty());
    }

    #[test]
    fn the_same_tag_replaces_and_long_text_is_cut() {
        let mut alerts = Alerts::default();
        alerts.add(request("1 message", "chat"), &account(false), "t", 1, &Settings::default());
        alerts.add(request("2 messages", "chat"), &account(false), "t", 2, &Settings::default());
        assert_eq!(alerts.list.len(), 1);
        alerts.add(request(&"é".repeat(500), ""), &account(false), "t", 3, &Settings::default());
        assert_eq!(alerts.list[0].title.chars().count(), TITLE);
        (0..LIMIT * 2).for_each(|_| { alerts.add(request("x", ""), &account(false), "t", 4, &Settings::default()); });
        assert_eq!(alerts.list.len(), LIMIT);
    }
}
