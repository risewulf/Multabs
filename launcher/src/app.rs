//! What the launcher does: it listens to the keys, the gamepad and the other threads, and acts.
//! What it looks like is in screen.rs.

use crate::{
    draw::{self, LOOKS, Signs},
    library::{Found, Memory, Program, Section},
    pad::{self, Hand, Press},
    picture::Picture,
    system,
};
use eframe::egui::{self, Color32, ColorImage, Context, Event as Input, Key, TextureHandle, Ui, ViewportCommand};
use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// A second click this soon is the end of a double click, not a wish to start the program twice.
const DOUBLE_CLICK: Duration = Duration::from_millis(1500);
/// The size of the window, when it is not the whole screen.
pub const WINDOW: [f32; 2] = [1280.0, 760.0];
/// Pictures kept ready. More would fill the memory of the graphics card.
const KEPT: usize = 160;
/// How many letters there are in a line of the keyboard on screen.
pub const LETTERS: [&str; 3] = ["ABCDEFGHIJKLM", "NOPQRSTUVWXYZ", "0123456789 ⌫"];

/// What the other threads have to say.
enum Event {
    Found { scan: u32, found: Found },
    Scanned { scan: u32, missing: Vec<PathBuf> },
    Drawn(Wanted, Option<(Picture, Color32)>),
    Launched(Program, Result<(), String>),
    Played(Program, u64),
    Failed(String),
    Picked(Vec<PathBuf>),
    Poster(Program, PathBuf),
    Press(Press, Hand),
}

/// A picture to find. What it is for, and its place or the key of its program.
pub type Wanted = (Use, String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Use { Icon, Poster, Wide, Logo }

pub struct Drawn {
    pub texture: TextureHandle,
    pub colour: Color32,
    /// When it came, so that it can appear softly.
    pub since: f64,
}

/// What was asked on a program.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action { Launch, LaunchAsAdministrator, Reveal, Favourite, Hide, Rename, Game, Poster, NoPoster }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page { Home, Games, Programs, Favourites, Search, Other(Section) }

impl Page {
    /// The ones at the top, in order.
    pub const TABS: [Self; 4] = [Self::Home, Self::Games, Self::Programs, Self::Favourites];

    pub fn name(self) -> &'static str {
        match self {
            Self::Home => "Accueil",
            Self::Games => "Jeux",
            Self::Programs => "Applications",
            Self::Favourites => "Favoris",
            Self::Search => "Recherche",
            Self::Other(section) => section.name(),
        }
    }
}

/// One line of the page.
pub enum Row {
    Letters(Vec<char>),
    Cards { title: &'static str, programs: Vec<usize>, tall: bool },
}

impl Row {
    pub fn len(&self) -> usize {
        match self {
            Self::Letters(letters) => letters.len(),
            Self::Cards { programs, .. } => programs.len(),
        }
    }
}

/// What a line of a menu does.
#[derive(Clone)]
pub enum Do {
    On(Program, Action),
    Add { folders: bool },
    Refresh,
    Looks,
    Look(&'static str),
    Folders,
    Forget(PathBuf),
    Open(Page),
    Window,
    Quit,
}

pub struct Menu {
    pub title: String,
    pub note: String,
    pub lines: Vec<(String, Do)>,
    pub at: usize,
    pub since: f64,
    /// The one to go back to.
    before: Option<Box<Menu>>,
}

pub struct Message { pub text: String, pub is_error: bool, pub until: Instant }

pub struct Renaming { pub program: Program, pub name: String, pub is_new: bool }

pub struct App {
    pub context: Context,
    file: Option<PathBuf>,
    pub memory: Memory,
    pub programs: Vec<Program>,
    /// The number of the last search of the disk. What older ones say is ignored.
    scan: u32,
    pub scanning: bool,
    missing: Vec<PathBuf>,
    /// None while a picture is being looked for, or when there is none.
    pub pictures: HashMap<Wanted, Option<Drawn>>,
    /// In the order they came, to forget the oldest.
    order: VecDeque<Wanted>,
    picture_wanted: Sender<(Wanted, Option<Program>)>,
    pub signs: Signs,
    tell: Sender<Event>,
    events: Receiver<Event>,
    pub page: Page,
    pub search: String,
    pub rows: Vec<Row>,
    /// The line, and the place in it.
    pub at: (usize, usize),
    /// The rows are to be made again, as something changed.
    pub stale: bool,
    /// How many tall and square cards fit in the page.
    pub columns: (usize, usize),
    presses: Vec<Press>,
    typed: String,
    pub hand: Hand,
    pub menu: Option<Menu>,
    last_launch: Option<(String, Instant)>,
    /// What is starting, and since when.
    pub starting: Option<(Program, f64)>,
    pub renaming: Option<Renaming>,
    pub message: Option<Message>,
    /// The program behind everything, the one before it, and since when.
    pub scene: (Option<Program>, Option<Program>, f64),
}

impl App {
    /// What was remembered, before there is a window.
    pub fn remember() -> (Option<PathBuf>, Memory, Option<String>) {
        let file = system::data_folder().map(|folder| folder.join("lanceur.json"));
        match file.as_deref().map(Memory::load) {
            Some(Ok(memory)) => (file, memory, None),
            // Nothing is saved this time, so as not to replace what could not be read.
            Some(Err(error)) => (None, Memory::default(), Some(format!("Vos réglages n'ont pas pu être lus : {error}"))),
            None => (None, Memory::default(), None),
        }
    }

    pub fn new(creation: &eframe::CreationContext<'_>, (file, memory, problem): (Option<PathBuf>, Memory, Option<String>)) -> Self {
        let context = creation.egui_ctx.clone();
        draw::set_fonts(&context);
        draw::set_look(&context, draw::look(&memory.look));
        // For the bar at the top, which Windows draws.
        context.send_viewport_cmd(ViewportCommand::SetTheme(egui::SystemTheme::Dark));
        let (tell, events) = mpsc::channel();
        let (picture_wanted, wanted) = mpsc::channel();
        find_pictures(wanted, tell.clone(), context.clone());
        let mut app = Self {
            signs: Signs::load(&context),
            context,
            file,
            memory,
            programs: Vec::new(),
            scan: 0,
            scanning: false,
            missing: Vec::new(),
            pictures: HashMap::new(),
            order: VecDeque::new(),
            picture_wanted,
            tell,
            events,
            page: Page::Home,
            search: String::new(),
            rows: Vec::new(),
            at: (0, 0),
            stale: true,
            columns: (1, 1),
            presses: Vec::new(),
            typed: String::new(),
            hand: Hand::Keyboard,
            menu: None,
            last_launch: None,
            starting: None,
            renaming: None,
            message: None,
            scene: (None, None, 0.0),
        };
        if let Some(problem) = problem {
            app.fail(problem);
        }
        let (tell, context) = (app.tell.clone(), app.context.clone());
        thread::spawn(move || {
            pad::listen(|press, hand| {
                let heard = tell.send(Event::Press(press, hand)).is_ok();
                context.request_repaint();
                heard
            });
        });
        app.search_disk();
        app
    }

    /// Runs something slow away from the window.
    fn away(&self, work: impl FnOnce(&dyn Fn(Event) -> bool) + Send + 'static) {
        let (tell, context) = (self.tell.clone(), self.context.clone());
        thread::spawn(move || {
            system::prepare_thread();
            work(&|event| {
                let heard = tell.send(event).is_ok();
                context.request_repaint();
                heard
            });
        });
    }

    fn search_disk(&mut self) {
        self.scan += 1;
        self.scanning = true;
        let (scan, folders, added) = (self.scan, self.memory.folders.clone(), self.memory.added.clone());
        // The first time, programs show up as they are found. Later, the list changes once, at the end.
        let step_by_step = self.programs.is_empty();
        self.away(move |tell| {
            let mut last = Found::default();
            let missing = system::scan(&folders, &added, |found| {
                if step_by_step {
                    return tell(Event::Found { scan, found: found.clone() });
                }
                last = found.clone();
                true
            });
            if !step_by_step {
                tell(Event::Found { scan, found: last });
            }
            tell(Event::Scanned { scan, missing });
        });
    }

    fn listen(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Found { scan, found } if scan == self.scan => (self.programs, self.stale) = (found.programs, true),
                Event::Scanned { scan, missing } if scan == self.scan => (self.scanning, self.missing) = (false, missing),
                Event::Found { .. } | Event::Scanned { .. } => {}
                Event::Drawn(wanted, picture) => self.keep(wanted, picture),
                Event::Launched(program, Ok(())) => {
                    let choice = self.memory.choice(&program);
                    choice.launches += 1;
                    choice.last = now();
                    self.save();
                }
                Event::Launched(program, Err(error)) => {
                    (self.last_launch, self.starting) = (None, None);
                    // Nothing to say when the user refused in the window of Windows.
                    if !error.is_empty() {
                        self.fail(format!("{} n'a pas démarré : {error}", self.memory.name(&program)));
                    }
                }
                Event::Played(program, minutes) => {
                    let choice = self.memory.choice(&program);
                    choice.minutes = choice.minutes.saturating_add(minutes as u32);
                    choice.last = now();
                    self.save();
                }
                Event::Failed(error) => self.fail(error),
                Event::Picked(paths) => self.add(&paths),
                Event::Poster(program, path) => {
                    self.pictures.remove(&(Use::Poster, path.to_string_lossy().into()));
                    self.memory.choice(&program).poster = Some(path);
                    self.save();
                }
                // Not while a game is in front.
                Event::Press(press, hand) => {
                    if self.context.input(|input| input.focused) {
                        self.hand = hand;
                        self.presses.push(press);
                    }
                }
            }
        }
    }

    fn keep(&mut self, wanted: Wanted, picture: Option<(Picture, Color32)>) {
        let drawn = picture.map(|(picture, colour)| {
            let image = ColorImage::from_rgba_unmultiplied([picture.width, picture.height], picture.pixels.as_flattened());
            Drawn { texture: self.context.load_texture(&wanted.1, image, draw::smooth()), colour, since: self.context.input(|input| input.time) }
        });
        self.pictures.insert(wanted.clone(), drawn);
        self.order.push_back(wanted);
        if self.order.len() > KEPT
            && let Some(oldest) = self.order.pop_front()
        {
            self.pictures.remove(&oldest);
        }
    }

    /// A picture, if it is there. Otherwise it is looked for, and the window is drawn again when it comes.
    pub fn picture(&mut self, wanted: Wanted, program: Option<&Program>) -> Option<&Drawn> {
        if !self.pictures.contains_key(&wanted) {
            let _ = self.picture_wanted.send((wanted.clone(), program.cloned()));
            self.pictures.insert(wanted.clone(), None);
        }
        self.pictures.get(&wanted).and_then(Option::as_ref)
    }

    pub fn save(&mut self) {
        self.stale = true;
        if let Some(Err(error)) = self.file.as_deref().map(|file| self.memory.save(file)) {
            self.fail(format!("Vos réglages n'ont pas pu être enregistrés : {error}"));
        }
    }

    fn say(&mut self, text: impl Into<String>) {
        self.message = Some(Message { text: text.into(), is_error: false, until: Instant::now() + Duration::from_secs(4) });
    }

    fn fail(&mut self, text: impl Into<String>) {
        self.message = Some(Message { text: text.into(), is_error: true, until: Instant::now() + Duration::from_secs(10) });
    }

    pub fn add(&mut self, paths: &[PathBuf]) {
        let (mut names, mut refused) = (Vec::new(), Vec::new());
        for path in paths {
            let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().to_string();
            let program = if path.is_dir() { None } else { system::read(path) };
            if !path.is_dir() && program.is_none() {
                refused.push(name);
                continue;
            }
            self.memory.add(path);
            if let Some(program) = program {
                // Chosen by hand, so shown even if it looks like a helper.
                self.memory.choice(&program).hidden = Some(false);
                names.push(self.memory.name(&program).to_string());
            } else {
                names.push(name);
            }
        }
        if !names.is_empty() {
            self.save();
            self.search_disk();
            self.say(format!("Ajouté : {}", names.join(", ")));
        }
        if !refused.is_empty() {
            self.fail(format!("Ce n'est pas un programme : {}", refused.join(", ")));
        }
    }

    fn act(&mut self, program: Program, action: Action, frame: &eframe::Frame) {
        match action {
            Action::Launch | Action::LaunchAsAdministrator => {
                if self.last_launch.as_ref().is_some_and(|(key, when)| *key == program.key && when.elapsed() < DOUBLE_CLICK) {
                    return;
                }
                self.last_launch = Some((program.key.clone(), Instant::now()));
                self.starting = Some((program.clone(), self.context.input(|input| input.time)));
                let as_administrator = action == Action::LaunchAsAdministrator;
                self.away(move |tell| match system::launch(&program, as_administrator) {
                    Ok(running) => {
                        tell(Event::Launched(program.clone(), Ok(())));
                        if let Some(running) = running {
                            let start = Instant::now();
                            running.wait();
                            // Shorter is often a program that only starts another one.
                            let minutes = start.elapsed().as_secs() / 60;
                            if minutes > 0 {
                                tell(Event::Played(program, minutes));
                            }
                        }
                    }
                    Err(error) => {
                        tell(Event::Launched(program, Err(error)));
                    }
                });
            }
            Action::Reveal => self.away(move |tell| {
                if let Err(error) = system::reveal(program.target.as_deref().unwrap_or(&program.open)) {
                    tell(Event::Failed(error));
                }
            }),
            Action::Favourite => {
                let choice = self.memory.choice(&program);
                choice.favourite = !choice.favourite;
                self.save();
            }
            Action::Hide => {
                let hidden = !self.memory.is_hidden(&program);
                self.memory.choice(&program).hidden = Some(hidden);
                self.save();
                let name = self.memory.name(&program).to_string();
                self.say(if hidden { format!("{name} est masqué. Menu, puis Masqués, pour le retrouver.") } else { format!("{name} est de nouveau visible") });
            }
            Action::Game => {
                let game = !self.memory.is_game(&program);
                self.memory.choice(&program).game = Some(game);
                self.save();
                self.say(format!("{} est maintenant dans {}", self.memory.name(&program), if game { "Jeux" } else { "Applications" }));
            }
            Action::Rename => self.renaming = Some(Renaming { name: self.memory.name(&program).to_string(), program, is_new: true }),
            Action::Poster => {
                let dialog = rfd::FileDialog::new().set_parent(frame).set_title("Choisir une affiche").add_filter("Images", &["jpg", "jpeg", "png", "webp"]);
                self.away(move |tell| {
                    if let Some(path) = dialog.pick_file() {
                        tell(Event::Poster(program, path));
                    }
                });
            }
            Action::NoPoster => {
                self.memory.choice(&program).poster = None;
                self.save();
            }
        }
    }

    pub fn open(&mut self, page: Page) {
        if page == Page::Search && self.page != Page::Search {
            self.search.clear();
        }
        (self.page, self.at, self.stale) = (page, (0, 0), true);
        self.rows.clear();
    }

    /// The program that is chosen, if it is one.
    pub fn chosen(&self) -> Option<&Program> {
        match self.rows.get(self.at.0)? {
            Row::Cards { programs, .. } => self.programs.get(*programs.get(self.at.1)?),
            Row::Letters(_) => None,
        }
    }

    /// Makes the lines of the page again if needed, and stays on the same program if it is still there.
    pub fn arrange(&mut self, columns: (usize, usize)) {
        if !self.stale && columns == self.columns {
            return;
        }
        (self.stale, self.columns) = (false, columns);
        let title = |row: &Row| if let Row::Cards { title, .. } = row { *title } else { "" };
        let before = self.rows.get(self.at.0).map(title).zip(self.chosen().map(|program| program.key.clone()));
        let show = |section| self.memory.show(&self.programs, section, "");
        let mut rows = Vec::new();
        // Lines that go on to the right on the first page, and that fill the page on the others.
        let shelf = |rows: &mut Vec<Row>, title, programs: Vec<usize>, tall| {
            if !programs.is_empty() {
                rows.push(Row::Cards { title, programs, tall });
            }
        };
        let grid = |rows: &mut Vec<Row>, title, programs: Vec<usize>, tall| {
            let count = if tall { columns.0 } else { columns.1 };
            for (line, programs) in programs.chunks(count.max(1)).enumerate() {
                rows.push(Row::Cards { title: if line == 0 { title } else { "" }, programs: programs.to_vec(), tall });
            }
        };
        match self.page {
            Page::Home => {
                let mut recent = show(Section::Recent);
                recent.truncate(12);
                shelf(&mut rows, "Reprendre", recent, true);
                shelf(&mut rows, "Favoris", show(Section::Favourites), true);
                shelf(&mut rows, "Jeux", show(Section::Games), true);
                shelf(&mut rows, "Applications", show(Section::Programs), false);
            }
            Page::Games => grid(&mut rows, "", show(Section::Games), true),
            Page::Programs => grid(&mut rows, "", show(Section::Programs), false),
            Page::Favourites => grid(&mut rows, "", show(Section::Favourites), true),
            Page::Other(section) => grid(&mut rows, "", show(section), false),
            Page::Search => {
                rows.extend(LETTERS.iter().map(|line| Row::Letters(line.chars().collect())));
                if !self.search.trim().is_empty() {
                    let found = self.memory.show(&self.programs, Section::Home, &self.search);
                    grid(&mut rows, "", found, true);
                }
            }
        }
        self.rows = rows;
        // The same program in a line of the same name, or else the nearest place.
        if let Some((name, key)) = before {
            let place = self.rows.iter().enumerate().find_map(|(line, row)| match row {
                Row::Cards { title, programs, .. } if *title == name || self.page != Page::Home => programs.iter().position(|&i| self.programs.get(i).is_some_and(|program| program.key == key)).map(|place| (line, place)),
                _ => None,
            });
            self.at = place.unwrap_or(self.at);
        }
        self.at.0 = self.at.0.min(self.rows.len().saturating_sub(1));
        self.at.1 = self.at.1.min(self.rows.get(self.at.0).map_or(0, Row::len).saturating_sub(1));
    }

    fn show_menu(&mut self, title: impl Into<String>, note: impl Into<String>, lines: Vec<(String, Do)>) {
        let before = self.menu.take().map(Box::new);
        self.menu = Some(Menu { title: title.into(), note: note.into(), lines, at: 0, since: self.context.input(|input| input.time), before });
    }

    /// What can be done with the chosen program.
    pub fn options(&mut self) {
        let Some(program) = self.chosen().cloned() else { return };
        let (favourite, hidden, game) = (self.memory.is_favourite(&program), self.memory.is_hidden(&program), self.memory.is_game(&program));
        let own = self.memory.choices.get(&program.key).is_some_and(|choice| choice.poster.is_some());
        let mut lines = vec![(if game { "Jouer" } else { "Ouvrir" }, Action::Launch), (if favourite { "Retirer des favoris" } else { "Ajouter aux favoris" }, Action::Favourite), ("Choisir une affiche…", Action::Poster)];
        if own {
            lines.push(("Revenir à l'affiche d'origine", Action::NoPoster));
        }
        lines.push((if game { "Ranger dans Applications" } else { "Ranger dans Jeux" }, Action::Game));
        lines.push(("Renommer…", Action::Rename));
        // The links of Steam and Epic only open their own app.
        if program.target.as_ref().is_some_and(|target| !program.open.to_string_lossy().contains("://") && target.is_file()) {
            lines.push(("Lancer en administrateur", Action::LaunchAsAdministrator));
        }
        if program.target.is_some() {
            lines.push(("Ouvrir son dossier", Action::Reveal));
        }
        lines.push((if hidden { "Ne plus masquer" } else { "Masquer" }, Action::Hide));
        let lines = lines.into_iter().map(|(text, action)| (text.to_string(), Do::On(program.clone(), action))).collect();
        let note = program.target.as_ref().map(|path| path.display().to_string()).unwrap_or_default();
        self.show_menu(self.memory.name(&program).to_string(), note, lines);
    }

    pub fn main_menu(&mut self) {
        let count = |section| self.memory.count(&self.programs, section);
        let mut lines = vec![("Ajouter un dossier…".to_string(), Do::Add { folders: true }), ("Ajouter un programme…".into(), Do::Add { folders: false })];
        if !self.memory.folders.is_empty() {
            lines.push(("Mes dossiers".into(), Do::Folders));
        }
        lines.push(("Actualiser".into(), Do::Refresh));
        lines.push(("Couleurs".into(), Do::Looks));
        for section in [Section::Installers, Section::Windows, Section::Hidden] {
            if count(section) > 0 {
                lines.push((format!("{} ({})", section.name(), count(section)), Do::Open(Page::Other(section))));
            }
        }
        lines.push((if self.memory.windowed { "Plein écran" } else { "Mettre en fenêtre" }.into(), Do::Window));
        lines.push(("Quitter".into(), Do::Quit));
        self.show_menu("Menu", "", lines);
    }

    pub fn choose(&mut self, what: Do, frame: &eframe::Frame) {
        // These open another menu, or can be tried one after the other.
        if !matches!(what, Do::Looks | Do::Look(_) | Do::Folders) {
            self.menu = None;
        }
        match what {
            Do::On(program, action) => self.act(program, action, frame),
            Do::Add { folders } => {
                let dialog = rfd::FileDialog::new().set_parent(frame);
                self.away(move |tell| {
                    let picked = if folders { dialog.set_title("Ajouter des dossiers").pick_folders() } else { dialog.set_title("Ajouter des programmes").add_filter("Programmes", &["exe", "lnk", "url"]).pick_files() };
                    if let Some(paths) = picked {
                        tell(Event::Picked(paths));
                    }
                });
            }
            Do::Refresh => self.refresh(),
            Do::Looks => self.show_menu("Couleurs", "", LOOKS.iter().map(|look| (look.name.to_string(), Do::Look(look.name))).collect()),
            Do::Look(name) => {
                self.memory.look = name.into();
                draw::set_look(&self.context, draw::look(name));
                self.save();
            }
            Do::Folders => {
                let line = |folder: &PathBuf| (format!("Retirer {}{}", folder.display(), if self.missing.contains(folder) { " (introuvable)" } else { "" }), Do::Forget(folder.clone()));
                self.show_menu("Mes dossiers", "Retirer un dossier de la liste ne supprime rien sur l'ordinateur.", self.memory.folders.iter().map(line).collect());
            }
            Do::Forget(folder) => {
                self.memory.folders.retain(|known| *known != folder);
                self.save();
                self.search_disk();
            }
            Do::Open(page) => self.open(page),
            Do::Window => self.resize(),
            Do::Quit => self.context.send_viewport_cmd(ViewportCommand::Close),
        }
    }

    /// From the whole screen to a window, and back.
    fn resize(&mut self) {
        self.memory.windowed = !self.memory.windowed;
        self.context.send_viewport_cmd(ViewportCommand::Fullscreen(!self.memory.windowed));
        if self.memory.windowed {
            self.context.send_viewport_cmd(ViewportCommand::InnerSize(WINDOW.into()));
        }
        self.save();
    }

    fn refresh(&mut self) {
        if !self.scanning {
            self.pictures.clear();
            self.order.clear();
            self.search_disk();
            self.say("Recherche des jeux et des programmes…");
        }
    }

    /// Does what the keys and the gamepad asked since the last time.
    pub fn obey(&mut self, frame: &eframe::Frame) {
        for letter in std::mem::take(&mut self.typed).chars() {
            self.write(letter);
        }
        for press in std::mem::take(&mut self.presses) {
            // A game is starting: nothing else to do, except change one's mind about looking at it.
            if self.starting.take().is_some() {
                continue;
            }
            if self.menu.is_some() {
                self.in_menu(press, frame);
            } else {
                self.in_page(press, frame);
            }
        }
    }

    fn in_menu(&mut self, press: Press, frame: &eframe::Frame) {
        let Some(menu) = &mut self.menu else { return };
        let count = menu.lines.len();
        match press {
            Press::Up => menu.at = (menu.at + count - 1) % count.max(1),
            Press::Down => menu.at = (menu.at + 1) % count.max(1),
            Press::Accept => {
                if let Some((_, what)) = menu.lines.get(menu.at).cloned() {
                    self.choose(what, frame);
                }
            }
            Press::Back => self.menu = self.menu.take().and_then(|menu| menu.before).map(|menu| *menu),
            Press::Menu | Press::Options => self.menu = None,
            _ => {}
        }
    }

    fn in_page(&mut self, press: Press, frame: &eframe::Frame) {
        let (line, place) = self.at;
        let length = |line: usize| self.rows.get(line).map_or(0, Row::len);
        match press {
            Press::Left => self.at.1 = place.saturating_sub(1),
            Press::Right if place + 1 < length(line) => self.at.1 += 1,
            Press::Up | Press::Down => {
                let next = if press == Press::Up { line.checked_sub(1) } else { Some(line + 1) };
                if let Some(next) = next.filter(|&next| length(next) > 0) {
                    // A line of the first page starts again from its first card.
                    self.at = (next, if self.page == Page::Home { 0 } else { place.min(length(next) - 1) });
                }
            }
            Press::Accept => self.accept(frame),
            Press::Back if self.page == Page::Home => self.main_menu(),
            Press::Back => self.open(Page::Home),
            Press::Options => self.options(),
            Press::Search => self.open(Page::Search),
            Press::Before | Press::After => {
                let (tabs, count) = (Page::TABS, Page::TABS.len());
                let at = tabs.iter().position(|&tab| tab == self.page).unwrap_or(0);
                self.open(tabs[if press == Press::After { at + 1 } else { at + count - 1 } % count]);
            }
            Press::Menu => self.main_menu(),
            Press::Right => {}
        }
    }

    pub fn accept(&mut self, frame: &eframe::Frame) {
        if let Some(Row::Letters(letters)) = self.rows.get(self.at.0) {
            if let Some(&letter) = letters.get(self.at.1) {
                self.letter(letter);
            }
        } else if let Some(program) = self.chosen().cloned() {
            self.act(program, Action::Launch, frame);
        }
    }

    /// One letter more in the search, or one less.
    pub fn letter(&mut self, letter: char) {
        if letter == '⌫' {
            self.search.pop();
        } else if letter != ' ' || !self.search.is_empty() {
            self.search.extend(letter.to_lowercase());
        }
        self.stale = true;
    }

    /// A letter from the keyboard opens the search from anywhere, and Enter then starts the first one found.
    fn write(&mut self, letter: char) {
        if self.menu.is_some() || letter.is_control() && letter != '⌫' || self.page != Page::Search && matches!(letter, ' ' | '⌫') {
            return;
        }
        if self.page != Page::Search {
            self.open(Page::Search);
        }
        self.letter(letter);
        self.rows.clear();
        self.arrange(self.columns);
        self.at = (if self.rows.len() > LETTERS.len() { LETTERS.len() } else { 0 }, 0);
    }
}

impl eframe::App for App {
    fn logic(&mut self, _: &Context, _: &mut eframe::Frame) {
        self.listen();
    }

    /// Takes the keys before egui does, except while a name is being written.
    fn raw_input_hook(&mut self, _: &Context, raw: &mut egui::RawInput) {
        if self.renaming.is_some() {
            return;
        }
        raw.events.retain(|event| {
            match event {
                Input::Text(text) => self.typed.push_str(text),
                Input::Key { key, pressed: true, modifiers, .. } if !modifiers.alt && !modifiers.command => {
                    let press = match key {
                        Key::ArrowUp => Press::Up,
                        Key::ArrowDown => Press::Down,
                        Key::ArrowLeft => Press::Left,
                        Key::ArrowRight => Press::Right,
                        Key::Enter => Press::Accept,
                        Key::Escape => Press::Back,
                        Key::Tab => Press::Options,
                        Key::PageUp => Press::Before,
                        Key::PageDown => Press::After,
                        Key::F10 => Press::Menu,
                        Key::Backspace => {
                            self.typed.push('⌫');
                            return false;
                        }
                        Key::F5 => {
                            self.refresh();
                            return false;
                        }
                        Key::F11 => {
                            self.resize();
                            return false;
                        }
                        _ => return false,
                    };
                    self.hand = Hand::Keyboard;
                    self.presses.push(press);
                }
                Input::Key { .. } => {}
                _ => return true,
            }
            false
        });
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let dropped: Vec<PathBuf> = ui.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.add(&dropped);
        }
        self.obey(frame);
        self.draw(ui, frame);
    }
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

/// Finds pictures one after the other, on a thread of its own.
fn find_pictures(wanted: Receiver<(Wanted, Option<Program>)>, tell: Sender<Event>, context: Context) {
    thread::spawn(move || {
        system::prepare_thread();
        for ((purpose, place), program) in wanted {
            let path = Path::new(&place);
            let picture = match purpose {
                Use::Icon => program.as_ref().and_then(system::icon),
                Use::Poster => system::picture(path, (480, 720), true),
                Use::Wide => system::picture(path, (1920, 1080), false),
                Use::Logo => system::picture(path, (720, 300), false),
            };
            let picture = picture.map(|picture| {
                let colour = picture.colour().map_or(draw::GREY, |[r, g, b]| Color32::from_rgb(r, g, b));
                (picture, colour)
            });
            if tell.send(Event::Drawn((purpose, place), picture)).is_err() {
                break;
            }
            context.request_repaint();
        }
    });
}
