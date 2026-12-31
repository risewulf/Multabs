//! The window: the sections on the left, the programs on the right.

use crate::{
    draw::{self, LOOKS, Look, SOFT, Sign, Signs, TEXT, bold, ease, mix},
    library::{Found, Memory, Program, Section},
    picture::Picture,
    system,
};
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, Context, CornerRadius, FontId, Frame, Id, Key, Label, Layout, Margin, Mesh, Modal, Modifiers, Panel, Popup, Pos2, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke, StrokeKind, TextEdit,
    TextureHandle, Ui, UiBuilder, Vec2, ViewportCommand, WidgetInfo, emath::Rot2, pos2, vec2,
};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The narrowest a tile can be. They then widen to fill the window.
const TILE: Vec2 = vec2(138.0, 144.0);
const GAP: f32 = 12.0;
const ICON: f32 = 64.0;
const HERO: f32 = 206.0;
const TITLE: f32 = 50.0;
/// A second click this soon is the end of a double click, not a wish to start the program twice.
const DOUBLE_CLICK: Duration = Duration::from_millis(1500);

/// One line of the page.
enum Row {
    Hero,
    Title(&'static str, usize),
    Tiles(Vec<usize>),
}

impl Row {
    fn height(&self) -> f32 {
        match self {
            Self::Hero => HERO + GAP,
            Self::Title(..) => TITLE,
            Self::Tiles(_) => TILE.y + GAP,
        }
    }
}

struct Icon { texture: TextureHandle, colour: Color32 }

/// What the other threads have to say.
enum Event {
    Found { scan: u32, found: Found },
    Scanned { scan: u32, missing: Vec<PathBuf> },
    Icon(String, Option<Picture>),
    Launched(Program, Result<(), String>),
    Failed(String),
    Picked(Vec<PathBuf>),
}

/// What was asked on a program.
enum Action { Launch, LaunchAsAdministrator, Reveal, Favourite, Hide, Rename, Game }

struct Message { text: String, is_error: bool, until: Instant }

struct Renaming { program: Program, name: String, is_new: bool }

pub struct App {
    context: Context,
    file: Option<PathBuf>,
    memory: Memory,
    programs: Vec<Program>,
    /// The number of the last search of the disk. What older ones say is ignored.
    scan: u32,
    scanning: bool,
    missing: Vec<PathBuf>,
    /// None while the icon is being looked for, or when there is none.
    icons: HashMap<String, Option<Icon>>,
    signs: Signs,
    icon_wanted: Sender<Program>,
    tell: Sender<Event>,
    events: Receiver<Event>,
    section: Section,
    search: String,
    selected: usize,
    /// The chosen program is only marked for those who use the keyboard.
    keyboard: bool,
    scroll_to_selected: bool,
    to_top: bool,
    /// How far down the list is.
    scrolled: f32,
    focus_search: bool,
    last_launch: Option<(String, Instant)>,
    renaming: Option<Renaming>,
    message: Option<Message>,
}

impl App {
    pub fn new(creation: &eframe::CreationContext<'_>) -> Self {
        let context = creation.egui_ctx.clone();
        draw::set_fonts(&context);
        // For the bar at the top, which Windows draws.
        context.send_viewport_cmd(ViewportCommand::SetTheme(egui::SystemTheme::Dark));
        let signs = Signs::load(&context);
        let (tell, events) = mpsc::channel();
        let (icon_wanted, icons) = mpsc::channel();
        find_icons(icons, tell.clone(), context.clone());
        let mut app = Self {
            context,
            file: system::data_folder().map(|folder| folder.join("lanceur.json")),
            memory: Memory::default(),
            programs: Vec::new(),
            scan: 0,
            scanning: false,
            missing: Vec::new(),
            icons: HashMap::new(),
            signs,
            icon_wanted,
            tell,
            events,
            section: Section::Home,
            search: String::new(),
            selected: 0,
            keyboard: false,
            scroll_to_selected: false,
            to_top: false,
            scrolled: 0.0,
            focus_search: true,
            last_launch: None,
            renaming: None,
            message: None,
        };
        match app.file.as_deref().map(Memory::load) {
            Some(Ok(memory)) => app.memory = memory,
            Some(Err(error)) => {
                // Nothing is saved this time, so as not to replace what could not be read.
                app.file = None;
                app.fail(format!("Vos réglages n'ont pas pu être lus : {error}"));
            }
            None => {}
        }
        draw::set_look(&app.context, draw::look(&app.memory.look));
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
                Event::Found { scan, found } if scan == self.scan => self.programs = found.programs,
                Event::Scanned { scan, missing } if scan == self.scan => (self.scanning, self.missing) = (false, missing),
                Event::Found { .. } | Event::Scanned { .. } => {}
                Event::Icon(key, image) => {
                    let icon = image.map(|picture| {
                        let image = ColorImage::from_rgba_unmultiplied([picture.width, picture.height], picture.pixels.as_flattened());
                        let colour = picture.colour().map_or(Color32::from_rgb(112, 118, 140), |[r, g, b]| Color32::from_rgb(r, g, b));
                        Icon { texture: self.context.load_texture(&key, image, draw::smooth()), colour }
                    });
                    self.icons.insert(key, icon);
                }
                Event::Launched(program, Ok(())) => {
                    let choice = self.memory.choice(&program);
                    choice.launches += 1;
                    choice.last = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
                    self.save();
                }
                Event::Launched(program, Err(error)) => {
                    self.last_launch = None;
                    // Nothing to say when the user refused in the window of Windows.
                    if error.is_empty() {
                        self.message = None;
                    } else {
                        self.fail(format!("{} n'a pas démarré : {error}", self.memory.name(&program)));
                    }
                }
                Event::Failed(error) => self.fail(error),
                Event::Picked(paths) => self.add(&paths),
            }
        }
    }

    fn save(&mut self) {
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

    fn add(&mut self, paths: &[PathBuf]) {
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

    fn pick(&self, frame: &eframe::Frame, folders: bool) {
        let dialog = rfd::FileDialog::new().set_parent(frame);
        self.away(move |tell| {
            let picked = if folders { dialog.set_title("Ajouter des dossiers").pick_folders() } else { dialog.set_title("Ajouter des programmes").add_filter("Programmes", &["exe", "lnk", "url"]).pick_files() };
            if let Some(paths) = picked {
                tell(Event::Picked(paths));
            }
        });
    }

    fn act(&mut self, program: Program, action: Action) {
        match action {
            Action::Launch | Action::LaunchAsAdministrator => {
                if self.last_launch.as_ref().is_some_and(|(key, when)| *key == program.key && when.elapsed() < DOUBLE_CLICK) {
                    return;
                }
                self.last_launch = Some((program.key.clone(), Instant::now()));
                self.say(format!("{} démarre…", self.memory.name(&program)));
                let as_administrator = matches!(action, Action::LaunchAsAdministrator);
                self.away(move |tell| {
                    let result = system::launch(&program, as_administrator);
                    tell(Event::Launched(program, result));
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
                self.say(if hidden { format!("{name} est maintenant dans Masqués") } else { format!("{name} est de nouveau visible") });
            }
            Action::Game => {
                let game = !self.memory.is_game(&program);
                self.memory.choice(&program).game = Some(game);
                self.save();
                self.say(format!("{} est maintenant dans {}", self.memory.name(&program), if game { "Jeux" } else { "Programmes" }));
            }
            Action::Rename => self.renaming = Some(Renaming { name: self.memory.name(&program).to_string(), program, is_new: true }),
        }
    }

    fn look(&self) -> &'static Look {
        draw::look(&self.memory.look)
    }

    fn open(&mut self, section: Section) {
        self.section = section;
        self.keyboard = false;
        self.search.clear();
        self.selected = 0;
        self.to_top = true;
        self.focus_search = true;
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        let look = self.look();
        let (brand, _) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::hover());
        let mark = Rect::from_center_size(pos2(brand.left() + 22.0, brand.center().y), Vec2::splat(32.0));
        ui.painter().add(draw::gradient(mark, 10.0, (Vec2::ZERO, look.accent), (Vec2::splat(1.0), look.second)));
        draw::play(ui.painter(), mark.center(), 11.0, Color32::WHITE);
        ui.painter().text(pos2(mark.right() + 12.0, mark.center().y), Align2::LEFT_CENTER, "Lanceur", bold(20.0), TEXT);
        ui.add_space(8.0);

        for section in Section::ALL {
            let count = self.memory.count(&self.programs, section);
            let open = self.section == section && self.search.trim().is_empty();
            // The last three are for tidying up, and stay out of the way when empty.
            if count == 0 && !open && matches!(section, Section::Installers | Section::Windows | Section::Hidden) {
                continue;
            }
            if section == Section::Installers {
                ui.add_space(10.0);
            }
            if self.section_button(ui, section, count, open).clicked() {
                self.open(section);
            }
        }

        let mut removed = None;
        ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for choice in &LOOKS {
                    let (rect, response) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                    let chosen = choice.name == look.name;
                    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, choice.name));
                    let grown = ease(ui.ctx().animate_bool(response.id, response.hovered() || chosen));
                    let dot = Rect::from_center_size(rect.center(), Vec2::splat(18.0 + 2.0 * grown));
                    ui.painter().add(draw::gradient(dot, dot.width() / 2.0, (Vec2::ZERO, choice.accent), (Vec2::splat(1.0), choice.second)));
                    if chosen || response.has_focus() {
                        ui.painter().circle_stroke(rect.center(), 13.0, Stroke::new(1.5, TEXT));
                    }
                    if response.on_hover_text(choice.name).clicked() {
                        self.memory.look = choice.name.into();
                        draw::set_look(&self.context, choice);
                        self.save();
                    }
                }
            });
            ui.add_space(8.0);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                if self.memory.folders.is_empty() {
                    return;
                }
                ui.add_space(16.0);
                ui.label(RichText::new("  Mes dossiers").size(12.0).color(SOFT));
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (i, folder) in self.memory.folders.iter().enumerate() {
                        let missing = self.missing.contains(folder);
                        let name = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy().to_string();
                        ui.horizontal(|ui| {
                            let (sign, _) = ui.allocate_exact_size(vec2(26.0, 24.0), Sense::hover());
                            self.signs.draw(ui.painter(), Sign::Folder, sign.center() + vec2(3.0, 0.0), 17.0, SOFT);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let remove = ui.add(egui::Button::new(RichText::new("×").size(17.0).color(SOFT)).frame(false)).on_hover_text("Retirer de la liste. Le dossier reste sur l'ordinateur.");
                                remove.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Retirer {name}")));
                                if remove.clicked() {
                                    removed = Some(i);
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    let text = RichText::new(&name).color(if missing { SOFT } else { TEXT });
                                    let label = ui.add(Label::new(if missing { text.strikethrough() } else { text }).truncate());
                                    label.on_hover_text(if missing { format!("Introuvable : {}", folder.display()) } else { folder.display().to_string() });
                                });
                            });
                        });
                    }
                });
            });
        });
        if let Some(i) = removed {
            self.memory.folders.remove(i);
            self.save();
            self.search_disk();
        }
    }

    fn section_button(&self, ui: &mut Ui, section: Section, count: usize, open: bool) -> Response {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 38.0), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, open, section.name()));
        let look = self.look();
        let lit = ease(ui.ctx().animate_bool(response.id, response.hovered() || open));
        let painter = ui.painter();
        if open {
            painter.add(draw::gradient(rect, 11.0, (Vec2::ZERO, look.accent.gamma_multiply(0.55)), (vec2(1.0, 0.0), look.accent.gamma_multiply(0.12))));
        } else {
            painter.rect_filled(rect, CornerRadius::same(11), Color32::from_white_alpha((14.0 * lit) as u8));
        }
        if response.has_focus() {
            painter.rect_stroke(rect, CornerRadius::same(11), Stroke::new(1.5, look.accent), StrokeKind::Inside);
        }
        let sign = match section {
            Section::Home => Sign::Home,
            Section::Games => Sign::Game,
            Section::Programs => Sign::Grid,
            Section::Favourites => Sign::Star,
            Section::Recent => Sign::Clock,
            Section::Installers => Sign::Download,
            Section::Windows => Sign::Tools,
            Section::Hidden => Sign::Hidden,
        };
        let colour = mix(SOFT, TEXT, lit);
        self.signs.draw(painter, sign, rect.left_center() + vec2(22.0, 0.0), 20.0, colour);
        painter.text(rect.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, section.name(), FontId::proportional(14.5), colour);
        if count > 0 && section != Section::Home {
            painter.text(rect.right_center() - vec2(13.0, 0.0), Align2::RIGHT_CENTER, count, FontId::proportional(12.0), SOFT);
        }
        response
    }

    /// The search, and the buttons next to it.
    fn top(&mut self, ui: &mut Ui, frame: &eframe::Frame) -> Response {
        let look = self.look();
        let (line, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::hover());
        // From right to left: Add, refresh, and the search in what is left.
        let add_place = Rect::from_min_max(pos2(line.right() - 114.0, line.top()), line.max);
        let refresh_place = Rect::from_min_size(pos2(add_place.left() - 56.0, line.top()), Vec2::splat(44.0));
        let field = ui.scope_builder(UiBuilder::new().max_rect(line), |ui| {
            let rect = Rect::from_min_max(line.min, pos2(refresh_place.left() - 12.0, line.bottom()));
            let focused = ui.ctx().memory(|memory| memory.has_focus(search_id()));
            let edge = if focused { look.accent.gamma_multiply(0.8) } else { Color32::from_white_alpha(22) };
            ui.painter().rect(rect, CornerRadius::same(22), Color32::from_white_alpha(14), Stroke::new(1.0, edge), StrokeKind::Inside);
            self.signs.draw(ui.painter(), Sign::Search, rect.left_center() + vec2(24.0, 0.0), 20.0, SOFT);
            let field = TextEdit::singleline(&mut self.search).id(search_id()).hint_text("Chercher un jeu, un programme…").font(FontId::proportional(15.5)).frame(Frame::NONE).align(Align2::LEFT_CENTER);
            let field = ui.put(Rect::from_min_max(rect.min + vec2(44.0, 8.0), rect.max - vec2(18.0, 8.0)), field.desired_width(f32::INFINITY));

            let (rect, refresh) = (refresh_place, ui.interact(refresh_place, Id::unique("refresh"), Sense::click()));
            refresh.widget_info(|| WidgetInfo::labeled(Role::Button, !self.scanning, "Actualiser"));
            ui.painter().circle_filled(rect.center(), 22.0, Color32::from_white_alpha(if refresh.hovered() { 32 } else { 14 }));
            self.signs.draw(ui.painter(), Sign::Refresh, rect.center(), 20.0, if self.scanning { look.accent } else { TEXT });
            if refresh.on_hover_text(if self.scanning { "Recherche des programmes…" } else { "Actualiser (F5)" }).clicked() {
                self.refresh();
            }

            let (rect, add) = (add_place, ui.interact(add_place, Id::unique("add"), Sense::click()));
            add.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Ajouter"));
            let light = ease(ui.ctx().animate_bool(add.id, add.hovered()));
            draw::shadow(ui.painter(), rect, 22, 18, look.accent.gamma_multiply(0.25 + 0.25 * light));
            ui.painter().add(draw::gradient(rect, 22.0, (Vec2::ZERO, mix(look.accent, Color32::WHITE, 0.12 * light)), (Vec2::splat(1.0), look.second)));
            self.signs.draw(ui.painter(), Sign::Plus, rect.left_center() + vec2(25.0, 0.0), 18.0, Color32::WHITE);
            ui.painter().text(rect.left_center() + vec2(40.0, 0.0), Align2::LEFT_CENTER, "Ajouter", bold(14.5), Color32::WHITE);
            Popup::menu(&add).gap(6.0).show(|ui| {
                ui.set_min_width(190.0);
                if ui.button("Un dossier entier").on_hover_text("Tous ses programmes seront dans la liste. Rien n'est déplacé.").clicked() {
                    self.pick(frame, true);
                }
                if ui.button("Un programme").clicked() {
                    self.pick(frame, false);
                }
            });
            field
        });
        field.inner
    }

    fn refresh(&mut self) {
        if !self.scanning {
            self.icons.clear();
            self.search_disk();
        }
    }

    /// What the page shows, line by line.
    fn rows(&self, columns: usize) -> Vec<Row> {
        let mut rows = Vec::new();
        let group = |rows: &mut Vec<Row>, title, programs: &[usize], lines: usize| {
            if !programs.is_empty() {
                rows.push(Row::Title(title, programs.len()));
                rows.extend(programs.chunks(columns).take(lines).map(|line| Row::Tiles(line.to_vec())));
            }
        };
        let show = |section| self.memory.show(&self.programs, section, "");
        if !self.search.trim().is_empty() {
            group(&mut rows, "Résultats", &self.memory.show(&self.programs, self.section, &self.search), usize::MAX);
        } else if self.section == Section::Home {
            if !self.programs.is_empty() {
                rows.push(Row::Hero);
            }
            group(&mut rows, "Favoris", &show(Section::Favourites), usize::MAX);
            // The last one is already in the large card.
            let recent = show(Section::Recent);
            group(&mut rows, "Récents", if recent.len() > 1 { &recent } else { &[] }, 1);
            group(&mut rows, "Jeux", &show(Section::Games), 2);
            group(&mut rows, "Tous les programmes", &show(Section::Home), usize::MAX);
        } else {
            group(&mut rows, self.section.name(), &show(self.section), usize::MAX);
        }
        rows
    }

    /// Moves in the programs with the keyboard, while the search keeps the letters. Tells when to start the chosen one.
    fn keys(&mut self, ui: &Ui, rows: &[Row]) -> bool {
        let pressed = |key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if pressed(Key::Escape) {
            self.search.clear();
            self.selected = 0;
            self.to_top = true;
        }
        if pressed(Key::F5) {
            self.refresh();
        }
        let lines: Vec<usize> = rows.iter().filter_map(|row| if let Row::Tiles(line) = row { Some(line.len()) } else { None }).collect();
        let count: usize = lines.iter().sum();
        if count == 0 {
            return false;
        }
        let before = self.selected;
        // The line of the chosen program, and its place in it.
        let (mut line, mut place) = (0, self.selected.min(count - 1));
        while place >= lines[line] {
            place -= lines[line];
            line += 1;
        }
        let at = |line: usize| lines[..line].iter().sum::<usize>() + place.min(lines[line] - 1);
        if pressed(Key::ArrowDown) && line + 1 < lines.len() {
            self.selected = at(line + 1);
        }
        if pressed(Key::ArrowUp) && line > 0 {
            self.selected = at(line - 1);
        }
        // In a search, these two move in the text.
        if self.search.is_empty() {
            if pressed(Key::ArrowRight) && self.selected + 1 < count {
                self.selected += 1;
            }
            if pressed(Key::ArrowLeft) && self.selected > 0 {
                self.selected -= 1;
            }
        }
        if self.selected != before {
            (self.scroll_to_selected, self.keyboard) = (true, true);
        }
        // Only for a program that is marked, and from the search, so that Enter still works on the buttons reached with Tab.
        (self.keyboard || !self.search.trim().is_empty()) && ui.ctx().memory(|memory| memory.has_focus(search_id())) && pressed(Key::Enter)
    }

    fn main(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        const EDGE: f32 = 24.0;
        let width = ui.available_width() - EDGE;
        let columns = (((width + GAP) / (TILE.x + GAP)).floor() as usize).max(1);
        let tile = vec2((width + GAP) / columns as f32 - GAP, TILE.y);
        let start = self.renaming.is_none() && {
            let rows = self.rows(columns);
            self.keys(ui, &rows)
        };

        let field = ui.scope(|ui| {
            ui.set_width(width);
            self.top(ui, frame)
        });
        if field.inner.changed() {
            self.selected = 0;
            self.to_top = true;
        }
        if std::mem::take(&mut self.focus_search) {
            field.inner.request_focus();
        }
        ui.add_space(14.0);

        let rows = self.rows(columns);
        let tiles = rows.iter().filter_map(|row| if let Row::Tiles(line) = row { Some(line) } else { None }).flatten();
        let shown: Vec<usize> = tiles.copied().collect();
        self.selected = self.selected.min(shown.len().saturating_sub(1));
        let mut asked = if start { shown.get(self.selected).map(|&i| (i, Action::Launch)) } else { None };
        if shown.is_empty() {
            self.empty(ui);
            return;
        }

        let marked = self.keyboard || !self.search.trim().is_empty();
        let mut area = ScrollArea::vertical().auto_shrink([false, false]);
        if std::mem::take(&mut self.to_top) {
            area = area.vertical_scroll_offset(0.0);
        } else if std::mem::take(&mut self.scroll_to_selected) {
            let (mut top, mut first) = (0.0, 0);
            for row in &rows {
                if let Row::Tiles(line) = row {
                    if self.selected < first + line.len() {
                        break;
                    }
                    first += line.len();
                }
                top += row.height();
            }
            let height = ui.available_height();
            // The first line also shows what is above it.
            if first == 0 {
                area = area.vertical_scroll_offset(0.0);
            } else if top - TITLE < self.scrolled {
                area = area.vertical_scroll_offset(top - TITLE);
            } else if top + TILE.y + GAP > self.scrolled + height {
                area = area.vertical_scroll_offset(top + TILE.y + GAP - height);
            }
        }
        let output = area.show_viewport(ui, |ui, seen| {
            ui.set_height(rows.iter().map(Row::height).sum::<f32>() + GAP);
            let origin = ui.max_rect().min;
            let (mut top, mut first) = (0.0, 0);
            for (number, row) in rows.iter().enumerate() {
                let visible = top < seen.max.y && top + row.height() > seen.min.y;
                let place = origin + vec2(0.0, top);
                match row {
                    Row::Hero if visible => {
                        if let Some(action) = self.hero(ui, Rect::from_min_size(place, vec2(width, HERO))) {
                            asked = Some(action);
                        }
                    }
                    Row::Title(title, count) if visible => {
                        let line = ui.painter().text(place + vec2(2.0, 30.0), Align2::LEFT_CENTER, title, bold(19.0), TEXT);
                        ui.painter().text(pos2(line.right() + 10.0, line.center().y + 1.0), Align2::LEFT_CENTER, count, FontId::proportional(14.0), SOFT);
                    }
                    Row::Tiles(line) => {
                        if visible {
                            for (column, &i) in line.iter().enumerate() {
                                let rect = Rect::from_min_size(place + vec2(column as f32 * (tile.x + GAP), 0.0), tile);
                                if let Some(action) = self.tile(ui, rect, i, ui.scope_id().with((number, &self.programs[i].key)), marked && first + column == self.selected) {
                                    asked = Some((i, action));
                                    (self.selected, self.keyboard) = (first + column, false);
                                }
                            }
                        }
                        first += line.len();
                    }
                    _ => {}
                }
                top += row.height();
            }
        });
        self.scrolled = output.state.clamped_offset().y;
        if let Some((i, action)) = asked {
            self.act(self.programs[i].clone(), action);
        }
    }

    fn empty(&self, ui: &mut Ui) {
        let (sign, title, text) = if !self.search.trim().is_empty() {
            (Sign::Search, "Rien trouvé", "Essayez un autre mot, ou ajoutez le dossier du programme.")
        } else if self.scanning {
            (Sign::Refresh, "Recherche des programmes…", "Un instant.")
        } else {
            match self.section {
                Section::Home | Section::Programs => (Sign::Grid, "Aucun programme", "Cliquez sur Ajouter, ou glissez un .exe ou un dossier dans la fenêtre."),
                Section::Games => (Sign::Game, "Aucun jeu pour l'instant", "Ajoutez le dossier de vos jeux. Clic droit sur un programme pour le ranger ici."),
                Section::Favourites => (Sign::Star, "Aucun favori", "Passez la souris sur un programme et cliquez sur son étoile."),
                Section::Recent => (Sign::Clock, "Rien de récent", "Ce que vous lancez d'ici apparaîtra dans cette liste."),
                Section::Installers => (Sign::Download, "Aucun installateur", "Ceux de vos téléchargements seront ici."),
                Section::Windows => (Sign::Tools, "Aucun outil", "Les outils de Windows seront ici."),
                Section::Hidden => (Sign::Hidden, "Rien de masqué", "Ce que vous masquez sera ici."),
            }
        };
        let look = self.look();
        let center = ui.max_rect().center() - vec2(0.0, 20.0);
        draw::glow(ui.painter(), center - vec2(0.0, 40.0), 150.0, look.accent.gamma_multiply(0.22));
        self.signs.draw(ui.painter(), sign, center - vec2(0.0, 40.0), 62.0, TEXT);
        ui.painter().text(center + vec2(0.0, 24.0), Align2::CENTER_CENTER, title, bold(21.0), TEXT);
        ui.painter().text(center + vec2(0.0, 54.0), Align2::CENTER_CENTER, text, FontId::proportional(14.5), SOFT);
    }

    /// The large card at the top: the last program that was started, or a few of them the first time.
    fn hero(&mut self, ui: &mut Ui, rect: Rect) -> Option<(usize, Action)> {
        let look = self.look();
        let last = self.memory.show(&self.programs, Section::Recent, "").first().copied();
        let colour = last.and_then(|i| self.icon(i)).map_or(look.accent, |(_, colour)| mix(colour, look.accent, 0.15));
        let (left, right) = (mix(colour, Color32::BLACK, 0.18), mix(mix(colour, look.second, 0.55), Color32::BLACK, 0.42));
        draw::shadow(ui.painter(), rect, 22, 30, colour.gamma_multiply(0.22));
        ui.painter().add(draw::gradient(rect, 22.0, (Vec2::ZERO, left), (vec2(1.0, 0.6), right)));
        let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
        painter.circle_stroke(rect.right_center() - vec2(150.0, 0.0), 128.0, Stroke::new(34.0, Color32::from_white_alpha(9)));
        painter.circle_stroke(rect.right_center() - vec2(150.0, 0.0), 210.0, Stroke::new(34.0, Color32::from_white_alpha(6)));
        ui.painter().rect_stroke(rect, CornerRadius::same(22), Stroke::new(1.0, Color32::from_white_alpha(34)), StrokeKind::Inside);

        let (x, room, pale) = (rect.left() + 32.0, (rect.width() - 340.0).max(200.0), Color32::from_white_alpha(205));
        let Some(i) = last else {
            let games = self.memory.count(&self.programs, Section::Games);
            let programs = self.memory.count(&self.programs, Section::Home) - games;
            let several = |count: usize, one: &str| format!("{count} {one}{}", if count > 1 { "s" } else { "" });
            let line = if games > 0 { format!("{} et {}, à un clic.", several(programs, "programme"), several(games, "jeu").replace("jeus", "jeux")) } else { format!("{}, à un clic.", several(programs, "programme")) };
            draw::text(ui, (pos2(x, rect.center().y - 46.0), Align::Min), "Tout est là.", (bold(38.0), Color32::WHITE), (room, 1));
            draw::text(ui, (pos2(x, rect.center().y + 12.0), Align::Min), &line, (FontId::proportional(16.0), pale), (room, 2));
            self.fan(ui, &painter, rect);
            return None;
        };

        let name = self.memory.name(&self.programs[i]).to_string();
        draw::text(ui, (pos2(x, rect.top() + 32.0), Align::Min), "Reprendre", (FontId::proportional(14.5), pale), (room, 1));
        draw::text(ui, (pos2(x, rect.top() + 54.0), Align::Min), &name, (bold(34.0), Color32::WHITE), (room, 1));
        let button = Rect::from_min_size(pos2(x, rect.bottom() - 74.0), vec2(136.0, 44.0));
        let response = ui.interact(button, ui.scope_id().with("hero"), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Lancer {name}")));
        let lit = ease(ui.ctx().animate_bool(response.id, response.hovered()));
        draw::shadow(ui.painter(), button, 22, 16, Color32::from_black_alpha(70));
        ui.painter().rect_filled(button.expand(1.5 * lit), CornerRadius::same(24), Color32::WHITE);
        if response.has_focus() {
            ui.painter().rect_stroke(button.expand(3.0), CornerRadius::same(25), Stroke::new(1.5, Color32::WHITE), StrokeKind::Outside);
        }
        let ink = mix(colour, Color32::BLACK, 0.62);
        draw::play(ui.painter(), button.left_center() + vec2(32.0, 0.0), 10.0, ink);
        ui.painter().text(button.left_center() + vec2(50.0, 0.0), Align2::LEFT_CENTER, "Lancer", bold(16.0), ink);
        if let Some((texture, _)) = self.icon(i) {
            let picture = Rect::from_center_size(rect.right_center() - vec2(150.0, 0.0), Vec2::splat(116.0));
            draw::glow(&painter, picture.center(), 130.0, Color32::from_white_alpha(46));
            draw::picture(&painter, texture, picture);
        }
        response.clicked().then_some((i, Action::Launch))
    }

    /// A few icons held like cards.
    fn fan(&mut self, ui: &Ui, painter: &egui::Painter, rect: Rect) {
        const CARDS: usize = 5;
        if rect.width() < 640.0 {
            return;
        }
        // From everywhere in the list, rather than five that start with the same letter.
        let all = self.memory.show(&self.programs, Section::Home, "");
        let cards = CARDS.min(all.len());
        let picked: Vec<usize> = (0..cards).map(|step| all[step * all.len() / cards]).collect();
        let count = picked.len();
        for (place, i) in picked.into_iter().enumerate() {
            let Some((texture, colour)) = self.icon(i) else { continue };
            let away = place as f32 - (count as f32 - 1.0) / 2.0;
            let arrived = ease(ui.ctx().animate_bool_with_time(Id::unique(("fan", place)), true, 0.35));
            let center = rect.right_center() + vec2(-178.0 + away * 56.0 * arrived, away * away * 7.0 + 4.0);
            let turn = Rot2::from_angle(away * 0.13 * arrived);
            let card = Rect::from_center_size(center, vec2(92.0, 118.0));
            let mut under = draw::gradient(card.expand(1.5), 19.0, (Vec2::ZERO, Color32::from_white_alpha(90)), (vec2(0.0, 1.0), Color32::from_white_alpha(20)));
            let mut face = draw::gradient(card, 18.0, (Vec2::ZERO, mix(colour, Color32::BLACK, 0.45)), (vec2(0.0, 1.0), mix(colour, Color32::BLACK, 0.78)));
            let mut picture = Mesh::with_texture(texture);
            picture.add_rect_with_uv(Rect::from_center_size(center, Vec2::splat(58.0)), Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            for mesh in [&mut under, &mut face, &mut picture] {
                mesh.rotate(turn, center);
            }
            painter.extend([under, face, picture].map(egui::Shape::mesh));
        }
    }

    /// The icon of a program and its colour, once found.
    fn icon(&mut self, i: usize) -> Option<(egui::TextureId, Color32)> {
        let program = &self.programs[i];
        if let Some(icon) = self.icons.get(&program.key) {
            return icon.as_ref().map(|icon| (icon.texture.id(), icon.colour));
        }
        let _ = self.icon_wanted.send(program.clone());
        self.icons.insert(program.key.clone(), None);
        None
    }

    fn tile(&mut self, ui: &mut Ui, rect: Rect, i: usize, id: Id, selected: bool) -> Option<Action> {
        let look = self.look();
        let icon = self.icon(i);
        let program = &self.programs[i];
        let (name, favourite) = (self.memory.name(program), self.memory.is_favourite(program));
        let response = ui.interact(rect, id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));

        // The star is in the way of `hovered`, and must not go when the mouse reaches it.
        let hovered = response.contains_pointer() || response.context_menu_opened();
        let lit = ease(ui.ctx().animate_bool(id, hovered));
        let colour = icon.map_or(Color32::from_rgb(112, 118, 140), |(_, colour)| colour);
        let (face, painter) = (rect.translate(vec2(0.0, -3.0 * lit)), ui.painter());
        if lit > 0.0 {
            draw::shadow(painter, face, 18, 26, colour.gamma_multiply(0.38 * lit));
        }
        let edge = if selected || response.has_focus() { Stroke::new(2.0, look.accent) } else { Stroke::new(1.0, mix(Color32::from_white_alpha(20), colour.gamma_multiply(0.9), lit)) };
        draw::card(painter, face, 18, colour.gamma_multiply(0.30 + 0.22 * lit), colour.gamma_multiply(0.08 + 0.12 * lit), edge);
        let picture = Rect::from_center_size(pos2(face.center().x, face.top() + 20.0 + ICON / 2.0), Vec2::splat(ICON + 5.0 * lit));
        match icon {
            Some((texture, _)) => draw::picture(painter, texture, picture),
            // Its first letter, until the icon comes.
            None => {
                painter.rect_filled(picture, CornerRadius::same(16), Color32::from_white_alpha(18));
                let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
                painter.text(picture.center(), Align2::CENTER_CENTER, letter, bold(28.0), SOFT);
            }
        }
        draw::text(ui, (pos2(face.center().x, face.top() + 96.0), Align::Center), name, (FontId::proportional(13.5), TEXT), (face.width() - 20.0, 2));

        let mut action = response.clicked().then_some(Action::Launch);
        // The star, always there on favourites and on the others only under the mouse.
        if favourite || hovered {
            let corner = Rect::from_min_size(pos2(face.right() - 34.0, face.top() + 6.0), Vec2::splat(28.0));
            let star = ui.interact(corner, id.with("star"), Sense::click());
            let gold = Color32::from_rgb(255, 200, 70);
            draw::star(ui.painter(), corner.center(), 7.5, favourite, if favourite || star.hovered() { gold } else { TEXT });
            star.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, favourite, format!("{name} dans les favoris")));
            if star.on_hover_text(if favourite { "Retirer des favoris" } else { "Ajouter aux favoris" }).clicked() {
                action = Some(Action::Favourite);
            }
        }
        response.context_menu(|ui| {
            ui.set_min_width(210.0);
            let hidden = self.memory.is_hidden(program);
            let mut entry = |ui: &mut Ui, text: &str, asked: Action| {
                if ui.button(text).clicked() {
                    action = Some(asked);
                    ui.close();
                }
            };
            entry(ui, "Lancer", Action::Launch);
            // The links of Steam and Epic only open their own app.
            if program.target.is_some() {
                entry(ui, "Lancer en administrateur", Action::LaunchAsAdministrator);
            }
            ui.separator();
            entry(ui, if favourite { "Retirer des favoris" } else { "Ajouter aux favoris" }, Action::Favourite);
            entry(ui, if self.memory.is_game(program) { "Ranger dans Programmes" } else { "Ranger dans Jeux" }, Action::Game);
            entry(ui, "Renommer dans le lanceur", Action::Rename);
            entry(ui, "Ouvrir son dossier", Action::Reveal);
            entry(ui, if hidden { "Ne plus masquer" } else { "Masquer" }, Action::Hide);
            ui.separator();
            let place = program.target.as_deref().map(|path| path.display().to_string()).unwrap_or_else(|| program.key.clone());
            ui.add(Label::new(RichText::new(&place).size(12.0).color(SOFT)).truncate()).on_hover_text(&place);
        });
        action
    }

    fn rename(&mut self) {
        let Some(renaming) = &mut self.renaming else { return };
        let mut done = None;
        let modal = Modal::new(Id::unique("rename")).frame(Frame::popup(&self.context.global_style()).inner_margin(Margin::same(18))).show(&self.context.clone(), |ui| {
            ui.set_width(320.0);
            ui.label(RichText::new("Renommer dans le lanceur").size(16.0).strong());
            ui.label(RichText::new("Le fichier garde son nom. Laissez vide pour retrouver le nom d'origine.").weak());
            ui.add_space(6.0);
            let field = ui.add(TextEdit::singleline(&mut renaming.name).hint_text(renaming.program.name.as_str()).frame(field_frame(ui)).desired_width(f32::INFINITY));
            if std::mem::take(&mut renaming.is_new) {
                field.request_focus();
            }
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            ui.add_space(6.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.button("Enregistrer").clicked() || enter {
                    done = Some(true);
                }
                if ui.button("Annuler").clicked() {
                    done = Some(false);
                }
            });
        });
        if done.is_none() && modal.should_close() {
            done = Some(false);
        }
        if let Some(save) = done
            && let Some(renaming) = self.renaming.take()
        {
            self.focus_search = true;
            if save {
                let name = renaming.name.trim();
                self.memory.choice(&renaming.program).name = (!name.is_empty() && name != renaming.program.name).then(|| name.to_string());
                self.save();
            }
        }
    }

    fn show_message(&mut self, ui: &Ui) {
        let Some(message) = &self.message else { return };
        let left = message.until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            self.message = None;
            return;
        }
        ui.ctx().request_repaint_after(left);
        egui::Area::new(Id::unique("message")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -18.0)).interactable(false).order(egui::Order::Tooltip).show(ui.ctx(), |ui| {
            let edge = if message.is_error { Color32::from_rgb(255, 92, 92) } else { ui.visuals().window_stroke.color };
            Frame::popup(ui.style()).inner_margin(Margin::symmetric(16, 10)).stroke(Stroke::new(1.0, edge)).show(ui, |ui| {
                ui.set_max_width(480.0);
                ui.label(&message.text);
            });
        });
    }
}

impl eframe::App for App {
    fn logic(&mut self, _: &Context, _: &mut eframe::Frame) {
        self.listen();
    }

    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        let dropped: Vec<PathBuf> = ui.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.add(&dropped);
        }
        draw::background(ui.painter(), ui.max_rect(), self.look());
        let side = Frame::new().fill(Color32::from_black_alpha(70)).inner_margin(Margin::same(14));
        Panel::left("sections").exact_size(226.0).resizable(false).show_separator_line(false).frame(side).show(ui, |ui| self.sidebar(ui));
        egui::CentralPanel::default().frame(Frame::new().inner_margin(Margin { left: 26, right: 4, top: 18, bottom: 0 })).show(ui, |ui| self.main(ui, frame));
        if ui.input(|input| !input.raw.hovered_files.is_empty()) {
            let (screen, painter) = (ui.ctx().viewport_rect(), ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("drop"))));
            painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(170));
            painter.text(screen.center(), Align2::CENTER_CENTER, "Déposez ici pour ajouter", FontId::proportional(24.0), Color32::WHITE);
        }
        self.rename();
        self.show_message(ui);
    }
}

fn search_id() -> Id {
    Id::unique("search")
}

fn field_frame(ui: &Ui) -> Frame {
    Frame::new().fill(ui.visuals().extreme_bg_color).stroke(ui.visuals().window_stroke).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(12, 9))
}

/// Finds icons one after the other, on a thread of its own.
fn find_icons(wanted: Receiver<Program>, tell: Sender<Event>, context: Context) {
    thread::spawn(move || {
        system::prepare_thread();
        for program in wanted {
            if tell.send(Event::Icon(program.key.clone(), system::icon(&program))).is_err() {
                break;
            }
            context.request_repaint();
        }
    });
}
