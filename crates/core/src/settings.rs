use crate::{address::Engine, catalog::COLORS};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme { #[default] System, Light, Dark }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language { #[default] System, En, Fr }

/// Who answers in the assistant. The names on disk are those of version 0.2.0, plus the new ones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    /// The real claude.ai, where the user signs in with their own account.
    #[default]
    ClaudeSite,
    #[serde(rename = "website")]
    ChatGptSite,
    GeminiSite,
    LeChatSite,
    /// A model running on this computer.
    Ollama,
    Claude,
    OpenAi,
    Mistral,
}

impl Provider {
    /// Used on their own website, with the user's account.
    pub const SITES: [Self; 4] = [Self::ClaudeSite, Self::ChatGptSite, Self::GeminiSite, Self::LeChatSite];
    /// Asked by the app itself.
    pub const DIRECT: [Self; 4] = [Self::Ollama, Self::Claude, Self::OpenAi, Self::Mistral];

    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeSite | Self::Claude => "Claude",
            Self::ChatGptSite => "ChatGPT",
            Self::GeminiSite => "Gemini",
            Self::LeChatSite => "Le Chat",
            Self::OpenAi => "OpenAI",
            Self::Mistral => "Mistral",
            Self::Ollama => "Ollama",
        }
    }

    pub fn site(self) -> Option<&'static str> {
        match self {
            Self::ClaudeSite => Some("https://claude.ai/new"),
            Self::ChatGptSite => Some("https://chatgpt.com/"),
            Self::GeminiSite => Some("https://gemini.google.com/app"),
            Self::LeChatSite => Some("https://chat.mistral.ai/chat"),
            _ => None,
        }
    }

    /// The website with a question already written, for those that accept one in their address.
    pub fn ask(self, question: &str) -> Option<url::Url> {
        let base = match self {
            Self::ClaudeSite => "https://claude.ai/new",
            Self::ChatGptSite => "https://chatgpt.com/",
            Self::LeChatSite => "https://chat.mistral.ai/chat",
            _ => return None,
        };
        url::Url::parse_with_params(base, [("q", question)]).ok()
    }

    pub fn needs_key(self) -> bool {
        matches!(self, Self::Claude | Self::OpenAi | Self::Mistral)
    }
}

/// What is behind the interface: a flat colour, one of our drawings, or the user's own picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backdrop { #[default] None, Dunes, Waves, Night, Leaves, Own }

/// "#4C8DFF". It goes into the interface's styles, so nothing else passes.
fn is_color(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

const DAY: u16 = 24 * 60;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    pub language: Language,
    /// Minutes before a hidden tab is unloaded. 0 keeps every tab awake.
    pub sleep_after: u32,
    pub sidebar_open: bool,
    pub engine: Engine,
    pub do_not_disturb: bool,
    /// The same, every day between two times, in minutes since midnight.
    pub quiet_hours: bool,
    pub quiet_from: u16,
    pub quiet_to: u16,
    pub accent: String,
    /// Colours the whole window, not only the buttons.
    pub tint: bool,
    pub backdrop: Backdrop,
    /// Minutes without a touch before the app asks for its code. 0 asks only when it opens.
    pub lock_after: u32,
    /// Keys that show or hide the window from anywhere, such as "Ctrl+Shift+Space". Empty for none.
    pub shortcut: String,
    /// Offer to remember passwords. They stay in the engine of the system, apart for each account.
    pub save_passwords: bool,
    /// Keep running in the notification area when the window is closed.
    pub background: bool,
    pub keep_history: bool,
    pub look_for_updates: bool,
    pub block_ads: bool,
    /// Hosts where the user turned the blocker off.
    pub ads_allowed: Vec<String>,
    pub provider: Provider,
    pub assistant_open: bool,
    pub model: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System, language: Language::System, sleep_after: 0, sidebar_open: true, engine: Engine::Google,
            do_not_disturb: false, quiet_hours: false, quiet_from: 23 * 60, quiet_to: 8 * 60, accent: COLORS[0].into(), tint: false,
            backdrop: Backdrop::None, lock_after: 15, shortcut: String::new(), save_passwords: true, background: false, keep_history: true, look_for_updates: true, block_ads: true, ads_allowed: Vec::new(), provider: Provider::ClaudeSite, assistant_open: false, model: String::new(),
        }
    }
}

impl Settings {
    /// Whether notifications stay in the list at this minute of the day.
    pub fn silent(&self, minute: u16) -> bool {
        let (from, to) = (self.quiet_from, self.quiet_to);
        let inside = if from <= to { (from..to).contains(&minute) } else { minute >= from || minute < to };
        self.do_not_disturb || self.quiet_hours && inside
    }

    /// Repairs what was read from a file.
    pub fn repaired(mut self) -> Self {
        if !is_color(&self.accent) {
            self.accent = COLORS[0].into();
        }
        (self.quiet_from, self.quiet_to) = (self.quiet_from % DAY, self.quiet_to % DAY);
        self.ads_allowed.retain(|h| !h.is_empty() && h.len() < 254);
        if !is_shortcut(&self.shortcut) {
            self.shortcut.clear();
        }
        self
    }

    pub fn set_accent(&mut self, color: &str) {
        if is_color(color) {
            self.accent = color.to_uppercase();
        }
    }
}

/// The keys the app proposes.
pub const SHORTCUT: &str = "Ctrl+Shift+Space";

/// Whether these keys can be taken from every other app: at least one that is held, then one key.
pub fn is_shortcut(text: &str) -> bool {
    let parts: Vec<&str> = text.split('+').collect();
    let Some((key, held)) = parts.split_last() else { return false };
    let holds = |name: &str| matches!(name, "Ctrl" | "Alt" | "Shift" | "Super");
    let function = key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (1..=24).contains(&n));
    let letter = key.len() == 1 && key.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    // Shift and a letter is how capitals are typed.
    let enough = held.iter().any(|name| *name != "Shift") || function;
    held.iter().all(|name| holds(name)) && enough && (function || letter || matches!(*key, "Space" | "Home" | "End" | "Insert" | "PageUp" | "PageDown"))
}

/// "23:05" as minutes since midnight.
pub fn minutes(time: &str) -> Option<u16> {
    let (hours, minutes) = time.split_once(':')?;
    let (hours, minutes): (u16, u16) = (hours.parse().ok()?, minutes.get(..2)?.parse().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

pub fn clock(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_settings_keep_their_values_and_gain_the_new_ones() {
        let old: Settings = serde_json::from_str(r#"{"theme":"dark","language":"fr","sleepAfter":15,"sidebarOpen":false}"#).unwrap();
        assert_eq!((old.theme, old.language, old.sleep_after, old.sidebar_open), (Theme::Dark, Language::Fr, 15, false));
        assert_eq!((old.engine, old.keep_history, old.provider), (Engine::Google, true, Provider::ClaudeSite));
    }

    #[test]
    fn quiet_hours_go_past_midnight() {
        let mut settings = Settings { quiet_hours: true, ..Default::default() };
        let at = |s: &Settings, time: &str| s.silent(minutes(time).unwrap());
        assert_eq!(["22:59", "23:00", "03:00", "07:59", "08:00", "12:00"].map(|t| at(&settings, t)), [false, true, true, true, false, false]);
        (settings.quiet_from, settings.quiet_to) = (minutes("09:30").unwrap(), minutes("12:00").unwrap());
        assert_eq!(["09:29", "09:30", "11:59", "12:00", "23:30"].map(|t| at(&settings, t)), [false, true, true, false, false]);
        settings.quiet_to = settings.quiet_from;
        assert!(!at(&settings, "09:30"));
        settings.quiet_hours = false;
        settings.do_not_disturb = true;
        assert!(at(&settings, "15:00"));
        assert_eq!((minutes("24:00"), minutes("7"), minutes("07:5"), clock(485)), (None, None, None, "08:05".to_owned()));
    }

    #[test]
    fn only_free_keys_are_taken_from_other_apps() {
        for good in [SHORTCUT, "Alt+M", "Ctrl+Alt+1", "F9", "Shift+F4", "Super+Space"] {
            assert!(is_shortcut(good), "{good}");
        }
        for bad in ["", "Space", "A", "Shift+A", "Ctrl", "Ctrl+", "Ctrl+Shift", "Ctrl+é", "Ctrl+a", "F0", "Ctrl+Escape", "Hyper+A"] {
            assert!(!is_shortcut(bad), "{bad}");
        }
        assert_eq!(serde_json::from_str::<Settings>(r#"{"shortcut":"A"}"#).unwrap().repaired().shortcut, "");
    }

    #[test]
    fn only_colours_reach_the_interface() {
        let odd: Settings = serde_json::from_str(r##"{"accent":"red;background:url(//x)","quietFrom":9999,"adsAllowed":[""]}"##).unwrap();
        let mut settings = odd.repaired();
        assert_eq!((settings.accent.as_str(), settings.quiet_from, settings.ads_allowed.len()), (COLORS[0], 9999 % DAY, 0));
        settings.set_accent("#12abEF");
        settings.set_accent("#12é45");
        assert_eq!(settings.accent, "#12ABEF");
    }

    #[test]
    fn choices_made_in_0_2_0_are_kept() {
        for (saved, provider) in [("website", Provider::ChatGptSite), ("claude", Provider::Claude), ("openai", Provider::OpenAi), ("ollama", Provider::Ollama)] {
            let settings: Settings = serde_json::from_str(&format!(r#"{{"provider":"{saved}"}}"#)).unwrap();
            assert_eq!(settings.provider, provider);
        }
        assert!(Provider::SITES.iter().all(|p| p.site().is_some_and(crate::address::is_web) && !p.needs_key()));
        assert!(Provider::DIRECT.iter().all(|p| p.site().is_none()));
    }
}
