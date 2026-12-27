// SPDX-License-Identifier: GPL-3.0-or-later

use adw::prelude::*;
use gettextrs::gettext;
use gtk::glib::clone;
use gtk::{gdk, glib};

/// Asks the user to press a new global shortcut.
///
/// `on_chosen` receives it in the format of GTK accelerators, or `None` to have no
/// shortcut at all. It is not called if the user cancels.
pub fn ask(parent: &impl IsA<gtk::Widget>, on_chosen: impl Fn(Option<&str>) + 'static) {
    let dialog = adw::AlertDialog::new(
        Some(&gettext("New Shortcut")),
        Some(&gettext(
            "Press the keys together, including Ctrl, Alt or Super. Backspace turns it off.",
        )),
    );
    dialog.add_response("cancel", &gettext("Cancel"));

    let keys = gtk::EventControllerKey::new();
    // Before the button of the dialog, which reacts to some keys.
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(clone!(
        #[weak]
        dialog,
        #[upgrade_or]
        glib::Propagation::Proceed,
        move |_, key, _, state| {
            let modifiers = state & gtk::accelerator_get_default_mod_mask();
            if key == gdk::Key::BackSpace && modifiers.is_empty() {
                on_chosen(None);
            } else if is_global(key, modifiers) {
                on_chosen(Some(&gtk::accelerator_name(key.to_lower(), modifiers)));
            } else {
                return glib::Propagation::Proceed;
            }
            dialog.close();
            glib::Propagation::Stop
        }
    ));
    dialog.add_controller(keys);
    dialog.present(Some(parent));
}

/// Whether it can be used everywhere without getting in the way of typing.
fn is_global(key: gdk::Key, modifiers: gdk::ModifierType) -> bool {
    let needed = gdk::ModifierType::CONTROL_MASK
        | gdk::ModifierType::ALT_MASK
        | gdk::ModifierType::SUPER_MASK;
    modifiers.intersects(needed) && gtk::accelerator_valid(key, modifiers)
}
