//! Every game and program of the computer on one screen, like a console.

#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod draw;
mod library;
#[cfg(windows)]
mod pad;
mod picture;
#[cfg(windows)]
mod screen;
mod stores;
#[cfg(windows)]
mod system;

#[cfg(windows)]
fn main() {
    use eframe::egui::{IconData, ViewportBuilder};

    const TITLE: &str = "Lanceur";
    if !system::is_first(TITLE) {
        return;
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../icons/icon.png")).unwrap_or_else(|_| IconData::default());
    let remembered = app::App::remember();
    let mut window = ViewportBuilder::default().with_title(TITLE).with_min_inner_size([720.0, 480.0]).with_icon(icon);
    // A size, or a place in the middle, would win over the whole screen.
    let windowed = remembered.1.windowed;
    window = if windowed { window.with_inner_size(app::WINDOW) } else { window.with_fullscreen(true) };
    let options = eframe::NativeOptions { viewport: window, centered: windowed, ..Default::default() };
    if let Err(error) = eframe::run_native(TITLE, options, Box::new(|context| Ok(Box::new(app::App::new(context, remembered))))) {
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title(TITLE)
            .set_description(format!("Le lanceur ne peut pas afficher sa fenêtre. Mettre à jour le pilote de la carte graphique règle souvent le problème.\n\n{error}"))
            .show();
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Lanceur ne fonctionne que sous Windows.");
}
