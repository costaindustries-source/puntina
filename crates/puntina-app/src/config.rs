// SPDX-License-Identifier: GPL-3.0-or-later
//! Names shared by the whole application.

/// Also the name of the settings schema and of the desktop file.
pub const APP_ID: &str = "io.github.costaindustries_source.Puntina";
pub const GETTEXT_DOMAIN: &str = "puntina";
pub const LOG_DOMAIN: &str = "puntina";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Set by Meson.
pub const LOCALE_DIR: &str = match option_env!("PUNTINA_LOCALE_DIR") {
    Some(directory) => directory,
    None => "/usr/share/locale",
};

/// Keys of the settings schema.
pub mod settings {
    pub const DEFAULT_COLOR: &str = "default-color";
    pub const NEW_NOTE_SHORTCUT: &str = "new-note-shortcut";
    pub const PIN_NEW_NOTES: &str = "pin-new-notes";
    pub const START_AT_LOGIN: &str = "start-at-login";
    pub const TRASH_DAYS: &str = "trash-days";
}
