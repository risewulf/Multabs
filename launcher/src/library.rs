//! What the launcher knows about the programs: how they are sorted, found and remembered.
//! Nothing here needs Windows, so that it can be tested anywhere.

use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

/// How deep to look in a folder. Enough for a folder of games, each in its own folders.
const DEPTH: usize = 8;

/// Folders full of programs that nobody starts by hand.
const SKIPPED: [&str; 5] = ["$recycle.bin", "system volume information", "node_modules", ".git", "windowsapps"];

/// Programs that come with others and are never started by hand.
const HELPERS: [&str; 22] = [
    "unins", "désinstall", "desinstall", "crashhandler", "crashpad", "crashreport", "crashsender", "bugreport", "errorreport", "vcredist", "vc_redist", "vc-redist", "dxsetup",
    "dxwebsetup", "dotnetfx", "ndp4", "oalinst", "ue4prereq", "ueprereq", "easyanticheat_setup", "notification_helper", "elevation_service",
];

/// Where games are installed, by their stores or by hand.
const GAMES: [&str; 14] = [
    "\\steamapps\\common\\", "\\epic games\\", "\\riot games\\", "\\gog games\\", "\\gog galaxy\\games\\", "\\ubisoft game launcher\\games\\", "\\ea games\\", "\\origin games\\", "\\xboxgames\\",
    "\\rockstar games\\", "\\games\\", "\\jeux\\", "\\.minecraft\\", "\\minecraft launcher\\",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Program,
    Game,
    Installer,
    /// Comes with Windows.
    Windows,
    /// Uninstallers, crash reporters and the like: hidden, unless asked for.
    Helper,
}

/// The pictures of a game.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Art {
    /// Taller than wide.
    pub poster: Option<PathBuf>,
    /// For the whole width of the screen, without words.
    pub wide: Option<PathBuf>,
    /// The name of the game, drawn.
    pub logo: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    /// The same for a program and for a shortcut to it. What the user chose is kept under it.
    pub key: String,
    pub name: String,
    /// What to open: the program, or the shortcut with its own settings.
    pub open: PathBuf,
    /// Where the program really is. None for the games of Steam and Epic, which are links.
    pub target: Option<PathBuf>,
    pub kind: Kind,
    pub art: Art,
    /// What its store knows of the time spent in it, and when it was last open, in seconds since 1970.
    pub minutes: u32,
    pub last: u64,
}

/// What a shortcut leads to.
pub struct Shortcut {
    pub target: PathBuf,
    pub arguments: String,
}

impl Program {
    /// None for a file that starts nothing. `resolve` reads a .lnk file.
    pub fn read(path: &Path, windows: &Path, resolve: impl Fn(&Path) -> Option<Shortcut>) -> Option<Self> {
        let name = path.file_stem()?.to_string_lossy().trim().to_string();
        let (key, target) = match extension(path).as_str() {
            "exe" => (lower(path), Some(path.to_path_buf())),
            "lnk" => {
                let link = resolve(path)?;
                if extension(&link.target) != "exe" {
                    return None;
                }
                let arguments = link.arguments.trim();
                let key = if arguments.is_empty() { lower(&link.target) } else { format!("{}|{arguments}", lower(&link.target)) };
                (key, Some(link.target))
            }
            "url" => (game_link(&String::from_utf8_lossy(&fs::read(path).ok()?))?, None),
            _ => return None,
        };
        let kind = kind(&name, target.as_deref(), windows);
        Some(Self { key, name, open: path.to_path_buf(), target, kind, ..Self::default() })
    }
}

/// The address in a .url file, if it opens a game rather than a web page.
fn game_link(content: &str) -> Option<String> {
    let address = content.lines().find_map(|line| line.trim().strip_prefix("URL="))?.trim();
    let scheme = address.split_once("://")?.0.to_lowercase();
    matches!(scheme.as_str(), "steam" | "com.epicgames.launcher" | "uplay" | "goggalaxy" | "battlenet").then(|| address.to_string())
}

fn kind(name: &str, target: Option<&Path>, windows: &Path) -> Kind {
    let name = name.to_lowercase();
    let file = target.map(file_name).unwrap_or_default();
    if HELPERS.iter().any(|word| name.starts_with(word) || file.starts_with(word) || (word.len() > 6 && (name.contains(word) || file.contains(word)))) {
        return Kind::Helper;
    }
    // Some installed programs leave the file their shortcut points to in Windows\Installer.
    if let Some(target) = target.map(lower)
        && let windows = lower(windows)
        && let Some(rest) = target.strip_prefix(&windows)
        && rest.starts_with('\\')
        && !rest.starts_with("\\installer\\")
    {
        return Kind::Windows;
    }
    if is_installer(&name) || is_installer(&file) {
        return Kind::Installer;
    }
    // The links are only those of game stores, and the app of a store is not a game.
    let is_game = target.is_none_or(|target| {
        let path = lower(target);
        GAMES.iter().any(|folder| path.contains(folder)) && !path.contains("\\launcher\\") && !path.contains("socialclub")
    });
    if is_game { Kind::Game } else { Kind::Program }
}

/// "Setup", "VLC-3.0-setup-x64" or "DiscordSetup", but not "Setupper".
fn is_installer(name: &str) -> bool {
    name.split(|c: char| !c.is_alphabetic()).any(|word| matches!(word, "install" | "installateur") || word.ends_with("setup") || word.ends_with("installer"))
}

/// Every program in a folder. Links to other folders are not followed, since they can go round in circles.
pub fn walk(folder: &Path, windows: &Path, found: &mut dyn FnMut(&Path)) {
    fn look(folder: &Path, depth: usize, windows: &str, found: &mut dyn FnMut(&Path)) {
        let Ok(entries) = fs::read_dir(folder) else { return };
        let mut folders = Vec::new();
        for entry in entries.flatten() {
            let (path, Ok(kind)) = (entry.path(), entry.file_type()) else { continue };
            if kind.is_file() && is_program(&path) {
                found(&path);
            } else if kind.is_dir() && !SKIPPED.contains(&entry.file_name().to_string_lossy().to_lowercase().as_str()) && lower(&path) != windows {
                folders.push(path);
            }
        }
        if depth > 0 {
            folders.iter().for_each(|folder| look(folder, depth - 1, windows, found));
        }
    }
    look(folder, DEPTH, &lower(windows), found);
}

pub fn is_program(path: &Path) -> bool {
    matches!(extension(path).as_str(), "exe" | "lnk" | "url")
}

fn extension(path: &Path) -> String {
    path.extension().map(|extension| extension.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Cut by hand, since only Windows knows that "\" separates folders, and the tests also run elsewhere.
fn file_name(path: &Path) -> String {
    let path = lower(path);
    path.rsplit(['\\', '/']).next().unwrap_or_default().to_string()
}

fn lower(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

/// Keeps the first of the programs that are the same, so the names of the Start menu win when it is read first.
#[derive(Clone, Default)]
pub struct Found {
    pub programs: Vec<Program>,
    keys: HashSet<String>,
    /// The folders of the games that their store told about.
    covered: Vec<String>,
}

impl Found {
    /// A game told by its store, and its folder. What is in the folder is then not listed.
    pub fn add_game(&mut self, program: Program, folder: &Path) {
        let folder = lower(folder).replace('/', "\\");
        self.covered.push(format!("{}\\", folder.trim_end_matches('\\')));
        if self.keys.insert(program.key.clone()) {
            self.programs.push(program);
        }
    }

    pub fn add(&mut self, program: Program) {
        if program.target.as_deref().map(lower).is_some_and(|target| self.covered.iter().any(|folder| target.starts_with(folder))) {
            return;
        }
        // The desktop and the Start menu often have the same shortcut, with other arguments.
        let same = program.target.as_deref().map(|target| format!("{}>{}", lower(target), program.name.to_lowercase()));
        if self.keys.contains(&program.key) || same.as_ref().is_some_and(|same| self.keys.contains(same)) {
            return;
        }
        self.keys.insert(program.key.clone());
        self.keys.extend(same);
        self.programs.push(program);
    }
}

/// What the user decided about a program.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub favourite: bool,
    /// None until the user decides: helpers are then hidden, and the others shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
    /// None until the user decides: the place of the program then tells.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game: Option<bool>,
    pub launches: u32,
    /// Time spent in it when started from here.
    pub minutes: u32,
    /// A picture chosen by the user.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poster: Option<PathBuf>,
    /// In seconds since 1970, 0 for never.
    pub last: u64,
}

/// Everything that is kept on disk.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memory {
    /// Searched for programs, besides the Start menu, the desktop and the downloads.
    pub folders: Vec<PathBuf>,
    /// Programs added one by one.
    pub added: Vec<PathBuf>,
    pub choices: HashMap<String, Choice>,
    /// The name of the colours of the window.
    pub look: String,
    /// In a window rather than on the whole screen.
    pub windowed: bool,
}

impl Memory {
    /// A file that cannot be understood is put aside rather than overwritten.
    pub fn load(path: &Path) -> io::Result<Self> {
        let content = match fs::read(path) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            content => content?,
        };
        serde_json::from_slice(&content).or_else(|_| fs::rename(path, path.with_extension("illisible.json")).map(|()| Self::default()))
    }

    /// Written next to the old one first, so that a power cut leaves one of the two whole.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("nouveau.json");
        fs::write(&new, serde_json::to_vec_pretty(self)?)?;
        fs::rename(new, path)
    }

    /// Remembers a folder or a program, and tells whether it is new. None if it is neither.
    pub fn add(&mut self, path: &Path) -> Option<bool> {
        let list = if path.is_dir() {
            &mut self.folders
        } else if is_program(path) {
            &mut self.added
        } else {
            return None;
        };
        let new = !list.iter().any(|known| lower(known) == lower(path));
        if new {
            list.push(path.to_path_buf());
        }
        Some(new)
    }

    pub fn choice(&mut self, program: &Program) -> &mut Choice {
        self.choices.entry(program.key.clone()).or_default()
    }

    pub fn name<'a>(&'a self, program: &'a Program) -> &'a str {
        self.choices.get(&program.key).and_then(|choice| choice.name.as_deref()).unwrap_or(&program.name)
    }

    pub fn is_favourite(&self, program: &Program) -> bool {
        self.choices.get(&program.key).is_some_and(|choice| choice.favourite)
    }

    pub fn is_hidden(&self, program: &Program) -> bool {
        self.choices.get(&program.key).and_then(|choice| choice.hidden).unwrap_or(program.kind == Kind::Helper)
    }

    pub fn is_game(&self, program: &Program) -> bool {
        self.choices.get(&program.key).and_then(|choice| choice.game).unwrap_or(program.kind == Kind::Game)
    }

    /// Times it was started from here, and when it was last open.
    fn usage(&self, program: &Program) -> (u32, u64) {
        let (launches, last) = self.choices.get(&program.key).map(|choice| (choice.launches, choice.last)).unwrap_or_default();
        (launches, last.max(program.last))
    }

    pub fn last(&self, program: &Program) -> u64 {
        self.usage(program).1
    }

    /// The store counts everything. Without one, only what was started from here is known.
    pub fn minutes(&self, program: &Program) -> u32 {
        program.minutes.max(self.choices.get(&program.key).map_or(0, |choice| choice.minutes))
    }

    pub fn poster<'a>(&'a self, program: &'a Program) -> Option<&'a PathBuf> {
        self.choices.get(&program.key).and_then(|choice| choice.poster.as_ref()).or(program.art.poster.as_ref())
    }

    /// The places, in `programs`, of those to show, in order.
    pub fn show(&self, programs: &[Program], section: Section, search: &str) -> Vec<usize> {
        let words: Vec<String> = search.split_whitespace().map(plain).collect();
        let name = |i: usize| plain(self.name(&programs[i]));
        let all = 0..programs.len();
        if words.is_empty() {
            let mut shown: Vec<usize> = all.filter(|&i| self.belongs(&programs[i], section)).collect();
            match section {
                Section::Recent => shown.sort_by_key(|&i| Reverse(self.usage(&programs[i]).1)),
                _ => shown.sort_by_cached_key(|&i| name(i)),
            }
            return shown;
        }
        // A search looks everywhere, except in what is hidden, unless that is what is on screen.
        let hidden = section == Section::Hidden;
        let mut shown: Vec<(u8, Reverse<u32>, String, usize)> = all
            .filter(|&i| self.is_hidden(&programs[i]) == hidden)
            .filter_map(|i| {
                let (name, file) = (name(i), plain(&file_name(programs[i].target.as_deref().unwrap_or(&programs[i].open))));
                let rank = if words.iter().all(|word| name.contains(word)) {
                    if name.starts_with(&words[0]) { 0 } else if name.split(' ').any(|part| part.starts_with(&words[0])) { 1 } else { 2 }
                } else if words.iter().all(|word| name.contains(word) || file.contains(word)) {
                    3
                } else {
                    return None;
                };
                Some((rank, Reverse(self.usage(&programs[i]).0), name, i))
            })
            .collect();
        shown.sort();
        shown.into_iter().map(|(.., i)| i).collect()
    }

    pub fn count(&self, programs: &[Program], section: Section) -> usize {
        programs.iter().filter(|program| self.belongs(program, section)).count()
    }

    fn belongs(&self, program: &Program, section: Section) -> bool {
        if self.is_hidden(program) {
            return section == Section::Hidden;
        }
        match section {
            Section::Home => self.is_game(program) || matches!(program.kind, Kind::Program | Kind::Game | Kind::Helper),
            Section::Programs => !self.is_game(program) && matches!(program.kind, Kind::Program | Kind::Game | Kind::Helper),
            Section::Games => self.is_game(program),
            Section::Favourites => self.is_favourite(program),
            Section::Recent => self.usage(program).1 > 0,
            Section::Installers => program.kind == Kind::Installer,
            Section::Windows => program.kind == Kind::Windows,
            Section::Hidden => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section { Home, Games, Programs, Favourites, Recent, Installers, Windows, Hidden }

impl Section {
    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "Accueil",
            Self::Games => "Jeux",
            Self::Programs => "Programmes",
            Self::Favourites => "Favoris",
            Self::Recent => "Récents",
            Self::Installers => "Installateurs",
            Self::Windows => "Outils Windows",
            Self::Hidden => "Masqués",
        }
    }
}

/// "45 min de jeu" or "12 h de jeu". None for less than a minute.
pub fn time_spent(minutes: u32) -> Option<String> {
    match minutes {
        0 => None,
        1..60 => Some(format!("{minutes} min de jeu")),
        _ => Some(format!("{} h de jeu", minutes / 60)),
    }
}

/// How long ago something was, from a number of seconds.
pub fn ago(seconds: u64) -> String {
    let (hours, days) = (seconds / 3600, seconds / 86_400);
    match days {
        0 if hours == 0 => "à l'instant".into(),
        0 => format!("il y a {hours} h"),
        1 => "hier".into(),
        2..60 => format!("il y a {days} jours"),
        60..730 => format!("il y a {} mois", days / 30),
        _ => format!("il y a {} ans", days / 365),
    }
}

/// Without capitals or accents, so that "elan" finds "Élan".
fn plain(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' | 'í' => 'i',
            'ô' | 'ö' | 'ó' | 'õ' => 'o',
            'ù' | 'û' | 'ü' | 'ú' => 'u',
            c => c,
        })
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A folder of its own for each test, removed at the end.
    pub struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("lanceur-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        pub fn file(&self, name: &str, content: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, content).unwrap();
            path
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn program(name: &str, kind: Kind) -> Program {
        let path = PathBuf::from(format!("C:\\{name}.exe"));
        Program { key: lower(&path), name: name.into(), open: path.clone(), target: Some(path), kind, ..Default::default() }
    }

    fn names(memory: &Memory, programs: &[Program], section: Section, search: &str) -> Vec<String> {
        memory.show(programs, section, search).into_iter().map(|i| memory.name(&programs[i]).to_string()).collect()
    }

    #[test]
    fn sorts_the_kinds() {
        let kind = |name: &str, target: &str| super::kind(name, Some(Path::new(target)), Path::new("C:\\Windows"));
        assert_eq!(kind("Discord", "C:\\Discord.exe"), Kind::Program);
        assert_eq!(kind("DiscordSetup", "x"), Kind::Installer);
        assert_eq!(kind("vlc-3.0.20-win64-setup", "x"), Kind::Installer);
        assert_eq!(kind("Git-Installer_64", "x"), Kind::Installer);
        assert_eq!(kind("Jeu", "C:\\Jeu\\setup.exe"), Kind::Installer);
        assert_eq!(kind("Setupper", "x"), Kind::Program);
        assert_eq!(kind("unins000", "x"), Kind::Helper);
        assert_eq!(kind("Désinstaller VLC", "x"), Kind::Helper);
        assert_eq!(kind("UnityCrashHandler64", "x"), Kind::Helper);
        assert_eq!(kind("Unity", "x"), Kind::Program);
        assert_eq!(kind("Bloc-notes", "C:\\WINDOWS\\system32\\notepad.exe"), Kind::Windows);
        assert_eq!(kind("LibreOffice", "C:\\Windows\\Installer\\{1}\\soffice.exe"), Kind::Program);
        assert_eq!(kind("Portal", "D:\\Steam\\steamapps\\common\\Portal\\portal.exe"), Kind::Game);
        assert_eq!(kind("Snake", "D:\\Jeux\\snake.exe"), Kind::Game);
        assert_eq!(kind("Steam", "C:\\Program Files (x86)\\Steam\\steam.exe"), Kind::Program);
        assert_eq!(kind("Epic Games Launcher", "C:\\Program Files\\Epic Games\\Launcher\\Portal\\EpicGamesLauncher.exe"), Kind::Program);
        assert_eq!(super::kind("Fortnite", None, Path::new("C:\\Windows")), Kind::Game);
        assert_eq!(kind("Faux", "C:\\WindowsApps\\faux.exe"), Kind::Program);
    }

    #[test]
    fn a_shortcut_and_its_program_are_one() {
        let windows = Path::new("C:\\Windows");
        let resolve = |arguments: &'static str| move |_: &Path| Some(Shortcut { target: "C:\\Jeux\\Jeu.EXE".into(), arguments: arguments.into() });
        let read = |path: &str, arguments| Program::read(Path::new(path), windows, resolve(arguments)).unwrap();
        let mut found = Found::default();
        found.add(read("Mon jeu.lnk", ""));
        found.add(read("C:\\Jeux\\jeu.exe", ""));
        assert_eq!(found.programs.len(), 1);
        assert_eq!(found.programs[0].name, "Mon jeu");
        // The web apps of Chrome are the same program, with other arguments.
        found.add(read("Autre.lnk", "--app-id=1"));
        assert_eq!(found.programs.len(), 2);
        // The same name twice would not tell them apart.
        found.add(read("Bureau/Autre.lnk", "--app-id=1 --new-window"));
        assert_eq!(found.programs.len(), 2);
        let document = |_: &Path| Some(Shortcut { target: "C:\\Lisez-moi.txt".into(), arguments: String::new() });
        assert!(Program::read(Path::new("Aide.lnk"), windows, document).is_none());
    }

    #[test]
    fn a_game_hides_its_files() {
        let mut found = Found::default();
        let game = Program { key: "steam://rungameid/1".into(), name: "Jeu".into(), kind: Kind::Game, minutes: 90, last: 5, ..Default::default() };
        found.add_game(game.clone(), Path::new("D:\\Steam/steamapps/common\\Jeu"));
        found.add_game(game, Path::new("D:\\Steam/steamapps/common\\Jeu"));
        let exe = |path: &str| Program { key: path.to_lowercase(), target: Some(path.into()), name: path.into(), ..Default::default() };
        found.add(exe("D:\\Steam\\steamapps\\common\\Jeu\\bin\\jeu.exe"));
        found.add(exe("D:\\Steam\\steamapps\\common\\Jeu 2\\jeu.exe"));
        assert_eq!(found.programs.len(), 2);
        let mut memory = Memory::default();
        memory.choice(&found.programs[0]).minutes = 10;
        memory.choice(&found.programs[1]).minutes = 10;
        assert_eq!((memory.minutes(&found.programs[0]), memory.minutes(&found.programs[1])), (90, 10));
        assert_eq!(names(&memory, &found.programs, Section::Recent, ""), ["Jeu"]);
    }

    #[test]
    fn keeps_games_but_not_web_pages() {
        assert_eq!(game_link("[InternetShortcut]\r\nURL=steam://rungameid/440\r\nIconFile=x").as_deref(), Some("steam://rungameid/440"));
        assert_eq!(game_link("[InternetShortcut]\r\nURL=https://example.com/\r\n"), None);
        assert_eq!(game_link("[InternetShortcut]\r\nURL=file:///C:/x.exe\r\n"), None);
        assert_eq!(game_link(""), None);
    }

    #[test]
    fn walks_folders() {
        let folder = Folder::new("walk");
        for name in ["a.exe", "b/B.EXE", "b/c/d.lnk", "notes.txt", "node_modules/x.exe", "windows/y.exe"] {
            folder.file(name, "");
        }
        let mut seen = Vec::new();
        walk(&folder.0, &folder.0.join("Windows"), &mut |path| seen.push(path.file_name().unwrap().to_string_lossy().to_string()));
        seen.sort();
        assert_eq!(seen, ["B.EXE", "a.exe", "d.lnk"]);
    }

    #[test]
    fn searches() {
        let programs = [program("Élan", Kind::Program), program("Visual Studio", Kind::Program), program("Studio One", Kind::Program), program("OBS Studio Setup", Kind::Installer), program("unins000", Kind::Helper)];
        let mut memory = Memory::default();
        assert_eq!(names(&memory, &programs, Section::Programs, "elan"), ["Élan"]);
        assert_eq!(names(&memory, &programs, Section::Favourites, "studio"), ["Studio One", "OBS Studio Setup", "Visual Studio"]);
        memory.choice(&programs[1]).launches = 3;
        assert_eq!(names(&memory, &programs, Section::Programs, "studio")[1], "Visual Studio");
        assert_eq!(names(&memory, &programs, Section::Programs, "vis stu"), ["Visual Studio"]);
        assert!(names(&memory, &programs, Section::Programs, "unins").is_empty());
        assert_eq!(names(&memory, &programs, Section::Hidden, "unins"), ["unins000"]);
        // A new name does not hide the real one.
        memory.choice(&programs[2]).name = Some("Musique".into());
        assert_eq!(names(&memory, &programs, Section::Programs, "studio one"), ["Musique"]);
    }

    #[test]
    fn puts_programs_in_sections() {
        let programs = [program("b", Kind::Program), program("A", Kind::Program), program("c", Kind::Installer), program("d", Kind::Windows), program("e", Kind::Helper)];
        let mut memory = Memory::default();
        let of = |memory: &Memory, section| names(memory, &programs, section, " ");
        assert_eq!(of(&memory, Section::Programs), ["A", "b"]);
        assert_eq!(of(&memory, Section::Installers), ["c"]);
        assert_eq!(of(&memory, Section::Windows), ["d"]);
        assert_eq!(of(&memory, Section::Hidden), ["e"]);
        memory.choice(&programs[0]).hidden = Some(true);
        memory.choice(&programs[4]).hidden = Some(false);
        memory.choice(&programs[2]).favourite = true;
        memory.choice(&programs[1]).last = 1;
        memory.choice(&programs[3]).last = 2;
        assert_eq!(of(&memory, Section::Programs), ["A", "e"]);
        assert_eq!(of(&memory, Section::Hidden), ["b"]);
        assert_eq!(of(&memory, Section::Favourites), ["c"]);
        assert_eq!(of(&memory, Section::Recent), ["d", "A"]);
        assert_eq!(memory.count(&programs, Section::Recent), 2);
    }

    #[test]
    fn says_times() {
        assert_eq!([0, 59, 60, 185].map(time_spent), [None, Some("59 min de jeu".into()), Some("1 h de jeu".into()), Some("3 h de jeu".into())]);
        assert_eq!([10, 7200, 90_000, 864_000, 86_400 * 90, 86_400 * 800].map(ago), ["à l'instant", "il y a 2 h", "hier", "il y a 10 jours", "il y a 3 mois", "il y a 2 ans"]);
    }

    #[test]
    fn separates_games() {
        let programs = [program("Portal", Kind::Game), program("Paint", Kind::Program)];
        let mut memory = Memory::default();
        assert_eq!(names(&memory, &programs, Section::Games, ""), ["Portal"]);
        assert_eq!(names(&memory, &programs, Section::Programs, ""), ["Paint"]);
        assert_eq!(names(&memory, &programs, Section::Home, ""), ["Paint", "Portal"]);
        memory.choice(&programs[0]).game = Some(false);
        memory.choice(&programs[1]).game = Some(true);
        assert_eq!(names(&memory, &programs, Section::Games, ""), ["Paint"]);
        assert_eq!(names(&memory, &programs, Section::Programs, ""), ["Portal"]);
    }

    #[test]
    fn remembers() {
        let folder = Folder::new("memory");
        let (path, exe) = (folder.0.join("sous/lanceur.json"), folder.file("jeu.exe", ""));
        let mut memory = Memory::load(&path).unwrap();
        assert_eq!(memory, Memory::default());
        assert_eq!(memory.add(&folder.0), Some(true));
        assert_eq!(memory.add(&exe), Some(true));
        assert_eq!(memory.add(&exe), Some(false));
        assert_eq!(memory.add(&folder.0.join("x.txt")), None);
        memory.choice(&program("a", Kind::Program)).favourite = true;
        memory.save(&path).unwrap();
        memory.save(&path).unwrap();
        assert_eq!(Memory::load(&path).unwrap(), memory);
        fs::write(&path, "{").unwrap();
        assert_eq!(Memory::load(&path).unwrap(), Memory::default());
        assert_eq!(fs::read_to_string(folder.0.join("sous/lanceur.illisible.json")).unwrap(), "{");
    }
}
