//! The window: the sections on the left, the programs on the right.

use crate::{
    library::{Found, Memory, Program, Section},
    system,
};
use eframe::egui::{
    self, Align, Align2, Color32, ColorImage, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Frame, Id, Key, Label, Layout, Margin, Mesh, Modal, Modifiers, Panel, Pos2, Rect, Response, RichText, Role, ScrollArea, Sense, Shadow, Shape,
    Stroke, StrokeKind, TextEdit, TextureHandle, TextureOptions, Ui, Vec2, WidgetInfo, pos2, text::LayoutJob, vec2,
};
use std::{
    collections::HashMap,
    f32::consts::TAU,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const ACCENT: Color32 = Color32::from_rgb(0xff, 0x5c, 0x38);
const TILE: Vec2 = vec2(124.0, 122.0);
const GAP: f32 = 8.0;
const ICON: f32 = 48.0;
/// A second click this soon is the end of a double click, not a wish to start the program twice.
const DOUBLE_CLICK: Duration = Duration::from_millis(1500);

/// What the other threads have to say.
enum Event {
    Found { scan: u32, found: Found },
    Scanned { scan: u32, missing: Vec<PathBuf> },
    Icon(String, Option<ColorImage>),
    Launched(Program, Result<(), String>),
    Failed(String),
    Picked(Vec<PathBuf>),
}

/// What was asked on a program.
enum Action { Launch, LaunchAsAdministrator, Reveal, Favourite, Hide, Rename }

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
    icons: HashMap<String, Option<TextureHandle>>,
    icon_wanted: Sender<Program>,
    tell: Sender<Event>,
    events: Receiver<Event>,
    section: Section,
    search: String,
    selected: usize,
    scroll_to_selected: bool,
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
        set_look(&context);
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
            icon_wanted,
            tell,
            events,
            section: Section::Programs,
            search: String::new(),
            selected: 0,
            scroll_to_selected: false,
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
                    let texture = image.map(|image| self.context.load_texture(&key, image, TextureOptions::LINEAR));
                    self.icons.insert(key, texture);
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
            Action::Rename => self.renaming = Some(Renaming { name: self.memory.name(&program).to_string(), program, is_new: true }),
        }
    }

    fn sidebar(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        ui.add_space(4.0);
        for section in Section::ALL {
            let count = self.memory.count(&self.programs, section);
            if section_button(ui, section, count, self.section == section && self.search.trim().is_empty()).clicked() {
                self.section = section;
                self.search.clear();
                self.selected = 0;
                self.scroll_to_selected = true;
                self.focus_search = true;
            }
        }
        ui.add_space(18.0);
        ui.label(RichText::new("DOSSIERS").size(11.0).weak());
        ui.add_space(2.0);
        ui.label(RichText::new("Menu Démarrer, Bureau et Téléchargements").weak()).on_hover_text("Toujours inclus");

        let mut removed = None;
        ui.with_layout(Layout::bottom_up(Align::Center).with_cross_justify(true), |ui| {
            ui.add_space(4.0);
            let refresh = if self.scanning { "Recherche…" } else { "Actualiser" };
            if ui.add_enabled(!self.scanning, egui::Button::new(refresh)).on_hover_text("F5").clicked() {
                self.icons.clear();
                self.search_disk();
            }
            if ui.button("Ajouter un programme").clicked() {
                self.pick(frame, false);
            }
            if ui.button("Ajouter un dossier").on_hover_text("Tous les programmes de ce dossier seront dans la liste. Rien n'est déplacé.").clicked() {
                self.pick(frame, true);
            }
            ui.add_space(6.0);
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for (i, folder) in self.memory.folders.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let missing = self.missing.contains(folder);
                            let name = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy().to_string();
                            let text = RichText::new(&name);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let remove = ui.add(egui::Button::new(RichText::new("×").size(16.0)).frame(false)).on_hover_text("Retirer de la liste. Le dossier reste sur l'ordinateur.");
                                remove.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Retirer {name}")));
                                if remove.clicked() {
                                    removed = Some(i);
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    let label = ui.add(Label::new(if missing { text.weak().strikethrough() } else { text }).truncate());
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

    /// Moves in the programs with the keyboard, while the search keeps the letters. Tells when to start the chosen one.
    fn keys(&mut self, ui: &Ui, columns: usize, count: usize) -> bool {
        let pressed = |key| ui.input_mut(|input| input.consume_key(Modifiers::NONE, key));
        if pressed(Key::Escape) {
            self.search.clear();
            self.selected = 0;
        }
        if pressed(Key::F5) && !self.scanning {
            self.icons.clear();
            self.search_disk();
        }
        if count == 0 {
            return false;
        }
        let before = self.selected;
        if pressed(Key::ArrowDown) && self.selected + columns < count {
            self.selected += columns;
        }
        if pressed(Key::ArrowUp) && self.selected >= columns {
            self.selected -= columns;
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
        self.scroll_to_selected |= self.selected != before;
        // Only from the search, so that Enter still works on the buttons reached with Tab.
        ui.ctx().memory(|memory| memory.has_focus(search_id())) && pressed(Key::Enter)
    }

    fn main(&mut self, ui: &mut Ui) {
        let columns = (((ui.available_width() + GAP) / (TILE.x + GAP)).floor() as usize).max(1);
        let mut shown = self.memory.show(&self.programs, self.section, &self.search);
        self.selected = self.selected.min(shown.len().saturating_sub(1));
        let mut asked = None;
        if self.renaming.is_none() {
            let searched = self.search.clone();
            let start = self.keys(ui, columns, shown.len());
            if self.search != searched {
                shown = self.memory.show(&self.programs, self.section, &self.search);
            }
            if start && let Some(&i) = shown.get(self.selected) {
                asked = Some((i, Action::Launch));
            }
        }

        let field = TextEdit::singleline(&mut self.search).id(search_id()).hint_text("Chercher un programme").font(FontId::proportional(16.0));
        let field = ui.add(field.frame(field_frame(ui)).desired_width(f32::INFINITY));
        if field.changed() {
            self.selected = 0;
            self.scroll_to_selected = true;
            shown = self.memory.show(&self.programs, self.section, &self.search);
        }
        if std::mem::take(&mut self.focus_search) {
            field.request_focus();
        }
        ui.add_space(10.0);

        if shown.is_empty() {
            let text = if !self.search.trim().is_empty() {
                "Aucun programme ne correspond."
            } else if self.scanning {
                "Recherche des programmes…"
            } else {
                match self.section {
                    Section::Programs => "Aucun programme trouvé. Ajoutez un dossier, ou glissez un .exe ici.",
                    Section::Favourites => "Clic droit sur un programme, puis Ajouter aux favoris.",
                    Section::Recent => "Les programmes lancés d'ici apparaîtront dans cette liste.",
                    Section::Installers => "Aucun installateur trouvé.",
                    Section::Windows => "Aucun outil Windows trouvé.",
                    Section::Hidden => "Aucun programme masqué.",
                }
            };
            ui.centered_and_justified(|ui| ui.label(RichText::new(text).size(15.0).weak()));
            return;
        }

        ui.spacing_mut().item_spacing = Vec2::splat(GAP);
        let mut area = ScrollArea::vertical().auto_shrink([false, false]);
        if std::mem::take(&mut self.scroll_to_selected) {
            // Rows out of sight are not drawn, so the place is worked out rather than asked.
            let (top, height) = ((self.selected / columns) as f32 * (TILE.y + GAP), ui.available_height());
            if top < self.scrolled {
                area = area.vertical_scroll_offset(top);
            } else if top + TILE.y > self.scrolled + height {
                area = area.vertical_scroll_offset(top + TILE.y - height);
            }
        }
        let output = area.show_rows(ui, TILE.y, shown.len().div_ceil(columns), |ui, rows| {
            for row in rows {
                ui.horizontal(|ui| {
                    for (place, &i) in shown.iter().enumerate().skip(row * columns).take(columns) {
                        if let Some(action) = self.tile(ui, i, place == self.selected) {
                            asked = Some((i, action));
                            self.selected = place;
                        }
                    }
                });
            }
        });
        self.scrolled = output.state.clamped_offset().y;
        if let Some((i, action)) = asked {
            self.act(self.programs[i].clone(), action);
        }
    }

    fn tile(&mut self, ui: &mut Ui, i: usize, selected: bool) -> Option<Action> {
        let program = &self.programs[i];
        let (name, favourite) = (self.memory.name(program), self.memory.is_favourite(program));
        let (rect, response) = ui.allocate_exact_size(TILE, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        let icon = self.icons.get(&program.key).cloned().unwrap_or_else(|| {
            let _ = self.icon_wanted.send(program.clone());
            self.icons.insert(program.key.clone(), None);
            None
        });

        let visuals = ui.visuals();
        // The star is in the way of `hovered`, and must not go when the mouse reaches it.
        let (hovered, strong) = (response.contains_pointer() || response.context_menu_opened(), visuals.strong_text_color());
        let fill = if hovered { visuals.widgets.hovered.weak_bg_fill } else { Color32::TRANSPARENT };
        let edge = if selected || response.has_focus() { Stroke::new(1.5, ACCENT) } else { Stroke::NONE };
        ui.painter().rect(rect, CornerRadius::same(12), fill, edge, StrokeKind::Inside);
        let picture = Rect::from_center_size(pos2(rect.center().x, rect.top() + 14.0 + ICON / 2.0), Vec2::splat(ICON));
        match icon {
            Some(icon) => {
                ui.painter().image(icon.id(), picture, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            // Its first letter, until the icon comes.
            None => {
                ui.painter().rect_filled(picture, CornerRadius::same(12), ui.visuals().faint_bg_color.gamma_multiply(2.0));
                let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
                ui.painter().text(picture.center(), Align2::CENTER_CENTER, letter, FontId::proportional(22.0), ui.visuals().weak_text_color());
            }
        }
        let mut text = LayoutJob::simple(name.to_string(), FontId::proportional(13.0), if hovered { strong } else { ui.visuals().text_color() }, TILE.x - 14.0);
        text.halign = Align::Center;
        text.wrap.max_rows = 2;
        let text = ui.fonts_mut(|fonts| fonts.layout_job(text));
        ui.painter().galley(pos2(rect.center().x, picture.bottom() + 9.0), text, strong);

        let mut action = response.clicked().then_some(Action::Launch);
        // The star, always there on favourites and on the others only under the mouse.
        if favourite || hovered {
            let corner = Rect::from_min_size(pos2(rect.right() - 28.0, rect.top() + 4.0), Vec2::splat(24.0));
            let star = ui.interact(corner, response.id.with("star"), Sense::click());
            let colour = if favourite || star.hovered() { ACCENT } else { ui.visuals().weak_text_color() };
            draw_star(ui, corner.center(), 7.5, favourite, colour);
            star.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, favourite, format!("{name} dans les favoris")));
            if star.on_hover_text(if favourite { "Retirer des favoris" } else { "Ajouter aux favoris" }).clicked() {
                action = Some(Action::Favourite);
            }
        }
        let place = program.target.as_deref().map(|path| path.display().to_string()).unwrap_or_else(|| program.key.clone());
        let response = response.on_hover_ui(|ui| {
            ui.set_max_width(420.0);
            ui.label(RichText::new(name).strong());
            ui.label(RichText::new(place).weak());
        });
        response.context_menu(|ui| {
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
            entry(ui, "Renommer dans le lanceur", Action::Rename);
            entry(ui, "Ouvrir son dossier", Action::Reveal);
            ui.separator();
            entry(ui, if hidden { "Ne plus masquer" } else { "Masquer" }, Action::Hide);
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
            let edge = if message.is_error { ACCENT } else { ui.visuals().window_stroke.color };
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
        let (side, page) = (ui.visuals().panel_fill, ui.visuals().window_fill);
        Panel::left("sections").exact_size(224.0).resizable(false).show_separator_line(false).frame(Frame::new().fill(side).inner_margin(Margin::same(12))).show(ui, |ui| self.sidebar(ui, frame));
        egui::CentralPanel::default().frame(Frame::new().fill(page).inner_margin(Margin { left: 18, right: 10, top: 16, bottom: 0 })).show(ui, |ui| self.main(ui));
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

/// Drawn by hand, since the letters of Windows have no star.
fn draw_star(ui: &Ui, center: Pos2, size: f32, full: bool, colour: Color32) {
    let points: Vec<Pos2> = (0..10)
        .map(|i| center + Vec2::angled(TAU * (i as f32 / 10.0 - 0.25)) * if i % 2 == 0 { size } else { size * 0.45 })
        .collect();
    if full {
        let mut inside = Mesh::default();
        inside.colored_vertex(center, colour);
        points.iter().for_each(|&point| inside.colored_vertex(point, colour));
        (0..10).for_each(|i| inside.add_triangle(0, i + 1, (i + 1) % 10 + 1));
        ui.painter().add(inside);
    }
    ui.painter().add(Shape::closed_line(points, Stroke::new(1.2, colour)));
}

fn section_button(ui: &mut Ui, section: Section, count: usize, open: bool) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Tab, true, open, section.name()));
    let visuals = ui.visuals();
    let fill = if open {
        visuals.widgets.active.weak_bg_fill
    } else if response.hovered() {
        visuals.widgets.hovered.weak_bg_fill
    } else {
        Color32::TRANSPARENT
    };
    let edge = if response.has_focus() { Stroke::new(1.5, ACCENT) } else { Stroke::NONE };
    let (text, weak) = (if open { visuals.strong_text_color() } else { visuals.text_color() }, visuals.weak_text_color());
    ui.painter().rect(rect, CornerRadius::same(8), fill, edge, StrokeKind::Inside);
    if open {
        ui.painter().rect_filled(Rect::from_center_size(pos2(rect.left() + 2.0, rect.center().y), vec2(3.0, 16.0)), CornerRadius::same(2), ACCENT);
    }
    ui.painter().text(rect.left_center() + vec2(14.0, 0.0), Align2::LEFT_CENTER, section.name(), FontId::proportional(14.0), text);
    if count > 0 {
        ui.painter().text(rect.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, count, FontId::proportional(12.0), weak);
    }
    response
}

fn set_look(context: &Context) {
    // The letters of Windows, when they are there.
    if let Ok(font) = std::fs::read(system::windows_folder().join("Fonts\\segoeui.ttf")) {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert("Segoe UI".into(), FontData::from_owned(font).into());
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "Segoe UI".into());
        context.set_fonts(fonts);
    }
    context.all_styles_mut(|style| {
        let dark = style.visuals.dark_mode;
        let grey = |dark_one: u8, light_one: u8| Color32::from_gray(if dark { dark_one } else { light_one });
        style.spacing.button_padding = vec2(12.0, 7.0);
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.interaction.selectable_labels = false;
        let visuals = &mut style.visuals;
        visuals.panel_fill = grey(20, 240);
        visuals.window_fill = grey(27, 252);
        visuals.extreme_bg_color = grey(38, 238);
        visuals.selection.bg_fill = ACCENT.gamma_multiply(0.45);
        visuals.selection.stroke = Stroke::new(1.0, grey(255, 0));
        visuals.window_corner_radius = CornerRadius::same(12);
        visuals.menu_corner_radius = CornerRadius::same(10);
        visuals.window_stroke = Stroke::new(1.0, grey(58, 210));
        visuals.popup_shadow = Shadow { offset: [0, 6], blur: 18, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 35 }) };
        let widgets = &mut visuals.widgets;
        for (state, fill) in [(&mut widgets.inactive, grey(42, 226)), (&mut widgets.hovered, grey(52, 230)), (&mut widgets.active, grey(60, 218)), (&mut widgets.open, grey(52, 230))] {
            state.corner_radius = CornerRadius::same(8);
            state.weak_bg_fill = fill;
            state.bg_fill = fill;
            state.bg_stroke = Stroke::NONE;
            state.expansion = 0.0;
        }
        widgets.inactive.fg_stroke.color = grey(215, 45);
        widgets.noninteractive.fg_stroke.color = grey(205, 55);
    });
}
