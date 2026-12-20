//! A file with the accounts, spaces, groups, favourites and settings, to find them again on another computer.
//! Never the sessions, the history or the keys: the file would open every account to whoever finds it.

use crate::{
    address, catalog,
    library::{Library, Page},
    settings::Settings,
    workspace::{Account, Group, Space, View, Workspace},
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

const FORMAT: u32 = 1;

#[derive(Debug, Serialize, Deserialize)]
pub struct Backup {
    /// Version of the format. Also what tells this file from any other.
    multabs: u32,
    accounts: Vec<Account>,
    #[serde(default)]
    groups: Vec<Group>,
    #[serde(default)]
    spaces: Vec<Space>,
    #[serde(default)]
    favourites: Vec<Page>,
    #[serde(default)]
    settings: Settings,
}

impl Backup {
    pub fn of(workspace: &Workspace, library: &Library, settings: &Settings) -> Self {
        Self {
            multabs: FORMAT,
            accounts: workspace.accounts.iter().filter(|a| !a.is_browser()).cloned().collect(),
            groups: workspace.groups.clone(),
            spaces: workspace.spaces.iter().map(|s| Space { view: View::default(), ..s.clone() }).collect(),
            favourites: library.favourites.clone(),
            settings: settings.clone(),
        }
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).expect("a backup is plain data")
    }

    /// Reads a file. It can come from anywhere, so anything odd in it is dropped.
    pub fn read(text: &str) -> Option<Self> {
        let mut backup: Self = serde_json::from_str(text).ok().filter(|b: &Self| b.multabs == FORMAT)?;
        backup.accounts.retain(|a| !a.id.is_empty() && !a.name.is_empty() && !a.is_browser() && address::is_web(&a.url));
        for account in &mut backup.accounts {
            account.name = account.name.chars().take(60).collect();
            if !catalog::COLORS.contains(&account.color.as_str()) {
                account.color = catalog::COLORS[0].into();
            }
            account.icon = account.icon.take().filter(|i| i.starts_with("data:image/"));
        }
        backup.spaces.retain(|s| !s.id.is_empty() && !s.name.is_empty());
        for space in &mut backup.spaces {
            space.name = space.name.chars().take(30).collect();
            if !catalog::COLORS.contains(&space.color.as_str()) {
                space.color = catalog::COLORS[0].into();
            }
        }
        backup.favourites.retain(|p| address::is_web(&p.url));
        backup.settings = backup.settings.repaired();
        Some(backup)
    }

    /// Adds what is missing. What is already here stays as it is. Returns how many accounts were added.
    pub fn restore(self, workspace: &mut Workspace, library: &mut Library, settings: &mut Settings) -> usize {
        let known: HashSet<String> = workspace.accounts.iter().map(|a| a.id.clone()).collect();
        let before = workspace.accounts.len();
        workspace.accounts.extend(self.accounts.into_iter().filter(|a| !known.contains(&a.id)));
        let added = workspace.accounts.len() - before;
        for group in self.groups {
            if !workspace.groups.iter().any(|g| g.id == group.id) {
                workspace.save_group(group);
            }
        }
        for space in self.spaces {
            if !workspace.spaces.iter().any(|s| s.id == space.id) {
                workspace.save_space(space);
            }
        }
        for page in self.favourites {
            if workspace.account(&page.account_id).is_some() && !library.is_favourite(&page.url, &page.account_id) {
                library.favourites.push(page);
            }
        }
        *settings = self.settings;
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{settings::Theme, workspace::Tab};

    fn full() -> (Workspace, Library, Settings) {
        let mut ws = Workspace::default().with_browser("Browser");
        ws.accounts.push(Account {
            id: "a".into(), site_id: Some("discord".into()), url: "https://discord.com/app".into(), name: "Gaming".into(), color: "#3DBE7B".into(),
            icon: None, muted: true, quiet: false,
        });
        ws.tabs.push(Tab::new("t".into(), "a", "https://discord.com/channels/secret"));
        ws.save_space(Space { id: "s".into(), name: "Games".into(), color: "#3DBE7B".into(), accounts: vec!["a".into()], view: View::default() });
        ws.enter(Some("s"));
        ws.save_group(Group { id: "g".into(), name: "Play".into(), accounts: vec!["a".into(), "browser".into()] });
        let page = |url: &str| Page { url: url.into(), title: "T".into(), account_id: "browser".into(), at: 1, folder: String::new() };
        let mut library = Library::default();
        library.visit(page("https://private.example/"));
        library.toggle_favourite(page("https://liked.example/"));
        (ws, library, Settings { theme: Theme::Dark, ..Default::default() })
    }

    #[test]
    fn another_computer_gets_everything_but_the_private_parts() {
        let (ws, library, settings) = full();
        let text = Backup::of(&ws, &library, &settings).to_text();
        assert!(!text.contains("secret") && !text.contains("private.example"), "{text}");

        let (mut ws2, mut library2, mut settings2) = (Workspace::default().with_browser("Navigateur"), Library::default(), Settings::default());
        assert_eq!(Backup::read(&text).unwrap().restore(&mut ws2, &mut library2, &mut settings2), 1);
        assert_eq!((ws2.accounts.len(), &ws2.groups, &library2.favourites, settings2.theme), (2, &ws.groups, &library.favourites, Theme::Dark));
        assert_eq!(Backup::read(&text).unwrap().restore(&mut ws2, &mut library2, &mut settings2), 0);
        assert_eq!((ws2.accounts.len(), ws2.groups.len(), ws2.spaces.len(), library2.favourites.len()), (2, 1, 1, 1));
        assert_eq!((ws2.spaces[0].accounts.as_slice(), &ws2.space), (["a".to_owned()].as_slice(), &None));
    }

    #[test]
    fn odd_files_are_refused_or_cleaned() {
        for bad in ["", "{}", "[]", r#"{"multabs":99,"accounts":[]}"#] {
            assert!(Backup::read(bad).is_none(), "{bad}");
        }
        let odd = r#"{"multabs":1,"accounts":[
            {"id":"x","url":"javascript:alert(1)","name":"X","color":"red"},
            {"id":"y","url":"https://ok.example/","name":"Y","color":"red;background:url(//evil)","icon":"https://evil.example/i.png"}]}"#;
        let backup = Backup::read(odd).unwrap();
        assert_eq!(backup.accounts.len(), 1);
        assert_eq!((backup.accounts[0].color.as_str(), &backup.accounts[0].icon), (catalog::COLORS[0], &None));
    }
}
