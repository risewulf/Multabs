//! The few things each system does its own way.

use crate::sessions::SavedCookie;
use std::path::PathBuf;
use tauri::{Webview, WebviewWindow, webview::{Cookie, cookie::{SameSite, time::OffsetDateTime}}};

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

    /// Tells when the process behind a page dies, which leaves the page empty. macOS says it in main.rs.
    pub fn on_crash(webview: &Webview, tell: impl Fn(bool, String) + Send + 'static) {
        #[cfg(target_os = "linux")]
        let _ = webview.with_webview(move |view| {
            webkit2gtk::WebViewExt::connect_web_process_terminated(&view.inner(), move |_, reason| tell(false, format!("{reason:?}")));
        });
        #[cfg(not(target_os = "linux"))]
        let _ = (webview, tell);
    }

    /// Tells when a page closes itself, as sign-in windows do.
    pub fn on_closed(window: &WebviewWindow, tell: impl Fn() + Send + 'static) {
        #[cfg(target_os = "linux")]
        let _ = window.with_webview(move |view| {
            webkit2gtk::glib::object::ObjectExt::connect_local(&view.inner(), "destroy", false, move |_| {
                tell();
                None
            });
        });
        #[cfg(not(target_os = "linux"))]
        let _ = (window, tell);
    }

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

    pub fn equip(_: &Webview, _: Vec<(String, PathBuf, bool)>, _: Vec<String>) {}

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
    use webview2_com::{
        BrowserExtensionRemoveCompletedHandler, GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler,
        ProfileAddBrowserExtensionCompletedHandler, ProfileGetBrowserExtensionsCompletedHandler, WindowCloseRequestedEventHandler, take_pwstr,
    };
    use windows_core::{BOOL, HSTRING, Interface, PCWSTR, PWSTR};

    /// Tells when a process behind a web view dies, which leaves it empty: the one of its page, or the
    /// engine itself (true), which takes every page with it. The others come back on their own.
    pub fn on_crash(webview: &Webview, tell: impl Fn(bool, String) + Send + 'static) {
        let _ = webview.with_webview(move |view| {
            let handler = ProcessFailedEventHandler::create(Box::new(move |_, failure| {
                let Some(failure) = failure else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                unsafe { failure.ProcessFailedKind(&mut kind)? };
                if matches!(kind, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED | COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED) {
                    tell(kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED, unsafe { reason(&failure) });
                }
                Ok(())
            }));
            let mut token = 0;
            if let Err(error) = unsafe { view.controller().CoreWebView2().and_then(|v| v.add_ProcessFailed(&handler, &mut token)) } {
                note!("crashes will not be seen: {error}");
            }
        });
    }

    unsafe fn reason(failure: &ICoreWebView2ProcessFailedEventArgs) -> String {
        let (mut reason, mut code, mut module) = (COREWEBVIEW2_PROCESS_FAILED_REASON::default(), 0, PWSTR::null());
        unsafe {
            if let Ok(more) = failure.cast::<ICoreWebView2ProcessFailedEventArgs2>() {
                let _ = more.Reason(&mut reason);
                let _ = more.ExitCode(&mut code);
            }
            if let Ok(more) = failure.cast::<ICoreWebView2ProcessFailedEventArgs3>() {
                let _ = more.FailureSourceModulePath(&mut module);
            }
        }
        format!("reason {}, exit code {code:#x}, module {:?}", reason.0, take_pwstr(module))
    }

    /// Tells when a page closes itself, as sign-in windows do.
    pub fn on_closed(window: &WebviewWindow, tell: impl Fn() + Send + 'static) {
        let _ = window.with_webview(move |view| {
            let handler = WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                tell();
                Ok(())
            }));
            let mut token = 0;
            let _ = unsafe { view.controller().CoreWebView2().and_then(|v| v.add_WindowCloseRequested(&handler, &mut token)) };
        });
    }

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

    /// Gives the account of a web view its extensions (name, folder, and whether to load it again), and takes others away.
    pub fn equip(webview: &Webview, add: Vec<(String, PathBuf, bool)>, remove: Vec<String>) {
        if add.is_empty() && remove.is_empty() {
            return;
        }
        let _ = webview.with_webview(move |view| {
            let start = || -> windows_core::Result<()> {
                unsafe {
                    let profile = view.controller().CoreWebView2()?.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile7>()?;
                    let owner = profile.clone();
                    profile.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |result, list| {
                        result?;
                        let mut there = Vec::new();
                        if let Some(list) = list {
                            let mut count = 0;
                            list.Count(&mut count)?;
                            for index in 0..count {
                                let extension = list.GetValueAtIndex(index)?;
                                let mut id = PWSTR::null();
                                extension.Id(&mut id)?;
                                let id = take_pwstr(id);
                                if remove.contains(&id) {
                                    extension.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| Ok(()))))?;
                                }
                                there.push(id);
                            }
                        }
                        for (id, folder, again) in &add {
                            if *again || !there.contains(id) {
                                let name = id.clone();
                                let done = ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |result, _| {
                                    note!("extension {name} added: {result:?}");
                                    Ok(())
                                }));
                                owner.AddBrowserExtension(&HSTRING::from(folder.as_path()), &done)?;
                            }
                        }
                        Ok(())
                    })))
                }
            };
            if let Err(error) = start() {
                note!("no extensions here: {error}");
            }
        });
    }

    pub fn set_muted(webview: &Webview, muted: bool) {
        let _ = webview.with_webview(move |view| unsafe {
            if let Ok(view) = view.controller().CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_8>()) {
                let _ = view.SetIsMuted(muted);
            }
        });
    }
}
