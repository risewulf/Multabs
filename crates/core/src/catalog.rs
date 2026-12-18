//! The sites Multabs knows by name.

use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
pub struct Site {
    pub id: String,
    pub name: String,
    pub url: String,
    pub category: Category,
    pub color: String,
    /// Outline of the logo in a 24 by 24 box.
    pub path: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Category { Social, Messaging, Mail, Dev, Ai, Work, Video, Music, Games, Shops }

impl Category {
    pub const ALL: [Self; 10] = [
        Self::Social, Self::Messaging, Self::Mail, Self::Dev, Self::Ai, Self::Work, Self::Video, Self::Music, Self::Games, Self::Shops,
    ];
}

pub static SITES: LazyLock<Vec<Site>> =
    LazyLock::new(|| serde_json::from_str(include_str!("catalog.json")).expect("the catalogue is checked by a test"));

pub const COLORS: [&str; 8] = ["#FF5C38", "#F2B01E", "#3DBE7B", "#22B8C7", "#4C8DFF", "#F0649B", "#9BC53D", "#8E99A8"];

pub fn site(id: &str) -> Option<&'static Site> {
    SITES.iter().find(|s| s.id == id)
}

/// Lower case, without the accents French keyboards make easy to add or forget.
pub fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

/// How well a name answers a query: the start of the name, the start of a word, then anywhere.
pub fn rank(query: &str, name: &str, address: &str) -> Option<u8> {
    let (query, name) = (plain(query.trim()), plain(name));
    if name.starts_with(&query) {
        Some(0)
    } else if name.contains(&format!(" {query}")) {
        Some(1)
    } else if name.contains(&query) {
        Some(2)
    } else {
        address.to_lowercase().contains(&query).then_some(3)
    }
}

pub fn search(query: &str, category: Option<Category>) -> Vec<&'static Site> {
    let pool = SITES.iter().filter(|s| category.is_none_or(|c| s.category == c));
    if query.trim().is_empty() {
        return pool.collect();
    }
    let mut found: Vec<_> = pool.filter_map(|s| rank(query, &s.name, &s.url).map(|r| (r, s))).collect();
    found.sort_by_key(|(rank, _)| *rank);
    found.into_iter().map(|(_, site)| site).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::normalize;

    #[test]
    fn every_entry_is_usable() {
        assert!(SITES.len() > 100);
        let mut ids: Vec<_> = SITES.iter().map(|s| &s.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), SITES.len());
        for site in SITES.iter() {
            assert!(normalize(&site.url).is_some(), "{}", site.name);
            assert!(site.color.len() == 7 && site.color.starts_with('#'), "{}", site.name);
        }
        assert!(Category::ALL.iter().all(|c| SITES.iter().any(|s| s.category == *c)));
    }

    #[test]
    fn the_closest_name_comes_first() {
        assert_eq!(search("GIT", None)[0].id, "github");
        assert_eq!(search("chat", None)[0].id, "chatgpt");
        assert!(search("zzzz", None).is_empty());
        assert!(search("", Some(Category::Dev)).iter().all(|s| s.category == Category::Dev));
        assert_eq!(plain("Éléments Reçus"), "elements recus");
    }
}
