//! The screens that take the place of the websites.

use super::{Found, account_icon, default_name, file_name, icon, icons::{logo, site_icon}, json, results, siblings};
use crate::state::{Change, Command, Page, Picked, Shelf, State};
use maud::{Markup, html};
use multabs_core::{
    address::{self, Engine}, catalog::{self, Category, Site}, library, settings::{Language, Provider, Theme}, text::fill, workspace::{Account, GROUP_LIMIT, Tab},
};

fn show(screen: Page) -> String {
    json(&Command::Show { screen })
}

pub fn add(state: &State, query: &str, category: Option<Category>, picked: Option<&Picked>) -> Markup {
    let t = state.texts;
    if let Some(picked) = picked {
        return account_form(state, None, picked);
    }
    let first = state.workspace.accounts.len() == 1 && state.workspace.tabs.is_empty();
    let typed = address::normalize(query).filter(|_| !query.trim().is_empty());
    let sites = catalog::search(query, category.filter(|_| query.trim().is_empty()));
    let tile = |site: &Site| html! {
        button.site data-do=(json(&Command::Pick { picked: Some(Picked { site: Some(site.id.clone()), url: site.url.clone() }) })) {
            (site_icon(Some(&site.id), &site.name, None, 36)) span { (site.name) }
            i.mine { @for a in state.workspace.accounts.iter().filter(|a| a.site_id.as_ref() == Some(&site.id)).take(4) { u style={ "background:" (a.color) } {} } }
        }
    };
    html! {
        div #catalogue .sheet.catalog {
            header.catalog-head {
                @if first { (logo()) }
                h1 { (t.add_account) }
                form.search data-on-input=(json(&Command::SearchSites { fields: Default::default() })) data-form=(match (&typed, sites.first()) {
                    (Some(url), _) => json(&Command::Pick { picked: Some(Picked { site: None, url: url.to_string() }) }),
                    (None, Some(site)) => json(&Command::Pick { picked: Some(Picked { site: Some(site.id.clone()), url: site.url.clone() }) }),
                    _ => json(&Command::SearchSites { fields: Default::default() }),
                }) {
                    (icon("search"))
                    input name="query" value=(query) placeholder=(t.search_sites) aria-label=(t.search_sites) spellcheck="false" autocomplete="off" data-autofocus;
                }
                div.chips role="group" {
                    @for choice in std::iter::once(None).chain(Category::ALL.map(Some)) {
                        button aria-pressed=(query.trim().is_empty() && choice == category) data-do=(json(&Command::Catalogue { category: choice })) {
                            (choice.map_or(t.all, |c| t.category(c)))
                        }
                    }
                }
            }
            @if let Some(url) = &typed {
                button.use-address data-do=(json(&Command::Pick { picked: Some(Picked { site: None, url: url.to_string() }) })) {
                    (icon("globe")) span { b { (address::host(url.as_str())) } (t.any_site) } em { (t.use_address) }
                }
            }
            @if query.trim().is_empty() && category.is_none() {
                @for group in Category::ALL {
                    section { h2 { (t.category(group)) } div.sites { @for site in sites.iter().filter(|s| s.category == group) { (tile(site)) } } }
                }
            } @else if !sites.is_empty() {
                section { div.sites { @for site in &sites { (tile(site)) } } }
            } @else if typed.is_none() {
                div.nothing { p { (t.no_site) } small { (t.no_site_hint) } }
            }
        }
    }
}

pub fn edit(state: &State, id: &str) -> Markup {
    let Some(account) = state.workspace.account(id) else { return html! {} };
    account_form(state, Some(account), &Picked { site: account.site_id.clone(), url: account.url.clone() })
}

/// Names and colours an account, new or not.
fn account_form(state: &State, account: Option<&Account>, picked: &Picked) -> Markup {
    let t = state.texts;
    let site = picked.site.as_deref().and_then(catalog::site).map_or_else(|| address::host(&picked.url), |s| s.name.clone());
    let site = if account.is_some_and(Account::is_browser) { t.browser.to_owned() } else { site };
    let used: Vec<&str> = siblings(state, picked).iter().map(|a| a.color.as_str()).collect();
    let free = catalog::COLORS.into_iter().find(|c| !used.contains(c)).unwrap_or(catalog::COLORS[0]);
    let color = account.map_or(free, |a| &a.color);
    let save = Command::SaveAccount { account: account.map(|a| a.id.clone()), picked: Some(picked.clone()), fields: Default::default() };
    let cancel = if account.is_some() { show(Page::Panes) } else { json(&Command::Pick { picked: None }) };
    html! {
        div #account .sheet {
            form.account-form data-form=(json(&save)) {
                (site_icon(picked.site.as_deref(), &site, account.and_then(|a| a.icon.as_deref()), 72))
                h1 { (site) }
                label.field { span { (t.account_name) }
                    input name="name" maxlength="60" value=(account.map_or("", |a| &a.name)) data-autofocus autocomplete="off"
                        placeholder={ @if account.is_none() { (default_name(state, picked)) } @else { (t.account_name_hint) } };
                }
                fieldset.field { legend { (t.color) }
                    div.colors {
                        @for value in catalog::COLORS {
                            label style={ "--who:" (value) } { input type="radio" name="color" value=(value) checked[value == color] aria-label=(value); }
                        }
                    }
                }
                div.actions {
                    button.button type="button" data-do=(cancel) { (t.cancel) }
                    button.button.primary { (if account.is_some() { t.save } else { t.add_and_sign_in }) }
                }
            }
        }
    }
}

/// Chooses the accounts of a group. The number on each one is its pane.
pub fn group(state: &State, id: Option<&str>, picked: &[String]) -> Markup {
    let (t, ws) = (state.texts, &state.workspace);
    let name = id.and_then(|id| ws.groups.iter().find(|g| g.id == id)).map_or("", |g| &g.name);
    let full = picked.len() >= GROUP_LIMIT;
    html! {
        div #group .sheet {
            form.account-form data-form=(json(&Command::SaveGroup { fields: Default::default() })) {
                h1 { (if id.is_some() { t.edit_group } else { t.new_group }) }
                p { (t.group_hint) }
                label.field { span { (t.group_name) }
                    input name="name" maxlength="40" required value=(name) placeholder=(t.group_name_hint) data-autofocus autocomplete="off"; }
                div.picks {
                    @for account in &ws.accounts {
                        @let place = picked.iter().position(|p| *p == account.id);
                        button.line type="button" aria-pressed=(place.is_some()) disabled[full && place.is_none()]
                            data-do=(json(&Command::PickForGroup { account: account.id.clone() })) {
                            (account_icon(account, 26)) b { (account.name) }
                            @if !account.is_browser() { small { (state.site_name(account)) } }
                            span.place { @if let Some(place) = place { (place + 1) } }
                        }
                    }
                }
                div.actions {
                    button.button type="button" data-do=(show(Page::Panes)) { (t.cancel) }
                    button.button.primary disabled[picked.is_empty()] { (t.save) }
                }
            }
        }
    }
}

pub fn remove(state: &State, id: &str) -> Markup {
    let t = state.texts;
    let Some(account) = state.workspace.account(id) else { return html! {} };
    html! {
        div #remove .sheet {
            div.account-form role="alertdialog" {
                (account_icon(account, 72))
                h1 { (fill(t.remove_title, "name", &account.name)) }
                p { (fill(t.remove_text, "site", state.site_name(account))) }
                div.actions {
                    button.button data-do=(show(Page::Panes)) data-autofocus { (t.cancel) }
                    button.button.primary data-do=(json(&Command::RemoveAccount { account: account.id.clone() })) { (t.remove) }
                }
            }
        }
    }
}

/// What a new tab shows: the search field, the favourites and the last pages.
pub fn start(state: &State, tab: &Tab, focused: bool) -> Markup {
    let t = state.texts;
    html! {
        div.start {
            form.search data-form=(json(&Command::Go { tab: tab.id.clone(), fields: Default::default() })) {
                (icon("search"))
                input name="address" placeholder=(t.search_web) aria-label=(t.search_web) spellcheck="false" autocomplete="off" data-autofocus[focused];
            }
            @if !state.library.favourites.is_empty() {
                h2 { (t.favourites) }
                div.sites { @for page in state.library.favourites.iter().take(12) { (page_tile(state, page)) } }
            }
            @let recent: Vec<_> = state.library.history.iter().filter(|p| p.account_id == tab.account_id).take(8).collect();
            @if !recent.is_empty() {
                h2 { (t.recent) }
                div.sites { @for page in recent { (page_tile(state, page)) } }
            } @else if state.library.favourites.is_empty() {
                p.hint { (t.no_favourite) }
            }
        }
    }
}

fn page_title(page: &library::Page) -> String {
    if page.title.is_empty() { address::host(&page.url) } else { page.title.clone() }
}

fn page_tile(state: &State, page: &library::Page) -> Markup {
    let Some(account) = state.workspace.account(&page.account_id) else { return html! {} };
    let host = address::host(&page.url);
    html! {
        button.site.page title=(page.url) data-do=(json(&Command::Visit { account: account.id.clone(), url: page.url.clone() })) {
            @if account.is_browser() { (site_icon(None, &host, None, 36)) } @else { (account_icon(account, 36)) }
            span { b { (page_title(page)) } small { (host) } }
        }
    }
}

pub fn library(state: &State, shelf: Shelf) -> Markup {
    let t = state.texts;
    let pages = match shelf {
        Shelf::Favourites => &state.library.favourites,
        _ => &state.library.history,
    };
    html! {
        div #library .sheet.page-sheet {
            header.sheet-head {
                h1 { (t.library) }
                div.choice role="group" {
                    @for (screen, label, here) in [(Page::Favourites, t.favourites, Shelf::Favourites), (Page::History, t.history, Shelf::History), (Page::Downloads, t.downloads, Shelf::Downloads)] {
                        button aria-pressed=(shelf == here) data-do=(show(screen)) { (label) }
                    }
                }
            }
            @if shelf == Shelf::Downloads {
                @if state.library.downloads.is_empty() { p.hint { (t.no_download) } }
                div.list { @for file in &state.library.downloads {
                    button.line disabled[file.done != Some(true)] title=(t.show_folder) data-do=(json(&Command::ShowDownload { path: file.path.clone() })) {
                        span.round { (icon("folder")) } b { (file_name(&file.path)) }
                        small { (match file.done { None => t.downloading, Some(true) => t.downloaded, Some(false) => t.download_failed }) }
                    }
                } }
            } @else {
                @if pages.is_empty() { p.hint { (if shelf == Shelf::Favourites { t.no_favourite } else { t.no_history }) } }
                div.list { @for page in pages.iter().take(300) {
                    @if let Some(account) = state.workspace.account(&page.account_id) {
                        button.line title=(page.url) data-do=(json(&Command::Visit { account: account.id.clone(), url: page.url.clone() })) {
                            (account_icon(account, 26)) b { (page_title(page)) } small { (address::host(&page.url)) }
                        }
                    }
                } }
                @if shelf == Shelf::History && !pages.is_empty() { button.button data-do=(json(&Command::ClearHistory)) { (t.clear_history) } }
            }
        }
    }
}

pub fn alerts(state: &State) -> Markup {
    let t = state.texts;
    html! {
        div #alerts .sheet.page-sheet {
            header.sheet-head { h1 { (t.notifications) }
                div.labelled { (t.do_not_disturb) (switch(t.do_not_disturb, state.settings.do_not_disturb, t.yes, t.no, Change::DoNotDisturb)) } }
            @if state.settings.do_not_disturb { p.hint { (t.do_not_disturb_hint) } }
            @if state.alerts.list.is_empty() { p.hint { (t.no_notification) } }
            div.list { @for (index, alert) in state.alerts.list.iter().enumerate() {
                @if let Some(account) = state.workspace.account(&alert.account_id) {
                    button.line.alert .new[!alert.read] data-do=(json(&Command::OpenAlert { index })) {
                        (account_icon(account, 34))
                        span { b { (alert.title) } @if !alert.body.is_empty() { span { (alert.body) } } }
                        small { (account.name) }
                    }
                }
            } }
        }
    }
}

pub fn go_to(state: &State, query: &str) -> Markup {
    let t = state.texts;
    html! {
        div #goto .sheet.page-sheet {
            form.search data-on-input=(json(&Command::GoTo { fields: Default::default() })) data-form=(json(&Command::OpenFirst { fields: Default::default() })) {
                (icon("search"))
                input name="query" value=(query) placeholder=(t.go_to) aria-label=(t.go_to) spellcheck="false" autocomplete="off" data-autofocus;
            }
            div.list.results { @for Found { command, icon, title, detail } in results(state, query) {
                button.line data-do=(json(&command)) { (icon) b { (title) } small { (detail) } }
            } }
        }
    }
}

/// Two buttons, yes and no.
fn switch(label: &str, on: bool, yes: &str, no: &str, change: impl Fn(bool) -> Change) -> Markup {
    choice(label, &[(yes, change(true), on), (no, change(false), !on)])
}

fn choice(label: &str, options: &[(&str, Change, bool)]) -> Markup {
    html! {
        div.choice role="group" aria-label=(label) {
            @for (text, change, on) in options { button aria-pressed=(on) data-do=(json(&Command::Set { change: *change })) { (text) } }
        }
    }
}

pub fn settings(state: &State, models: &[String]) -> Markup {
    let (t, s) = (state.texts, &state.settings);
    let row = |title: &str, hint: &str, control: Markup| html! {
        div.row { div { h3 { (title) } @if !hint.is_empty() { p { (hint) } } } (control) }
    };
    let theme = |text, value| (text, Change::Theme(value), s.theme == value);
    let language = |text, value| (text, Change::Language(value), s.language == value);
    let engines = Engine::ALL.map(|e| (e.name(), Change::Engine(e), s.engine == e));
    let providers = |list: [Provider; 4]| list.map(|p| (p.name(), Change::Provider(p), s.provider == p));
    let hours = ["15 min", "1 h", "4 h"];
    html! {
        div #settings .sheet.settings {
            h1 { (t.settings) }
            h2 { (t.general) }
            (row(t.appearance, "", choice(t.appearance, &[theme(t.automatic, Theme::System), theme(t.light, Theme::Light), theme(t.dark, Theme::Dark)])))
            (row(t.language, "", choice(t.language, &[language(t.automatic, Language::System), language("Français", Language::Fr), language("English", Language::En)])))
            (row(t.start_with_system, "", switch(t.start_with_system, state.autostart, t.yes, t.no, Change::Autostart)))
            (row(t.background, t.background_hint, switch(t.background, s.background, t.yes, t.no, Change::Background)))
            (row(t.sleep, t.sleep_hint, choice(t.sleep, &[
                (t.never, Change::Sleep(0), s.sleep_after == 0), (hours[0], Change::Sleep(15), s.sleep_after == 15),
                (hours[1], Change::Sleep(60), s.sleep_after == 60), (hours[2], Change::Sleep(240), s.sleep_after == 240),
            ])))
            h2 { (t.browser) }
            (row(t.engine, "", choice(t.engine, &engines)))
            (row(t.keep_history, "", switch(t.keep_history, s.keep_history, t.yes, t.no, Change::KeepHistory)))
            @if crate::blocker::AVAILABLE { (row(t.blocker, t.blocker_hint, switch(t.blocker, s.block_ads, t.yes, t.no, Change::BlockAds))) }
            h2 { (t.assistant_source) }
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
            @if crate::updates::available() {
                h2 { (t.updates) }
                (row(t.updates_auto, t.updates_hint, html! {
                    div.two {
                        button.button data-do=(json(&Command::LookForUpdate)) { (t.update_look) }
                        (switch(t.updates_auto, s.look_for_updates, t.yes, t.no, Change::LookForUpdates))
                    }
                }))
            }
            h2 { (t.backup) }
            (row(t.backup_row, t.backup_hint, html! {
                div.two { button.button data-do=(json(&Command::SaveBackup)) { (t.backup_save) } button.button data-do=(json(&Command::OpenBackup)) { (t.backup_open) } }
            }))
            @if let Some(notice) = &state.notice { p.notice role="status" { (notice) } }
            h2 { (t.privacy) }
            p.row { (t.privacy_text) }
            footer {
                span { "Multabs " (env!("CARGO_PKG_VERSION")) }
                button.button.primary data-do=(show(Page::Panes)) { (t.done) }
            }
        }
    }
}
