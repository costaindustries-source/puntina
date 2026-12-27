// SPDX-License-Identifier: GPL-3.0-or-later

use gettextrs::gettext;
use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use puntina_core::{Color, Note};

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/costaindustries_source/Puntina/ui/note-row.ui")]
    pub struct NoteRow {
        #[template_child]
        pub(super) dot: TemplateChild<gtk::Box>,
        #[template_child]
        pub(super) title: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) summary: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) button: TemplateChild<gtk::Button>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for NoteRow {
        const NAME: &'static str = "PuntinaNoteRow";
        type Type = super::NoteRow;
        type ParentType = gtk::Box;

        fn class_init(class: &mut Self::Class) {
            class.bind_template();
        }

        fn instance_init(object: &glib::subclass::InitializingObject<Self>) {
            object.init_template();
        }
    }

    impl ObjectImpl for NoteRow {}
    impl WidgetImpl for NoteRow {}
    impl BoxImpl for NoteRow {}
}

glib::wrapper! {
    /// A note in a list, with one button.
    pub struct NoteRow(ObjectSubclass<imp::NoteRow>)
        @extends gtk::Box, gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Orientable;
}

impl NoteRow {
    /// The button activates `action`, passing the identifier of the note.
    pub fn new(icon: &str, tooltip: &str, action: &str) -> Self {
        let row: Self = glib::Object::new();
        let button = &row.imp().button;
        button.set_icon_name(icon);
        button.set_tooltip_text(Some(tooltip));
        // The target comes first: with an action but no target GTK would complain.
        button.set_action_target_value(Some(&0_i64.to_variant()));
        button.set_action_name(Some(action));
        row
    }

    pub fn show(&self, note: &Note) {
        let imp = self.imp();
        imp.title.set_label(&note.title().unwrap_or_else(|| gettext("Empty Note")));
        let summary = note.summary();
        imp.summary.set_visible(!summary.is_empty());
        imp.summary.set_label(&summary);
        for color in Color::ALL {
            imp.dot.remove_css_class(color.as_str());
        }
        imp.dot.add_css_class(note.color.as_str());
        imp.button.set_action_target_value(Some(&note.id.get().to_variant()));
    }
}
