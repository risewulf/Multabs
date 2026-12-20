#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Multabs: the window, the websites in it, and what surrounds them.

/// Says what happens when MULTABS_LOG is set, to find out why something fails on a computer we cannot see.
macro_rules! note {
    ($($word:tt)*) => {
        if std::env::var_os("MULTABS_LOG").is_some() {
            eprintln!("multabs: {}", format_args!($($word)*));
        }
    };
}

mod actor;
mod assistant;
mod blocker;
mod browsers;
mod cloud;
mod desktop;
mod extensions;
mod lock;
mod pictures;
mod platform;
#[cfg(windows)]
mod refuse;
mod sessions;
mod state;
mod store;
mod translate;
mod ui;
mod updates;
mod vault;
mod views;

use actor::{Actor, Message, SiteMessage};
use state::Command;
use std::{path::PathBuf, sync::mpsc, thread};
use tauri::{Manager, State, Webview, WindowEvent};

type Outbox = mpsc::Sender<Message>;

/// What the user did in the interface.
#[tauri::command]
fn command(command: Command, outbox: State<'_, Outbox>) {
    let _ = outbox.send(Message::Command(command));
}

/// What a website says through web/site.js. The assistant's websites can only pass on shortcuts.
#[tauri::command]
fn site_message(webview: Webview, message: SiteMessage, outbox: State<'_, Outbox>) {
    if let Some(tab) = webview.label().strip_prefix("tab-") {
        let _ = outbox.send(Message::Site { tab: tab.to_owned(), message });
    } else if let ("assistant", SiteMessage::Key { name }) = (webview.label(), message) {
        let _ = outbox.send(Message::AssistantKey(name));
    }
}

fn main() {
    let (outbox, inbox) = mpsc::channel::<Message>();
    let raise = outbox.clone();
    let menu = outbox.clone();
    let window = outbox.clone();

    let summon = outbox.clone();
    let mut builder = tauri::Builder::default();
    // A test can run next to the user's own window by naming another folder.
    let folder = std::env::var_os("MULTABS_DATA").map(PathBuf::from);
    if folder.is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(move |_, _, _| {
            let _ = raise.send(Message::Raise);
        }));
    }

    #[cfg(target_os = "macos")]
    {
        let crash = outbox.clone();
        builder = builder.on_web_content_process_terminate(move |view| {
            let _ = crash.send(Message::Crashed { view: view.label().to_owned(), age: 0, engine: false, why: String::new() });
        });
    }

    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(move |_, _, event| {
            if event.state() == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                let _ = summon.send(Message::Summon);
            }
        }).build())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .register_uri_scheme_protocol(pictures::SCHEME, pictures::serve)
        .manage(outbox.clone())
        .invoke_handler(tauri::generate_handler![command, site_message])
        .on_menu_event(move |_, event| {
            let _ = menu.send(Message::Menu(event.id().0.clone()));
        })
        .on_window_event(move |target, event| {
            let mini = target.label() == "mini";
            if target.label() != "main" && !mini {
                return;
            }
            let message = match event {
                // Closing the mini window brings its page back, it does not close the page.
                WindowEvent::CloseRequested { api, .. } if mini => {
                    api.prevent_close();
                    Message::MiniClosed
                }
                // The sessions are written before the window goes: see Actor::leave.
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    Message::CloseWindow
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => Message::Resized,
                WindowEvent::ThemeChanged(_) => Message::Redraw,
                WindowEvent::Focused(on) if !mini => Message::Focused(*on),
                _ => return,
            };
            let _ = window.send(message);
        })
        .setup(move |app| {
            let data = match folder {
                Some(folder) => folder,
                None => app.path().app_local_data_dir()?,
            };
            std::fs::create_dir_all(&data)?;
            store::erase_now(&data);
            app.manage(pictures::Folder(data.clone()));
            let stop = outbox.clone();
            let _ = ctrlc::set_handler(move || {
                let _ = stop.send(Message::Quit);
            });
            let actor = Actor::open(app.handle().clone(), outbox, data)?;
            thread::Builder::new().name("multabs".into()).spawn(move || actor.run(inbox))?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Multabs could not start");
}
