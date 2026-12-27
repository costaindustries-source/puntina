// SPDX-License-Identifier: GPL-3.0-or-later
//! Whether the GNOME Shell extension that keeps notes above other windows works.

use gettextrs::gettext;
use gtk::prelude::*;
use gtk::{gio, glib};

use crate::config;

/// Also written in the metadata of the extension.
const UUID: &str = "puntina@costaindustries-source.github.io";
const SHELL_NAME: &str = "org.gnome.Shell";
const SHELL_PATH: &str = "/org/gnome/Shell";
const INTERFACE: &str = "org.gnome.Shell.Extensions";
const TIMEOUT_MS: i32 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    On,
    Off,
    /// Not installed, or installed after the user logged in.
    Missing,
    /// It failed, or it was made for another version of GNOME.
    Broken,
}

/// Fails outside GNOME, where there is no extension to talk about.
async fn state(connection: &gio::DBusConnection) -> Result<State, glib::Error> {
    let reply = call(connection, "GetExtensionInfo", "(a{sv})").await?;
    let info = glib::VariantDict::new(Some(&reply.child_value(0)));
    // The numbers are `ExtensionState` in GNOME Shell. D-Bus gets them as doubles.
    Ok(match info.lookup::<f64>("state").ok().flatten().map(|state| state as i32) {
        None => State::Missing,
        Some(1 | 8) => State::On,
        Some(3 | 4) => State::Broken,
        Some(_) => State::Off,
    })
}

/// Why notes cannot stay above other windows, in words for the user.
#[derive(Debug)]
pub struct Problem {
    pub message: String,
    /// The name of the button that solves it with `turn_on`, if that is enough.
    pub remedy: Option<String>,
}

/// Returns nothing when the extension works, and also outside GNOME: there the user cannot
/// do anything about it.
pub async fn problem(connection: &gio::DBusConnection) -> Option<Problem> {
    let (message, remedy) = match state(connection).await {
        Ok(State::On) | Err(_) => return None,
        Ok(State::Off) => (
            gettext("The GNOME extension that keeps notes above other windows is off"),
            Some(gettext("Turn On")),
        ),
        Ok(State::Missing) => {
            (gettext("Log out and log in again to keep notes above other windows"), None)
        }
        Ok(State::Broken) => {
            (gettext("The Puntina extension does not work with this version of GNOME"), None)
        }
    };
    Some(Problem { message, remedy })
}

/// Asks GNOME Shell to turn the extension on, now and at every login.
pub async fn turn_on(connection: &gio::DBusConnection) {
    if let Err(error) = call(connection, "EnableExtension", "(b)").await {
        glib::g_warning!(config::LOG_DOMAIN, "Cannot turn on the extension: {error}");
    }
}

/// Calls `callback` when the extension is turned on or off, until the result is dropped.
pub fn connect_changed(
    connection: &gio::DBusConnection,
    callback: impl Fn() + 'static,
) -> gio::SignalSubscription {
    connection.subscribe_to_signal(
        Some(SHELL_NAME),
        Some(INTERFACE),
        Some("ExtensionStateChanged"),
        Some(SHELL_PATH),
        Some(UUID),
        gio::DBusSignalFlags::NONE,
        move |_| callback(),
    )
}

async fn call(
    connection: &gio::DBusConnection,
    method: &str,
    reply: &str,
) -> Result<glib::Variant, glib::Error> {
    let reply = glib::VariantType::new(reply).expect("the callers pass valid types");
    connection
        .call_future(
            Some(SHELL_NAME),
            SHELL_PATH,
            INTERFACE,
            method,
            Some(&(UUID,).to_variant()),
            Some(&reply),
            gio::DBusCallFlags::NO_AUTO_START,
            TIMEOUT_MS,
        )
        .await
}
