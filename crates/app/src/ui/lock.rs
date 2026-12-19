//! What is shown while the app is locked: a code to type, and nothing of what is behind.

use super::{icons::logo, json};
use crate::state::{Command, State};
use maud::{Markup, html};

pub fn screen(state: &State) -> Markup {
    let t = state.texts;
    html! {
        main #main {
            @if state.forgot {
                div #forgot .locked {
                    div.account-form role="alertdialog" {
                        h1 { (t.forgot_title) }
                        p { (t.forgot_text) }
                        div.actions {
                            button.button data-do=(json(&Command::Forgot { asked: false })) data-autofocus { (t.cancel) }
                            button.button.primary data-do=(json(&Command::EraseAll)) { (t.forgot_erase) }
                        }
                    }
                }
            } @else {
                div #lock .locked {
                    form.unlock data-form=(json(&Command::Unlock { fields: Default::default() })) data-clear {
                        (logo())
                        h1 { (t.locked) }
                        div.code-field {
                            input type="password" name="code" required placeholder=(t.secret) aria-label=(t.secret) autocomplete="off" data-autofocus;
                            button.button.primary { (t.unlock) }
                        }
                        p.refused role="alert" { (state.refused.unwrap_or_default()) }
                        button.forgot type="button" data-do=(json(&Command::Forgot { asked: true })) { (t.forgot_code) }
                    }
                }
            }
        }
    }
}
