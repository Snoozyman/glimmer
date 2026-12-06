mod commands;
mod state;

use std::path::Path;
use std::sync::Arc;

use state::DesktopState;
use tauri::Manager;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use wiz_core::{LightRegistry, StateStore};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    tauri::Builder::default()
        // Opens the release page from the update banner in the system browser.
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let store = match app.path().app_data_dir() {
                Ok(directory) => match std::fs::create_dir_all(&directory) {
                    Ok(()) => {
                        let path = directory.join("lights.json");
                        adopt_previous_lights(&path);
                        tracing::info!("Persisting lights to {}", path.display());
                        Some(StateStore::new(path))
                    }
                    Err(error) => {
                        tracing::warn!(
                            %error,
                            path = %directory.display(),
                            "failed to create app data directory; lights will not persist"
                        );
                        None
                    }
                },
                Err(error) => {
                    tracing::warn!(%error, "failed to resolve app data directory; lights will not persist");
                    None
                }
            };

            app.manage(DesktopState {
                registry: Arc::new(LightRegistry::open(store)),
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::discover_lights,
            commands::list_scenes,
            commands::list_lights,
            commands::get_light,
            commands::set_light,
            commands::add_light,
            commands::rename_light,
            commands::remove_light,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Glimmer");
}

/// The app id before the rename to Glimmer. On desktop its data folder sits
/// next to the current one, in the same parent directory.
const PREVIOUS_IDENTIFIER: &str = "eu.snoozyman.wizlights";

/// Copies the saved lights from the previous app id's folder to `path`, once:
/// only while `path` does not exist yet. It copies rather than moves, so an
/// older build can still be started.
///
/// On mobile each app id has its own sandbox, so there is never an old file
/// to find and this does nothing.
fn adopt_previous_lights(path: &Path) {
    if path.exists() {
        return;
    }
    let Some(previous) = path
        .parent()
        .and_then(Path::parent)
        .map(|base| base.join(PREVIOUS_IDENTIFIER).join("lights.json"))
    else {
        return;
    };
    if !previous.is_file() {
        return;
    }
    match std::fs::copy(&previous, path) {
        Ok(_) => {
            tracing::info!(from = %previous.display(), "copied saved lights from before the rename")
        }
        Err(error) => {
            tracing::warn!(%error, from = %previous.display(), "could not copy saved lights from before the rename")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data_file(base: &Path, identifier: &str) -> std::path::PathBuf {
        let dir = base.join(identifier);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("lights.json")
    }

    #[test]
    fn copies_lights_saved_under_the_previous_id() {
        let base = tempfile::tempdir().unwrap();
        std::fs::write(data_file(base.path(), PREVIOUS_IDENTIFIER), "old").unwrap();
        let current = data_file(base.path(), "eu.snoozyman.glimmer");

        adopt_previous_lights(&current);

        assert_eq!(std::fs::read_to_string(&current).unwrap(), "old");
        assert!(
            data_file(base.path(), PREVIOUS_IDENTIFIER).exists(),
            "kept for older builds"
        );
    }

    #[test]
    fn never_overwrites_the_current_list() {
        let base = tempfile::tempdir().unwrap();
        std::fs::write(data_file(base.path(), PREVIOUS_IDENTIFIER), "old").unwrap();
        let current = data_file(base.path(), "eu.snoozyman.glimmer");
        std::fs::write(&current, "new").unwrap();

        adopt_previous_lights(&current);

        assert_eq!(std::fs::read_to_string(&current).unwrap(), "new");
    }

    #[test]
    fn does_nothing_without_a_previous_list() {
        let base = tempfile::tempdir().unwrap();
        let current = data_file(base.path(), "eu.snoozyman.glimmer");

        adopt_previous_lights(&current);

        assert!(!current.exists());
    }
}
