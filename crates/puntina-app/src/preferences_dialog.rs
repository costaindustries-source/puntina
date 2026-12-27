// SPDX-License-Identifier: GPL-3.0-or-later

use adw::prelude::*;
use adw::subclass::prelude::*;
use gtk::glib::clone;
use gtk::{gio, glib};
use puntina_core::Color;

use crate::config::settings;
use crate::shortcut_dialog;

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/costaindustries_source/Puntina/ui/preferences-dialog.ui")]
    pub struct PreferencesDialog {
        #[template_child]
        pub(super) color: TemplateChild<adw::ComboRow>,
        #[template_child]
        pub(super) pinned: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub(super) shortcut: TemplateChild<adw::ActionRow>,
        #[template_child]
        pub(super) shortcut_label: TemplateChild<adw::ShortcutLabel>,
        #[template_child]
        pub(super) start_at_login: TemplateChild<adw::SwitchRow>,
        #[template_child]
        pub(super) trash_days: TemplateChild<adw::SpinRow>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for PreferencesDialog {
        const NAME: &'static str = "PuntinaPreferencesDialog";
        type Type = super::PreferencesDialog;
        type ParentType = adw::PreferencesDialog;

        fn class_init(class: &mut Self::Class) {
            class.bind_template();
        }

        fn instance_init(object: &glib::subclass::InitializingObject<Self>) {
            object.init_template();
        }
    }

    impl ObjectImpl for PreferencesDialog {}
    impl WidgetImpl for PreferencesDialog {}
    impl AdwDialogImpl for PreferencesDialog {}
    impl PreferencesDialogImpl for PreferencesDialog {}
}

glib::wrapper! {
    /// The preferences. Rows locked by an administrator are not editable:
    /// binding them to the settings takes care of it.
    pub struct PreferencesDialog(ObjectSubclass<imp::PreferencesDialog>)
        @extends adw::PreferencesDialog, adw::Dialog, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget,
                    gtk::ShortcutManager;
}

impl PreferencesDialog {
    pub fn new(settings: &gio::Settings) -> Self {
        let dialog: Self = glib::Object::new();
        let imp = dialog.imp();
        // The rows of the list are in the same order as `Color::ALL`.
        settings
            .bind(settings::DEFAULT_COLOR, &*imp.color, "selected")
            .mapping(|value, _| {
                let color: Color = value.str()?.parse().ok()?;
                let index = Color::ALL.iter().position(|other| *other == color)?;
                Some(u32::try_from(index).ok()?.to_value())
            })
            .set_mapping(|value, _| {
                let index = usize::try_from(value.get::<u32>().ok()?).ok()?;
                Some(Color::ALL.get(index)?.as_str().to_variant())
            })
            .build();
        settings.bind(settings::PIN_NEW_NOTES, &*imp.pinned, "active").build();
        settings.bind(settings::START_AT_LOGIN, &*imp.start_at_login, "active").build();
        settings.bind(settings::TRASH_DAYS, &*imp.trash_days, "value").build();

        settings
            .bind(settings::NEW_NOTE_SHORTCUT, &*imp.shortcut_label, "accelerator")
            .mapping(|value, _| {
                // GNOME allows many, but one is enough here.
                let shortcuts: Vec<String> = value.get()?;
                Some(shortcuts.into_iter().next().unwrap_or_default().to_value())
            })
            .get_only()
            .build();
        settings.bind_writable(settings::NEW_NOTE_SHORTCUT, &*imp.shortcut, "sensitive", false);
        imp.shortcut.connect_activated(clone!(
            #[strong]
            settings,
            move |row| {
                let settings = settings.clone();
                shortcut_dialog::ask(row, move |shortcut| {
                    let shortcuts: Vec<&str> = shortcut.into_iter().collect();
                    // It fails only if it is locked, and then the row cannot be used.
                    let _ = settings.set_strv(settings::NEW_NOTE_SHORTCUT, shortcuts);
                });
            }
        ));
        dialog
    }
}
