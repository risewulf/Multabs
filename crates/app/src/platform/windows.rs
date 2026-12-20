//! WebView2, the engine of Windows.

use super::SavedCookie;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{path::PathBuf, sync::mpsc, time::Duration};
use tauri::{Webview, WebviewWindow, Window};
use webview2_com::{
    BrowserExtensionRemoveCompletedHandler, CallDevToolsProtocolMethodCompletedHandler, ClearBrowsingDataCompletedHandler, GetCookiesCompletedHandler, Microsoft::Web::WebView2::Win32::*, ProcessFailedEventHandler,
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

/// Offers to remember the passwords typed in a web view, and fills in those it knows.
pub fn remember_passwords(webview: &Webview, on: bool) {
    let _ = webview.with_webview(move |view| {
        let done = unsafe { view.controller().CoreWebView2().and_then(|v| v.Settings()).and_then(|s| s.cast::<ICoreWebView2Settings4>()).and_then(|s| s.SetIsPasswordAutosaveEnabled(on)) };
        if let Err(error) = done {
            note!("passwords cannot be remembered: {error}");
        }
    });
}

/// Erases the passwords of the account of a web view.
pub fn forget_passwords(webview: &Webview) {
    let _ = webview.with_webview(move |view| {
        let done = || -> windows_core::Result<()> {
            unsafe {
                let profile = view.controller().CoreWebView2()?.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile2>()?;
                profile.ClearBrowsingData(COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE, &ClearBrowsingDataCompletedHandler::create(Box::new(|_| Ok(()))))
            }
        };
        if let Err(error) = done() {
            note!("passwords not erased: {error}");
        }
    });
}

pub const WHOLE_PAGE: bool = true;

/// Takes a picture of a page, as a PNG file: what is on screen, or all of it.
pub fn capture(webview: &Webview, whole: bool, then: impl FnOnce(Option<Vec<u8>>) + Send + 'static) {
    let (sender, receiver) = mpsc::channel::<String>();
    std::thread::spawn(move || {
        let answer = receiver.recv_timeout(Duration::from_secs(20)).ok();
        let picture = answer.and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok()?["data"].as_str().and_then(|data| STANDARD.decode(data).ok()));
        then(picture);
    });
    let _ = webview.with_webview(move |view| {
        let options = HSTRING::from(format!(r#"{{"format":"png","captureBeyondViewport":{whole}{}}}"#, if whole { r#","fromSurface":true"# } else { "" }));
        let asked = unsafe {
            view.controller().CoreWebView2().and_then(|v| {
                v.CallDevToolsProtocolMethod(&HSTRING::from("Page.captureScreenshot"), &options, &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |result, json| {
                    if result.is_ok() {
                        let _ = sender.send(json);
                    }
                    Ok(())
                })))
            })
        };
        if let Err(error) = asked {
            note!("no picture: {error}");
        }
    });
}

/// Whether the window is the one in use. A page in it has the keyboard, so the window itself says it is not.
pub fn in_front(window: &Window) -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetForegroundWindow() -> isize;
    }
    window.hwnd().is_ok_and(|ours| ours.0 as isize == unsafe { GetForegroundWindow() })
}

/// Not used here: every request is asked about, in refuse.rs.
pub fn set_blocking(_: &Webview, _: bool) {}
