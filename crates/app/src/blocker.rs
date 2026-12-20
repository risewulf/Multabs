//! Blocks ads and trackers with the filter lists other blockers use. The lists are downloaded by the
//! app, not shipped with it, and kept for a few days.
//!
//! Windows asks the app about every request. The other systems take the rules once, and refuse by themselves.

use crate::Outbox;
#[cfg(not(windows))]
use crate::{actor::Message, platform};
use adblock::{Engine, lists::{FilterSet, ParseOptions}, request::Request};
use multabs_core::{address, settings::Settings};
#[cfg(not(windows))]
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use std::{collections::HashSet, fs, path::{Path, PathBuf}, sync::{Arc, RwLock}, time::Duration};

const LISTS: [(&str, &str); 3] = [
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    ("easyprivacy.txt", "https://easylist.to/easylist/easyprivacy.txt"),
    ("liste_fr.txt", "https://easylist-downloads.adblockplus.org/liste_fr.txt"),
];
const KEEP: Duration = Duration::from_secs(4 * 24 * 3600);
const LARGEST: usize = 20_000_000;

#[derive(Default)]
struct Inner {
    engine: Option<Engine>,
    on: bool,
    allowed: HashSet<String>,
}

/// Shared with the web views, which ask about every request.
#[derive(Clone, Default)]
pub struct Blocker(Arc<RwLock<Inner>>);

impl Blocker {
    /// Returns true when this turns the blocker on, which then needs its lists.
    pub fn configure(&self, settings: &Settings) -> bool {
        let Ok(mut inner) = self.0.write() else { return false };
        let before = std::mem::replace(&mut inner.on, settings.block_ads);
        inner.allowed = settings.ads_allowed.iter().cloned().collect();
        inner.on && !before
    }

    /// Whether ads are refused on a page.
    pub fn works_on(&self, page: &str) -> bool {
        self.0.read().is_ok_and(|inner| inner.on && !inner.allowed.contains(&address::host(page)))
    }

    /// Whether a page may not load this. `kind` is the filter lists' own word for it: "script", "image"…
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn refuses(&self, url: &str, page: &str, kind: &str) -> bool {
        let Ok(inner) = self.0.read() else { return false };
        let Some(engine) = inner.engine.as_ref().filter(|_| inner.on && !inner.allowed.contains(&address::host(page))) else { return false };
        Request::new(url, page, kind, "get").is_ok_and(|request| engine.check_network_request(&request).should_block())
    }

    /// Styles that hide the empty places ads leave on a page.
    pub fn hidden(&self, page: &str) -> Vec<String> {
        let Ok(inner) = self.0.read() else { return Vec::new() };
        let Some(engine) = inner.engine.as_ref().filter(|_| inner.on && !inner.allowed.contains(&address::host(page))) else { return Vec::new() };
        engine.url_cosmetic_resources(page).hide_selectors.into_iter().collect()
    }

    fn learn(&self, lists: &[String]) {
        let mut filters = FilterSet::new(false);
        for list in lists {
            filters.add_filter_list(list.clone(), ParseOptions::default());
        }
        let engine = Engine::new_with_filter_set(filters);
        if let Ok(mut inner) = self.0.write() {
            inner.engine = Some(engine);
        }
    }

    /// Uses the lists on disk at once, then fetches those that are missing or old. To call only
    /// when the blocker is on: nothing is fetched for someone who turned it off.
    pub fn start(&self, data: &Path, app: &AppHandle, outbox: &Outbox) {
        let (blocker, folder, app, outbox) = (self.clone(), data.join("filters"), app.clone(), outbox.clone());
        tauri::async_runtime::spawn(async move {
            let _ = fs::create_dir_all(&folder);
            let known = read(&folder);
            if !known.is_empty() {
                blocker.learn(&known);
                teach(&app, &folder, known, &outbox);
            }
            if refresh(&folder).await {
                let lists = read(&folder);
                blocker.learn(&lists);
                teach(&app, &folder, lists, &outbox);
            }
        });
    }
}

/// Windows asks about each request instead.
#[cfg(windows)]
fn teach(_: &AppHandle, _: &Path, _: Vec<String>, _: &Outbox) {}

/// WebKit compiles the rules, which takes a few seconds, and keeps the result for the next times.
#[cfg(not(windows))]
fn teach(app: &AppHandle, folder: &Path, lists: Vec<String>, outbox: &Outbox) {
    let names: Vec<String> = lists.iter().enumerate().map(|(i, text)| format!("{i}-{}", hex(&Sha256::digest(text)[..8]))).collect();
    let (place, done, app, outbox) = (folder.join("compiled"), folder.join("compiled.txt"), app.clone(), outbox.clone());
    let all = names.join("\n");
    let ready = Message::FiltersReady;
    let compile = {
        let (app, place, names, outbox, done, all, ready) = (app.clone(), place.clone(), names.clone(), outbox.clone(), done.clone(), all.clone(), ready.clone());
        move || {
            let _ = fs::remove_dir_all(&place);
            let _ = fs::create_dir_all(&place);
            let rules = names.iter().cloned().zip(lists.iter().map(|text| Some(rules(text)))).collect();
            platform::learn_filters(&app, &place, rules, move |any| {
                if any {
                    let _ = crate::store::write(&done, all.as_bytes());
                    let _ = outbox.send(ready.clone());
                }
            });
        }
    };
    if fs::read_to_string(&done).is_ok_and(|text| text == all) {
        let compile = std::sync::Mutex::new(Some(compile));
        let again = move |any| {
            if any {
                let _ = outbox.send(ready.clone());
            } else if let Some(compile) = compile.lock().ok().and_then(|mut c| c.take()) {
                std::thread::spawn(compile);
            }
        };
        platform::learn_filters(&app, &place, names.into_iter().map(|name| (name, None)).collect(), again);
    } else {
        compile();
    }
}

#[cfg(not(windows))]
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(any(not(windows), test))]
/// A list as WebKit wants it. It takes 150,000 rules at most. Hiding what is left on the page is done by `hidden`.
fn rules(list: &str) -> String {
    let mut filters = FilterSet::new(true);
    filters.add_filter_list(list.to_owned(), ParseOptions { rule_types: adblock::lists::RuleTypes::NetworkOnly, ..Default::default() });
    let mut rules = filters.into_content_blocking().map(|(rules, _)| rules).unwrap_or_default();
    // The exceptions come last, and the count must leave them in.
    let extra = rules.len().saturating_sub(149_000);
    rules.drain(..extra);
    serde_json::to_string(&rules).expect("rules are plain data")
}

fn read(folder: &Path) -> Vec<String> {
    LISTS.iter().filter_map(|(name, _)| fs::read_to_string(folder.join(name)).ok()).collect()
}

fn fresh(path: &PathBuf) -> bool {
    fs::metadata(path).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|age| age < KEEP))
}

/// Returns true when a list changed.
async fn refresh(folder: &Path) -> bool {
    let mut changed = false;
    for (name, url) in LISTS {
        let path = folder.join(name);
        if fresh(&path) {
            continue;
        }
        let Ok(Ok(response)) = reqwest::Client::new().get(url).timeout(Duration::from_secs(60)).send().await.map(|r| r.error_for_status()) else {
            note!("filter list {name} could not be downloaded");
            continue;
        };
        // An error page must not replace a good list.
        if let Ok(text) = response.text().await
            && text.len() < LARGEST
            && text.trim_start().starts_with('[')
        {
            changed |= crate::store::write(&path, text.as_bytes()).is_ok();
        }
    }
    changed
}

/// A script that adds styles to a page without tripping over its security policy.
pub fn style_script(css: &str) -> String {
    format!(
        "(() => {{ const sheet = new CSSStyleSheet(); sheet.replaceSync({}); document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet] }})()",
        serde_json::Value::from(css)
    )
}

/// One rule for each selector, so that one the engine does not know spoils only itself.
pub fn hiding_css(selectors: &[String]) -> String {
    selectors.iter().filter(|s| !s.contains(['{', '}'])).map(|s| format!("{s}{{display:none!important}}\n")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blocker() -> Blocker {
        let blocker = Blocker::default();
        blocker.learn(&["[Adblock Plus 2.0]\n||ads.example^\n||tracker.example^$third-party\n@@||ads.example/ok.js\nnews.example##.banner\n".to_owned()]);
        blocker.configure(&Settings::default());
        blocker
    }

    #[test]
    fn ads_are_refused_and_the_rest_is_not() {
        let blocker = blocker();
        let page = "https://www.news.example/today";
        assert!(blocker.refuses("https://ads.example/a.js", page, "script"));
        assert!(blocker.refuses("https://cdn.tracker.example/p.gif", page, "image"));
        assert!(!blocker.refuses("https://ads.example/ok.js", page, "script"));
        assert!(!blocker.refuses("https://www.news.example/app.js", page, "script"));
        assert!(!blocker.refuses("not an address", page, "script"));
        assert_eq!(hiding_css(&blocker.hidden(page)), ".banner{display:none!important}\n");
    }

    #[test]
    fn it_can_be_off_for_one_site_or_everywhere() {
        let blocker = blocker();
        let (ad, page) = ("https://ads.example/a.js", "https://www.news.example/");
        blocker.configure(&Settings { ads_allowed: vec!["news.example".into()], ..Default::default() });
        assert!(!blocker.refuses(ad, page, "script") && blocker.hidden(page).is_empty());
        assert!(blocker.refuses(ad, "https://other.example/", "script"));
        assert!(!blocker.configure(&Settings { block_ads: false, ..Default::default() }), "off: no lists to fetch");
        assert!(!blocker.refuses(ad, "https://other.example/", "script"));
        assert!(blocker.configure(&Settings::default()), "on again: the lists are fetched");
        assert!(!blocker.configure(&Settings::default()), "still on: they are not fetched twice");
    }

    #[test]
    fn webkit_gets_the_same_rules() {
        let text = rules("[Adblock Plus 2.0]\n! a comment\n||ads.example^\n/banner.$image\n@@||ads.example/ok.js\nnews.example##.banner\n");
        let all: serde_json::Value = serde_json::from_str(&text).unwrap();
        let kinds: Vec<&str> = all.as_array().unwrap().iter().map(|r| r["action"]["type"].as_str().unwrap()).collect();
        // The last one lets the pages themselves through.
        assert_eq!(kinds, ["block", "block", "ignore-previous-rules", "ignore-previous-rules"]);
        assert!(text.contains("ads") && !text.contains("css-display-none"));
    }

    #[test]
    fn without_lists_nothing_is_refused() {
        assert!(!Blocker::default().refuses("https://ads.example/a.js", "https://a.example/", "script"));
    }
}
