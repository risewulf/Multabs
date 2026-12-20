//! The settings, in five parts.

use super::{extension_icon, icon, json};
use crate::{extensions, pictures, state::{Change, Command, Page, Section, State}};
use maud::{Markup, html};
use multabs_core::{
    address::Engine, catalog,
    settings::{Backdrop, Language, Provider, Theme, clock}, text::fill,
};

/// Two buttons, yes and no.
pub fn switch(label: &str, on: bool, yes: &str, no: &str, change: impl Fn(bool) -> Change) -> Markup {
    choice(label, &[(yes, change(true), on), (no, change(false), !on)])
}

fn choice(label: &str, options: &[(&str, Change, bool)]) -> Markup {
    html! {
        div.choice role="group" aria-label=(label) {
            @for (text, change, on) in options { button aria-pressed=(on) data-do=(json(&Command::Set { change: *change })) { (text) } }
        }
    }
}

fn row(title: &str, hint: &str, control: Markup) -> Markup {
    html! { div.row { div { h3 { (title) } @if !hint.is_empty() { p { (hint) } } } (control) } }
}

pub fn page(state: &State, models: &[String], section: Section) -> Markup {
    let t = state.texts;
    html! {
        div #settings .sheet.settings {
            header.sheet-head {
                h1 { (t.settings) }
                div.choice role="group" aria-label=(t.settings) {
                    @for (part, name) in [(Section::General, t.general), (Section::Look, t.look), (Section::Browsing, t.browser), (Section::Security, t.security), (Section::Assistant, t.assistant)] {
                        button aria-pressed=(part == section) data-do=(json(&Command::Configure { section: part })) { (name) }
                    }
                }
            }
            div id={ "part-" (section as u8) } .part {
                @match section {
                    Section::General => (general(state)),
                    Section::Look => (look(state)),
                    Section::Browsing => (browsing(state)),
                    Section::Security => (security(state)),
                    Section::Assistant => (assistant(state, models)),
                }
            }
            @if let Some(notice) = &state.notice { p.notice role="status" { (notice) } }
            footer {
                span { "Multabs " (env!("CARGO_PKG_VERSION")) }
                button.button.primary data-do=(json(&Command::Show { screen: Page::Panes })) { (t.done) }
            }
        }
    }
}

fn general(state: &State) -> Markup {
    let (t, s) = (state.texts, &state.settings);
    let language = |text, value| (text, Change::Language(value), s.language == value);
    let time = |name: &str, label: &str, minutes: u16| html! { label { (label) input type="time" name=(name) value=(clock(minutes)) required; } };
    html! {
        (row(t.language, "", choice(t.language, &[language(t.automatic, Language::System), language("Français", Language::Fr), language("English", Language::En)])))
        (row(t.start_with_system, "", switch(t.start_with_system, state.autostart, t.yes, t.no, Change::Autostart)))
        (row(t.background, t.background_hint, switch(t.background, s.background, t.yes, t.no, Change::Background)))
        (row(t.shortcut, t.shortcut_hint, html! {
            form.keys data-on-change=(json(&Command::SetShortcut { fields: Default::default() })) {
                input name="keys" readonly data-keys value=(if s.shortcut.is_empty() { String::new() } else { super::welcome::spoken(&s.shortcut, t.code == "fr") }) title=(t.shortcut_press) aria-label=(t.shortcut) placeholder=(t.shortcut_press);
                @if !s.shortcut.is_empty() {
                    button.button type="button" data-do=(json(&Command::SetShortcut { fields: [("keys".to_owned(), String::new())].into() })) { (t.shortcut_off) }
                }
            }
        }))
        (row(t.quiet_hours, t.quiet_hours_hint, html! {
            div.two {
                @if s.quiet_hours {
                    form.hours data-on-change=(json(&Command::SetQuietHours { fields: Default::default() })) { (time("from", t.from, s.quiet_from)) (time("to", t.to, s.quiet_to)) }
                }
                (switch(t.quiet_hours, s.quiet_hours, t.yes, t.no, Change::QuietHours))
            }
        }))
        (row(t.sleep, t.sleep_hint, choice(t.sleep, &[
            (t.never, Change::Sleep(0), s.sleep_after == 0), ("15 min", Change::Sleep(15), s.sleep_after == 15),
            ("1 h", Change::Sleep(60), s.sleep_after == 60), ("4 h", Change::Sleep(240), s.sleep_after == 240),
        ])))
        @if crate::updates::available() {
            (row(t.updates_auto, t.updates_hint, html! {
                div.two {
                    button.button data-do=(json(&Command::LookForUpdate)) { (t.update_look) }
                    (switch(t.updates_auto, s.look_for_updates, t.yes, t.no, Change::LookForUpdates))
                }
            }))
        }
        (row(t.backup_row, t.backup_hint, html! {
            div.two { button.button data-do=(json(&Command::SaveBackup)) { (t.backup_save) } button.button data-do=(json(&Command::OpenBackup)) { (t.backup_open) } }
        }))
        @let hint = match &state.keeping {
            Some(k) => fill(if k.lost { t.keep_backup_lost } else { t.keep_backup_in }, "folder", k.folder.display()),
            None => t.keep_backup_hint.to_owned(),
        };
        (row(t.keep_backup, &hint, html! {
            div.two {
                @if state.keeping.is_some() { button.button data-do=(json(&Command::StopBackup)) { (t.lock_off) } }
                @else { @for (index, place) in state.places.iter().enumerate() { button.button data-do=(json(&Command::KeepBackup { index: Some(index) })) { (place.name) } } }
                button.button data-do=(json(&Command::KeepBackup { index: None })) { (t.choose_folder) }
            }
        }))
    }
}

fn look(state: &State) -> Markup {
    let (t, s) = (state.texts, &state.settings);
    let theme = |text, value| (text, Change::Theme(value), s.theme == value);
    let own = !catalog::COLORS.contains(&s.accent.as_str());
    let drawing = |value: Backdrop, name: &str, file: Option<&str>| html! {
        button aria-pressed=(s.backdrop == value) data-do=(json(&Command::Set { change: Change::Backdrop(value) })) {
            i style=[file.map(|f| format!("background-image:url('backdrops/{f}.svg')"))] {} (name)
        }
    };
    html! {
        (row(t.appearance, "", choice(t.appearance, &[theme(t.automatic, Theme::System), theme(t.light, Theme::Light), theme(t.dark, Theme::Dark)])))
        (row(t.accent, "", html! {
            form.colors data-on-change=(json(&Command::SetAccent { fields: Default::default() })) {
                @for value in catalog::COLORS {
                    label style={ "--who:" (value) } { input type="radio" name="accent" value=(value) checked[value == s.accent] aria-label=(value); }
                }
            }
            form.own-color .on[own] title=(t.accent_own) data-on-change=(json(&Command::SetAccent { fields: Default::default() })) {
                input type="color" name="accent" value=(s.accent.to_lowercase()) aria-label=(t.accent_own);
            }
        }))
        (row(t.tint, "", switch(t.tint, s.tint, t.yes, t.no, Change::Tint)))
        div.row { h3 { (t.backdrop) } }
        div.backdrops role="group" aria-label=(t.backdrop) {
            (drawing(Backdrop::None, t.backdrop_none, None))
            (drawing(Backdrop::Dunes, t.backdrop_dunes, Some("dunes")))
            (drawing(Backdrop::Waves, t.backdrop_waves, Some("waves")))
            (drawing(Backdrop::Night, t.backdrop_night, Some("night")))
            (drawing(Backdrop::Leaves, t.backdrop_leaves, Some("leaves")))
            button aria-pressed=(s.backdrop == Backdrop::Own) data-do=(json(&Command::ChooseBackdrop)) {
                i style=[(s.backdrop == Backdrop::Own).then(|| format!("background-image:url('{}')", pictures::backdrop_address(state.picture)))] { @if s.backdrop != Backdrop::Own { (icon("plus")) } }
                (t.backdrop_own)
            }
        }
    }
}

/// The bookmarks of the other browsers. None of their files is read before a click.
pub fn import(state: &State) -> Markup {
    let t = state.texts;
    row(t.import, t.import_hint, html! {
        div.two {
            @for (index, browser) in state.browsers.iter().enumerate() { button.button data-do=(json(&Command::ImportFrom { index })) { (browser.name) } }
            button.button data-do=(json(&Command::ImportFile)) { (t.import_file) }
        }
    })
}

fn browsing(state: &State) -> Markup {
    let (t, s) = (state.texts, &state.settings);
    html! {
        (row(t.engine, "", choice(t.engine, &Engine::ALL.map(|e| (e.name(), Change::Engine(e), s.engine == e)))))
        (row(t.keep_history, "", switch(t.keep_history, s.keep_history, t.yes, t.no, Change::KeepHistory)))
        (row(t.blocker, t.blocker_hint, switch(t.blocker, s.block_ads, t.yes, t.no, Change::BlockAds)))
        @if cfg!(windows) {
            (row(t.passwords, t.passwords_hint, html! {
                div.two {
                    button.button data-do=(json(&Command::ForgetPasswords)) { (t.passwords_forget) }
                    (switch(t.passwords, s.save_passwords, t.yes, t.no, Change::SavePasswords))
                }
            }))
        }
        (import(state))
        @if extensions::AVAILABLE {
            (row(t.extensions, t.extensions_hint, html! {
                button.button data-do=(json(&Command::Visit { account: multabs_core::workspace::BROWSER.into(), url: extensions::STORE.into() })) { (t.store) }
            }))
            form #extension .add-extension data-form=(json(&Command::AddExtension { fields: Default::default() })) {
                input name="link" required placeholder=(t.extension_link) aria-label=(t.extension_link) spellcheck="false" autocomplete="off";
                button.button.primary disabled[state.adding] { (if state.adding { t.extension_adding } else { t.extension_add }) }
            }
            div.list { @for extension in &state.extensions {
                div.line {
                    (extension_icon(extension, 26))
                    b { (extension.name) } small { (extension.version) }
                    @if extension.page.is_some() { button.button data-do=(json(&Command::OpenExtension { id: extension.id.clone() })) { (t.open) } }
                    button.tool title=(t.remove) aria-label={ (t.remove) " " (extension.name) } data-do=(json(&Command::RemoveExtension { id: extension.id.clone() })) { (icon("trash")) }
                }
            } }
        }
    }
}

fn security(state: &State) -> Markup {
    let (t, s) = (state.texts, &state.settings);
    let on = state.code.is_some();
    let after = |text, minutes| (text, Change::LockAfter(minutes), s.lock_after == minutes);
    let password = |name: &str, label: &str| html! { label.field { span { (label) } input type="password" name=(name) required autocomplete="off"; } };
    html! {
        (row(t.lock_row, t.lock_hint, html! { @if on { button.button data-do=(json(&Command::Lock)) { (t.lock_now) } } }))
        @if on {
            (row(t.lock_after, t.lock_after_hint, choice(t.lock_after, &[after(t.never, 0), after("1 min", 1), after("5 min", 5), after("15 min", 15), after("1 h", 60)])))
            form #change-code .code-form data-form=(json(&Command::SetCode { fields: Default::default() })) data-clear {
                (password("current", t.lock_current)) (password("code", t.lock_new)) button.button { (t.lock_change) }
            }
            form #remove-code .code-form data-form=(json(&Command::RemoveCode { fields: Default::default() })) data-clear {
                (password("current", t.lock_current)) button.button { (t.lock_off) }
            }
        } @else {
            form #new-code .code-form data-form=(json(&Command::SetCode { fields: Default::default() })) data-clear {
                (password("code", t.lock_new)) button.button.primary { (t.lock_on) }
            }
        }
        (row(t.privacy, t.privacy_text, html! {}))
    }
}

fn assistant(state: &State, models: &[String]) -> Markup {
    let (t, s) = (state.texts, &state.settings);
    let providers = |list: [Provider; 4]| list.map(|p| (p.name(), Change::Provider(p), s.provider == p));
    html! {
        (row(t.assistant_account, t.assistant_account_hint, choice(t.assistant_account, &providers(Provider::SITES))))
        (row(t.assistant_direct, t.assistant_direct_hint, choice(t.assistant_direct, &providers(Provider::DIRECT))))
        @if s.provider.site().is_none() {
            form #key .key data-form=(json(&Command::SaveKey { fields: Default::default() })) {
                @if s.provider.needs_key() {
                    label.field { span { (t.api_key) } input type="password" name="key" autocomplete="off" placeholder=(if state.key_saved { t.api_key_saved } else { "" });
                        small { (t.api_key_hint) } }
                }
                label.field { span { (t.model) }
                    input name="model" list="models" value=(s.model) placeholder=(models.first().map_or(t.model_hint, String::as_str)) spellcheck="false" autocomplete="off"; }
                datalist #models { @for model in models { option value=(model) {} } }
                button.button { (t.save) }
            }
        }
    }
}
