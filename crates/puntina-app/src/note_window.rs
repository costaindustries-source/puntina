// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::{Cell, OnceCell, RefCell};
use std::time::Duration;

use adw::prelude::*;
use adw::subclass::prelude::*;
use gettextrs::gettext;
use gtk::glib::clone;
use gtk::{gio, glib};
use puntina_core::{Color, Note, NoteId, Size, Timestamp};
use puntina_store::Error;

use crate::application::{Application, log_error};
use crate::extension;
use crate::library::Library;
use crate::timer::Timer;

/// How long to wait for more changes before writing them.
const SAVE_DELAY: Duration = Duration::from_millis(300);
/// How long a note moved to the trash offers to undo it.
const UNDO_TIME: Duration = Duration::from_secs(6);

const NOTE_PAGE: &str = "note";
const TRASHED_PAGE: &str = "trashed";

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/costaindustries_source/Puntina/ui/note-window.ui")]
    pub struct NoteWindow {
        #[template_child]
        pub(super) pages: TemplateChild<gtk::Stack>,
        #[template_child]
        pub(super) text_view: TemplateChild<gtk::TextView>,
        #[template_child]
        pub(super) menu_button: TemplateChild<gtk::MenuButton>,
        #[template_child]
        pub(super) save_error: TemplateChild<adw::Banner>,
        #[template_child]
        pub(super) undo_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub(super) pin_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub(super) pin_problem: TemplateChild<gtk::Popover>,
        #[template_child]
        pub(super) pin_problem_text: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) pin_problem_button: TemplateChild<gtk::Button>,

        pub(super) library: OnceCell<Library>,
        pub(super) library_handler: RefCell<Option<glib::SignalHandlerId>>,
        pub(super) note_id: OnceCell<NoteId>,
        /// Only while the problem with the pin is on screen.
        pub(super) extension_watch: RefCell<Option<gio::SignalSubscription>>,
        pub(super) unsaved_text: Cell<bool>,
        pub(super) closing: Cell<bool>,
        pub(super) save_timer: Timer,
        pub(super) size_timer: Timer,
        pub(super) undo_timer: Timer,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for NoteWindow {
        const NAME: &'static str = "PuntinaNoteWindow";
        type Type = super::NoteWindow;
        type ParentType = adw::ApplicationWindow;

        fn class_init(class: &mut Self::Class) {
            class.bind_template();
        }

        fn instance_init(object: &glib::subclass::InitializingObject<Self>) {
            object.init_template();
        }
    }

    impl ObjectImpl for NoteWindow {
        fn dispose(&self) {
            for timer in [&self.save_timer, &self.size_timer, &self.undo_timer] {
                timer.cancel();
            }
            if let (Some(library), Some(handler)) =
                (self.library.get(), self.library_handler.take())
            {
                library.disconnect(handler);
            }
            self.extension_watch.take();
            if self.pin_problem.parent().is_some() {
                self.pin_problem.unparent();
            }
        }
    }

    impl WidgetImpl for NoteWindow {}

    impl WindowImpl for NoteWindow {
        fn close_request(&self) -> glib::Propagation {
            if self.obj().prepare_to_close() {
                self.parent_close_request()
            } else {
                glib::Propagation::Stop
            }
        }
    }

    impl ApplicationWindowImpl for NoteWindow {}
    impl AdwApplicationWindowImpl for NoteWindow {}
}

glib::wrapper! {
    /// The window of one note.
    pub struct NoteWindow(ObjectSubclass<imp::NoteWindow>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
                    gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl NoteWindow {
    pub fn new(app: &Application, library: &Library, note: &Note) -> Self {
        let window: Self = glib::Object::builder()
            .property("application", app)
            .property("default-width", note.size.width())
            .property("default-height", note.size.height())
            .build();
        let imp = window.imp();
        imp.library.set(library.clone()).expect("the library is set only here");
        imp.note_id.set(note.id).expect("the identifier is set only here");

        window.show_title(note);
        window.add_css_class(note.color.as_str());
        window.set_up_actions(note);
        window.set_up_text(&note.text);
        // Ready to write: otherwise the first button would get the focus.
        GtkWindowExt::set_focus(&window, Some(&*imp.text_view));

        let handler = library.connect_changed(clone!(
            #[weak]
            window,
            move || window.sync()
        ));
        imp.library_handler.replace(Some(handler));
        imp.pin_problem.set_parent(&*imp.pin_button);
        imp.pin_problem.connect_closed(clone!(
            #[weak]
            window,
            move |_| {
                window.imp().extension_watch.take();
            }
        ));
        imp.pin_problem_button.connect_clicked(clone!(
            #[weak]
            window,
            move |_| window.turn_on_extension()
        ));
        for popover in [Some(imp.pin_problem.get()), imp.menu_button.popover()].iter().flatten() {
            // Whoever used one of these goes on writing.
            popover.connect_closed(clone!(
                #[weak]
                window,
                move |_| {
                    // Later, because GTK still has to give the focus to the button.
                    glib::idle_add_local_once(move || {
                        window.imp().text_view.grab_focus();
                    });
                }
            ));
        }
        imp.save_error.connect_button_clicked(clone!(
            #[weak]
            window,
            move |_| {
                window.save_text();
            }
        ));
        imp.undo_button.connect_clicked(clone!(
            #[weak]
            app,
            #[weak]
            window,
            move |_| app.restore_note(window.note_id())
        ));
        window.connect_default_width_notify(Self::queue_save_size);
        window.connect_default_height_notify(Self::queue_save_size);
        window
    }

    pub fn note_id(&self) -> NoteId {
        *self.imp().note_id.get().expect("the identifier is set by the constructor")
    }

    fn library(&self) -> &Library {
        self.imp().library.get().expect("the library is set by the constructor")
    }

    fn app(&self) -> Option<Application> {
        self.application().and_downcast()
    }

    fn set_up_actions(&self, note: &Note) {
        self.add_action_entries([
            gio::ActionEntry::builder("pinned")
                .state(note.pinned.to_variant())
                .change_state(|window: &Self, action, value| {
                    let Some(pinned) = value.and_then(glib::Variant::get::<bool>) else { return };
                    window.set_pinned(action, pinned);
                    // Also when it is released: the note may have been pinned from the start,
                    // and the user presses the pin because the note does not stay above.
                    window.check_extension();
                })
                .build(),
            gio::ActionEntry::builder("color")
                .parameter_type(Some(glib::VariantTy::STRING))
                .state(note.color.as_str().to_variant())
                .change_state(|window: &Self, action, value| {
                    let color =
                        value.and_then(glib::Variant::str).and_then(|name| name.parse().ok());
                    let Some(color) = color else { return };
                    let id = window.note_id();
                    match window
                        .library()
                        .edit(|store| store.set_color(id, color, Timestamp::now()))
                    {
                        Ok(()) => {
                            action.set_state(&color.as_str().to_variant());
                            window.show_color(color);
                        }
                        Err(error) => window.show_save_error(&error),
                    }
                    window.imp().menu_button.popdown();
                })
                .build(),
            gio::ActionEntry::builder("trash")
                .activate(|window: &Self, _, _| window.trash())
                .build(),
        ]);
    }

    fn set_pinned(&self, action: &gio::SimpleAction, pinned: bool) {
        let id = self.note_id();
        match self.library().edit(|store| store.set_pinned(id, pinned)) {
            Ok(()) => {
                action.set_state(&pinned.to_variant());
                if let Some(app) = self.app() {
                    app.placement_changed(self);
                }
            }
            Err(error) => self.show_save_error(&error),
        }
    }

    /// Without the extension the pin does nothing: say so next to it, until it is solved.
    fn check_extension(&self) {
        let Some(connection) = self.app().and_then(|app| app.dbus_connection()) else { return };
        glib::spawn_future_local(clone!(
            #[weak(rename_to = window)]
            self,
            async move {
                let imp = window.imp();
                let Some(problem) = extension::problem(&connection).await else {
                    imp.pin_problem.popdown();
                    return;
                };
                imp.pin_problem_text.set_label(&problem.message);
                imp.pin_problem_button.set_visible(problem.remedy.is_some());
                imp.pin_problem_button.set_label(&problem.remedy.unwrap_or_default());
                if window.is_visible() && !imp.pin_problem.is_visible() {
                    let check = clone!(
                        #[weak]
                        window,
                        move || window.check_extension()
                    );
                    let watch = extension::connect_changed(&connection, check);
                    imp.extension_watch.replace(Some(watch));
                    imp.pin_problem.popup();
                }
            }
        ));
    }

    fn turn_on_extension(&self) {
        let Some(connection) = self.app().and_then(|app| app.dbus_connection()) else { return };
        // It is what the user wanted from the pin.
        if let Some(action) = self.lookup_action("pinned").and_downcast::<gio::SimpleAction>() {
            self.set_pinned(&action, true);
        }
        glib::spawn_future_local(clone!(
            #[weak(rename_to = window)]
            self,
            async move {
                extension::turn_on(&connection).await;
                window.check_extension();
            }
        ));
    }

    fn set_up_text(&self, text: &str) {
        let buffer = self.imp().text_view.buffer();
        // Loading the note is not something the user can undo.
        buffer.begin_irreversible_action();
        buffer.set_text(text);
        buffer.end_irreversible_action();
        buffer.place_cursor(&buffer.end_iter());
        buffer.connect_changed(clone!(
            #[weak(rename_to = window)]
            self,
            move |_| {
                window.imp().unsaved_text.set(true);
                let save = clone!(
                    #[weak]
                    window,
                    move || {
                        window.save_text();
                    }
                );
                window.imp().save_timer.start(SAVE_DELAY, save);
            }
        ));
    }

    fn show_title(&self, note: &Note) {
        self.set_title(Some(&note.title().unwrap_or_else(|| gettext("Empty Note"))));
    }

    fn show_color(&self, color: Color) {
        for other in Color::ALL {
            self.remove_css_class(other.as_str());
        }
        self.add_css_class(color.as_str());
    }

    /// Follows changes made elsewhere: a note can be trashed or restored from the list.
    fn sync(&self) {
        let imp = self.imp();
        if imp.closing.get() {
            return;
        }
        match self.library().store().get(self.note_id()) {
            Ok(note) => {
                self.show_title(&note);
                imp.undo_timer.cancel();
                imp.pages.set_visible_child_name(NOTE_PAGE);
            }
            Err(Error::NotFound(_)) => {
                if imp.pages.visible_child_name().as_deref() != Some(TRASHED_PAGE) {
                    imp.pages.set_visible_child_name(TRASHED_PAGE);
                    let close = clone!(
                        #[weak(rename_to = window)]
                        self,
                        move || window.close()
                    );
                    imp.undo_timer.start(UNDO_TIME, close);
                }
            }
            Err(error) => log_error("Cannot read a note", &error),
        }
    }

    fn trash(&self) {
        let blank = {
            let buffer = self.imp().text_view.buffer();
            buffer.text(&buffer.start_iter(), &buffer.end_iter(), true).trim().is_empty()
        };
        if blank {
            // There is nothing to recover: closing it deletes it.
            self.close();
        } else if let Some(app) = self.app() {
            app.trash_note(self.note_id());
        }
    }

    /// Returns whether the window can close without losing anything.
    fn prepare_to_close(&self) -> bool {
        let imp = self.imp();
        if imp.pages.visible_child_name().as_deref() == Some(TRASHED_PAGE) {
            return true;
        }
        if !self.flush() {
            return false;
        }
        imp.closing.set(true);
        let id = self.note_id();
        let result = self
            .library()
            .edit(|store| if store.delete_blank(id)? { Ok(()) } else { store.set_open(id, false) });
        if let Err(error) = result {
            // The text is safe: at worst the note comes back next time.
            log_error("Cannot mark a note as closed", &error);
        }
        true
    }

    /// Writes what is still waiting. Returns whether everything is saved.
    pub fn flush(&self) -> bool {
        if self.imp().size_timer.cancel() {
            self.save_size();
        }
        self.imp().save_timer.cancel();
        !self.imp().unsaved_text.get() || self.save_text()
    }

    fn save_text(&self) -> bool {
        let imp = self.imp();
        let buffer = imp.text_view.buffer();
        let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), true);
        let id = self.note_id();
        match self.library().edit(|store| store.set_text(id, &text, Timestamp::now())) {
            Ok(()) => {
                imp.unsaved_text.set(false);
                imp.save_error.set_revealed(false);
                true
            }
            Err(error) => {
                self.show_save_error(&error);
                false
            }
        }
    }

    fn show_save_error(&self, error: &Error) {
        log_error("Cannot save a note", error);
        self.imp().save_error.set_revealed(true);
    }

    fn queue_save_size(&self) {
        let save = clone!(
            #[weak(rename_to = window)]
            self,
            move || window.save_size()
        );
        self.imp().size_timer.start(SAVE_DELAY, save);
    }

    fn save_size(&self) {
        let (width, height) = self.default_size();
        let size = Size::new(width, height);
        // The list does not show sizes, so there is no need to tell it.
        if let Err(error) = self.library().store().set_size(self.note_id(), size) {
            log_error("Cannot save the size of a note", &error);
        }
    }
}
