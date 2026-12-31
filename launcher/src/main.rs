//! A window with every program of the computer, to start them all from one place.

#![cfg_attr(not(test), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod draw;
mod library;
mod picture;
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
    let window = ViewportBuilder::default().with_title(TITLE).with_inner_size([1180.0, 780.0]).with_min_inner_size([720.0, 480.0]).with_icon(icon);
    let options = eframe::NativeOptions { viewport: window, centered: true, ..Default::default() };
    if let Err(error) = eframe::run_native(TITLE, options, Box::new(|context| Ok(Box::new(app::App::new(context))))) {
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
