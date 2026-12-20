//! WebKitGTK, the engine of Linux.

use super::SavedCookie;
use std::{cell::RefCell, ffi::CString, path::{Path, PathBuf}, ptr, sync::{Arc, atomic::{AtomicUsize, Ordering}}};
use tauri::{AppHandle, Webview, WebviewWindow, Window};
use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt, ffi, gio, glib, glib::translate::ToGlibPtr};

/// Tells when the process behind a page dies, which leaves the page empty.
pub fn on_crash(webview: &Webview, tell: impl Fn(bool, String) + Send + 'static) {
    let _ = webview.with_webview(move |view| {
        view.inner().connect_web_process_terminated(move |_, reason| tell(false, format!("{reason:?}")));
    });
}

/// Tells when a page closes itself, as sign-in windows do.
pub fn on_closed(window: &WebviewWindow, tell: impl Fn() + Send + 'static) {
    let _ = window.with_webview(move |view| {
        glib::object::ObjectExt::connect_local(&view.inner(), "destroy", false, move |_| {
            tell();
            None
        });
    });
}

pub fn cookies(webview: &Webview) -> Option<Vec<SavedCookie>> {
    super::webkit_cookies(webview)
}

pub fn set_muted(webview: &Webview, muted: bool) {
    let _ = webview.with_webview(move |view| view.inner().set_is_muted(muted));
}

pub fn equip(_: &Webview, _: Vec<(String, PathBuf, bool)>, _: Vec<String>) {}
/// Whether the window is the one in use.
pub fn in_front(window: &Window) -> bool {
    window.is_focused().unwrap_or(false)
}

pub fn remember_passwords(_: &Webview, _: bool) {}
pub fn forget_passwords(_: &Webview) {}

pub const WHOLE_PAGE: bool = true;

/// Takes a picture of a page, as a PNG file: what is on screen, or all of it.
pub fn capture(webview: &Webview, whole: bool, then: impl FnOnce(Option<Vec<u8>>) + Send + 'static) {
    let region = if whole { SnapshotRegion::FullDocument } else { SnapshotRegion::Visible };
    let _ = webview.with_webview(move |view| {
        view.inner().snapshot(region, SnapshotOptions::empty(), None::<&gio::Cancellable>, move |surface| {
            let picture = surface.ok().and_then(|s| cairo::ImageSurface::try_from(s).ok()).and_then(|mut s| {
                let (width, height, stride) = (s.width() as usize, s.height() as usize, s.stride() as usize);
                let data = s.data().ok()?.to_vec();
                Some((width, height, stride, data))
            });
            // Writing the file takes a moment, and this is the thread that draws.
            std::thread::spawn(move || then(picture.and_then(|(width, height, stride, data)| png(width, height, stride, &data))));
        });
    });
}

/// Cairo keeps blue first, and colours already multiplied by their opacity. Pages are opaque.
fn png(width: usize, height: usize, stride: usize, data: &[u8]) -> Option<Vec<u8>> {
    let mut colours = Vec::with_capacity(width * height * 3);
    for row in data.chunks(stride).take(height) {
        for pixel in row.as_chunks::<4>().0.iter().take(width) {
            colours.extend([pixel[2], pixel[1], pixel[0]]);
        }
    }
    super::encode(width as u32, height as u32, png::ColorType::Rgb, &colours)
}

thread_local! {
    /// Only for the thread that draws, as everything of GTK. They live as long as the app.
    static FILTERS: RefCell<Vec<*mut ffi::WebKitUserContentFilter>> = const { RefCell::new(Vec::new()) };
}

struct Job {
    left: Arc<AtomicUsize>,
    then: Arc<dyn Fn(bool) + Send + Sync>,
}

unsafe extern "C" fn compiled(store: *mut glib::gobject_ffi::GObject, result: *mut gio::ffi::GAsyncResult, data: glib::ffi::gpointer, load: bool) {
    unsafe {
        let job = Box::from_raw(data.cast::<Job>());
        let mut error = ptr::null_mut();
        let store = store.cast();
        let filter = if load { ffi::webkit_user_content_filter_store_load_finish(store, result, &mut error) } else { ffi::webkit_user_content_filter_store_save_finish(store, result, &mut error) };
        if !error.is_null() {
            let error: glib::Error = glib::translate::from_glib_full(error);
            note!("filters {}: {error}", if load { "not there yet" } else { "refused" });
        }
        if !filter.is_null() {
            FILTERS.with_borrow_mut(|all| all.push(filter));
        }
        if job.left.fetch_sub(1, Ordering::SeqCst) == 1 {
            (job.then)(FILTERS.with_borrow(|all| !all.is_empty()));
        }
    }
}

unsafe extern "C" fn loaded(store: *mut glib::gobject_ffi::GObject, result: *mut gio::ffi::GAsyncResult, data: glib::ffi::gpointer) {
    unsafe { compiled(store, result, data, true) }
}

unsafe extern "C" fn saved(store: *mut glib::gobject_ffi::GObject, result: *mut gio::ffi::GAsyncResult, data: glib::ffi::gpointer) {
    unsafe { compiled(store, result, data, false) }
}

/// Makes the engine ready to refuse what the lists name. Each one has a name and, unless it was compiled
/// before, its rules. Says at the end whether there are any.
pub fn learn_filters(app: &AppHandle, folder: &Path, lists: Vec<(String, Option<String>)>, then: impl Fn(bool) + Send + Sync + 'static) {
    let folder = folder.to_owned();
    let _ = app.run_on_main_thread(move || {
        FILTERS.with_borrow_mut(Vec::clear);
        let Ok(path) = CString::new(folder.to_string_lossy().as_bytes()) else { return };
        let (left, then) = (Arc::new(AtomicUsize::new(lists.len())), Arc::new(then));
        // The store belongs to the calls that use it, which each keep it until they end.
        let store = unsafe { ffi::webkit_user_content_filter_store_new(path.as_ptr()) };
        for (name, rules) in lists {
            let Ok(name) = CString::new(name) else { continue };
            let job = Box::into_raw(Box::new(Job { left: left.clone(), then: then.clone() })).cast();
            unsafe {
                match rules {
                    Some(rules) => {
                        let bytes = glib::Bytes::from_owned(rules.into_bytes());
                        ffi::webkit_user_content_filter_store_save(store, name.as_ptr(), bytes.to_glib_none().0, ptr::null_mut(), Some(saved), job);
                    }
                    None => ffi::webkit_user_content_filter_store_load(store, name.as_ptr(), ptr::null_mut(), Some(loaded), job),
                }
            }
        }
        unsafe { glib::gobject_ffi::g_object_unref(store.cast()) };
    });
}

/// Turns the refusing on or off for one web view.
pub fn set_blocking(webview: &Webview, on: bool) {
    let _ = webview.with_webview(move |view| {
        let Some(manager) = view.inner().user_content_manager() else { return };
        webkit2gtk::UserContentManagerExt::remove_all_filters(&manager);
        if on {
            FILTERS.with_borrow(|all| all.iter().for_each(|filter| unsafe { ffi::webkit_user_content_manager_add_filter(manager.to_glib_none().0, *filter) }));
        }
    });
}
