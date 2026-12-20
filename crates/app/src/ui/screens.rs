//! The screens that take the place of the websites.

use super::{account_icon, default_name, file_name, icon, icons::{logo, page_icon, site_icon}, json, line_of, results, settings::switch, siblings, tool};
use crate::{pictures, state::{Change, Command, Done, Page, Picked, Shelf, State}};
use maud::{Markup, html};
use multabs_core::{
    address, catalog::{self, Category, Site}, library::{self, When}, settings::clock, text::fill, workspace::{Account, GROUP_LIMIT, Tab},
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
                (colors(t.color, color))
                div.actions {
                    button.button type="button" data-do=(cancel) { (t.cancel) }
                    button.button.primary { (if account.is_some() { t.save } else { t.add_and_sign_in }) }
                }
            }
        }
    }
}

fn colors(label: &str, chosen: &str) -> Markup {
    html! {
        fieldset.field { legend { (label) }
            div.colors {
                @for value in catalog::COLORS {
                    label style={ "--who:" (value) } { input type="radio" name="color" value=(value) checked[value == chosen] aria-label=(value); }
                }
            }
        }
    }
}

/// Chooses the accounts of a space. The browser is in all of them, so it is not offered.
pub fn space(state: &State, id: Option<&str>, picked: &[String]) -> Markup {
    let (t, ws) = (state.texts, &state.workspace);
    let known = id.and_then(|id| ws.spaces.iter().find(|s| s.id == id));
    let free = catalog::COLORS.into_iter().find(|c| !ws.spaces.iter().any(|s| s.color == *c)).unwrap_or(catalog::COLORS[0]);
    html! {
        div #space .sheet {
            form.account-form data-form=(json(&Command::SaveSpace { fields: Default::default() })) {
                h1 { (if known.is_some() { t.edit_space } else { t.new_space }) }
                p { (t.space_hint) }
                label.field { span { (t.space_name) }
                    input name="name" maxlength="30" required value=(known.map_or("", |s| &s.name)) placeholder=(t.space_name_hint) data-autofocus autocomplete="off"; }
                (colors(t.color, known.map_or(free, |s| &s.color)))
                div.picks {
                    @for account in ws.accounts.iter().filter(|a| !a.is_browser()) {
                        @let inside = picked.contains(&account.id);
                        button.line type="button" aria-pressed=(inside) data-do=(json(&Command::PickForSpace { account: account.id.clone() })) {
                            (account_icon(account, 26)) b { (account.name) } small { (state.site_name(account)) }
                            span.place { @if inside { (icon("check")) } }
                        }
                    }
                }
                div.actions {
                    button.button type="button" data-do=(show(Page::Panes)) { (t.cancel) }
                    button.button.primary { (t.save) }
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
                section { h2 { (t.favourites) } div.sites { @for page in state.library.favourites.iter().take(12) { (page_tile(state, page)) } } }
            }
            @let recent: Vec<_> = state.library.history.iter().filter(|p| p.account_id == tab.account_id).take(8).collect();
            @if !recent.is_empty() {
                section { h2 { (t.recent) } div.sites { @for page in recent { (page_tile(state, page)) } } }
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
            @if account.is_browser() { (page_icon(state, &page.url, 36)) } @else { (account_icon(account, 36)) }
            span { b { (page_title(page)) } small { (host) } }
        }
    }
}

pub fn library(state: &State, shelf: Shelf, query: &str) -> Markup {
    let t = state.texts;
    let searched = !query.is_empty();
    let pages: Vec<&library::Page> = match shelf {
        Shelf::Favourites => {
            let found = |p: &&library::Page| !searched || [&p.title, &p.folder].iter().any(|name| catalog::rank(query, name, &p.url).is_some());
            let mut pages: Vec<_> = state.library.favourites.iter().filter(found).collect();
            // One heading for each folder, in the order they came.
            let mut folders: Vec<&str> = Vec::new();
            for page in &pages {
                if !folders.contains(&page.folder.as_str()) {
                    folders.push(&page.folder);
                }
            }
            pages.sort_by_key(|p| (!p.folder.is_empty(), folders.iter().position(|f| *f == p.folder)));
            pages.truncate(500);
            pages
        }
        _ => state.library.history.iter().filter(|p| !searched || catalog::rank(query, &p.title, &p.url).is_some()).take(300).collect(),
    };
    // Each page under the day it was seen. The list goes back in time, so a name only starts once.
    let day = |page: &library::Page| library::when(page.at, state.now, state.offset);
    let name = |when: When| match when { When::Today => t.today, When::Yesterday => t.yesterday, When::ThisWeek => t.this_week, When::Earlier => t.earlier };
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
                @let search = if shelf == Shelf::History { t.search_history } else { t.search_favourites };
                @if if shelf == Shelf::History { !state.library.history.is_empty() } else { state.library.favourites.len() > 12 } {
                    form.search data-on-input=(json(&Command::SearchLibrary { fields: Default::default() })) data-form=(json(&Command::SearchLibrary { fields: Default::default() })) {
                        (icon("search")) input name="query" value=(query) placeholder=(search) aria-label=(search) spellcheck="false" autocomplete="off" data-autofocus;
                    }
                }
                @if pages.is_empty() { p.hint { (if searched { t.nothing_found } else if shelf == Shelf::Favourites { t.no_favourite } else { t.no_history }) } }
                div.list { @for (index, page) in pages.iter().enumerate() {
                    @if let Some(account) = state.workspace.account(&page.account_id) {
                        @if shelf == Shelf::History && (index == 0 || day(pages[index - 1]) != day(page)) { h2.day { (name(day(page))) } }
                        @if shelf == Shelf::Favourites && !page.folder.is_empty() && (index == 0 || pages[index - 1].folder != page.folder) { h2.day { (page.folder) } }
                        div.line title=(page.url) {
                            button.wide data-do=(json(&Command::Visit { account: account.id.clone(), url: page.url.clone() })) {
                                @if account.is_browser() { (page_icon(state, &page.url, 26)) } @else { (account_icon(account, 26)) }
                                b { (page_title(page)) } small { (address::host(&page.url)) }
                            }
                            @if shelf == Shelf::History { (tool("close", t.forget, &Command::ForgetVisit { account: account.id.clone(), url: page.url.clone() })) }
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
            @else if state.silent() { p.hint { (fill(t.quiet_now, "time", clock(state.settings.quiet_to))) } }
            @if state.alerts.list.is_empty() { p.hint { (t.no_notification) } }
            div.list { @for (index, alert) in state.alerts.list.iter().enumerate() {
                @if let Some(account) = state.workspace.account(&alert.account_id) {
                    div.line.alert .new[!alert.read] {
                        button.wide data-do=(json(&Command::OpenAlert { index })) {
                            (account_icon(account, 34))
                            span { b { (alert.title) } @if !alert.body.is_empty() { span { (alert.body) } } }
                            small { (account.name) }
                        }
                        @if state.workspace.tab(&alert.tab_id).is_some() { (tool("reply", t.reply, &Command::Reply { index })) }
                    }
                }
            } }
        }
    }
}

/// The picture of a page, and what can be done with it.
pub fn capture(state: &State) -> Markup {
    let t = state.texts;
    html! {
        div #capture .sheet.capture {
            header.sheet-head {
                div.two {
                    button.button.primary data-do=(json(&Command::AskCapture)) { (icon("spark")) (t.capture_ask) }
                    button.button data-do=(json(&Command::CopyCapture)) { (icon("copy")) (if state.chat.done == Some(Done::PictureCopied) { t.copied } else { t.copy }) }
                    button.button data-do=(json(&Command::SaveCapture)) { (icon("update")) (t.save) }
                }
                @if let Some(notice) = &state.notice { span.notice role="status" { (notice) } }
                (tool("close", t.close, &Command::Show { screen: Page::Panes }))
            }
            div.shot { img src=(pictures::capture_address(state.picture)) alt=(t.capture); }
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
            div.list.results { @for line in results(state, query) { (line_of(line)) } }
        }
    }
}
