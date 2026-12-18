//! The few things each system does its own way.

use crate::sessions::SavedCookie;
use tauri::{Webview, webview::{Cookie, cookie::{SameSite, time::OffsetDateTime}}};

pub use system::*;

/// Puts cookies back as they were.
pub fn set_cookies(webview: &Webview, cookies: &[SavedCookie]) {
    for c in cookies {
        // The cookie type drops one leading dot, and the dot is what opens a cookie to the subdomains.
        let domain = if c.domain.starts_with('.') { format!(".{}", c.domain) } else { c.domain.clone() };
        let mut cookie = Cookie::build((c.name.clone(), c.value.clone())).domain(domain).path(c.path.clone()).secure(c.secure).http_only(c.http_only);
        cookie = match c.same_site.as_deref() {
            Some("strict") => cookie.same_site(SameSite::Strict),
            Some("lax") => cookie.same_site(SameSite::Lax),
            Some("none") => cookie.same_site(SameSite::None),
            _ => cookie,
        };
        if let Some(end) = c.expires.and_then(|e| OffsetDateTime::from_unix_timestamp(e).ok()) {
            cookie = cookie.expires(end);
        }
        if let Err(error) = webview.set_cookie(cookie.build()) {
            note!("cookie {} not set: {error}", c.name);
        }
    }
}

#[cfg(not(windows))]
mod system {
    use super::*;

    pub fn cookies(webview: &Webview) -> Option<Vec<SavedCookie>> {
        let cookies = webview.cookies().ok()?;
        Some(cookies.iter().map(|c| {
            let domain = c.domain().unwrap_or_default();
            // WebKit does not say whether a cookie is for one host. A bare "example.com" rarely is;
            // a longer name, and the __Host- prefix, usually mean it.
            let one_host = c.name().starts_with("__Host-") || domain.matches('.').count() != 1;
            SavedCookie {
                name: c.name().into(), value: c.value().into(),
                domain: if one_host { domain.into() } else { format!(".{domain}") },
                path: c.path().unwrap_or("/").into(), secure: c.secure().unwrap_or(false), http_only: c.http_only().unwrap_or(false),
                same_site: c.same_site().map(|s| s.to_string().to_lowercase()),
                expires: c.expires_datetime().map(|t| t.unix_timestamp()),
            }
        }).collect())
    }

    pub fn set_muted(webview: &Webview, muted: bool) {
        #[cfg(target_os = "linux")]
        let _ = webview.with_webview(move |view| webkit2gtk::WebViewExt::set_is_muted(&view.inner(), muted));
        // macOS has no such setting, so the menu does not offer it there.
        #[cfg(not(target_os = "linux"))]
        let _ = (webview, muted);
    }
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::{sync::mpsc, time::Duration};
    use webview2_com::{GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*, take_pwstr};
    use windows_core::{BOOL, Interface, PCWSTR, PWSTR};

    /// Asked directly, because only the engine knows if a cookie is for one host or its subdomains too.
    pub fn cookies(webview: &Webview) -> Option<Vec<SavedCookie>> {
        let (sender, receiver) = mpsc::channel();
        webview.with_webview(move |view| {
            let list = move || -> windows_core::Result<()> {
                unsafe {
                    let manager = view.controller().CoreWebView2()?.cast::<ICoreWebView2_2>()?.CookieManager()?;
                    manager.GetCookies(PCWSTR::null(), &GetCookiesCompletedHandler::create(Box::new(move |result, cookies| {
                        result?;
                        let _ = sender.send(cookies.map(|c| read_all(&c)).transpose()?.unwrap_or_default());
                        Ok(())
                    })))
                }
            };
            if let Err(error) = list() {
                note!("cookies not listed: {error}");
            }
        }).ok()?;
        receiver.recv_timeout(Duration::from_secs(3)).ok()
    }

    unsafe fn read_all(list: &ICoreWebView2CookieList) -> windows_core::Result<Vec<SavedCookie>> {
        unsafe {
            let mut count = 0;
            list.Count(&mut count)?;
            let mut cookies = Vec::new();
            for index in 0..count {
                let cookie = list.GetValueAtIndex(index)?;
                let (mut session, mut secure, mut http_only) = (BOOL(0), BOOL(0), BOOL(0));
                cookie.IsSession(&mut session)?;
                let mut expires = 0.0;
                cookie.Expires(&mut expires)?;
                cookie.IsSecure(&mut secure)?;
                cookie.IsHttpOnly(&mut http_only)?;
                let mut same_site = COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX;
                cookie.SameSite(&mut same_site)?;
                let (mut name, mut value, mut domain, mut path) = (PWSTR::null(), PWSTR::null(), PWSTR::null(), PWSTR::null());
                cookie.Name(&mut name)?;
                cookie.Value(&mut value)?;
                cookie.Domain(&mut domain)?;
                cookie.Path(&mut path)?;
                cookies.push(SavedCookie {
                    name: take_pwstr(name), value: take_pwstr(value), domain: take_pwstr(domain), path: take_pwstr(path),
                    secure: secure.as_bool(), http_only: http_only.as_bool(),
                    same_site: Some(match same_site {
                        COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT => "strict",
                        COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE => "none",
                        _ => "lax",
                    }.into()),
                    expires: (!session.as_bool()).then_some(expires as i64),
                });
            }
            Ok(cookies)
        }
    }

    pub fn set_muted(webview: &Webview, muted: bool) {
        let _ = webview.with_webview(move |view| unsafe {
            if let Ok(view) = view.controller().CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_8>()) {
                let _ = view.SetIsMuted(muted);
            }
        });
    }
}
