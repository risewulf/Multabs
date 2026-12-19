//! What people type, and what pages say about themselves.

use url::{Host, Url};

/// Turns what a person types into a web address, or `None` when it cannot be one.
pub fn normalize(input: &str) -> Option<Url> {
    let text = input.trim();
    if text.is_empty() || text.contains(char::is_whitespace) {
        return None;
    }
    let has_scheme = text.contains("://");
    let local = is_local(text);
    let full = match (has_scheme, local) {
        (true, _) => text.to_owned(),
        (false, true) => format!("http://{text}"),
        (false, false) => format!("https://{text}"),
    };
    let url = Url::parse(&full).ok()?;
    let web = matches!(url.scheme(), "http" | "https");
    let plain = url.username().is_empty() && url.password().is_none();
    let named = has_scheme || local || url.host_str().is_some_and(looks_like_domain);
    (web && plain && named).then_some(url)
}

fn is_local(text: &str) -> bool {
    let host = text.split(['/', ':', '?', '#']).next().unwrap_or_default();
    host.eq_ignore_ascii_case("localhost") || host.parse::<std::net::Ipv4Addr>().is_ok()
}

/// "example.com" is a domain; "3.5" and "hello." are not.
fn looks_like_domain(host: &str) -> bool {
    host.rsplit_once('.')
        .is_some_and(|(name, ending)| !name.is_empty() && ending.len() > 1 && ending.chars().any(char::is_alphabetic))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    #[default]
    Google,
    DuckDuckGo,
    Bing,
    Brave,
    Qwant,
}

impl Engine {
    pub const ALL: [Self; 5] = [Self::Google, Self::DuckDuckGo, Self::Bing, Self::Brave, Self::Qwant];

    pub fn name(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Bing => "Bing",
            Self::Brave => "Brave",
            Self::Qwant => "Qwant",
        }
    }

    pub fn search(self, words: &str) -> Url {
        let base = match self {
            Self::Google => "https://www.google.com/search",
            Self::DuckDuckGo => "https://duckduckgo.com/",
            Self::Bing => "https://www.bing.com/search",
            Self::Brave => "https://search.brave.com/search",
            Self::Qwant => "https://www.qwant.com/",
        };
        Url::parse_with_params(base, [("q", words.trim())]).expect("search addresses are valid")
    }
}

/// The address bar: an address opens, anything else is searched. `None` only for empty input.
pub fn resolve(input: &str, engine: Engine) -> Option<Url> {
    if input.trim().is_empty() {
        return None;
    }
    Some(normalize(input).unwrap_or_else(|| engine.search(input)))
}

/// The page as Google Translate shows it. Google opens the page itself, so this only works for public ones.
pub fn translated(url: &str, language: &str) -> Option<Url> {
    is_web(url).then(|| Url::parse_with_params("https://translate.google.com/translate", [("sl", "auto"), ("tl", language), ("u", url)]).expect("a valid address"))
}

pub fn is_web(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
}

pub fn host(url: &str) -> String {
    Url::parse(url)
        .ok()
        .and_then(|u| u.host().map(|h| match h {
            Host::Domain(name) => name.strip_prefix("www.").unwrap_or(name).to_owned(),
            other => other.to_string(),
        }))
        .unwrap_or_else(|| url.to_owned())
}

/// Sites put their unread count in the title: "(3) Home", "Inbox (3) - me@…", "• Discord".
pub fn unread(title: &str) -> u32 {
    if let Some((count, _)) = leading_count(title) {
        return count;
    }
    if title.starts_with(['•', '●']) {
        return 1;
    }
    let Some((before, rest)) = title.split_once(" (") else { return 0 };
    let Some((inside, after)) = rest.split_once(')') else { return 0 };
    let numeric = !inside.is_empty() && inside.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '.' | ' ' | '\u{a0}' | '\u{202f}'));
    if before.chars().count() > 40 || !numeric || !(after.starts_with(" - ") || after.starts_with(" – ")) {
        return 0;
    }
    inside.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0)
}

fn leading_count(title: &str) -> Option<(u32, &str)> {
    let (inside, rest) = title.strip_prefix('(')?.split_once(')')?;
    let digits = inside.strip_suffix('+').unwrap_or(inside);
    (1..=6).contains(&digits.len()).then(|| digits.parse().ok()).flatten().map(|count| (count, rest))
}

/// The title without the count, which the tab already shows as a badge.
pub fn bare_title(title: &str) -> &str {
    match leading_count(title) {
        Some((_, rest)) => rest.trim_start(),
        None => title.trim_start_matches(['•', '●']).trim_start(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_addresses_become_web_addresses() {
        let cases = [
            (" example.com ", "https://example.com/"),
            ("localhost:3000/a", "http://localhost:3000/a"),
            ("192.168.1.10:8080", "http://192.168.1.10:8080/"),
            ("http://example.com", "http://example.com/"),
        ];
        for (typed, expected) in cases {
            assert_eq!(normalize(typed).unwrap().as_str(), expected);
        }
        for bad in ["", "hello", "two words.com", "javascript:alert(1)", "file:///etc/passwd", "3.5", "https://me:secret@example.com"] {
            assert_eq!(normalize(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_address_bar_searches_what_is_not_an_address() {
        assert_eq!(resolve("github.com", Engine::Google).unwrap().as_str(), "https://github.com/");
        assert_eq!(resolve("rust & tauri", Engine::DuckDuckGo).unwrap().as_str(), "https://duckduckgo.com/?q=rust+%26+tauri");
        assert_eq!(resolve("javascript:alert(1)", Engine::Bing).unwrap().host_str(), Some("www.bing.com"));
        assert_eq!(resolve("  ", Engine::Google), None);
    }

    #[test]
    fn unread_counts_come_from_titles() {
        let cases = [
            ("(3) Discord | #general", 3), ("(99+) X", 99), ("(12375) Discord | #general", 12375), ("Inbox (12) - me@example.com - Gmail", 12),
            ("Inbox (1,204) - me@example.com", 1204), ("• Discord | Friends", 1), ("GitHub", 0), ("Report (2024) final", 0),
        ];
        for (title, count) in cases {
            assert_eq!(unread(title), count, "{title}");
        }
        assert_eq!(bare_title("(3) Discord | #general"), "Discord | #general");
        assert_eq!(bare_title("• Discord"), "Discord");
        assert_eq!(bare_title("(draft) Notes"), "(draft) Notes");
    }

    #[test]
    fn pages_are_translated_whole() {
        let url = translated("https://example.com/a?b=1&c=2", "fr").unwrap();
        assert_eq!(url.as_str(), "https://translate.google.com/translate?sl=auto&tl=fr&u=https%3A%2F%2Fexample.com%2Fa%3Fb%3D1%26c%3D2");
        assert_eq!(translated("javascript:alert(1)", "fr"), None);
    }

    #[test]
    fn hosts_are_short() {
        assert_eq!(host("https://www.github.com/login"), "github.com");
        assert_eq!(host("http://localhost:3000/"), "localhost");
    }
}
