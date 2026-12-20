//! Bookmarks of other browsers: the file Chrome and its cousins keep, or the page every browser can export.

use crate::address::is_web;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
    /// The folder it is in, or nothing at the top.
    pub folder: String,
}

const TITLE: usize = 200;
const DEEPEST: usize = 40;

fn short(text: &str, limit: usize) -> String {
    text.trim().chars().take(limit).collect()
}

/// The "Bookmarks" file of Chrome, Edge, Brave, Vivaldi and Opera.
pub fn from_browser(json: &str) -> Vec<Bookmark> {
    let mut found = Vec::new();
    let Ok(file) = serde_json::from_str::<Value>(json) else { return found };
    // The bar first, as its owner sees it first.
    for root in ["bookmark_bar", "other", "synced"] {
        walk(&file["roots"][root], "", 0, &mut found);
    }
    found
}

fn walk(node: &Value, folder: &str, depth: usize, found: &mut Vec<Bookmark>) {
    for child in node["children"].as_array().into_iter().flatten() {
        let name = child["name"].as_str().unwrap_or_default();
        match child["url"].as_str() {
            Some(url) if is_web(url) => found.push(Bookmark { title: short(name, TITLE), url: url.to_owned(), folder: folder.to_owned() }),
            None if depth < DEEPEST => walk(child, &short(name, 60), depth + 1, found),
            _ => {}
        }
    }
}

/// The page that Firefox, Safari and the others export. It is old HTML whose tags are rarely closed.
pub fn from_page(html: &str) -> Vec<Bookmark> {
    let mut found = Vec::new();
    let (mut folders, mut next): (Vec<String>, String) = (Vec::new(), String::new());
    let mut parts = html.split('<');
    parts.next();
    for part in parts {
        let Some((tag, text)) = part.split_once('>') else { continue };
        let name = tag.split_whitespace().next().unwrap_or_default().to_ascii_uppercase();
        match name.as_str() {
            "H3" => next = short(&plain(text), 60),
            "DL" => folders.push(std::mem::take(&mut next)),
            "/DL" => drop(folders.pop()),
            "A" => {
                let url = attribute(tag, "href").map(plain).unwrap_or_default();
                if is_web(&url) {
                    found.push(Bookmark { title: short(&plain(text), TITLE), url, folder: folders.last().cloned().unwrap_or_default() });
                }
            }
            _ => {}
        }
    }
    found
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let at = tag.to_ascii_lowercase().find(&format!("{name}=\""))? + name.len() + 2;
    tag.get(at..)?.split('"').next()
}

fn plain(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(list: &[Bookmark]) -> Vec<(&str, &str, &str)> {
        list.iter().map(|b| (b.title.as_str(), b.url.as_str(), b.folder.as_str())).collect()
    }

    #[test]
    fn the_file_of_chrome_is_read_with_its_folders() {
        let file = r#"{"checksum":"x","roots":{
            "other":{"children":[{"name":"Later","type":"url","url":"https://later.example/"}],"name":"Other bookmarks","type":"folder"},
            "bookmark_bar":{"children":[
                {"name":" News ","type":"url","url":"https://news.example/?a=1&b=2"},
                {"name":"Code","type":"folder","children":[{"name":"Rust","type":"url","url":"https://www.rust-lang.org/"},{"name":"Run","type":"url","url":"javascript:alert(1)"},{"name":"Settings","type":"url","url":"chrome://settings/"}]}
            ],"name":"Bookmarks bar","type":"folder"},"sync_transaction_version":"1"},"version":1}"#;
        assert_eq!(marks(&from_browser(file)), [
            ("News", "https://news.example/?a=1&b=2", ""), ("Rust", "https://www.rust-lang.org/", "Code"), ("Later", "https://later.example/", ""),
        ]);
        assert!(from_browser("{}").is_empty() && from_browser("not a file").is_empty());
    }

    #[test]
    fn an_exported_page_is_read_with_its_folders() {
        let page = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
            <META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8"><TITLE>Bookmarks</TITLE><H1>Bookmarks Menu</H1>
            <DL><p>
                <DT><A HREF="https://a.example/?x=1&amp;y=2" ADD_DATE="1">Tom &amp; Jerry &lt;3</A>
                <DT><H3 ADD_DATE="1">Cuisine</H3>
                <DL><p>
                    <DT><a href="https://levain.example/">Levain</a>
                    <DT><A HREF="place:sort=8">Recent</A>
                </DL><p>
                <DT><A HREF="https://b.example/">B</A>
            </DL>"#;
        assert_eq!(marks(&from_page(page)), [
            ("Tom & Jerry <3", "https://a.example/?x=1&y=2", ""), ("Levain", "https://levain.example/", "Cuisine"), ("B", "https://b.example/", ""),
        ]);
        assert!(from_page("").is_empty() && from_page("<<<a href=\">").is_empty());
    }
}
