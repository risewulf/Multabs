//! Favourites, history and downloads.

use crate::{bookmarks::Bookmark, catalog::rank};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const HISTORY_LIMIT: usize = 3000;
const DOWNLOAD_LIMIT: usize = 100;
const FAVOURITE_LIMIT: usize = 5000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub url: String,
    pub title: String,
    pub account_id: String,
    /// Seconds since 1970.
    #[serde(default)]
    pub at: u64,
    /// For a favourite, the folder it came in from another browser.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub folder: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Download {
    pub url: String,
    pub path: String,
    /// `None` while it runs.
    pub done: Option<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub favourites: Vec<Page>,
    /// Newest first.
    pub history: Vec<Page>,
    pub downloads: Vec<Download>,
    /// The size each site was set to, in percent. Those at 100 are not listed.
    pub zoom: BTreeMap<String, u16>,
}

const ZOOMS: [u16; 13] = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When { Today, Yesterday, ThisWeek, Earlier }

/// When a page was seen, from here: `offset` is how many seconds the local time is ahead.
pub fn when(at: u64, now: u64, offset: i64) -> When {
    let day = |time: u64| (time as i64 + offset).div_euclid(24 * 3600);
    match day(now) - day(at) {
        ..=0 => When::Today,
        1 => When::Yesterday,
        2..7 => When::ThisWeek,
        _ => When::Earlier,
    }
}

impl Library {
    /// Remembers a visit. Coming back to a page moves it to the top instead of listing it twice.
    pub fn visit(&mut self, page: Page) {
        self.history.retain(|p| p.url != page.url || p.account_id != page.account_id);
        self.history.insert(0, page);
        self.history.truncate(HISTORY_LIMIT);
    }

    pub fn is_favourite(&self, url: &str, account: &str) -> bool {
        self.favourites.iter().any(|p| p.url == url && p.account_id == account)
    }

    pub fn toggle_favourite(&mut self, page: Page) {
        if self.is_favourite(&page.url, &page.account_id) {
            self.favourites.retain(|p| p.url != page.url || p.account_id != page.account_id);
        } else {
            self.favourites.push(page);
        }
    }

    /// Adds the bookmarks of another browser after the favourites, without those that are there. Returns how many were new.
    pub fn import(&mut self, bookmarks: Vec<Bookmark>, account: &str) -> usize {
        let before = self.favourites.len();
        let mut known: HashSet<String> = self.favourites.iter().filter(|p| p.account_id == account).map(|p| p.url.clone()).collect();
        for Bookmark { title, url, folder } in bookmarks {
            if self.favourites.len() < FAVOURITE_LIMIT && known.insert(url.clone()) {
                self.favourites.push(Page { url, title, account_id: account.to_owned(), at: 0, folder });
            }
        }
        self.favourites.len() - before
    }

    pub fn forget_visit(&mut self, url: &str, account: &str) {
        self.history.retain(|p| p.url != url || p.account_id != account);
    }

    pub fn zoom_of(&self, host: &str) -> u16 {
        self.zoom.get(host).copied().filter(|z| ZOOMS.contains(z)).unwrap_or(100)
    }

    /// One step larger or smaller, or back to the normal size with 0.
    pub fn set_zoom(&mut self, host: &str, step: i8) {
        let at = ZOOMS.iter().position(|z| *z == self.zoom_of(host)).unwrap_or_default();
        let next = if step == 0 { 100 } else { ZOOMS[at.saturating_add_signed(step.signum().into()).min(ZOOMS.len() - 1)] };
        if next == 100 {
            self.zoom.remove(host);
        } else {
            self.zoom.insert(host.to_owned(), next);
        }
    }

    /// Favourites first, then the closest and most recent pages.
    pub fn find(&self, query: &str, limit: usize) -> Vec<&Page> {
        let mut found: Vec<(bool, u8, &Page)> = Vec::new();
        for (from_history, page) in self.favourites.iter().map(|p| (false, p)).chain(self.history.iter().map(|p| (true, p))) {
            let known = found.iter().any(|(_, _, p)| p.url == page.url && p.account_id == page.account_id);
            if let (false, Some(rank)) = (known, rank(query, &page.title, &page.url)) {
                found.push((from_history, rank, page));
            }
        }
        found.sort_by_key(|(from_history, rank, _)| (*from_history, *rank));
        found.into_iter().take(limit).map(|(_, _, page)| page).collect()
    }

    pub fn forget_account(&mut self, account: &str) {
        self.favourites.retain(|p| p.account_id != account);
        self.history.retain(|p| p.account_id != account);
    }

    pub fn start_download(&mut self, url: String, path: String) {
        self.downloads.insert(0, Download { url, path, done: None });
        self.downloads.truncate(DOWNLOAD_LIMIT);
    }

    pub fn finish_download(&mut self, url: &str, success: bool) {
        if let Some(download) = self.downloads.iter_mut().find(|d| d.url == url && d.done.is_none()) {
            download.done = Some(success);
        }
    }

    /// Nothing is still downloading when the app starts.
    pub fn repaired(mut self) -> Self {
        for download in &mut self.downloads {
            download.done.get_or_insert(false);
        }
        self
    }
}

/// "photo.png", then "photo (1).png" when the first one is taken.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let name: String = name.chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    let name = match name.trim().trim_matches('.') {
        "" => "download",
        ok => ok,
    };
    if !taken(name) {
        return name.to_owned();
    }
    let (stem, ending) = name.rsplit_once('.').map_or((name, String::new()), |(s, e)| (s, format!(".{e}")));
    (1..).map(|n| format!("{stem} ({n}){ending}")).find(|n| !taken(n)).expect("some number is free")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(title: &str, url: &str) -> Page {
        Page { url: url.into(), title: title.into(), account_id: "a".into(), at: 0, folder: String::new() }
    }

    #[test]
    fn a_page_visited_twice_is_listed_once_at_the_top() {
        let mut lib = Library::default();
        lib.visit(page("One", "https://one.com/"));
        lib.visit(page("Two", "https://two.com/"));
        lib.visit(page("One again", "https://one.com/"));
        assert_eq!(lib.history.iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["One again", "Two"]);
        for i in 0..HISTORY_LIMIT + 5 {
            lib.visit(page("x", &format!("https://x.com/{i}")));
        }
        assert_eq!(lib.history.len(), HISTORY_LIMIT);
    }

    #[test]
    fn favourites_toggle_and_come_first() {
        let mut lib = Library::default();
        lib.visit(page("Rust book", "https://doc.rust-lang.org/book/"));
        lib.visit(page("Rust", "https://www.rust-lang.org/"));
        lib.toggle_favourite(page("Rust book", "https://doc.rust-lang.org/book/"));
        assert_eq!(lib.find("rust", 5).iter().map(|p| p.title.as_str()).collect::<Vec<_>>(), ["Rust book", "Rust"]);
        lib.toggle_favourite(page("Rust book", "https://doc.rust-lang.org/book/"));
        assert!(lib.favourites.is_empty());
    }

    #[test]
    fn bookmarks_come_after_the_favourites_and_only_once() {
        let mut lib = Library::default();
        lib.toggle_favourite(page("Mine", "https://a.example/"));
        let mark = |url: &str, folder: &str| Bookmark { title: "T".into(), url: url.into(), folder: folder.into() };
        let all = vec![mark("https://a.example/", ""), mark("https://b.example/", "Code"), mark("https://b.example/", "Twice")];
        assert_eq!((lib.import(all.clone(), "a"), lib.import(all, "a")), (1, 0));
        assert_eq!(lib.favourites.iter().map(|p| (p.title.as_str(), p.folder.as_str())).collect::<Vec<_>>(), [("Mine", ""), ("T", "Code")]);
    }

    #[test]
    fn each_site_keeps_its_size() {
        let mut lib = Library::default();
        (0..20).for_each(|_| lib.set_zoom("a.com", 1));
        (0..2).for_each(|_| lib.set_zoom("b.com", -1));
        assert_eq!((lib.zoom_of("a.com"), lib.zoom_of("b.com"), lib.zoom_of("c.com")), (300, 80, 100));
        (0..20).for_each(|_| lib.set_zoom("a.com", -1));
        assert_eq!(lib.zoom_of("a.com"), 50);
        lib.set_zoom("a.com", 0);
        lib.set_zoom("b.com", 1);
        lib.set_zoom("b.com", 1);
        assert!(lib.zoom.is_empty());
    }

    #[test]
    fn days_change_at_midnight_here() {
        // 10 January 2026, 00:30 in Paris, which is still the 9th in London.
        let (now, paris) = (1_768_001_400, 3600);
        let hours = |h: u64| now - h * 3600;
        assert_eq!([0, 1, 24, 25, 24 * 6, 24 * 9].map(|h| when(hours(h), now, paris)), [When::Today, When::Yesterday, When::Yesterday, When::ThisWeek, When::ThisWeek, When::Earlier]);
        assert_eq!(when(hours(1), now, 0), When::Today);
        assert_eq!(when(now + 60, now, paris), When::Today);
    }

    #[test]
    fn downloads_never_overwrite_or_leave_the_folder() {
        let taken = ["photo.png", "photo (1).png"];
        assert_eq!(free_name("photo.png", |n| taken.contains(&n)), "photo (2).png");
        assert_eq!(free_name("../../etc/passwd", |_| false), "_.._etc_passwd");
        assert_eq!(free_name("..", |_| false), "download");
        let mut lib = Library::default();
        lib.start_download("u".into(), "p".into());
        assert_eq!(lib.clone().repaired().downloads[0].done, Some(false));
        lib.finish_download("u", true);
        assert_eq!(lib.downloads[0].done, Some(true));
    }
}
