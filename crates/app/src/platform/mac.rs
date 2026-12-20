//! WebKit, the engine of macOS.

use super::SavedCookie;
use block2::RcBlock;
use objc2::{AnyThread, MainThreadMarker, rc::Retained};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
use objc2_foundation::{NSDictionary, NSError, NSString, NSURL};
use objc2_web_kit::{WKContentRuleList, WKContentRuleListStore, WKUserContentController, WKWebView};
use std::{cell::RefCell, path::{Path, PathBuf}, sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}}};
use tauri::{AppHandle, Webview, WebviewWindow, Window};

/// Told in main.rs.
pub fn on_crash(_: &Webview, _: impl Fn(bool, String) + Send + 'static) {}

/// WebKit closes the window by itself.
pub fn on_closed(_: &WebviewWindow, _: impl Fn() + Send + 'static) {}

pub fn cookies(webview: &Webview) -> Option<Vec<SavedCookie>> {
    super::webkit_cookies(webview)
}

/// There is no such setting, so the menu does not offer it.
pub fn set_muted(_: &Webview, _: bool) {}

pub fn equip(_: &Webview, _: Vec<(String, PathBuf, bool)>, _: Vec<String>) {}
/// Whether the window is the one in use.
pub fn in_front(window: &Window) -> bool {
    window.is_focused().unwrap_or(false)
}

pub fn remember_passwords(_: &Webview, _: bool) {}
pub fn forget_passwords(_: &Webview) {}

/// WebKit only takes pictures of what is on screen here.
pub const WHOLE_PAGE: bool = false;

/// Takes a picture of what is on screen, as a PNG file.
pub fn capture(webview: &Webview, _whole: bool, then: impl FnOnce(Option<Vec<u8>>) + Send + 'static) {
    let then = Mutex::new(Some(then));
    let _ = webview.with_webview(move |view| {
        let done = RcBlock::new(move |image: *mut NSImage, _error: *mut NSError| {
            let picture = unsafe { image.as_ref() }.and_then(|image| {
                let bitmap = NSBitmapImageRep::initWithData(NSBitmapImageRep::alloc(), &*image.TIFFRepresentation()?)?;
                let file = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
                Some(file.to_vec())
            });
            if let Some(then) = then.lock().ok().and_then(|mut t| t.take()) {
                then(picture);
            }
        });
        unsafe { (*view.inner().cast::<WKWebView>()).takeSnapshotWithConfiguration_completionHandler(None, &done) };
    });
}

thread_local! {
    /// Only for the main thread, as everything of WebKit.
    static FILTERS: RefCell<Vec<Retained<WKContentRuleList>>> = const { RefCell::new(Vec::new()) };
}

/// Makes the engine ready to refuse what the lists name. Each one has a name and, unless it was compiled
/// before, its rules. Says at the end whether there are any.
pub fn learn_filters(app: &AppHandle, folder: &Path, lists: Vec<(String, Option<String>)>, then: impl Fn(bool) + Send + Sync + 'static) {
    let folder = folder.to_owned();
    let _ = app.run_on_main_thread(move || {
        let Some(main) = MainThreadMarker::new() else { return };
        FILTERS.with_borrow_mut(Vec::clear);
        let (left, then) = (Arc::new(AtomicUsize::new(lists.len())), Arc::new(then));
        let _ = std::fs::create_dir_all(&folder);
        let url = NSURL::fileURLWithPath(&NSString::from_str(&folder.to_string_lossy()));
        let Some(store) = (unsafe { WKContentRuleListStore::storeWithURL(Some(&url), main) }) else { return };
        for (name, rules) in lists {
            let (left, then, known) = (left.clone(), then.clone(), rules.is_none());
            let done = RcBlock::new(move |list: *mut WKContentRuleList, error: *mut NSError| {
                if let Some(list) = unsafe { Retained::retain(list) } {
                    FILTERS.with_borrow_mut(|all| all.push(list));
                } else if let Some(error) = unsafe { error.as_ref() } {
                    note!("filters {}: {}", if known { "not there yet" } else { "refused" }, error.localizedDescription());
                }
                if left.fetch_sub(1, Ordering::SeqCst) == 1 {
                    then(FILTERS.with_borrow(|all| !all.is_empty()));
                }
            });
            let name = NSString::from_str(&name);
            unsafe {
                match rules {
                    Some(rules) => store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(Some(&name), Some(&NSString::from_str(&rules)), Some(&done)),
                    None => store.lookUpContentRuleListForIdentifier_completionHandler(Some(&name), Some(&done)),
                }
            }
        }
    });
}

/// Turns the refusing on or off for one web view.
pub fn set_blocking(webview: &Webview, on: bool) {
    let _ = webview.with_webview(move |view| {
        let controller = unsafe { &*view.controller().cast::<WKUserContentController>() };
        unsafe { controller.removeAllContentRuleLists() };
        if on {
            FILTERS.with_borrow(|all| all.iter().for_each(|list| unsafe { controller.addContentRuleList(list) }));
        }
    });
}
