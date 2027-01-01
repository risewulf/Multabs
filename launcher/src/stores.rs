//! The games that Steam and Epic installed, read from the files they keep on the computer.

use crate::library::{Art, Kind, Program};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

/// A game, and the folder it is in, so that its files are not listed a second time.
pub type Installed = (Program, PathBuf);

/// The files of Steam: a name followed by a text, or by more of the same in braces.
#[derive(Debug, Default, PartialEq)]
struct Node {
    text: String,
    inside: Vec<(String, Node)>,
}

impl Node {
    fn read(content: &str) -> Self {
        fn word(letters: &mut std::iter::Peekable<std::str::Chars>) -> Option<String> {
            loop {
                match letters.next()? {
                    '"' => break,
                    sign @ ('{' | '}') => return Some(sign.to_string()),
                    '/' if letters.peek() == Some(&'/') => while letters.next().is_some_and(|letter| letter != '\n') {},
                    _ => {}
                }
            }
            // Marked as a text, so as not to take "{" in a name for a brace.
            let mut text = String::from("\"");
            while let Some(letter) = letters.next() {
                match letter {
                    '"' => break,
                    '\\' => text.extend(letters.next()),
                    letter => text.push(letter),
                }
            }
            Some(text)
        }
        fn fill(node: &mut Node, letters: &mut std::iter::Peekable<std::str::Chars>, depth: usize) {
            while let Some(name) = word(letters).and_then(|word| word.strip_prefix('"').map(str::to_lowercase)) {
                let mut inner = Node::default();
                match word(letters) {
                    Some(text) if text.starts_with('"') => inner.text = text[1..].to_string(),
                    Some(brace) if brace == "{" && depth < 32 => fill(&mut inner, letters, depth + 1),
                    _ => return,
                }
                node.inside.push((name, inner));
            }
        }
        let mut node = Self::default();
        fill(&mut node, &mut content.chars().peekable(), 0);
        node
    }

    fn file(path: &Path) -> Option<Self> {
        Some(Self::read(&String::from_utf8_lossy(&fs::read(path).ok()?)))
    }

    /// Steam does not always use the same capitals.
    fn at(&self, path: &[&str]) -> Option<&Self> {
        path.iter().try_fold(self, |node, name| node.inside.iter().find(|(known, _)| known == name).map(|(_, inner)| inner))
    }

    fn text(&self, name: &str) -> Option<&str> {
        self.at(&[name]).map(|node| node.text.as_str())
    }
}

/// Every game in the libraries of Steam. `root` is the folder of Steam itself.
pub fn steam(root: &Path) -> Vec<Installed> {
    let mut libraries = vec![root.to_path_buf()];
    if let Some(known) = Node::file(&root.join("steamapps/libraryfolders.vdf")) {
        let others = known.inside.iter().flat_map(|(_, all)| &all.inside).filter_map(|(_, library)| library.text("path"));
        libraries.extend(others.map(PathBuf::from));
    }
    let played = steam_time(root);
    let mut games = Vec::new();
    for library in libraries {
        let Ok(files) = fs::read_dir(library.join("steamapps")) else { continue };
        for path in files.flatten().map(|file| file.path()) {
            let is_game = path.extension().is_some_and(|extension| extension == "acf");
            let Some(file) = is_game.then(|| Node::file(&path)).flatten() else { continue };
            let Some(game) = file.at(&["appstate"]) else { continue };
            let (Some(id), Some(name), Some(folder)) = (game.text("appid"), game.text("name"), game.text("installdir")) else { continue };
            // Installed next to the games, for their own use.
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) || ["Steamworks Common", "Proton", "Steam Linux Runtime"].iter().any(|tool| name.starts_with(tool)) {
                continue;
            }
            let (minutes, last) = played.get(id).copied().unwrap_or_default();
            let address = format!("steam://rungameid/{id}");
            let program = Program { key: address.clone(), name: name.trim().into(), open: address.into(), target: None, kind: Kind::Game, art: steam_art(root, id), minutes, last };
            games.push((program, library.join("steamapps/common").join(folder)));
        }
    }
    games
}

/// Minutes played and the last time, for the account used last on this computer.
fn steam_time(root: &Path) -> HashMap<String, (u32, u64)> {
    let accounts = fs::read_dir(root.join("userdata")).into_iter().flatten().flatten().map(|account| account.path().join("config/localconfig.vdf"));
    let latest = accounts.filter_map(|path| Some((path.metadata().ok()?.modified().ok()?, path))).max();
    let Some(file) = latest.and_then(|(_, path)| Node::file(&path)) else { return HashMap::new() };
    let Some(games) = file.at(&["userlocalconfigstore", "software", "valve", "steam", "apps"]) else { return HashMap::new() };
    let number = |game: &Node, name| game.text(name).and_then(|text| text.parse::<u64>().ok()).unwrap_or_default();
    games.inside.iter().map(|(id, game)| (id.clone(), (number(game, "playtime").min(u32::MAX.into()) as u32, number(game, "lastplayed")))).collect()
}

/// The pictures that Steam keeps for its own library. Their place changed over the years.
fn steam_art(root: &Path, id: &str) -> Art {
    let cache = root.join("appcache/librarycache");
    let mut pictures: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(cache.join(id)).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if entry.is_dir() {
            pictures.extend(fs::read_dir(entry).into_iter().flatten().flatten().map(|entry| entry.path()));
        } else {
            pictures.push(entry);
        }
    }
    let find = |names: &[&str]| {
        names.iter().find_map(|name| {
            let old = cache.join(format!("{id}_{name}"));
            pictures.iter().find(|path| path.file_name().is_some_and(|file| file == *name)).cloned().or_else(|| old.is_file().then_some(old))
        })
    };
    Art { poster: find(&["library_600x900.jpg", "library_600x900_2x.jpg", "library_capsule.jpg"]), wide: find(&["library_hero.jpg", "library_hero_2x.jpg"]), logo: find(&["logo.png"]) }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct EpicGame {
    display_name: String,
    install_location: PathBuf,
    app_name: String,
    #[serde(default)]
    launch_executable: String,
    #[serde(default)]
    catalog_namespace: String,
    #[serde(default)]
    catalog_item_id: String,
    #[serde(default)]
    app_categories: Vec<String>,
}

/// Every game of Epic, from the folder where its launcher notes what it installed.
pub fn epic(manifests: &Path) -> Vec<Installed> {
    let files = fs::read_dir(manifests).into_iter().flatten().flatten().map(|file| file.path()).filter(|path| path.extension().is_some_and(|extension| extension == "item"));
    let read = |path: PathBuf| -> Option<Installed> {
        let game: EpicGame = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        // The engine and what is added to a game are noted there too.
        if game.launch_executable.is_empty() || !(game.app_categories.is_empty() || game.app_categories.iter().any(|category| category == "games")) {
            return None;
        }
        let name = if game.catalog_namespace.is_empty() || game.catalog_item_id.is_empty() { game.app_name } else { format!("{}%3A{}%3A{}", game.catalog_namespace, game.catalog_item_id, game.app_name) };
        let address = format!("com.epicgames.launcher://apps/{name}?action=launch&silent=true");
        let target = Some(game.install_location.join(game.launch_executable));
        Some((Program { key: address.clone(), name: game.display_name, open: address.into(), target, kind: Kind::Game, ..Default::default() }, game.install_location))
    };
    files.filter_map(read).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::tests::Folder;

    #[test]
    fn reads_the_files_of_steam() {
        let file = Node::read("\"Racine\"\n{\n\t// une note \"fausse\"\n\t\"Chemin\"\t\t\"D:\\\\Jeux {1}\"\n\t\"Vide\" \"\"\n\t\"Dedans\" { \"a\" \"dit \\\"oui\\\"\" }\n}\n");
        assert_eq!(file.at(&["racine"]).unwrap().text("chemin"), Some("D:\\Jeux {1}"));
        assert_eq!(file.at(&["racine"]).unwrap().text("vide"), Some(""));
        assert_eq!(file.at(&["racine", "dedans"]).unwrap().text("a"), Some("dit \"oui\""));
        // Broken files give what can be read, and do not stop anything.
        for broken in ["", "}", "\"a\" {", "\"a\" \"b", "\"a\" } {", &"\"a\" {".repeat(10_000)] {
            Node::read(broken);
        }
    }

    #[test]
    fn finds_the_games_of_steam() {
        let folder = Folder::new("steam");
        let other = folder.0.join("autre");
        let path = other.to_string_lossy().replace('\\', "\\\\");
        folder.file("steamapps/libraryfolders.vdf", &format!("\"libraryfolders\" {{ \"contentstatsid\" \"1\" \"0\" {{ \"path\" \"{path}\" }} }}"));
        folder.file("steamapps/appmanifest_10.acf", "\"AppState\" { \"appid\" \"10\" \"name\" \"Nébula\" \"installdir\" \"Nebula\" }");
        folder.file("steamapps/appmanifest_228980.acf", "\"AppState\" { \"appid\" \"228980\" \"name\" \"Steamworks Common Redistributables\" \"installdir\" \"x\" }");
        folder.file("autre/steamapps/appmanifest_20.acf", "\"AppState\" { \"appid\" \"20\" \"name\" \"Donjon\" \"installdir\" \"Donjon\" }");
        folder.file("autre/steamapps/appmanifest_30.acf", "\"AppState\" {");
        folder.file("userdata/1/config/localconfig.vdf", "\"UserLocalConfigStore\" { \"Software\" { \"Valve\" { \"Steam\" { \"apps\" { \"10\" { \"LastPlayed\" \"1700000000\" \"Playtime\" \"95\" } } } } } }");
        let poster = folder.file("appcache/librarycache/10/abc/library_600x900.jpg", "");
        let wide = folder.file("appcache/librarycache/20_library_hero.jpg", "");
        let mut games = steam(&folder.0);
        games.sort_by(|a, b| a.0.key.cmp(&b.0.key));
        assert_eq!(games.len(), 2);
        let (game, place) = &games[0];
        assert_eq!((game.name.as_str(), game.key.as_str(), game.minutes, game.last), ("Nébula", "steam://rungameid/10", 95, 1_700_000_000));
        assert_eq!(place, &folder.0.join("steamapps/common/Nebula"));
        assert_eq!(game.art, Art { poster: Some(poster), wide: None, logo: None });
        assert_eq!(games[1].0.art.wide, Some(wide));
        assert!(steam(&folder.0.join("rien")).is_empty());
    }

    #[test]
    fn finds_the_games_of_epic() {
        let folder = Folder::new("epic");
        folder.file("a.item", r#"{ "DisplayName": "Lagune", "InstallLocation": "D:\\Epic\\Lagune", "LaunchExecutable": "bin/lagune.exe", "AppName": "Lag", "CatalogNamespace": "n", "CatalogItemId": "i", "AppCategories": ["public", "games"] }"#);
        folder.file("b.item", r#"{ "DisplayName": "Moteur", "InstallLocation": "D:\\UE", "LaunchExecutable": "ue.exe", "AppName": "UE", "AppCategories": ["engines"] }"#);
        folder.file("c.item", "{");
        let games = epic(&folder.0);
        assert_eq!(games.len(), 1);
        assert_eq!(games[0].0.key, "com.epicgames.launcher://apps/n%3Ai%3ALag?action=launch&silent=true");
        assert_eq!(games[0].0.name, "Lagune");
    }
}
