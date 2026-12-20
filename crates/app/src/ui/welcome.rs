//! The first time: a few sites to tick, names to give, and the accounts are there.

use super::{icon, icons::{logo, site_icon}, json};
use crate::state::{Change, Chosen, Command, State, Step1};
use maud::{Markup, html};
use multabs_core::{catalog::{self, Category}, settings::SHORTCUT, text::fill};

/// What most people have, the likeliest first.
const POPULAR: [&str; 20] = [
    "discord", "instagram", "gmail", "whatsapp", "youtube", "tiktok", "x", "github", "reddit", "twitch", "spotify", "snapchat", "chatgpt", "telegram",
    "facebook", "outlook", "netflix", "notion", "steam", "linkedin",
];

/// "Personal", then what the next account of this site usually is.
pub fn name(state: &State, site: &str, index: usize) -> String {
    let t = state.texts;
    let plays = catalog::site(site).is_some_and(|s| matches!(s.category, Category::Messaging | Category::Games | Category::Video));
    let names = if plays { [t.name_me, t.name_games, t.name_work] } else { [t.name_me, t.name_work, t.name_games] };
    names.get(index).map_or_else(|| format!("{} {}", t.name_me, index + 1), |n| (*n).to_owned())
}

pub fn screen(state: &State, step: Step1) -> Markup {
    html! {
        div id={ "welcome-" (step as u8) } .sheet.welcome {
            @match step { Step1::Sites => (sites(state)), Step1::Names => (names(state)), Step1::Extras => (extras(state)) }
        }
    }
}

fn sites(state: &State) -> Markup {
    let t = state.texts;
    html! {
        header { (logo()) h1 { (t.welcome) } p { (t.welcome_hint) } }
        @for (index, left) in state.left.iter().enumerate().take(2) {
            div.welcome-back {
                div { b { (fill(t.welcome_back, "name", &left.computer)) } p { (fill(t.welcome_back_hint, "place", left.place)) } }
                button.button.primary data-do=(json(&Command::BringBack { index })) { (t.welcome_restore) }
            }
        }
        div.sites {
            @for site in POPULAR.into_iter().filter_map(catalog::site) {
                @let count = state.chosen.iter().filter(|c| c.site == site.id).count();
                div.site.tick .on[count > 0] {
                    button.wide aria-label=(site.name) aria-pressed=(count > 0) data-do=(json(&Command::WelcomeAdd { site: site.id.clone() })) {
                        (site_icon(Some(&site.id), &site.name, None, 36)) span { (site.name) }
                    }
                    @if count > 0 {
                        button.tool title=(t.one_less) aria-label={ (t.one_less) ", " (site.name) } data-do=(json(&Command::WelcomeLess { site: site.id.clone() })) { (icon("minus")) }
                        span.times aria-live="polite" { (count) }
                    }
                }
            }
        }
        (foot(Command::WelcomeSkip, t.welcome_other, t.continue_, !state.chosen.is_empty()))
    }
}

fn names(state: &State) -> Markup {
    let t = state.texts;
    html! {
        form data-form=(json(&Command::WelcomeNext { fields: Default::default() })) {
            header { h1 { (t.welcome_names) } p { (t.welcome_names_hint) } }
            div.names {
                @for (index, Chosen { site, name }) in state.chosen.iter().enumerate() {
                    @if let Some(site) = catalog::site(site) {
                        label { (site_icon(Some(&site.id), &site.name, None, 36)) span { (site.name) }
                            input name={ "name" (index) } value=(name) maxlength="60" spellcheck="false" autocomplete="off" data-autofocus[index == 0]; }
                    }
                }
            }
            div.actions {
                button.button type="button" data-do=(json(&Command::WelcomeBack)) { (t.back) }
                button.button.primary { (t.continue_) }
            }
        }
    }
}

fn extras(state: &State) -> Markup {
    let (t, s) = (state.texts, &state.settings);
    let keys = |keys: &str| json(&Command::SetShortcut { fields: [("keys".to_owned(), keys.to_owned())].into() });
    html! {
        header { h1 { (t.welcome_extras) } }
        (super::settings::import(state))
        div.row { div { h3 { (t.shortcut) } p { (t.shortcut_hint) } }
            @if s.shortcut.is_empty() { button.button data-do=(keys(SHORTCUT)) { (fill(t.shortcut_on, "keys", spoken(SHORTCUT, t.code == "fr"))) } }
            @else { div.two { kbd { (spoken(&s.shortcut, t.code == "fr")) } button.button data-do=(keys("")) { (t.shortcut_off) } } }
        }
        div.row { div { h3 { (t.start_with_system) } } (super::settings::switch(t.start_with_system, state.autostart, t.yes, t.no, Change::Autostart)) }
        @if let Some(notice) = &state.notice { p.notice role="status" { (notice) } }
        (foot(Command::WelcomeBack, t.back, t.welcome_open, true))
    }
}

fn foot(other: Command, other_label: &str, next: &str, on: bool) -> Markup {
    html! {
        div.actions {
            button.button data-do=(json(&other)) { (other_label) }
            button.button.primary disabled[!on] data-do=(json(&Command::WelcomeNext { fields: Default::default() })) { (next) }
        }
    }
}

/// Keys as they are written on the keyboard.
pub fn spoken(keys: &str, french: bool) -> String {
    let parts = keys.split('+').map(|key| match key {
        "Ctrl" if cfg!(target_os = "macos") => "⌃",
        "Super" if cfg!(target_os = "macos") => "⌘",
        "Alt" if cfg!(target_os = "macos") => "⌥",
        "Super" if cfg!(windows) => "Windows",
        "Shift" if french => "Maj",
        "Space" if french => "Espace",
        other => other,
    });
    parts.collect::<Vec<_>>().join(" + ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_popular_sites_are_in_the_catalogue() {
        assert!(POPULAR.iter().all(|id| catalog::site(id).is_some()));
        assert!(spoken(SHORTCUT, true).ends_with("Maj + Espace") && spoken(SHORTCUT, false).ends_with("Shift + Space"));
    }
}
