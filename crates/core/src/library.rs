//! Favourites, history and downloads.

use crate::catalog::rank;
use serde::{Deserialize, Serialize};

const HISTORY_LIMIT: usize = 3000;
const DOWNLOAD_LIMIT: usize = 100;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub url: String,
    pub title: String,
    pub account_id: String,
    /// Seconds since 1970.
    #[serde(default)]
    pub at: u64,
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
        Page { url: url.into(), title: title.into(), account_id: "a".into(), at: 0 }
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
