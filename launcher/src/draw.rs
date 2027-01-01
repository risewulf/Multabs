//! What egui does not draw on its own: gradients, glows, signs, and the colours of the window.

use crate::system;
use eframe::egui::{
    self, Align, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Mesh, Painter, Pos2, Rect, Shadow, Shape, Stroke, TextureHandle, TextureId, TextureOptions, Theme, Vec2, epaint::RectShape, lerp, pos2, remap_clamp,
    text::LayoutJob, vec2,
};
use std::f32::consts::TAU;

pub const TEXT: Color32 = Color32::from_rgb(238, 238, 244);
pub const SOFT: Color32 = Color32::from_rgb(168, 170, 186);
/// For programs whose icon has no colour.
pub const GREY: Color32 = Color32::from_rgb(112, 118, 140);

/// The colours of the window.
pub struct Look {
    pub name: &'static str,
    pub accent: Color32,
    pub second: Color32,
    pub base: Color32,
}

/// The first is the one of a new user.
pub const LOOKS: [Look; 5] = [
    Look { name: "Braise", accent: Color32::from_rgb(255, 98, 58), second: Color32::from_rgb(196, 32, 110), base: Color32::from_rgb(17, 13, 19) },
    Look { name: "Nébuleuse", accent: Color32::from_rgb(147, 92, 255), second: Color32::from_rgb(40, 96, 235), base: Color32::from_rgb(13, 12, 24) },
    Look { name: "Océan", accent: Color32::from_rgb(32, 156, 238), second: Color32::from_rgb(10, 170, 160), base: Color32::from_rgb(9, 15, 24) },
    Look { name: "Forêt", accent: Color32::from_rgb(38, 176, 104), second: Color32::from_rgb(150, 160, 30), base: Color32::from_rgb(10, 17, 15) },
    Look { name: "Bonbon", accent: Color32::from_rgb(240, 78, 152), second: Color32::from_rgb(126, 84, 240), base: Color32::from_rgb(20, 12, 24) },
];

pub fn look(name: &str) -> &'static Look {
    LOOKS.iter().find(|look| look.name == name).unwrap_or(&LOOKS[0])
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let one = |a: u8, b: u8| lerp(f32::from(a)..=f32::from(b), t.clamp(0.0, 1.0)).round() as u8;
    Color32::from_rgba_premultiplied(one(a.r(), b.r()), one(a.g(), b.g()), one(a.b(), b.b()), one(a.a(), b.a()))
}

/// Light that fades away from a point, softly at both ends.
pub fn glow(painter: &Painter, center: Pos2, radius: f32, colour: Color32) {
    const SIDES: u32 = 48;
    const RINGS: u32 = 8;
    let mut mesh = Mesh::default();
    mesh.colored_vertex(center, colour);
    for ring in 1..=RINGS {
        let far = ring as f32 / RINGS as f32;
        let strength = (1.0 - far * far).powi(2);
        for side in 0..SIDES {
            mesh.colored_vertex(center + Vec2::angled(TAU * side as f32 / SIDES as f32) * radius * far, colour.gamma_multiply(strength));
        }
    }
    let at = |ring: u32, side: u32| 1 + (ring - 1) * SIDES + side % SIDES;
    for side in 0..SIDES {
        mesh.add_triangle(0, at(1, side), at(1, side + 1));
        for ring in 1..RINGS {
            mesh.add_triangle(at(ring, side), at(ring + 1, side), at(ring, side + 1));
            mesh.add_triangle(at(ring + 1, side), at(ring + 1, side + 1), at(ring, side + 1));
        }
    }
    painter.add(mesh);
}

/// A rounded card that goes from one colour to another, from `start` to `end`: (0, 0) is its top left and (1, 1) its bottom right.
pub fn gradient(rect: Rect, radius: f32, (start, from): (Vec2, Color32), (end, to): (Vec2, Color32)) -> Mesh {
    let mut mesh = Mesh::default();
    let way = end - start;
    let mut add = |point: Pos2| {
        let place = (point - rect.min) / rect.size() - start;
        mesh.colored_vertex(point, mix(from, to, place.dot(way) / way.length_sq()));
    };
    add(rect.center());
    let inside = rect.shrink(radius);
    const STEPS: u32 = 8;
    for (corner, center) in [inside.right_bottom(), inside.left_bottom(), inside.left_top(), inside.right_top()].into_iter().enumerate() {
        for step in 0..=STEPS {
            add(center + Vec2::angled(TAU / 4.0 * (corner as f32 + step as f32 / STEPS as f32)) * radius);
        }
    }
    let count = 4 * (STEPS + 1);
    (0..count).for_each(|i| mesh.add_triangle(0, i + 1, (i + 1) % count + 1));
    mesh
}

pub fn shadow(painter: &Painter, rect: Rect, radius: u8, blur: u8, colour: Color32) {
    painter.add(Shadow { offset: [0, 6], blur, spread: 0, color: colour }.as_shape(rect, CornerRadius::same(radius)));
}

/// A picture with round corners, cut to fill its place.
pub fn picture(painter: &Painter, texture: TextureId, size: Vec2, rect: Rect, radius: f32, tint: Color32) {
    let scale = (rect.width() / size.x).max(rect.height() / size.y);
    let shown = rect.size() / (size * scale);
    let uv = Rect::from_center_size(pos2(0.5, 0.5), shown);
    painter.add(RectShape::filled(rect, CornerRadius::same(radius as u8), tint).with_texture(texture, uv));
}

/// A rectangle with a colour in each corner: top left, top right, bottom left, bottom right.
pub fn shade(painter: &Painter, rect: Rect, colours: [Color32; 4]) {
    let mut mesh = Mesh::default();
    for (point, colour) in [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()].into_iter().zip(colours) {
        mesh.colored_vertex(point, colour);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 2, 3);
    painter.add(mesh);
}

pub fn star(painter: &Painter, center: Pos2, size: f32, full: bool, colour: Color32) {
    let points: Vec<Pos2> = (0..10).map(|i| center + Vec2::angled(TAU * (i as f32 / 10.0 - 0.25)) * if i % 2 == 0 { size } else { size * 0.48 }).collect();
    if full {
        let mut inside = Mesh::default();
        inside.colored_vertex(center, colour);
        points.iter().for_each(|&point| inside.colored_vertex(point, colour));
        (0..10).for_each(|i| inside.add_triangle(0, i + 1, (i + 1) % 10 + 1));
        painter.add(inside);
    }
    painter.add(Shape::closed_line(points, Stroke::new(1.3, colour)));
}

/// The triangle that means "start".
pub fn play(painter: &Painter, center: Pos2, size: f32, colour: Color32) {
    let points = [vec2(-0.42, -0.6), vec2(0.62, 0.0), vec2(-0.42, 0.6)].map(|point| center + point * size);
    painter.add(Shape::convex_polygon(points.to_vec(), colour, Stroke::new(size * 0.18, colour)));
}

/// Text cut after a number of lines. Gives back the height it takes.
pub fn text(painter: &Painter, (place, align): (Pos2, Align), words: &str, (font, colour): (FontId, Color32), (width, lines): (f32, usize)) -> f32 {
    let mut job = LayoutJob::simple(words.to_string(), font, colour, width);
    job.halign = align;
    job.wrap.max_rows = lines;
    let galley = painter.layout_job(job);
    let height = galley.size().y;
    painter.galley(place, galley, colour);
    height
}

/// The signs of icons/signs.png, in order.
#[derive(Clone, Copy)]
pub enum Sign { Game, Grid, Star, Tools, Search, Refresh }

#[derive(Clone)]
pub struct Signs(TextureHandle);

impl Signs {
    pub fn load(context: &Context) -> Self {
        let picture = eframe::icon_data::from_png_bytes(include_bytes!("../icons/signs.png")).expect("the signs are a picture");
        let image = egui::ColorImage::from_rgba_unmultiplied([picture.width as usize, picture.height as usize], &picture.rgba);
        Self(context.load_texture("signs", image, smooth()))
    }

    pub fn draw(&self, painter: &Painter, sign: Sign, center: Pos2, size: f32, colour: Color32) {
        let left = sign as usize as f32 / 6.0;
        painter.image(self.0.id(), Rect::from_center_size(center, Vec2::splat(size)), Rect::from_min_max(pos2(left, 0.0), pos2(left + 1.0 / 6.0, 1.0)), colour);
    }
}

/// For pictures shown smaller than they are.
pub fn smooth() -> TextureOptions {
    TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn set_fonts(context: &Context) {
    // The letters of Windows, when they are there.
    let mut fonts = FontDefinitions::default();
    let mut heavy = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    for (name, file) in [("Segoe UI", "segoeui.ttf"), ("Segoe UI Semibold", "seguisb.ttf")] {
        if let Ok(font) = std::fs::read(system::windows_folder().join("Fonts").join(file)) {
            fonts.font_data.insert(name.into(), FontData::from_owned(font).into());
            let family = if file == "segoeui.ttf" { fonts.families.entry(FontFamily::Proportional).or_default() } else { &mut heavy };
            family.insert(0, name.into());
        }
    }
    fonts.families.insert(FontFamily::Name("bold".into()), heavy);
    context.set_fonts(fonts);
}

/// Always dark, so that the colours of the programs stand out.
pub fn set_look(context: &Context, look: &Look) {
    context.set_theme(Theme::Dark);
    context.style_mut_of(Theme::Dark, |style| {
        style.spacing.button_padding = vec2(14.0, 8.0);
        style.spacing.item_spacing = vec2(8.0, 6.0);
        style.interaction.selectable_labels = false;
        let raised = mix(look.base, Color32::WHITE, 0.07);
        let visuals = &mut style.visuals;
        visuals.panel_fill = look.base;
        visuals.window_fill = raised;
        visuals.extreme_bg_color = Color32::from_white_alpha(14);
        visuals.selection.bg_fill = look.accent.gamma_multiply(0.5);
        visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        visuals.text_cursor.stroke.color = look.accent;
        // Nothing moves when nobody uses the window, so that it costs nothing to leave it open.
        visuals.text_cursor.blink = false;
        visuals.window_corner_radius = CornerRadius::same(16);
        visuals.menu_corner_radius = CornerRadius::same(12);
        visuals.window_stroke = Stroke::new(1.0, Color32::from_white_alpha(28));
        visuals.popup_shadow = Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(140) };
        let widgets = &mut visuals.widgets;
        for (state, light) in [(&mut widgets.inactive, 16), (&mut widgets.hovered, 32), (&mut widgets.active, 44), (&mut widgets.open, 32)] {
            state.corner_radius = CornerRadius::same(10);
            state.weak_bg_fill = Color32::from_white_alpha(light);
            state.bg_fill = state.weak_bg_fill;
            state.bg_stroke = Stroke::NONE;
            state.expansion = 0.0;
            state.fg_stroke.color = TEXT;
        }
        widgets.noninteractive.fg_stroke.color = TEXT;
        widgets.noninteractive.bg_stroke.color = Color32::from_white_alpha(22);
    });
}

/// How much of something is there while it comes or goes, from 0 to 1, without jerks.
pub fn ease(t: f32) -> f32 {
    remap_clamp(t * t * (3.0 - 2.0 * t), 0.0..=1.0, 0.0..=1.0)
}
