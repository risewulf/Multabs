//! The assistant, on the right of the window.

use super::{icon, json, markdown, place, tool};
use crate::state::{Change, Command, Line, Page, Problem, State};
use maud::{Markup, html};
use multabs_core::{geometry::Rect, settings::Provider, text::fill};

pub fn assistant(state: &State, rect: Rect) -> Markup {
    let (t, provider) = (state.texts, state.settings.provider);
    html! {
        aside #assistant .assistant style=(place(rect)) aria-label=(t.assistant) {
            header {
                @if provider.site().is_some() {
                    div.choice.who-answers role="group" aria-label=(t.assistant_account) {
                        @for site in Provider::SITES {
                            button aria-pressed=(provider == site) data-do=(json(&Command::Set { change: Change::Provider(site) })) { (site.name()) }
                        }
                    }
                } @else {
                    h2 { (provider.name()) }
                    (tool("plus", t.new_chat, &Command::NewChat))
                }
                (tool("settings", t.settings, &Command::Show { screen: Page::Settings }))
                (tool("close", t.close, &Command::ToggleAssistant))
            }
            // The website covers everything between this bar and the one below.
            @if provider.site().is_none() { (conversation(state)) } @else {
                div.copy-bar {
                    button.include title=(t.copy_page_hint) aria-live="polite" data-do=(json(&Command::CopyPage)) { (if state.chat.copied { t.page_copied } else { t.copy_page }) }
                }
            }
        }
    }
}

fn conversation(state: &State) -> Markup {
    let (t, provider) = (state.texts, state.settings.provider);
    let ready = !provider.needs_key() || state.key_saved;
    let last = state.chat.lines.len().saturating_sub(1);
    html! {
        div #messages .messages {
            @if state.chat.lines.is_empty() { p.hint { (if ready { t.assistant_empty } else { t.assistant_setup }) } }
            @for (index, line) in state.chat.lines.iter().enumerate() {
                @match line {
                    Line::Question { text, page } => div.question {
                        p { (text) }
                        @if let Some(title) = page.as_deref().and_then(|p| p.lines().next()) { small { (title) } }
                    },
                    Line::Answer { text, problem } => div.answer {
                        (markdown(text))
                        @if state.chat.answering && index == last { i.thinking {} }
                        @if let Some(problem) = problem { p.problem role="alert" { (explain(state, *problem)) } }
                    },
                }
            }
        }
        form #ask .ask data-form=(json(&Command::Ask { fields: Default::default() })) data-clear {
            textarea name="question" rows="3" placeholder=(t.ask) aria-label=(t.ask) {}
            div {
                button.include type="button" aria-pressed=(state.chat.include_page) title=(fill(t.ask_page_hint, "name", provider.name()))
                    data-do=(json(&Command::IncludePage { on: !state.chat.include_page })) { (t.ask_page) }
                @if state.chat.answering {
                    button.round.primary type="button" title=(t.stop) aria-label=(t.stop) data-do=(json(&Command::StopAnswer)) { (icon("stop")) }
                } @else {
                    button.round.primary title=(t.send) aria-label=(t.send) { (icon("send")) }
                }
            }
        }
    }
}

fn explain(state: &State, problem: Problem) -> String {
    let (t, provider) = (state.texts, state.settings.provider);
    let text = match problem {
        Problem::Offline if provider == Provider::Ollama => t.error_ollama,
        Problem::Offline => t.error_offline,
        Problem::Key if !state.key_saved => t.assistant_setup,
        Problem::Key => t.error_key,
        Problem::Limit => t.error_limit,
        Problem::Model => t.error_model,
        Problem::Refused => t.error_refused,
        Problem::Cut => t.error_cut,
    };
    fill(text, "name", provider.name())
}
