//! The interface: a function from the state to HTML. web/interface.js puts it on screen and sends back
//! the command written on whatever the user touches.

mod icons;
mod panel;
mod screens;

use crate::state::{Command, Page, Picked, Screen, State, Step, WindowAction};
use icons::{account_icon, group_icon, icon};
use maud::{Markup, PreEscaped, html};
use multabs_core::{
    address, catalog,
    geometry::{GAP, PANE_BAR, Rect, SIDEBAR_CLOSED, SIDEBAR_OPEN, TITLEBAR},
    text::fill,
    workspace::{Account, BROWSER, Group, Tab},
};
use serde::Serialize;
use std::path::Path;

/// A command as it is written on an element.
fn json(command: &impl Serialize) -> String {
    serde_json::to_string(command).expect("commands are plain data")
}

fn place(r: Rect) -> String {
    format!("left:{}px;top:{}px;width:{}px;height:{}px", r.x, r.y, r.width, r.height)
}

/// A button that is only an icon, with its name for the pointer and for screen readers.
fn tool(name: &str, label: &str, command: &Command) -> Markup {
    html! { button.tool title=(label) aria-label=(label) data-do=(json(command)) { (icon(name)) } }
}

fn count(n: u32) -> Markup {
    html! { @if n > 0 { span.count { (if n > 99 { "99+".to_owned() } else { n.to_string() }) } } }
}

pub fn unread_total(state: &State) -> u32 {
    state.workspace.tabs.iter().map(|t| address::unread(&t.title)).sum()
}

/// "Discord", then "Discord 2" for the next account of the same site.
pub fn default_name(state: &State, picked: &Picked) -> String {
    let name = picked.site.as_deref().and_then(catalog::site).map_or_else(|| address::host(&picked.url), |s| s.name.clone());
    match siblings(state, picked).len() {
        0 => name,
        n => format!("{name} {}", n + 1),
    }
}

fn siblings<'a>(state: &'a State, picked: &Picked) -> Vec<&'a Account> {
    let same = |a: &&Account| match &picked.site {
        Some(site) => a.site_id.as_ref() == Some(site),
        None => a.site_id.is_none() && address::host(&a.url) == address::host(&picked.url),
    };
    state.workspace.accounts.iter().filter(same).collect()
}

pub fn page(state: &State, models: &[String]) -> String {
    if state.fullscreen.is_some() {
        return String::new();
    }
    let side = if state.settings.sidebar_open { SIDEBAR_OPEN } else { SIDEBAR_CLOSED };
    let right = state.layout().assistant().map_or(GAP, |r| r.width + GAP * 2.0);
    let markup = html! {
        div #frame style={ "--titlebar:" (TITLEBAR) "px;--sidebar:" (side) "px;--right:" (right) "px" } {
            (titlebar(state))
            (sidebar(state))
            main #main {
                @match &state.screen {
                    Screen::Panes => (panes(state)),
                    Screen::Add { query, category, picked } => (screens::add(state, query, *category, picked.as_ref())),
                    Screen::Edit(id) => (screens::edit(state, id)),
                    Screen::Group { id, picked } => (screens::group(state, id.as_deref(), picked)),
                    Screen::Remove(id) => (screens::remove(state, id)),
                    Screen::Library(shelf) => (screens::library(state, *shelf)),
                    Screen::Alerts => (screens::alerts(state)),
                    Screen::Settings => (screens::settings(state, models)),
                    Screen::GoTo(query) => (screens::go_to(state, query)),
                }
            }
            @if let Some(rect) = state.layout().assistant() { (panel::assistant(state, rect)) }
        }
    };
    markup.into_string()
}

fn titlebar(state: &State) -> Markup {
    let t = state.texts;
    html! {
        header #titlebar .titlebar .native-lights[cfg!(target_os = "macos")] data-tauri-drag-region {
            @if !cfg!(target_os = "macos") {
                div.lights {
                    @for (class, label, action, shape) in [
                        ("close", t.close, WindowAction::Close, "m3.8 3.8 4.4 4.4m0-4.4-4.4 4.4"),
                        ("minimize", t.minimise, WindowAction::Minimise, "M3 6h6"),
                        ("zoom", t.zoom, WindowAction::Zoom, "M6 3v6M3 6h6"),
                    ] {
                        button class={ "light " (class) } title=(label) aria-label=(label) data-do=(json(&Command::Window { action })) {
                            svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true" { path d=(shape) {} }
                        }
                    }
                }
            }
            (tool("sidebar", t.toggle_names, &Command::ToggleNames))
            div #tabs .tabs role="tablist" aria-label=(t.tabs) { @for tab in &state.workspace.tabs { (tab_of(state, tab)) } }
            (tool("plus", t.new_tab, &Command::NewTab { account: BROWSER.into() }))
            div.drag-space data-tauri-drag-region {}
            div.segmented role="group" {
                @for (n, label) in [(1, t.panes1), (2, t.panes2), (3, t.panes3), (4, t.panes4)] {
                    button title=(label) aria-label=(label) aria-pressed=(state.workspace.panes.len() == n) data-do=(json(&Command::Panes { count: n })) {
                        (icon(&format!("panes{n}")))
                    }
                }
            }
            button.tool.switch title=(t.assistant) aria-label=(t.assistant) aria-pressed=(state.settings.assistant_open) data-do=(json(&Command::ToggleAssistant)) { (icon("assistant")) }
        }
    }
}

fn tab_of(state: &State, tab: &Tab) -> Markup {
    let t = state.texts;
    let Some(account) = state.workspace.account(&tab.account_id) else { return html! {} };
    let pane = state.workspace.pane_of(&tab.id);
    let front = state.screen == Screen::Panes && pane == Some(state.workspace.focused);
    let status = state.status.get(&tab.id);
    let title = if tab.url.is_empty() { t.new_tab } else { address::bare_title(&tab.title) };
    html! {
        div id={ "tab-" (tab.id) } data-tab=(tab.id) role="tab" tabindex="0" aria-selected=(front) title={ (account.name) " – " (title) }
            .tab .front[front] .shown[pane.is_some()] .asleep[status.is_none() && !tab.url.is_empty()]
            data-do=(json(&Command::OpenTab { tab: tab.id.clone() }))
            data-menu=(json(&Command::AccountMenu { account: account.id.clone(), tab: Some(tab.id.clone()) })) {
            (account_icon(account, 18))
            // For the browser the page matters; for an account, which account it is.
            span.tab-text { @if account.is_browser() { b { (title) } } @else { b { (account.name) } " " (title) } }
            @if account.muted { span.tab-sound { (icon("muted")) } }
            (count(address::unread(&tab.title)))
            button.tab-close tabindex="-1" title=(t.close_tab) aria-label=(t.close_tab) data-do=(json(&Command::CloseTab { tab: tab.id.clone() })) { (icon("close")) }
            @if status.is_some_and(|s| s.loading) { i.tab-progress {} }
        }
    }
}

fn sidebar(state: &State) -> Markup {
    let t = state.texts;
    let open = state.settings.sidebar_open;
    let front = state.workspace.focused_tab().filter(|_| state.screen == Screen::Panes).map(|tab| tab.account_id.as_str());
    // Accounts of one site sit together, sites in the order they were first added.
    let mut groups: Vec<(String, Vec<&Account>)> = Vec::new();
    for account in &state.workspace.accounts {
        let site = if account.is_browser() { String::new() } else { state.site_name(account) };
        match groups.iter_mut().find(|(name, _)| *name == site) {
            Some((_, accounts)) => accounts.push(account),
            None => groups.push((site, vec![account])),
        }
    }
    let foot = |name: &str, label: &str, command: Command, here: bool, badge: u32| html! {
        button .front[here] title=(label) aria-label=(label) data-do=(json(&command)) { (icon(name)) @if open { span.label { (label) } } (count(badge)) }
    };
    html! {
        nav #sidebar .sidebar .open[open] aria-label=(t.accounts) {
            div #accounts .account-list {
                @for (index, (site, accounts)) in groups.iter().enumerate() {
                    @if index == 1 { (group_list(state)) }
                    div.group {
                        @if open && !site.is_empty() { h2 { (site) } }
                        @for account in accounts {
                            button id={ "account-" (account.id) } .account .front[front == Some(account.id.as_str())]
                                title={ (account.name) @if !site.is_empty() { " – " (site) } } aria-label={ (account.name) " " (site) }
                                data-do=(json(&Command::OpenAccount { account: account.id.clone() }))
                                data-menu=(json(&Command::AccountMenu { account: account.id.clone(), tab: None })) {
                                (account_icon(account, if open { 26 } else { 34 }))
                                @if open {
                                    span.account-name { (account.name) }
                                    @if account.quiet { (icon("bell-off")) }
                                }
                                (count(state.workspace.tabs.iter().filter(|tab| tab.account_id == account.id).map(|tab| address::unread(&tab.title)).sum()))
                            }
                        }
                    }
                }
            }
            div.sidebar-foot {
                (new_version(state))
                (foot("plus", t.add_account, Command::Catalogue { category: None }, matches!(state.screen, Screen::Add { .. }), 0))
                (foot("search", t.go_to_short, Command::Show { screen: Page::GoTo }, matches!(state.screen, Screen::GoTo(_)), 0))
                (foot("books", t.library, Command::Show { screen: Page::Favourites }, matches!(state.screen, Screen::Library(_)), 0))
                (foot(if state.settings.do_not_disturb { "bell-off" } else { "bell" }, t.notifications, Command::Show { screen: Page::Alerts },
                    state.screen == Screen::Alerts, state.alerts.unread() as u32))
                (foot("settings", t.settings, Command::Show { screen: Page::Settings }, state.screen == Screen::Settings, 0))
            }
        }
    }
}

/// The one thing that stands out when there is a new version.
fn new_version(state: &State) -> Markup {
    let (t, open) = (state.texts, state.settings.sidebar_open);
    let Some(update) = &state.update else { return html! {} };
    let (label, short) = match update.step {
        Step::Found => (fill(t.update_to, "v", &update.version), String::new()),
        Step::Downloading(percent) => (fill(t.update_progress, "n", percent), format!("{percent} %")),
        Step::Failed => (t.update_failed.to_owned(), String::new()),
    };
    html! {
        button.update title={ (label) ". " (t.update_hint) } aria-label=(label) aria-live="polite" data-do=(json(&Command::Update)) {
            @if open { (icon("update")) span.label { (label) } } @else if short.is_empty() { (icon("update")) } @else { (short) }
        }
    }
}

/// Nothing to group with a single account, so it only shows from two.
fn group_list(state: &State) -> Markup {
    let (t, ws, open) = (state.texts, &state.workspace, state.settings.sidebar_open);
    if ws.groups.is_empty() && ws.accounts.len() < 3 {
        return html! {};
    }
    html! {
        div #groups .group {
            @if open { div.group-head { h2 { (t.groups) } (tool("plus", t.new_group, &Command::NewGroup)) } }
            @for group in &ws.groups {
                button id={ "group-" (group.id) } .account title=[(!open).then_some(&group.name)] aria-label=(group.name)
                    data-do=(json(&Command::OpenGroup { group: group.id.clone() })) data-menu=(json(&Command::GroupMenu { group: group.id.clone() })) {
                    (group_icon(&members(state, group), if open { 26 } else { 34 }))
                    @if open { span.account-name { (group.name) } }
                }
            }
        }
    }
}

fn members<'a>(state: &'a State, group: &Group) -> Vec<&'a Account> {
    group.accounts.iter().filter_map(|id| state.workspace.account(id)).collect()
}

fn panes(state: &State) -> Markup {
    let ws = &state.workspace;
    let rects = state.layout().panes();
    let split = ws.panes.len() > 1;
    html! {
        @for (index, (pane, rect)) in ws.panes.iter().zip(&rects).enumerate() {
            @let tab = pane.as_deref().and_then(|id| ws.tab(id));
            @let account = tab.and_then(|tab| ws.account(&tab.account_id));
            @let focused = split && index == ws.focused;
            section id={ "pane-" (index) } .pane .split[split] .focused[focused] style={ "--who:" (account.map_or("var(--quiet)", |a| &a.color)) } {
                div.pane-bar style=(place(Rect { height: PANE_BAR, ..*rect })) data-do=[(split && !focused).then(|| json(&Command::FocusPane { pane: index }))] {
                    @if let (Some(tab), Some(account)) = (tab, account) { (pane_bar(state, tab, account)) }
                }
                div.pane-view style=(place(rect.below(PANE_BAR))) {
                    @match tab {
                        None => (choose(state, index)),
                        Some(tab) if state.mini.as_ref() == Some(&tab.id) => div.pane-empty {
                            p { (state.texts.in_mini) }
                            button.button data-do=(json(&Command::Mini { tab: tab.id.clone() })) { (state.texts.mini_back) }
                        },
                        Some(tab) if state.stopped.contains(&tab.id) => div.pane-empty {
                            p { (state.texts.page_stopped) }
                            button.button data-do=(json(&Command::Reload { tab: tab.id.clone() })) { (state.texts.reload) }
                        },
                        Some(tab) if tab.url.is_empty() => (screens::start(state, tab, index == ws.focused)),
                        Some(_) => {}
                    }
                }
            }
        }
        @if ws.panes.len() == 2 {
            @let left = rects[0];
            @let width = left.width + rects[1].width;
            div #divider .divider role="separator" aria-orientation="vertical" tabindex="0" data-left=(left.x) data-width=(width) data-ratio=(ws.ratio)
                aria-valuenow=((ws.ratio * 100.0).round()) aria-valuemin="25" aria-valuemax="75"
                style=(place(Rect { x: left.x + left.width, width: GAP, ..left })) {}
        }
    }
}

fn pane_bar(state: &State, tab: &Tab, account: &Account) -> Markup {
    let t = state.texts;
    let id = || tab.id.clone();
    let status = state.status.get(&tab.id);
    let starred = state.library.is_favourite(&tab.url, &tab.account_id);
    let nav = |name: &str, label: &str, command: Command, on: bool| html! {
        button.tool title=(label) aria-label=(label) disabled[!on] data-do=(json(&command)) { (icon(name)) }
    };
    html! {
        div.pane-nav {
            (nav("back", t.back, Command::Back { tab: id() }, status.is_some_and(|s| s.back)))
            (nav("forward", t.forward, Command::Forward { tab: id() }, status.is_some_and(|s| s.forward)))
            (nav("reload", t.reload, Command::Reload { tab: id() }, status.is_some() || state.stopped.contains(&tab.id)))
        }
        form.address id={ "address-" (tab.id) } data-form=(json(&Command::Go { tab: id(), fields: Default::default() })) {
            @if !account.is_browser() { span.who { (account.name) } }
            input name="address" value=(tab.url) placeholder=(t.search_web) aria-label=(t.search_web) spellcheck="false" autocomplete="off";
        }
        div.pane-nav.end {
            @if !tab.url.is_empty() {
                @if crate::blocker::AVAILABLE && state.settings.block_ads {
                    @let allowed = state.settings.ads_allowed.contains(&address::host(&tab.url));
                    (tool(if allowed { "shield-off" } else { "shield" }, if allowed { t.ads_allowed } else { t.ads_blocked }, &Command::Shield { tab: id() }))
                }
                (tool("mini", if state.mini.as_ref() == Some(&tab.id) { t.mini_back } else { t.mini }, &Command::Mini { tab: id() }))
                @let label = if starred { t.remove_favourite } else { t.add_favourite };
                button.tool .starred[starred] title=(label) aria-label=(label) aria-pressed=(starred) data-do=(json(&Command::Favourite { tab: id() })) { (icon("star")) }
            }
            (tool("more", &account.name, &Command::AccountMenu { account: account.id.clone(), tab: Some(id()) }))
        }
    }
}

fn choose(state: &State, pane: usize) -> Markup {
    html! {
        div.pane-empty {
            p { (state.texts.choose_account) }
            div.pane-choices {
                @for account in &state.workspace.accounts {
                    button data-do=(json(&Command::OpenAccount { account: account.id.clone() })) data-pane=(pane) {
                        (account_icon(account, 30)) span { (account.name) }
                    }
                }
            }
        }
    }
}

/// One line of the "go to" list.
pub struct Found {
    pub command: Command,
    icon: Markup,
    title: String,
    detail: String,
}

/// Everything a few letters can lead to: accounts, favourites and history, sites, then the web.
pub fn results(state: &State, query: &str) -> Vec<Found> {
    let (t, ws) = (state.texts, &state.workspace);
    let account_line = |account: &Account| Found {
        command: Command::OpenAccount { account: account.id.clone() }, icon: account_icon(account, 26), title: account.name.clone(),
        detail: if account.is_browser() { String::new() } else { state.site_name(account) },
    };
    if query.trim().is_empty() {
        return ws.accounts.iter().map(account_line).collect();
    }
    let mut found: Vec<Found> = Vec::new();
    if address::normalize(query).is_some() {
        found.push(web(state, query, fill(t.open_address, "q", query.trim())));
    }
    found.extend(ws.groups.iter().filter(|g| catalog::rank(query, &g.name, "").is_some()).map(|group| Found {
        command: Command::OpenGroup { group: group.id.clone() }, icon: group_icon(&members(state, group), 26), title: group.name.clone(), detail: t.groups.to_owned(),
    }));
    let mut accounts: Vec<_> = ws.accounts.iter().filter_map(|a| catalog::rank(query, &a.name, &a.url).map(|r| (r, a)).or_else(|| {
        catalog::rank(query, &state.site_name(a), &a.url).map(|r| (r, a))
    })).collect();
    accounts.sort_by_key(|(rank, _)| *rank);
    found.extend(accounts.into_iter().take(6).map(|(_, a)| account_line(a)));
    for page in state.library.find(query, 8) {
        if let Some(account) = ws.account(&page.account_id) {
            found.push(Found {
                command: Command::Visit { account: account.id.clone(), url: page.url.clone() }, icon: account_icon(account, 26),
                title: if page.title.is_empty() { address::host(&page.url) } else { page.title.clone() }, detail: address::host(&page.url),
            });
        }
    }
    if address::normalize(query).is_none() {
        found.push(web(state, query, fill(t.search_for, "q", query.trim())));
    }
    found.extend(catalog::search(query, None).into_iter().take(4).map(|site| Found {
        command: Command::Pick { picked: Some(Picked { site: Some(site.id.clone()), url: site.url.clone() }) },
        icon: icons::site_icon(Some(&site.id), &site.name, None, 26), title: site.name.clone(), detail: t.add_account.to_owned(),
    }));
    found
}

fn web(state: &State, query: &str, title: String) -> Found {
    let url = address::resolve(query, state.settings.engine).map(String::from).unwrap_or_default();
    let detail = if address::normalize(query).is_some() { state.texts.browser } else { state.settings.engine.name() };
    Found { command: Command::Visit { account: BROWSER.into(), url }, icon: html! { span.round { (icon("search")) } }, title, detail: detail.to_owned() }
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(|| path.to_owned(), |n| n.to_string_lossy().into_owned())
}

/// Text from the assistant as HTML. It is never trusted: its own HTML, images and odd links are dropped.
fn markdown(text: &str) -> Markup {
    use pulldown_cmark::{CowStr, Event, Options, Parser, Tag, TagEnd, html::push_html};
    let mut address = None;
    let events = Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH).filter_map(|event| match event {
        Event::Html(html) | Event::InlineHtml(html) => Some(Event::Text(html)),
        // Links are shown with their address, for the user to open on purpose.
        Event::Start(Tag::Link { dest_url, .. }) => {
            address = Some(dest_url);
            None
        }
        Event::End(TagEnd::Link) => address.take().map(|url| Event::Text(CowStr::from(format!(" ({url})")))),
        Event::Start(Tag::Image { .. }) | Event::End(TagEnd::Image) => None,
        other => Some(other),
    });
    let mut out = String::new();
    push_html(&mut out, events);
    PreEscaped(out)
}


#[cfg(test)]
mod tests {
    use super::markdown;

    #[test]
    fn answers_cannot_put_code_in_the_interface() {
        let html = markdown("Hi **you** <img src=x onerror=alert(1)>\n\n<script>alert(1)</script>\n\n![x](https://a.b/c.png) [here](javascript:alert(1))").into_string();
        assert!(html.contains("<strong>you</strong>") && html.contains("here (javascript:alert(1))"));
        assert!(!html.contains("<img") && !html.contains("<script") && !html.contains("<a "), "{html}");
    }
}
