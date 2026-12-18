use crate::address::Engine;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme { #[default] System, Light, Dark }

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language { #[default] System, En, Fr }

/// Where the assistant's answers come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    /// The chat website itself, in the side panel. Needs no key.
    #[default]
    Website,
    Claude,
    OpenAi,
    Mistral,
    /// A model running on this computer.
    Ollama,
}

impl Provider {
    pub const ALL: [Self; 5] = [Self::Website, Self::Ollama, Self::Claude, Self::OpenAi, Self::Mistral];

    pub fn name(self) -> &'static str {
        match self {
            Self::Website => "ChatGPT",
            Self::Claude => "Claude",
            Self::OpenAi => "OpenAI",
            Self::Mistral => "Mistral",
            Self::Ollama => "Ollama",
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
    pub provider: Provider,
    pub model: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System, language: Language::System, sleep_after: 0, sidebar_open: true, engine: Engine::Google,
            do_not_disturb: false, background: false, keep_history: true, provider: Provider::Website, model: String::new(),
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
        assert_eq!((old.engine, old.keep_history, old.provider), (Engine::Google, true, Provider::Website));
    }
}
