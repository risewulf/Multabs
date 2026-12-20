//! The few things each system does its own way.

use crate::sessions::SavedCookie;
use tauri::{Webview, webview::{Cookie, cookie::{SameSite, time::OffsetDateTime}}};

#[cfg_attr(windows, path = "platform/windows.rs")]
#[cfg_attr(target_os = "macos", path = "platform/mac.rs")]
#[cfg_attr(target_os = "linux", path = "platform/linux.rs")]
mod system;
pub use system::*;

/// Puts cookies back as they were.
pub fn set_cookies(webview: &Webview, cookies: &[SavedCookie]) {
    for c in cookies {
        // The cookie type drops one leading dot, and the dot is what opens a cookie to the subdomains.
        let domain = if c.domain.starts_with('.') { format!(".{}", c.domain) } else { c.domain.clone() };
        let mut cookie = Cookie::build((c.name.clone(), c.value.clone())).domain(domain).path(c.path.clone());
        // Only when they are true: macOS takes "not secure" for "secure", and the page could not read its own cookies any more.
        if c.secure {
            cookie = cookie.secure(true);
        }
        if c.http_only {
            cookie = cookie.http_only(true);
        }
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

/// A picture as a PNG file.
#[cfg(target_os = "linux")]
fn encode(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(color);
    encoder.set_compression(png::Compression::Fast);
    encoder.write_header().ok()?.write_image_data(data).ok()?;
    Some(file)
}

/// The cookies as WebKit tells them.
#[cfg(not(windows))]
fn webkit_cookies(webview: &Webview) -> Option<Vec<SavedCookie>> {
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
