//! The assistant, on the right of the window.

use super::{icon, json, markdown, place, tool};
use crate::state::{Change, Command, Done, Include, Line, Problem, Quick, State};
use maud::{Markup, html};
use multabs_core::{geometry::Rect, settings::Provider, text::fill};

pub fn assistant(state: &State, models: &[String], rect: Rect) -> Markup {
    let (t, provider) = (state.texts, state.settings.provider);
    let site = provider.site().is_some();
    html! {
        aside #assistant .assistant style=(place(rect)) aria-label=(t.assistant) {
            header {
                @if site {
                    div.choice.who-answers role="group" aria-label=(t.assistant_account) {
                        @for site in Provider::SITES {
                            button aria-pressed=(provider == site) data-do=(json(&Command::Set { change: Change::Provider(site) })) { (site.name()) }
                        }
                    }
                } @else {
                    h2 { (provider.name()) }
                    (models_of(state, models))
                    button.tool title=(t.chats) aria-label=(t.chats) aria-pressed=(state.chat.listing) data-do=(json(&Command::ToggleChats)) { (icon("clock")) }
                    (tool("plus", t.new_chat, &Command::NewChat))
                }
                (tool("settings", t.settings, &Command::Configure { section: crate::state::Section::Assistant }))
                (tool("close", t.close, &Command::ToggleAssistant))
            }
            // The website covers everything between this bar and the one below.
            @if site { (questions(state)) } @else if state.chat.listing { (chats(state)) } @else { (conversation(state)) }
        }
    }
}

/// The model in use. The whole list is long for some services, so it is the system's own menu.
fn models_of(state: &State, models: &[String]) -> Markup {
    let (t, model) = (state.texts, &state.settings.model);
    if models.len() < 2 {
        return html! {};
    }
    html! {
        form.model data-on-change=(json(&Command::SetModel { fields: Default::default() })) {
            select name="model" aria-label=(t.model) {
                option value="" selected[model.is_empty()] { (t.automatic) }
                @for name in models { option value=(name) selected[name == model] { (name) } }
            }
        }
    }
}

/// Ready questions about the page. On a website, they are written in its conversation and the user sends them.
fn questions(state: &State) -> Markup {
    let t = state.texts;
    let said = match state.chat.done {
        Some(Done::PutInChat) => Some(t.put_done),
        Some(Done::CopiedForChat) => Some(t.page_copied),
        Some(Done::PictureCopied) => Some(t.picture_put),
        _ => None,
    };
    html! {
        div.copy-bar aria-live="polite" {
            @if let Some(said) = said { span.said { (said) } } @else {
                @for quick in Quick::ALL { button.include title=(t.put_in_chat) data-do=(json(&Command::Quick { quick })) { (quick.name(t)) } }
            }
        }
    }
}

fn chats(state: &State) -> Markup {
    let t = state.texts;
    html! {
        div #chats .messages {
            @if state.chat.kept.is_empty() { p.hint { (t.no_chat) } }
            div.list { @for chat in &state.chat.kept {
                div.line {
                    button.wide data-do=(json(&Command::OpenChat { id: chat.id })) { (chat.title()) }
                    (tool("trash", t.forget_chat, &Command::ForgetChat { id: chat.id }))
                }
            } }
        }
    }
}

fn conversation(state: &State) -> Markup {
    let (t, provider, chat) = (state.texts, state.settings.provider, &state.chat);
    let ready = !provider.needs_key() || state.key_saved;
    let last = chat.lines.len().saturating_sub(1);
    let include = |choice: Include, label: &str, hint: &str| html! {
        button.include type="button" aria-pressed=(chat.include == choice) title=(fill(hint, "name", provider.name()))
            data-do=(json(&Command::Include { include: if chat.include == choice { Include::Nothing } else { choice } })) { (label) }
    };
    html! {
        div #messages .messages {
            @if chat.lines.is_empty() { p.hint { (if ready { t.assistant_empty } else { t.assistant_setup }) } }
            @for (index, line) in chat.lines.iter().enumerate() {
                @match line {
                    Line::Question { text, page, picture } => div.question {
                        @if let Some(picture) = picture { img src={ "data:image/png;base64," (picture) } alt=""; }
                        p { (text) }
                        @if let Some(title) = page.as_deref().and_then(|p| p.lines().next()) { small { (title) } }
                    },
                    Line::Answer { text, problem } => div.answer {
                        (markdown(text))
                        @if chat.answering && index == last { i.thinking {} } @else { (after(state, index, text, index == last)) }
                        @if let Some(problem) = problem { p.problem role="alert" { (explain(state, *problem)) } }
                    },
                }
            }
        }
        @if ready && !chat.answering {
            div.quick { @for quick in Quick::ALL { button.include data-do=(json(&Command::Quick { quick })) { (quick.name(t)) } } }
        }
        form #ask .ask data-form=(json(&Command::Ask { fields: Default::default() })) data-clear {
            @if chat.picture.is_some() {
                span.attached { (icon("camera")) (t.picture_with) (tool("close", t.picture_drop, &Command::DropPicture)) }
            }
            textarea name="question" rows="3" placeholder=(t.ask) aria-label=(t.ask) {}
            div {
                span.two {
                    (include(Include::Page, t.ask_page, t.ask_page_hint))
                    @if state.workspace.panes.iter().flatten().count() > 1 { (include(Include::AllPanes, t.ask_all, t.ask_all_hint)) }
                }
                @if chat.answering {
                    button.round.primary type="button" title=(t.stop) aria-label=(t.stop) data-do=(json(&Command::StopAnswer)) { (icon("stop")) }
                } @else {
                    button.round.primary title=(t.send) aria-label=(t.send) { (icon("send")) }
                }
            }
        }
    }
}

/// What can be done with an answer.
fn after(state: &State, line: usize, text: &str, last: bool) -> Markup {
    let (t, done) = (state.texts, state.chat.done);
    html! {
        div.after {
            @if !text.is_empty() {
                button.include data-do=(json(&Command::CopyAnswer { line })) { (icon("copy")) (if done == Some(Done::Copied(line)) { t.copied } else { t.copy }) }
                button.include data-do=(json(&Command::InsertAnswer { line })) { (icon("insert")) (if done == Some(Done::Inserted(line)) { t.inserted } else { t.insert }) }
            }
            @if last { button.include title=(t.again) aria-label=(t.again) data-do=(json(&Command::Again)) { (icon("reload")) } }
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
