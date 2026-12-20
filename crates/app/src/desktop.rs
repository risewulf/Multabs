//! What lives outside the window: notifications, the icon near the clock, the context menus.

use crate::{Outbox, actor::Message, state::State};
use multabs_core::alerts::Alert;
use tauri::{AppHandle, Window, image::Image, menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu}, tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent}};

/// Shows a notification. A click brings the message back with the tab and the page's own number.
/// While the app is locked, `hidden` is shown in place of what it says.
pub fn notify(app: &AppHandle, alert: &Alert, hidden: Option<&str>, reply: &str, account: &str, outbox: Outbox) {
    let (tab, page_id) = (alert.tab_id.clone(), alert.page_id);
    // Behind the lock there is nothing to reply to.
    let reply = hidden.is_none().then(|| reply.to_owned());
    let (title, body) = hidden.map_or_else(|| (alert.title.clone(), alert.body.clone()), |text| (text.to_owned(), String::new()));
    let account = account.to_owned();
    let name = app.config().identifier.clone();
    std::thread::spawn(move || show(&name, &title, &body, &account, reply.as_deref(), move |reply| drop(outbox.send(Message::AlertClicked { tab: tab.clone(), page_id, reply }))));
}

#[cfg(windows)]
fn show(app: &str, title: &str, body: &str, account: &str, reply: Option<&str>, clicked: impl Fn(bool) + Send + 'static) {
    use tauri_winrt_notification::Toast;
    let toast = |id: &str, clicked: Box<dyn Fn(bool) + Send>| {
        let toast = Toast::new(id).title(title).text1(body).text2(account);
        let toast = if let Some(reply) = reply { toast.add_button(reply, "reply") } else { toast };
        toast.on_activated(move |action| {
            clicked(action.as_deref() == Some("reply"));
            Ok(())
        }).show()
    };
    // Windows only accepts the app's name once it is installed.
    if toast(app, Box::new(clicked)).is_err() {
        let _ = toast(Toast::POWERSHELL_APP_ID, Box::new(|_| ()));
    }
}

#[cfg(not(windows))]
fn show(_app: &str, title: &str, body: &str, account: &str, reply: Option<&str>, clicked: impl Fn(bool) + Send + 'static) {
    let mut note = notify_rust::Notification::new();
    note.appname("Multabs").summary(title).body(&if body.is_empty() { account.to_owned() } else { format!("{body}\n{account}") });
    #[cfg(target_os = "linux")]
    {
        note.action("default", "default");
        if let Some(reply) = reply {
            note.action("reply", reply);
        }
        if let Ok(handle) = note.show() {
            handle.wait_for_action(|action| if matches!(action, "default" | "reply") { clicked(action == "reply") });
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (note.show(), reply, clicked);
    }
}

pub fn tray(app: &AppHandle, outbox: Outbox, state: &State) -> tauri::Result<TrayIcon> {
    let icon = Image::from_bytes(include_bytes!("../icons/tray.png"))?;
    TrayIconBuilder::with_id("main")
        .icon(icon)
        .tooltip("Multabs")
        .menu(&tray_menu(app, state)?)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(move |_, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let _ = outbox.send(Message::Raise);
            }
        })
        .build(app)
}

pub fn tray_menu(app: &AppHandle, state: &State) -> tauri::Result<Menu<tauri::Wry>> {
    let t = state.texts;
    let quiet = CheckMenuItem::with_id(app, "quiet-all", t.do_not_disturb, true, state.settings.do_not_disturb, None::<&str>)?;
    Menu::with_items(app, &[
        &MenuItem::with_id(app, "raise", t.show_window, true, None::<&str>)?,
        &quiet,
        &PredefinedMenuItem::separator(app)?,
        &MenuItem::with_id(app, "quit", t.quit, true, None::<&str>)?,
    ])
}

/// The menu of an account, or of one of its tabs. Each entry is named "action account tab".
pub fn account_menu(app: &AppHandle, window: &Window, state: &State, account: &str, tab: Option<&str>) -> tauri::Result<()> {
    let Some(account) = state.workspace.account(account) else { return Ok(()) };
    let t = state.texts;
    let item = |action: &str, text: &str| MenuItem::with_id(app, format!("{action} {} {}", account.id, tab.unwrap_or("-")), text, true, None::<&str>);
    let menu = Menu::new(app)?;
    menu.append(&item("new-tab", t.new_tab)?)?;
    menu.append(&item("quiet", if account.quiet { t.unquiet } else { t.quiet })?)?;
    if !cfg!(target_os = "macos") {
        menu.append(&item("mute", if account.muted { t.unmute } else { t.mute })?)?;
    }
    menu.append(&item("edit", t.edit_account)?)?;
    if let Some(tab) = tab {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        let there = state.mini.as_deref() == Some(tab);
        let pinned = state.workspace.tab(tab).is_some_and(|t| t.pinned);
        menu.append(&item("mini", if there { t.mini_back } else { t.mini })?)?;
        menu.append(&item("capture", t.capture)?)?;
        if crate::platform::WHOLE_PAGE {
            menu.append(&item("capture-whole", t.capture_whole)?)?;
        }
        menu.append(&item("pin", if pinned { t.unpin } else { t.pin })?)?;
        let others = Submenu::new(app, t.open_with, state.workspace.accounts.len() > 1)?;
        for other in state.workspace.accounts.iter().filter(|a| a.id != account.id) {
            let name = if other.is_browser() { other.name.clone() } else { format!("{}, {}", other.name, state.site_name(other)) };
            others.append(&MenuItem::with_id(app, format!("open-with {} {tab}", other.id), name.replace('&', "&&"), true, None::<&str>)?)?;
        }
        menu.append(&others)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&item("close", t.close_tab)?)?;
        menu.append(&MenuItem::with_id(app, "reopen", t.reopen, !state.workspace.closed.is_empty(), None::<&str>)?)?;
    }
    if !account.is_browser() {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&item("remove", t.remove_account)?)?;
    }
    window.popup_menu(&menu)
}

pub fn group_menu(app: &AppHandle, window: &Window, state: &State, group: &str) -> tauri::Result<()> {
    let t = state.texts;
    let item = |action: &str, text: &str| MenuItem::with_id(app, format!("{action} {group}"), text, true, None::<&str>);
    window.popup_menu(&Menu::with_items(app, &[&item("edit-group", t.edit_group)?, &item("remove-group", t.remove_group)?])?)
}

/// The menu of a space, or with `None` the list of them all, for the narrow sidebar.
pub fn space_menu(app: &AppHandle, window: &Window, state: &State, space: Option<&str>) -> tauri::Result<()> {
    let (t, ws) = (state.texts, &state.workspace);
    if let Some(space) = space {
        let item = |action: &str, text: &str| MenuItem::with_id(app, format!("{action} {space}"), text, true, None::<&str>);
        return window.popup_menu(&Menu::with_items(app, &[&item("edit-space", t.edit_space)?, &item("remove-space", t.remove_space)?])?);
    }
    let menu = Menu::new(app)?;
    menu.append(&CheckMenuItem::with_id(app, "enter -", t.everything, true, ws.space.is_none(), None::<&str>)?)?;
    for space in &ws.spaces {
        menu.append(&CheckMenuItem::with_id(app, format!("enter {}", space.id), space.name.replace('&', "&&"), true, ws.space.as_ref() == Some(&space.id), None::<&str>)?)?;
    }
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "new-space", t.new_space, true, None::<&str>)?)?;
    window.popup_menu(&menu)
}

/// The number of unread messages on the taskbar or the Dock.
pub fn badge(window: &Window, count: u32) {
    #[cfg(windows)]
    {
        let dot = (count > 0).then(|| Image::new_owned(dot(), 32, 32));
        let _ = window.set_overlay_icon(dot);
    }
    #[cfg(not(windows))]
    let _ = window.set_badge_count((count > 0).then_some(i64::from(count)));
}

/// A coral disc, 32 pixels wide.
#[cfg(any(windows, test))]
fn dot() -> Vec<u8> {
    (0..32 * 32)
        .flat_map(|i| {
            let (x, y) = ((i % 32) as f32 - 15.5, (i / 32) as f32 - 15.5);
            let edge = (15.5 - x.hypot(y)).clamp(0.0, 1.0);
            [0xFF, 0x5C, 0x38, (edge * 255.0) as u8]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_unread_dot_is_round() {
        let dot = super::dot();
        assert_eq!((dot.len(), dot[3], dot[(16 * 32 + 16) * 4 + 3]), (32 * 32 * 4, 0, 255));
    }
}
