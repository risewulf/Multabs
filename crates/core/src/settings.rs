use crate::address::Engine;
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

    pub fn needs_key(self) -> bool {
        matches!(self, Self::Claude | Self::OpenAi | Self::Mistral)
    }
}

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
            do_not_disturb: false, background: false, keep_history: true, look_for_updates: true, block_ads: true, ads_allowed: Vec::new(), provider: Provider::ClaudeSite, assistant_open: false, model: String::new(),
        }
    }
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
    fn choices_made_in_0_2_0_are_kept() {
        for (saved, provider) in [("website", Provider::ChatGptSite), ("claude", Provider::Claude), ("openai", Provider::OpenAi), ("ollama", Provider::Ollama)] {
            let settings: Settings = serde_json::from_str(&format!(r#"{{"provider":"{saved}"}}"#)).unwrap();
            assert_eq!(settings.provider, provider);
        }
        assert!(Provider::SITES.iter().all(|p| p.site().is_some_and(crate::address::is_web) && !p.needs_key()));
        assert!(Provider::DIRECT.iter().all(|p| p.site().is_none()));
    }
}
