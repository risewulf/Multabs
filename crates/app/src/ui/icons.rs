use maud::{Markup, PreEscaped, html};
use crate::{pictures, state::State};
use multabs_core::{catalog, workspace::Account};

const LINES: &[(&str, &str)] = &[
    ("plus", "M8 3v10M3 8h10"),
    ("close", "m4.5 4.5 7 7m0-7-7 7"),
    ("back", "M10 3 5 8l5 5"),
    ("forward", "m6 3 5 5-5 5"),
    ("reload", "M13 8a5 5 0 1 1-1.6-3.7M13 2.5v3h-3"),
    ("search", "M7 12A5 5 0 1 0 7 2a5 5 0 0 0 0 10Zm3.7-1.3L14 14"),
    ("sidebar", "M4 2.8h8a2 2 0 0 1 2 2v6.4a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V4.8a2 2 0 0 1 2-2ZM6.3 2.8v10.4"),
    ("assistant", "M4 2.8h8a2 2 0 0 1 2 2v4.6a2 2 0 0 1-2 2H8.6L5.4 13.800v-2.400H4a2 2 0 0 1-2-2V4.800a2 2 0 0 1 2-2ZM5.3 6h5.400M5.3 8.300h3.2"),
    ("settings", "M2 5h6m4 0h2M2 11h2m4 0h6M10 7a2 2 0 1 0 0-4 2 2 0 0 0 0 4Zm-4 6a2 2 0 1 0 0-4 2 2 0 0 0 0 4Z"),
    ("bell", "M8 2a3.7 3.7 0 0 0-3.7 3.700c0 3.5-1.5 4.8-1.5 4.800h10.400s-1.5-1.3-1.5-4.800A3.7 3.7 0 0 0 8 2ZM6.7 13a1.5 1.5 0 0 0 2.6 0"),
    ("bell-off", "M5 3.600a3.7 3.7 0 0 1 6.7 2.100c0 1.3.2 2.3.5 3M10.5 10.500H2.800s1.5-1.3 1.5-4.800M6.7 13a1.5 1.5 0 0 0 2.6 0M2.5 2.500l11 11"),
    ("star", "m8 2.2 1.8 3.6 4 .6-2.9 2.8.7 4L8 11.300l-3.6 1.9.7-4L2.2 6.400l4-.6Z"),
    ("books", "M3 2.800h2.500v10.400H3ZM5.5 2.800H8v10.400H5.500ZM9.6 3.600l2.3-.7 2 9.8-2.3.6Z"),
    ("update", "M8 2.5v7.5M4.8 7 8 10.2 11.2 7M3 13.3h10"),
    ("mini", "M4 3h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM8.5 8.5h3v2.200h-3Z"),
    ("shield", "M8 2 3.2 3.800v3.700c0 3 2 5.2 4.8 6.5 2.8-1.3 4.8-3.5 4.8-6.500V3.800ZM6 8l1.5 1.500L10.2 6.5"),
    ("shield-off", "M8 2 3.2 3.800v3.700c0 3 2 5.2 4.8 6.5 2.8-1.3 4.8-3.5 4.8-6.500V3.800ZM2.5 13.500l11-11"),
    ("more", "M3.5 8h0M8 8h0M12.5 8h0"),
    ("lock", "M4.500 7h7a1.500 1.500 0 0 1 1.500 1.500v3.500a1.500 1.500 0 0 1-1.500 1.500h-7A1.500 1.500 0 0 1 3 12V8.500A1.500 1.500 0 0 1 4.500 7ZM5.300 7V5a2.700 2.700 0 0 1 5.400 0v2"),
    ("translate", "M2 4h7M5.500 2.500V4M8 4c-.6 2.600-2.600 4.700-5.300 5.800M3.800 6.200c.9 1.500 2.200 2.700 3.700 3.400M8 13.500l3-7 3 7M9 11.300h4"),
    ("puzzle", "M6.300 3.600a1.600 1.600 0 1 1 3.200 0v.700h2.700v2.700h-.700a1.600 1.600 0 1 0 0 3.200h.700v3H3.500V4.300h2.800Z"),
    ("pin", "M5.500 2.500h5M6.300 2.500v4L4.500 9h7L9.700 6.500v-4M8 9v4.500"),
    ("minus", "M3.500 8h9"),
    ("camera", "M3.500 5h1.700l1-1.500h3.600l1 1.500h1.700A1.500 1.500 0 0 1 14 6.500v5a1.500 1.500 0 0 1-1.500 1.500h-9A1.500 1.500 0 0 1 2 11.500v-5A1.500 1.500 0 0 1 3.500 5ZM8 11a2.200 2.200 0 1 0 0-4.400A2.200 2.200 0 0 0 8 11Z"),
    ("reply", "M6.500 3.500 2.500 7.300l4 3.800M2.800 7.300H9a4.500 4.500 0 0 1 4.500 4.500v.700"),
    ("check", "m3.500 8.500 3 3 6-7"),
    ("up", "m4 10 4-4 4 4"),
    ("down", "m4 6 4 4 4-4"),
    ("clock", "M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12ZM8 4.800V8l2.200 1.400"),
    ("trash", "M3 4.500h10M6.500 4.500V3h3v1.500M4.300 4.500l.6 8.500h6.200l.6-8.500M6.800 7v3.700M9.200 7v3.700"),
    ("copy", "M6 5.500h6a1 1 0 0 1 1 1V13a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1V6.500a1 1 0 0 1 1-1ZM3 10.500V3a1 1 0 0 1 1-1h6"),
    ("insert", "M8 2.500V9M5.300 6.500 8 9.200l2.700-2.700M3 9.500V12a1.500 1.500 0 0 0 1.500 1.500h7A1.500 1.500 0 0 0 13 12V9.500"),
    ("spark", "M8 2.200 9.400 6.600 13.800 8 9.400 9.400 8 13.800 6.600 9.400 2.200 8l4.400-1.400Z"),
    ("muted", "M2.5 6v4H5l3.5 3V3L5 6H2.500Zm8.5.5 3 3m0-3-3 3"),
    ("send", "M8 13V3M3.5 7.5 8 3l4.5 4.5"),
    ("stop", "M4.5 4.500h7v7h-7Z"),
    ("folder", "M2 4.500a1.5 1.5 0 0 1 1.5-1.500h2.700l1.5 1.800h4.800A1.5 1.5 0 0 1 14 6.300v5.200a1.5 1.5 0 0 1-1.5 1.500h-9A1.5 1.5 0 0 1 2 11.500Z"),
    ("globe", "M8 14A6 6 0 1 0 8 2a6 6 0 0 0 0 12Zm0 0c1.6-1.5 2.4-3.5 2.4-6S9.6 3.5 8 2C6.4 3.5 5.6 5.5 5.6 8s.8 4.5 2.4 6ZM2.2 8h11.6"),
    ("panes1", "M4 3h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z"),
    ("panes2", "M4 3h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM8 3v10"),
    ("panes3", "M4 3h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM6 3v10M10 3v10"),
    ("panes4", "M4 3h8a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2ZM8 3v10M2 8h12"),
];

pub fn icon(name: &str) -> Markup {
    let path = LINES.iter().find(|(n, _)| *n == name).map_or("", |(_, p)| p);
    html! {
        svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width=(if name == "more" { "2" } else { "1.5" })
            stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { path d=(path) {} }
    }
}

/// The logo, as in build/icon.svg.
pub fn logo() -> Markup {
    PreEscaped(include_str!("../../web/logo.svg").replace("<svg ", "<svg width=\"60\" height=\"60\" aria-hidden=\"true\" "))
}

pub fn brightness(color: &str) -> f64 {
    let channel = |i: usize| {
        let c = color.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).map_or(0.0, |v| f64::from(v) / 255.0);
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5)
}

pub fn site_icon(site: Option<&str>, name: &str, picture: Option<&str>, size: u32) -> Markup {
    let frame = format!("width:{size}px;height:{size}px;border-radius:{}px;font-size:{}px;", f64::from(size) * 0.27, f64::from(size) * 0.48);
    let known = site.and_then(catalog::site);
    if let (None, Some(picture)) = (known, picture) {
        let inner = size * 68 / 100;
        return html! { span.site-icon.plain style=(frame) { img src=(picture) alt="" width=(inner) height=(inner); } };
    }
    // Near-black brands would vanish on the dark theme, so they sit on a neutral tile instead.
    let tone = known.map(|s| (s.color.as_str(), brightness(&s.color))).filter(|(_, b)| *b > 0.025);
    let style = tone.map_or(String::new(), |(color, b)| format!("background:{color};color:{};", if b > 0.5 { "#15171B" } else { "#FFFFFF" }));
    let inner = size * 58 / 100;
    html! {
        span.site-icon style=(frame + &style) {
            @if let Some(path) = known.and_then(|s| s.path.as_ref()) {
                svg viewBox="0 0 24 24" width=(inner) height=(inner) fill="currentColor" aria-hidden="true" { path d=(path) {} }
            } @else {
                (name.chars().next().unwrap_or('?').to_uppercase())
            }
        }
    }
}

/// A page of the browser: the icon of its site, once it is known.
pub fn page_icon(state: &State, url: &str, size: u32) -> Markup {
    let host = multabs_core::address::host(url);
    if !state.icons.contains(&host) {
        return if url.is_empty() { bare(html! { (icon("globe")) }, size) } else { site_icon(None, &host, None, size) };
    }
    let inner = size * 64 / 100;
    let frame = format!("width:{size}px;height:{size}px;border-radius:{}px", f64::from(size) * 0.27);
    html! { span.site-icon.plain style=(frame) { img src=(pictures::icon_address(&host)) alt="" width=(inner) height=(inner); } }
}

fn bare(inside: Markup, size: u32) -> Markup {
    let frame = format!("width:{size}px;height:{size}px;border-radius:{}px;", f64::from(size) * 0.27);
    html! { span.account-icon.bare { span.site-icon style=(frame) { (inside) } } }
}

/// The accounts of a group in one tile, placed as they will open.
pub fn group_icon(accounts: &[&Account], size: u32) -> Markup {
    let inner = size * 42 / 100;
    html! {
        span.group-icon style={ "width:" (size) "px;height:" (size) "px;border-radius:" (f64::from(size) * 0.27) "px" } {
            @for account in accounts.iter().take(4) {
                @if account.is_browser() { span.site-icon style={ "width:" (inner) "px;height:" (inner) "px;border-radius:4px" } { (icon("globe")) } }
                @else { (site_icon(account.site_id.as_deref(), &multabs_core::address::host(&account.url), account.icon.as_deref(), inner)) }
            }
        }
    }
}

/// The site's logo and the account's colour: how two accounts of one site are told apart.
pub fn account_icon(account: &Account, size: u32) -> Markup {
    let dot = (f64::from(size) * 0.42).round();
    if account.is_browser() {
        return bare(icon("globe"), size);
    }
    html! {
        span.account-icon style={ "--who:" (account.color) ";--dot:" (dot) "px" } {
            (site_icon(account.site_id.as_deref(), &multabs_core::address::host(&account.url), account.icon.as_deref(), size))
        }
    }
}
