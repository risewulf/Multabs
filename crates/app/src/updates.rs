//! Finds new versions on GitHub and installs them. Every update is signed: the app refuses one that was
//! not made with the project's key, or that claims another version than the one it was signed for.

use crate::{Outbox, actor::Message};
use std::path::PathBuf;
use tauri::{AppHandle, async_runtime};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

/// Where the tests put an update: a folder with its description and its file, installed without asking,
/// or an address to look at instead of GitHub. The signature is checked all the same.
fn test_source() -> Option<String> {
    std::env::var("MULTABS_UPDATES").ok().filter(|s| !s.is_empty())
}

/// A Linux package is updated by the system that installed it. A development build is not updated.
pub fn available() -> bool {
    test_source().is_some() || !cfg!(debug_assertions) && (!cfg!(target_os = "linux") || std::env::var_os("APPIMAGE").is_some())
}

/// Looks for a new version. `asked` when the user did: they then also hear that there is none.
pub fn look(app: AppHandle, outbox: Outbox, asked: bool) {
    if !available() {
        return;
    }
    async_runtime::spawn(async move {
        let message = match find(&app).await {
            Ok(Some((update, None))) => Message::UpdateFound(Box::new(update)),
            Ok(Some((update, Some(file)))) => {
                let _ = outbox.send(Message::UpdateFound(Box::new(update)));
                Message::UpdateReady(file)
            }
            Ok(None) => Message::UpdateNone { asked, reached: true },
            Err(error) => {
                note!("no update: {error}");
                Message::UpdateNone { asked, reached: false }
            }
        };
        let _ = outbox.send(message);
    });
}

async fn find(app: &AppHandle) -> Result<Option<(Update, Option<Vec<u8>>)>, Error> {
    let Some(source) = test_source() else {
        return Ok(app.updater()?.check().await?.map(|update| (update, None)));
    };
    if source.starts_with("http") {
        let updater = app.updater_builder().endpoints(vec![source.parse()?])?.build()?;
        return Ok(updater.check().await?.map(|update| (update, None)));
    }
    let folder = PathBuf::from(source);
    let Ok(description) = std::fs::read(folder.join("latest.json")) else { return Ok(None) };
    // Used once, or the updated app would install it again and again.
    std::fs::rename(folder.join("latest.json"), folder.join("installed.json"))?;
    let updater = app.updater_builder().version_comparator(|current, update| update.version >= current).build()?;
    let update = updater.restore_update(serde_json::from_slice(&description)?)?;
    Ok(match update {
        Some(update) => Some((update, Some(std::fs::read(folder.join("update.bin"))?))),
        None => None,
    })
}

pub fn download(update: Update, outbox: Outbox) {
    async_runtime::spawn(async move {
        let (mut done, mut shown, progress) = (0, 0, outbox.clone());
        let file = update
            .download(
                move |size, total| {
                    done += size as u64;
                    let percent = total.filter(|t| *t > 0).map_or(0, |t| (done * 100 / t).min(100) as u8);
                    if percent != shown {
                        shown = percent;
                        let _ = progress.send(Message::UpdateProgress(percent));
                    }
                },
                || {},
            )
            .await;
        let _ = outbox.send(match file {
            Ok(file) => Message::UpdateReady(file),
            Err(error) => {
                note!("update not downloaded: {error}");
                Message::UpdateFailed
            }
        });
    });
}
