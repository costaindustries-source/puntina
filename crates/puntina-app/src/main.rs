// SPDX-License-Identifier: GPL-3.0-or-later
//! Puntina: sticky notes that stay on your screen.

mod application;
mod config;
mod extension;
mod library;
mod list_window;
mod note_row;
mod note_window;
mod placement;
mod preferences_dialog;
mod search_provider;
mod shortcut_dialog;
mod timer;

use gtk::prelude::*;
use gtk::{gio, glib};

use crate::application::Application;

fn main() -> glib::ExitCode {
    glib::set_application_name("Puntina");
    // Dialogs without a parent window take their icon in the dock from this name.
    glib::set_prgname(Some(config::APP_ID));
    if let Err(error) = set_up_translations() {
        // The interface is still usable, in English.
        glib::g_warning!(config::LOG_DOMAIN, "Translations are not available: {error}");
    }
    gio::resources_register_include!("puntina.gresource")
        .expect("the resources are part of the program");
    Application::new().run()
}

/// Tells gettext where the translations are. GTK sets the language when it starts.
fn set_up_translations() -> std::io::Result<()> {
    gettextrs::bindtextdomain(config::GETTEXT_DOMAIN, config::LOCALE_DIR)?;
    gettextrs::bind_textdomain_codeset(config::GETTEXT_DOMAIN, "UTF-8")?;
    gettextrs::textdomain(config::GETTEXT_DOMAIN)?;
    Ok(())
}
