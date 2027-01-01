//! What the launcher looks like. Sizes are those of a screen 1080 points high, times `u`.

use crate::{
    app::{App, Menu, Page, Row, Use, now},
    draw::{self, GREY, Look, SOFT, Sign, TEXT, bold, ease, mix},
    library::{self, Program},
    pad::Hand,
    system,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Frame, Id, Key, Layout, Margin, MouseWheelUnit, Painter, Pos2, Rect, RichText, Role, Sense, Shape, Stroke, StrokeKind, TextEdit, TextureId, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::time::{Duration, Instant};

const TALL: Vec2 = vec2(216.0, 324.0);
const SQUARE: Vec2 = vec2(196.0, 196.0);
const GAP: f32 = 22.0;
const EDGE: f32 = 90.0;
/// How long the picture of a game that starts stays.
const STARTING: f64 = 3.5;

/// A picture that is ready.
#[derive(Clone, Copy)]
struct Seen { id: TextureId, size: Vec2, colour: Color32, light: f32 }

/// How a card is shown.
#[derive(Clone, Copy)]
struct Shown {
    rect: Rect,
    tall: bool,
    /// From 0 to 1, for the chosen one.
    grown: f32,
    /// From 0 to 1, for those that fade away.
    light: f32,
    hovered: bool,
}

/// What to press, drawn as it is on the gamepad or on the keyboard.
#[derive(Clone, Copy)]
enum Button { Accept, Back, Options, Search, Before, After, Menu }

fn soft(size: f32) -> FontId {
    FontId::proportional(size)
}

impl App {
    fn look(&self) -> &'static Look {
        draw::look(&self.memory.look)
    }

    fn seen(&mut self, ui: &Ui, purpose: Use, place: String, program: Option<&Program>) -> Option<Seen> {
        let time = ui.input(|input| input.time);
        let drawn = self.picture((purpose, place), program)?;
        let light = ((time - drawn.since) / 0.25).clamp(0.0, 1.0) as f32;
        let seen = Seen { id: drawn.texture.id(), size: drawn.texture.resolution_vec2(), colour: drawn.colour, light: ease(light) };
        if light < 1.0 {
            ui.ctx().request_repaint();
        }
        Some(seen)
    }

    fn icon(&mut self, ui: &Ui, program: &Program) -> Option<Seen> {
        self.seen(ui, Use::Icon, program.key.clone(), Some(program))
    }

    fn poster(&mut self, ui: &Ui, program: &Program) -> Option<Seen> {
        let path = self.memory.poster(program)?.to_string_lossy().into_owned();
        self.seen(ui, Use::Poster, path, None)
    }

    fn colour(&mut self, ui: &Ui, program: &Program) -> Color32 {
        self.poster(ui, program).or_else(|| self.icon(ui, program)).map_or(GREY, |seen| seen.colour)
    }

    pub fn draw(&mut self, ui: &mut Ui, frame: &eframe::Frame) {
        let screen = ui.max_rect();
        let u = (screen.height() / 1080.0).min(screen.width() / 1500.0).max(0.58);
        let fit = |card: Vec2| (((screen.width() / u - 2.0 * EDGE + GAP) / (card.x + GAP)).floor() as usize).max(1);
        self.arrange((fit(TALL), fit(SQUARE)));

        self.background(ui, screen);
        // The page is out of reach behind a menu.
        let free = self.menu.is_none() && self.starting.is_none() && self.renaming.is_none();
        self.wheel(ui, free);
        if self.page == Page::Home {
            self.about(ui, screen, u, frame, free);
        }
        self.cards(ui, screen, u, frame, free);
        if self.page == Page::Search {
            self.query(ui, screen, u);
        }
        self.top(ui, screen, u, free);
        self.hints(ui, screen, u);
        self.draw_menu(ui, screen, u, frame);
        self.draw_starting(ui, screen, u);
        self.rename(ui);
        self.show_message(ui);
        if ui.input(|input| !input.raw.hovered_files.is_empty()) {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("drop")));
            painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha(190));
            painter.text(screen.center(), Align2::CENTER_CENTER, "Déposez ici pour ajouter", bold(34.0 * u), TEXT);
        }
    }

    /// The picture of the chosen game on the whole screen, which melts into the next one.
    fn background(&mut self, ui: &Ui, screen: Rect) {
        const MELT: f64 = 0.45;
        let (look, time) = (self.look(), ui.input(|input| input.time));
        ui.painter().rect_filled(screen, CornerRadius::ZERO, look.base);
        let wanted = self.chosen().cloned();
        let same = |a: &Option<Program>, b: &Option<Program>| a.as_ref().map(|a| &a.key) == b.as_ref().map(|b| &b.key);
        // On the letters of the search, what was there stays.
        if wanted.is_some() && !same(&wanted, &self.scene.0) && time - self.scene.2 > MELT * 0.4 {
            self.scene = (wanted.clone(), self.scene.0.take(), time);
        } else if wanted.is_some() && !same(&wanted, &self.scene.0) {
            ui.ctx().request_repaint();
        }
        let melted = ((time - self.scene.2) / MELT).clamp(0.0, 1.0) as f32;
        if melted < 1.0 {
            ui.ctx().request_repaint();
        }
        let (front, back) = (self.scene.0.clone(), self.scene.1.clone());
        if let Some(back) = back.filter(|_| melted < 1.0) {
            self.scenery(ui, screen, &back, 1.0);
        }
        if let Some(front) = front {
            self.scenery(ui, screen, &front, ease(melted));
        }
        // Dark where there is something to read.
        let (base, none) = (look.base, look.base.gamma_multiply(0.0));
        let quiet = self.page != Page::Home;
        if quiet {
            ui.painter().rect_filled(screen, CornerRadius::ZERO, base.gamma_multiply(0.72));
        }
        draw::shade(ui.painter(), Rect::from_min_size(screen.min, vec2(screen.width() * 0.66, screen.height())), [base.gamma_multiply(0.9), none, base.gamma_multiply(0.9), none]);
        let low = Rect::from_min_max(pos2(screen.left(), screen.top() + screen.height() * 0.3), pos2(screen.right(), screen.top() + screen.height() * 0.74));
        draw::shade(ui.painter(), low, [none, none, base, base]);
        ui.painter().rect_filled(Rect::from_min_max(low.left_bottom(), screen.max), CornerRadius::ZERO, base);
        draw::shade(ui.painter(), Rect::from_min_size(screen.min, vec2(screen.width(), screen.height() * 0.16)), [base.gamma_multiply(0.7), base.gamma_multiply(0.7), none, none]);
        if let Some(program) = self.scene.0.clone() {
            let colour = self.colour(ui, &program);
            draw::glow(ui.painter(), pos2(screen.center().x, screen.bottom() + screen.height() * 0.25), screen.width() * 0.6, mix(colour, look.accent, 0.3).gamma_multiply(0.22 * ease(melted)));
        }
    }

    fn scenery(&mut self, ui: &Ui, screen: Rect, program: &Program, light: f32) {
        let painter = ui.painter();
        let place = Rect::from_min_size(screen.min, vec2(screen.width(), screen.height() * 0.76));
        if let Some(wide) = program.art.wide.as_ref().and_then(|path| self.seen(ui, Use::Wide, path.to_string_lossy().into(), None)) {
            draw::picture(painter, wide.id, wide.size, place, 0.0, Color32::from_white_alpha((255.0 * light * wide.light) as u8));
            return;
        }
        // Without one, light in its colours and its picture, large and faint.
        let colour = self.colour(ui, program);
        let base = self.look().base;
        painter.rect_filled(place, CornerRadius::ZERO, base.gamma_multiply(light));
        draw::shade(painter, place, [mix(base, colour, 0.16), mix(base, colour, 0.62), mix(base, colour, 0.05), mix(base, colour, 0.28)].map(|colour| colour.gamma_multiply(light)));
        draw::glow(painter, place.right_top() + vec2(-place.width() * 0.24, place.height() * 0.42), place.height() * 0.85, mix(colour, Color32::WHITE, 0.25).gamma_multiply(0.4 * light));
        if let Some(icon) = self.icon(ui, program) {
            let size = place.height() * 0.5;
            let rect = Rect::from_center_size(place.right_top() + vec2(-place.width() * 0.24, place.height() * 0.45), Vec2::splat(size));
            if self.memory.poster(program).is_none() {
                draw::picture(painter, icon.id, icon.size, rect, 0.0, Color32::from_white_alpha((235.0 * light * icon.light) as u8));
            }
        }
        if let Some(poster) = self.poster(ui, program) {
            let size = vec2(place.height() * 0.46, place.height() * 0.69);
            let rect = Rect::from_center_size(place.right_top() + vec2(-place.width() * 0.22, place.height() * 0.50), size);
            draw::shadow(painter, rect, 20, 50, Color32::from_black_alpha((150.0 * light) as u8));
            draw::picture(painter, poster.id, poster.size, rect, 20.0, Color32::from_white_alpha((255.0 * light * poster.light) as u8));
        }
    }

    /// The name of the chosen game, in large, and what to do with it.
    fn about(&mut self, ui: &Ui, screen: Rect, u: f32, frame: &eframe::Frame, free: bool) {
        let Some(program) = self.chosen().cloned() else {
            self.empty(ui, screen, u);
            return;
        };
        let painter = ui.painter();
        let (x, width) = (screen.left() + EDGE * u, 760.0 * u);
        let floor = screen.top() + 392.0 * u;
        let logo = program.art.logo.as_ref().and_then(|path| self.seen(ui, Use::Logo, path.to_string_lossy().into(), None));
        if let Some(logo) = logo {
            let size = logo.size * (520.0 * u / logo.size.x).min(190.0 * u / logo.size.y);
            draw::picture(painter, logo.id, logo.size, Rect::from_min_size(pos2(x, floor - size.y), size), 0.0, Color32::from_white_alpha((255.0 * logo.light) as u8));
        } else {
            let galley = painter.layout(self.memory.name(&program).to_string(), bold(62.0 * u), Color32::WHITE, width);
            // A very long name goes up, never down on the rest.
            let painter = painter.with_clip_rect(Rect::from_min_max(pos2(x - 10.0, screen.top() + 120.0 * u), pos2(screen.right(), floor + 8.0 * u)));
            painter.galley(pos2(x, floor - galley.size().y), galley, Color32::WHITE);
        }

        let game = self.memory.is_game(&program);
        let last = self.memory.last(&program);
        let mut facts = Vec::new();
        if self.memory.is_favourite(&program) {
            facts.push("Favori".to_string());
        }
        facts.extend(library::time_spent(self.memory.minutes(&program)));
        if last > 0 {
            facts.push(format!("Ouvert {}", library::ago(now().saturating_sub(last))));
        }
        let shop = if program.key.starts_with("steam:") { Some("Steam") } else if program.key.starts_with("com.epic") { Some("Epic Games") } else { None };
        facts.extend(shop.map(str::to_string));
        if facts.is_empty() {
            facts.push(if game { "Prêt à jouer" } else { "Jamais ouvert d'ici" }.into());
        }
        painter.text(pos2(x + 2.0, floor + 32.0 * u), Align2::LEFT_CENTER, facts.join("   ·   "), soft(21.0 * u), Color32::from_white_alpha(200));

        let word = if game { "Jouer" } else { "Ouvrir" };
        let play = Rect::from_min_size(pos2(x, floor + 62.0 * u), vec2(186.0, 62.0) * u);
        let clicked = self.pill(ui, play, free, "play", word, |painter, center, ink| draw::play(painter, center, 12.0 * u, ink));
        let more = Rect::from_min_size(pos2(play.right() + 14.0 * u, play.top()), vec2(62.0, 62.0) * u);
        let response = ui.interact(more, Id::unique("more"), if free { Sense::click() } else { Sense::hover() });
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Options"));
        ui.painter().circle_filled(more.center(), 31.0 * u, Color32::from_white_alpha(if response.hovered() && free { 70 } else { 36 }));
        for side in [-1.0, 0.0, 1.0] {
            ui.painter().circle_filled(more.center() + vec2(side * 10.0 * u, 0.0), 3.0 * u, TEXT);
        }
        if clicked {
            self.accept(frame);
        } else if response.clicked() {
            self.options();
        }
    }

    /// A white button with a sign and a word.
    fn pill(&self, ui: &Ui, rect: Rect, free: bool, id: &str, word: &str, sign: impl Fn(&Painter, Pos2, Color32)) -> bool {
        let response = ui.interact(rect, Id::unique(id.to_string()), if free { Sense::click() } else { Sense::hover() });
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, word));
        let lit = ease(ui.ctx().animate_bool(response.id, response.hovered() && free));
        let ink = Color32::from_rgb(16, 16, 22);
        draw::shadow(ui.painter(), rect, (rect.height() / 2.0) as u8, 24, Color32::from_black_alpha(90));
        ui.painter().rect_filled(rect.expand(2.0 * lit), CornerRadius::same((rect.height() / 2.0 + 2.0) as u8), Color32::WHITE);
        sign(ui.painter(), pos2(rect.left() + rect.height() * 0.66, rect.center().y), ink);
        ui.painter().text(pos2(rect.left() + rect.height() * 1.08, rect.center().y), Align2::LEFT_CENTER, word, bold(rect.height() * 0.37), ink);
        response.clicked()
    }

    fn empty(&self, ui: &Ui, screen: Rect, u: f32) {
        let (sign, title, text) = match self.page {
            _ if self.scanning && self.programs.is_empty() => (Sign::Refresh, "Recherche de vos jeux…", "Steam, Epic et le reste de l'ordinateur. Un instant."),
            Page::Games => (Sign::Game, "Aucun jeu trouvé", "Ceux de Steam et d'Epic viennent seuls. Pour les autres : Menu, puis Ajouter un dossier."),
            Page::Favourites => (Sign::Star, "Aucun favori", "Dans les options d'un jeu, choisissez Ajouter aux favoris."),
            _ => (Sign::Grid, "Rien ici pour l'instant", "Menu, puis Ajouter un dossier. Ou glissez un .exe sur cet écran."),
        };
        let center = screen.center();
        draw::glow(ui.painter(), center - vec2(0.0, 60.0 * u), 260.0 * u, self.look().accent.gamma_multiply(0.3));
        self.signs.draw(ui.painter(), sign, center - vec2(0.0, 60.0 * u), 96.0 * u, TEXT);
        ui.painter().text(center + vec2(0.0, 36.0 * u), Align2::CENTER_CENTER, title, bold(38.0 * u), TEXT);
        ui.painter().text(center + vec2(0.0, 84.0 * u), Align2::CENTER_CENTER, text, soft(21.0 * u), SOFT);
    }

    /// One notch of the wheel is one line.
    fn wheel(&mut self, ui: &Ui, free: bool) {
        let turn: f32 = ui.input(|input| {
            let wheel = |event: &egui::Event| match event {
                egui::Event::MouseWheel { unit, delta, .. } => Some(if *unit == MouseWheelUnit::Point { delta.y / 60.0 } else { delta.y }),
                _ => None,
            };
            input.events.iter().filter_map(wheel).sum()
        });
        let id = Id::unique("wheel");
        let total = ui.ctx().data(|data| data.get_temp::<f32>(id)).unwrap_or_default() + turn;
        let lines = total.trunc();
        ui.ctx().data_mut(|data| data.insert_temp(id, total - lines));
        if free && lines != 0.0 && !self.rows.is_empty() {
            let line = (self.at.0 as f32 - lines).clamp(0.0, self.rows.len() as f32 - 1.0) as usize;
            self.at = (line, self.at.1.min(self.rows[line].len().saturating_sub(1)));
        }
    }

    /// The lines of cards. They slide so that the chosen one is always in view.
    fn cards(&mut self, ui: &mut Ui, screen: Rect, u: f32, frame: &eframe::Frame, free: bool) {
        let home = self.page == Page::Home;
        if !home && self.page != Page::Search && self.rows.is_empty() {
            self.empty(ui, screen, u);
            return;
        }
        // How far each line is from the first, without the letters, which do not move.
        let mut places = Vec::new();
        let mut total = 0.0;
        for row in &self.rows {
            places.push(total);
            if let Row::Cards { title, tall, .. } = row {
                let title = if title.is_empty() { 0.0 } else { 62.0 };
                total += (title + if *tall { TALL.y } else { SQUARE.y } + if home { 34.0 } else { GAP }) * u;
            }
        }
        let top = screen.top() + match self.page { Page::Home => 548.0, Page::Search => 480.0, _ => 168.0 } * u;
        let window = Rect::from_min_max(pos2(screen.left(), top - 16.0 * u), pos2(screen.right(), screen.bottom()));
        let room = screen.bottom() - 92.0 * u - top;
        let chosen = places.get(self.at.0).copied().unwrap_or_default();
        let goal = if home { chosen } else { (chosen - room * 0.3).clamp(0.0, (total - room).max(0.0)) };
        let slide = ui.ctx().animate_value_with_time(Id::unique(("slide", self.page.name())), goal, 0.16);

        let painter = ui.painter().with_clip_rect(window);
        let mut clicked = None;
        // The chosen card is above the others.
        let mut above = None;
        for line in 0..self.rows.len() {
            let Row::Cards { title, programs, tall } = &self.rows[line] else { continue };
            let (title, tall, programs) = (*title, *tall, programs.clone());
            let card = if tall { TALL } else { SQUARE } * u;
            let y = top + places[line] - slide;
            let height = card.y + if title.is_empty() { 0.0 } else { 62.0 * u };
            if y > screen.bottom() || y + height < window.top() {
                continue;
            }
            // On the first page, what goes up fades before it reaches the name of the game.
            let light = if home { (1.0 + (y - top) / (height * 0.45)).clamp(0.0, 1.0) } else { 1.0 };
            if light <= 0.02 {
                continue;
            }
            let here = line == self.at.0;
            let mut y = y;
            if !title.is_empty() {
                let colour = mix(SOFT, TEXT, ease(ui.ctx().animate_bool(Id::unique(("title", title)), here)));
                painter.text(pos2(screen.left() + EDGE * u, y + 22.0 * u), Align2::LEFT_CENTER, title, bold(25.0 * u), colour.gamma_multiply(light));
                y += 62.0 * u;
            }
            let step = card.x + GAP * u;
            let along = if home {
                let (place, view) = (if here { self.at.1 } else { 0 }, screen.width() - 2.0 * EDGE * u);
                let goal = (place as f32 * step - 2.0 * step).clamp(0.0, (programs.len() as f32 * step - GAP * u - view).max(0.0));
                ui.ctx().animate_value_with_time(Id::unique(("along", title)), goal, 0.16)
            } else {
                0.0
            };
            for (place, &i) in programs.iter().enumerate() {
                let rect = Rect::from_min_size(pos2(screen.left() + EDGE * u + place as f32 * step - along, y), card);
                if rect.right() < screen.left() || rect.left() > screen.right() {
                    continue;
                }
                let Some(program) = self.programs.get(i).cloned() else { continue };
                let id = Id::unique(("card", line, &program.key));
                let response = ui.interact(rect.intersect(window), id, if free { Sense::click() } else { Sense::hover() });
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, self.memory.name(&program)));
                let chosen = here && place == self.at.1;
                if response.clicked() || response.secondary_clicked() {
                    clicked = Some(((line, place), chosen, response.secondary_clicked()));
                }
                let grown = ease(ui.ctx().animate_bool_with_time(id, chosen, 0.13));
                let shown = Shown { rect, tall, grown, light, hovered: response.hovered() && free };
                if chosen {
                    above = Some((program, shown));
                } else {
                    self.card(ui, &painter, &program, shown, u);
                }
            }
        }
        if let Some((program, shown)) = above {
            self.card(ui, &painter, &program, shown, u);
        }
        if let Some((at, chosen, options)) = clicked {
            self.at = at;
            if options {
                self.options();
            } else if chosen {
                self.accept(frame);
            }
        }
    }

    /// The poster of a game, or one made from its icon.
    fn card(&mut self, ui: &Ui, painter: &Painter, program: &Program, Shown { rect, tall, grown, light, hovered }: Shown, u: f32) {
        let rect = rect.expand2(rect.size() * 0.035 * grown);
        let radius = 16.0 * u;
        let icon = self.icon(ui, program);
        let poster = self.poster(ui, program);
        let colour = poster.or(icon).map_or(GREY, |seen| seen.colour);
        let base = self.look().base;
        if grown > 0.0 {
            draw::shadow(painter, rect, radius as u8, (46.0 * u) as u8, colour.gamma_multiply(0.55 * grown * light));
        }
        // Always there first, for the time the poster takes to come.
        painter.add(draw::gradient(rect, radius, (Vec2::ZERO, mix(base, colour, 0.72).gamma_multiply(light)), (vec2(0.35, 1.0), mix(base, colour, 0.16).gamma_multiply(light))));
        let name = self.memory.name(program).to_string();
        if poster.is_none_or(|poster| poster.light < 1.0) {
            let side = if tall { rect.width() * 0.56 } else { rect.width() * 0.44 };
            let center = pos2(rect.center().x, rect.top() + if tall { rect.height() * 0.40 } else { rect.height() * 0.38 });
            let inside = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
            draw::glow(&inside, center, side * 1.05, mix(colour, Color32::WHITE, 0.4).gamma_multiply(0.34 * light));
            if let Some(icon) = icon {
                draw::picture(painter, icon.id, icon.size, Rect::from_center_size(center, Vec2::splat(side)), 0.0, Color32::from_white_alpha((255.0 * light * icon.light) as u8));
            } else {
                let letter: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
                painter.text(center, Align2::CENTER_CENTER, letter, bold(side * 0.7), TEXT.gamma_multiply(0.75 * light));
            }
            let (size, top) = if tall { (21.0 * u, rect.top() + rect.height() * 0.73) } else { (17.5 * u, rect.top() + rect.height() * 0.69) };
            draw::text(painter, (pos2(rect.center().x, top), Align::Center), &name, (bold(size), TEXT.gamma_multiply(light)), (rect.width() - 22.0 * u, 2));
        }
        if let Some(poster) = poster {
            draw::picture(painter, poster.id, poster.size, rect, radius, Color32::from_white_alpha((255.0 * light * poster.light) as u8));
        }
        let edge = if hovered { 110 } else { 26 };
        painter.rect_stroke(rect, CornerRadius::same(radius as u8), Stroke::new(1.0, Color32::from_white_alpha((edge as f32 * light) as u8)), StrokeKind::Inside);
        if self.memory.is_favourite(program) {
            let center = rect.right_top() + vec2(-22.0, 22.0) * u;
            painter.circle_filled(center, 15.0 * u, Color32::from_black_alpha((150.0 * light) as u8));
            draw::star(painter, center, 8.0 * u, true, Color32::from_rgb(255, 200, 70).gamma_multiply(light));
        }
        if grown > 0.0 {
            painter.rect_stroke(rect.expand(6.0 * u), CornerRadius::same((radius + 6.0 * u) as u8), Stroke::new(3.0 * u, Color32::from_white_alpha((255.0 * grown * light) as u8)), StrokeKind::Inside);
        }
    }

    /// What is searched, and the letters for those who only have a gamepad.
    fn query(&mut self, ui: &Ui, screen: Rect, u: f32) {
        let painter = ui.painter();
        let x = screen.left() + EDGE * u;
        let box_ = Rect::from_min_size(pos2(x, screen.top() + 142.0 * u), vec2(13.0 * 62.0 * u - 8.0 * u, 62.0 * u));
        painter.rect(box_, CornerRadius::same((18.0 * u) as u8), Color32::from_white_alpha(22), Stroke::new(1.5, self.look().accent.gamma_multiply(0.8)), StrokeKind::Inside);
        self.signs.draw(painter, Sign::Search, box_.left_center() + vec2(34.0, 0.0) * u, 28.0 * u, SOFT);
        let (words, colour) = if self.search.is_empty() { ("Tapez le nom d'un jeu ou d'un programme", SOFT) } else { (self.search.as_str(), TEXT) };
        let written = painter.text(box_.left_center() + vec2(64.0, 0.0) * u, Align2::LEFT_CENTER, words, soft(25.0 * u), colour);
        if !self.search.is_empty() {
            painter.rect_filled(Rect::from_center_size(pos2(written.right() + 5.0 * u, box_.center().y), vec2(2.5, 32.0) * u), CornerRadius::ZERO, self.look().accent);
        }
        let mut pressed = None;
        for line in 0..self.rows.len() {
            let Row::Letters(letters) = &self.rows[line] else { break };
            let mut left = x;
            for (place, &letter) in letters.iter().enumerate() {
                let wide = letter == ' ' || letter == '⌫';
                let rect = Rect::from_min_size(pos2(left, box_.bottom() + (18.0 + line as f32 * 60.0) * u), vec2(if wide { 85.0 } else { 54.0 }, 52.0) * u);
                left = rect.right() + 8.0 * u;
                let (word, sign) = match letter { ' ' => ("Espace", 15.0), '⌫' => ("Effacer", 15.0), _ => ("", 22.0) };
                let word = if word.is_empty() { letter.to_string() } else { word.into() };
                let response = ui.interact(rect, Id::unique(("letter", letter)), Sense::click());
                response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &word));
                let chosen = self.at == (line, place);
                let (fill, ink) = if chosen { (Color32::WHITE, Color32::from_rgb(16, 16, 22)) } else { (Color32::from_white_alpha(if response.hovered() { 44 } else { 20 }), TEXT) };
                painter.rect_filled(rect, CornerRadius::same((12.0 * u) as u8), fill);
                painter.text(rect.center(), Align2::CENTER_CENTER, word, bold(sign * u), ink);
                if response.clicked() {
                    pressed = Some(((line, place), letter));
                }
            }
        }
        if self.rows.iter().all(|row| matches!(row, Row::Letters(_))) && !self.search.trim().is_empty() {
            painter.text(pos2(x, screen.top() + 510.0 * u), Align2::LEFT_CENTER, "Rien trouvé. Essayez un autre mot.", soft(24.0 * u), SOFT);
        }
        if let Some((at, letter)) = pressed {
            self.at = at;
            self.letter(letter);
        }
    }

    /// The pages, the clock, and the signs on the right.
    fn top(&mut self, ui: &Ui, screen: Rect, u: f32, free: bool) {
        let look = self.look();
        let y = screen.top() + 62.0 * u;
        let sense = if free { Sense::click() } else { Sense::hover() };
        let mut x = screen.left() + EDGE * u;
        if self.hand != Hand::Keyboard {
            self.button(ui.painter(), Button::Before, pos2(x + 20.0 * u, y), u);
            x += 62.0 * u;
        }
        let mut tabs = Page::TABS.to_vec();
        if matches!(self.page, Page::Other(_)) {
            tabs.push(self.page);
        }
        let mut asked = None;
        for tab in tabs {
            let open = tab == self.page;
            let galley = ui.painter().layout_no_wrap(tab.name().into(), if open { bold(25.0 * u) } else { soft(25.0 * u) }, Color32::PLACEHOLDER);
            let rect = Rect::from_min_size(pos2(x, y - 27.0 * u), vec2(galley.size().x + 44.0 * u, 54.0 * u));
            let response = ui.interact(rect, Id::unique(("tab", tab.name())), sense);
            response.widget_info(|| WidgetInfo::selected(Role::Tab, true, open, tab.name()));
            if open {
                ui.painter().add(draw::gradient(rect, rect.height() / 2.0, (Vec2::ZERO, look.accent), (Vec2::splat(1.0), look.second)));
            } else if response.hovered() && free {
                ui.painter().rect_filled(rect, CornerRadius::same((27.0 * u) as u8), Color32::from_white_alpha(28));
            }
            ui.painter().galley(pos2(rect.left() + 22.0 * u, rect.center().y - galley.size().y / 2.0), galley, if open { Color32::WHITE } else { Color32::from_white_alpha(200) });
            if response.clicked() {
                asked = Some(tab);
            }
            x = rect.right() + 6.0 * u;
        }
        if self.hand != Hand::Keyboard {
            self.button(ui.painter(), Button::After, pos2(x + 28.0 * u, y), u);
        }

        let (hour, minute) = system::clock();
        ui.ctx().request_repaint_after(Duration::from_secs(20));
        let clock = ui.painter().text(pos2(screen.right() - EDGE * u, y), Align2::RIGHT_CENTER, format!("{hour}:{minute:02}"), bold(27.0 * u), TEXT);
        let mut right = clock.left() - 26.0 * u;
        for (sign, page) in [(Sign::Tools, None), (Sign::Search, Some(Page::Search))] {
            let rect = Rect::from_min_size(pos2(right - 54.0 * u, y - 27.0 * u), Vec2::splat(54.0 * u));
            let word = if page.is_some() { "Recherche" } else { "Menu" };
            let response = ui.interact(rect, Id::unique(word), sense);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, word));
            let open = page == Some(self.page);
            ui.painter().circle_filled(rect.center(), 27.0 * u, if open { look.accent } else { Color32::from_white_alpha(if response.hovered() && free { 52 } else { 22 }) });
            self.signs.draw(ui.painter(), sign, rect.center(), 27.0 * u, TEXT);
            if response.on_hover_text(word).clicked() {
                match page {
                    Some(page) => asked = Some(page),
                    None => self.main_menu(),
                }
            }
            right = rect.left() - 12.0 * u;
        }
        if let Some(page) = asked {
            self.open(page);
        }
    }

    /// What the buttons do, at the bottom.
    fn hints(&self, ui: &Ui, screen: Rect, u: f32) {
        let base = self.look().base;
        let floor = Rect::from_min_max(pos2(screen.left(), screen.bottom() - 116.0 * u), screen.max);
        let none = base.gamma_multiply(0.0);
        draw::shade(ui.painter(), Rect::from_min_size(floor.min, vec2(floor.width(), 56.0 * u)), [none, none, base.gamma_multiply(0.95), base.gamma_multiply(0.95)]);
        ui.painter().rect_filled(Rect::from_min_max(floor.min + vec2(0.0, 56.0 * u), floor.max), CornerRadius::ZERO, base.gamma_multiply(0.95));
        let chosen = self.chosen();
        let word = match chosen {
            Some(program) if self.memory.is_game(program) => "Jouer",
            Some(_) => "Ouvrir",
            None => "Choisir",
        };
        let mut hints = vec![(Button::Accept, word)];
        if self.menu.is_some() {
            hints = vec![(Button::Accept, "Choisir"), (Button::Back, "Retour")];
        } else {
            if chosen.is_some() {
                hints.push((Button::Options, "Options"));
            }
            hints.push((Button::Search, "Chercher"));
            if self.page != Page::Home {
                hints.push((Button::Back, "Accueil"));
            }
            hints.push((Button::Menu, "Menu"));
        }
        let mut x = screen.right() - EDGE * u;
        let y = screen.bottom() - 36.0 * u;
        for (button, word) in hints.into_iter().rev() {
            let text = ui.painter().text(pos2(x, y), Align2::RIGHT_CENTER, word, soft(19.0 * u), Color32::from_white_alpha(210));
            let width = self.width(ui.painter(), button, u);
            self.button(ui.painter(), button, pos2(text.left() - 10.0 * u - width / 2.0, y), u);
            x = text.left() - 10.0 * u - width - 30.0 * u;
        }
        if self.scanning {
            ui.painter().text(pos2(screen.left() + EDGE * u, y), Align2::LEFT_CENTER, "Recherche des programmes…", soft(18.0 * u), SOFT);
        }
    }

    /// The name of a button that is not a round one.
    fn cap(&self, button: Button) -> Option<&'static str> {
        match (self.hand, button) {
            (Hand::Keyboard, Button::Accept) => Some("Entrée"),
            (Hand::Keyboard, Button::Back) => Some("Échap"),
            (Hand::Keyboard, Button::Options) => Some("Tab"),
            (Hand::Keyboard, Button::Search) => Some("A-Z"),
            (Hand::Keyboard, Button::Menu) => Some("F10"),
            (Hand::Xbox, Button::Before) => Some("LB"),
            (Hand::Xbox, Button::After) => Some("RB"),
            (Hand::PlayStation, Button::Menu) => Some("OPTIONS"),
            (_, Button::Before) => Some("L1"),
            (_, Button::After) => Some("R1"),
            _ => None,
        }
    }

    fn width(&self, painter: &Painter, button: Button, u: f32) -> f32 {
        self.cap(button).map_or(34.0 * u, |cap| painter.layout_no_wrap(cap.into(), bold(15.0 * u), TEXT).size().x + 20.0 * u)
    }

    fn button(&self, painter: &Painter, button: Button, center: Pos2, u: f32) {
        if let Some(cap) = self.cap(button) {
            let rect = Rect::from_center_size(center, vec2(self.width(painter, button, u), 32.0 * u));
            painter.rect(rect, CornerRadius::same((9.0 * u) as u8), Color32::from_white_alpha(30), Stroke::new(1.0, Color32::from_white_alpha(70)), StrokeKind::Inside);
            painter.text(center, Align2::CENTER_CENTER, cap, bold(15.0 * u), TEXT);
            return;
        }
        painter.circle_filled(center, 17.0 * u, Color32::from_rgb(34, 35, 44));
        painter.circle_stroke(center, 16.5 * u, Stroke::new(1.0, Color32::from_white_alpha(60)));
        let (size, width) = (7.5 * u, 2.2 * u);
        let points = |points: &[(f32, f32)]| points.iter().map(|&(x, y)| center + vec2(x, y) * size).collect::<Vec<_>>();
        if let (Hand::PlayStation, Button::Accept | Button::Back | Button::Options | Button::Search) = (self.hand, button) {
            let colour = |r, g, b| Stroke::new(width, Color32::from_rgb(r, g, b));
            match button {
                Button::Accept => {
                    painter.add(Shape::line(points(&[(-0.8, -0.8), (0.8, 0.8)]), colour(138, 176, 255)));
                    painter.add(Shape::line(points(&[(-0.8, 0.8), (0.8, -0.8)]), colour(138, 176, 255)));
                }
                Button::Back => {
                    painter.circle_stroke(center, size, colour(255, 120, 120));
                }
                Button::Options => {
                    painter.add(Shape::closed_line(points(&[(-0.85, -0.85), (0.85, -0.85), (0.85, 0.85), (-0.85, 0.85)]), colour(240, 150, 210)));
                }
                _ => {
                    painter.add(Shape::closed_line(points(&[(0.0, -1.0), (1.0, 0.75), (-1.0, 0.75)]), colour(110, 220, 180)));
                }
            }
            return;
        }
        let (letter, colour) = match button {
            Button::Accept => ("A", Color32::from_rgb(112, 214, 120)),
            Button::Back => ("B", Color32::from_rgb(255, 110, 100)),
            Button::Options => ("X", Color32::from_rgb(96, 164, 255)),
            Button::Search => ("Y", Color32::from_rgb(255, 206, 84)),
            _ => {
                for y in [-0.6, 0.0, 0.6] {
                    painter.add(Shape::line(points(&[(-0.9, y), (0.9, y)]), Stroke::new(width, TEXT)));
                }
                return;
            }
        };
        painter.text(center, Align2::CENTER_CENTER, letter, bold(19.0 * u), colour);
    }

    /// A panel that comes from the right.
    fn draw_menu(&mut self, ui: &Ui, screen: Rect, u: f32, frame: &eframe::Frame) {
        let Some(Menu { title, note, lines, at, since, .. }) = &self.menu else { return };
        let came = ease((((ui.input(|input| input.time) - since) / 0.16) as f32).min(1.0));
        if came < 1.0 {
            ui.ctx().request_repaint();
        }
        let look = self.look();
        let painter = ui.painter();
        painter.rect_filled(screen, CornerRadius::ZERO, Color32::from_black_alpha((140.0 * came) as u8));
        // A click next to the panel closes it.
        let outside = ui.interact(screen, Id::unique("outside"), Sense::click());
        let width = 560.0 * u;
        let panel = Rect::from_min_max(pos2(screen.right() - width + 60.0 * u * (1.0 - came), screen.top()), screen.max);
        painter.rect_filled(panel, CornerRadius::ZERO, mix(look.base, Color32::WHITE, 0.05).gamma_multiply(0.985));
        painter.vline(panel.left(), panel.y_range(), Stroke::new(1.0, Color32::from_white_alpha(30)));
        ui.interact(panel, Id::unique("panel"), Sense::click());
        let inside = panel.shrink2(vec2(40.0, 0.0) * u);
        let mut y = panel.top() + 70.0 * u;
        y += draw::text(painter, (pos2(inside.left() + 10.0 * u, y), Align::Min), title, (bold(36.0 * u), TEXT), (inside.width() - 20.0 * u, 2)) + 8.0 * u;
        if !note.is_empty() {
            y += draw::text(painter, (pos2(inside.left() + 10.0 * u, y), Align::Min), note, (soft(17.0 * u), SOFT), (inside.width() - 20.0 * u, 3)) + 8.0 * u;
        }
        y += 18.0 * u;
        let (step, room) = (66.0 * u, panel.bottom() - 90.0 * u - y);
        let fit = ((room / step) as usize).max(1);
        let first = (at + 1).saturating_sub(fit);
        let (mut hovered, mut clicked) = (None, None);
        for (line, (word, what)) in lines.iter().enumerate().skip(first).take(fit) {
            let rect = Rect::from_min_size(pos2(inside.left(), y + (line - first) as f32 * step), vec2(inside.width(), step - 6.0 * u));
            let response = ui.interact(rect, Id::unique(("line", line)), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::MenuItem, true, word));
            let chosen = line == *at;
            if chosen {
                painter.rect_filled(rect, CornerRadius::same((16.0 * u) as u8), Color32::WHITE);
            }
            if response.hovered() && ui.input(|input| input.pointer.is_moving()) {
                hovered = Some(line);
            }
            let ink = if chosen { Color32::from_rgb(16, 16, 22) } else { TEXT };
            let mut left = rect.left() + 24.0 * u;
            if let crate::app::Do::Look(name) = what {
                let look = draw::look(name);
                let dot = Rect::from_center_size(pos2(left + 14.0 * u, rect.center().y), Vec2::splat(28.0 * u));
                painter.add(draw::gradient(dot, 14.0 * u, (Vec2::ZERO, look.accent), (Vec2::splat(1.0), look.second)));
                left += 46.0 * u;
            }
            draw::text(painter, (pos2(left, rect.center().y - 15.0 * u), Align::Min), word, (if chosen { bold(22.0 * u) } else { soft(22.0 * u) }, ink), (rect.right() - left - 16.0 * u, 1));
            if response.clicked() {
                clicked = Some(what.clone());
            }
        }
        if let (Some(line), Some(menu)) = (hovered, &mut self.menu) {
            menu.at = line;
        }
        if let Some(what) = clicked {
            self.choose(what, frame);
        } else if outside.clicked() {
            self.menu = None;
        }
    }

    /// The game that starts, for the time Windows takes to show it.
    fn draw_starting(&mut self, ui: &Ui, screen: Rect, u: f32) {
        let Some((program, since)) = self.starting.clone() else { return };
        let age = ui.input(|input| input.time) - since;
        if age > STARTING {
            self.starting = None;
            return;
        }
        ui.ctx().request_repaint();
        let light = ease((age / 0.25).min(1.0) as f32) * ease(((STARTING - age) / 0.3).min(1.0) as f32);
        let (colour, painter) = (self.colour(ui, &program), ui.painter());
        ui.interact(screen, Id::unique("starting"), Sense::click());
        painter.rect_filled(screen, CornerRadius::ZERO, self.look().base.gamma_multiply(0.94 * light));
        let center = screen.center() - vec2(0.0, 70.0 * u);
        draw::glow(painter, center, 420.0 * u * (0.94 + 0.06 * (age * 3.0).sin() as f32), colour.gamma_multiply(0.5 * light));
        let tint = Color32::from_white_alpha((255.0 * light) as u8);
        if let Some(poster) = self.poster(ui, &program) {
            draw::picture(painter, poster.id, poster.size, Rect::from_center_size(center, vec2(240.0, 360.0) * u), 20.0 * u, tint);
        } else if let Some(icon) = self.icon(ui, &program) {
            draw::picture(painter, icon.id, icon.size, Rect::from_center_size(center, Vec2::splat(190.0 * u)), 0.0, tint);
        }
        painter.text(center + vec2(0.0, 244.0 * u), Align2::CENTER_CENTER, self.memory.name(&program), bold(38.0 * u), TEXT.gamma_multiply(light));
        for dot in 0..3 {
            let beat = ((age * 4.5 - f64::from(dot) * 0.7).sin() * 0.5 + 0.5) as f32;
            painter.circle_filled(center + vec2((dot as f32 - 1.0) * 22.0 * u, 300.0 * u), 5.0 * u, TEXT.gamma_multiply(light * (0.25 + 0.75 * beat)));
        }
    }

    fn rename(&mut self, ui: &Ui) {
        let Some(renaming) = &mut self.renaming else { return };
        let mut done = None;
        let window = Frame::popup(ui.style()).inner_margin(Margin::same(24));
        let modal = egui::Modal::new(Id::unique("rename")).frame(window).show(ui.ctx(), |ui| {
            ui.set_width(420.0);
            ui.label(RichText::new("Renommer").font(bold(24.0)));
            ui.label(RichText::new("Le fichier garde son nom. Laissez vide pour retrouver le nom d'origine.").color(SOFT));
            ui.add_space(10.0);
            let edge = Frame::new().fill(Color32::from_white_alpha(18)).stroke(ui.visuals().window_stroke).corner_radius(CornerRadius::same(12)).inner_margin(Margin::symmetric(14, 11));
            let field = ui.add(TextEdit::singleline(&mut renaming.name).font(soft(18.0)).hint_text(renaming.program.name.as_str()).frame(edge).desired_width(f32::INFINITY));
            if std::mem::take(&mut renaming.is_new) {
                field.request_focus();
            }
            let enter = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
            ui.add_space(10.0);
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
            && save
        {
            let name = renaming.name.trim();
            self.memory.choice(&renaming.program).name = (!name.is_empty() && name != renaming.program.name).then(|| name.to_string());
            self.save();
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
        egui::Area::new(Id::unique("message")).anchor(Align2::CENTER_TOP, vec2(0.0, 26.0)).interactable(false).order(egui::Order::Tooltip).show(ui.ctx(), |ui| {
            let edge = if message.is_error { Color32::from_rgb(255, 92, 92) } else { ui.visuals().window_stroke.color };
            Frame::popup(ui.style()).inner_margin(Margin::symmetric(22, 13)).corner_radius(CornerRadius::same(24)).stroke(Stroke::new(1.0, edge)).show(ui, |ui| {
                ui.set_max_width(620.0);
                ui.label(RichText::new(&message.text).size(17.0));
            });
        });
    }
}
