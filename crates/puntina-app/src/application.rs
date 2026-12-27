// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::{Cell, OnceCell, RefCell};
use std::error::Error as _;
use std::ops::ControlFlow;
use std::time::Duration;

use adw::prelude::*;
use adw::subclass::prelude::*;
use gettextrs::gettext;
use gtk::glib::clone;
use gtk::{gio, glib};
use puntina_core::{Note, NoteId, Position, Timestamp};
use puntina_store::{Error, Store};

use crate::config::{self, settings};
use crate::library::Library;
use crate::list_window::ListWindow;
use crate::note_window::NoteWindow;
use crate::preferences_dialog::PreferencesDialog;
use crate::{placement, search_provider};

/// Used by the desktop file that starts Puntina at login.
const AT_LOGIN_OPTION: &str = "at-login";
const PURGE_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Application {
        pub(super) library: OnceCell<Library>,
        pub(super) settings: OnceCell<gio::Settings>,
        pub(super) startup_error: RefCell<Option<Error>>,
        pub(super) notes_shown: Cell<bool>,
        pub(super) at_login: Cell<bool>,
        pub(super) services: RefCell<Vec<gio::RegistrationId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Application {
        const NAME: &'static str = "PuntinaApplication";
        type Type = super::Application;
        type ParentType = adw::Application;
    }

    impl ObjectImpl for Application {}

    impl ApplicationImpl for Application {
        fn handle_local_options(&self, options: &glib::VariantDict) -> ControlFlow<glib::ExitCode> {
            if !options.contains(AT_LOGIN_OPTION) {
                return self.parent_handle_local_options(options);
            }
            let wanted = gio::Settings::new(config::APP_ID).boolean(settings::START_AT_LOGIN);
            // If it is already running, there is nothing to bring back.
            let app = self.obj();
            if !wanted || (app.register(gio::Cancellable::NONE).is_ok() && app.is_remote()) {
                return ControlFlow::Break(glib::ExitCode::SUCCESS);
            }
            self.at_login.set(true);
            ControlFlow::Continue(())
        }

        fn dbus_register(
            &self,
            connection: &gio::DBusConnection,
            object_path: &str,
        ) -> Result<(), glib::Error> {
            self.parent_dbus_register(connection, object_path)?;
            let app = self.obj();
            let mut services = self.services.borrow_mut();
            services.push(placement::register(&app, connection)?);
            services.push(search_provider::register(&app, connection)?);
            Ok(())
        }

        fn dbus_unregister(&self, connection: &gio::DBusConnection, object_path: &str) {
            for service in self.services.take() {
                if let Err(error) = connection.unregister_object(service) {
                    glib::g_warning!(config::LOG_DOMAIN, "Cannot stop a service: {error}");
                }
            }
            self.parent_dbus_unregister(connection, object_path);
        }

        fn startup(&self) {
            self.parent_startup();
            let app = self.obj();
            self.settings.set(gio::Settings::new(config::APP_ID)).expect("startup runs once");

            match Store::open(&glib::user_data_dir().join("puntina/notes.db")) {
                Ok(store) => {
                    self.library.set(Library::new(store)).expect("startup runs once");
                    app.set_up_actions();
                    app.purge_trash();
                    glib::timeout_add_local(
                        PURGE_INTERVAL,
                        clone!(
                            #[weak]
                            app,
                            #[upgrade_or]
                            glib::ControlFlow::Break,
                            move || {
                                app.purge_trash();
                                glib::ControlFlow::Continue
                            }
                        ),
                    );
                }
                Err(error) => {
                    self.startup_error.replace(Some(error));
                }
            }
        }

        fn activate(&self) {
            self.parent_activate();
            let app = self.obj();
            if let Some(error) = self.startup_error.borrow().as_ref() {
                app.report(&gettext("Puntina cannot open your notes"), error);
                return;
            }
            // The first time bring back the notes; after that, show the list. At login
            // there is nothing to show if no note was open.
            let at_login = self.at_login.take();
            let brought_back = !self.notes_shown.replace(true) && app.show_open_notes();
            if !brought_back && !at_login {
                app.show_list();
            }
        }
    }

    impl GtkApplicationImpl for Application {}
    impl AdwApplicationImpl for Application {}
}

glib::wrapper! {
    /// The program: owns the notes and decides which windows are open.
    pub struct Application(ObjectSubclass<imp::Application>)
        @extends adw::Application, gtk::Application, gio::Application,
        @implements gio::ActionGroup, gio::ActionMap;
}

impl Application {
    pub fn new() -> Self {
        let app: Self = glib::Object::builder()
            .property("application-id", config::APP_ID)
            .property("resource-base-path", "/io/github/costaindustries_source/Puntina")
            .build();
        app.add_main_option(
            AT_LOGIN_OPTION,
            glib::Char::from(b'\0'),
            glib::OptionFlags::HIDDEN,
            glib::OptionArg::None,
            "Bring back the notes, if the user wants them at login",
            None,
        );
        app
    }

    fn library(&self) -> &Library {
        self.imp().library.get().expect("actions exist only if the notes were opened")
    }

    fn settings(&self) -> &gio::Settings {
        self.imp().settings.get().expect("settings are set at startup")
    }

    fn set_up_actions(&self) {
        self.add_action_entries([
            gio::ActionEntry::builder("new-note")
                .activate(|app: &Self, _, _| app.new_note())
                .build(),
            gio::ActionEntry::builder("show-list")
                .activate(|app: &Self, _, _| {
                    app.show_list();
                })
                .build(),
            gio::ActionEntry::builder("preferences")
                .activate(|app: &Self, _, _| app.show_preferences())
                .build(),
            gio::ActionEntry::builder("about")
                .activate(|app: &Self, _, _| app.show_about())
                .build(),
            gio::ActionEntry::builder("quit")
                .activate(|app: &Self, _, _| {
                    // When the computer is slow, this request can overtake what the user
                    // has just typed. Waiting for a quiet moment lets the text in first.
                    glib::idle_add_local_full(
                        glib::Priority::LOW,
                        clone!(
                            #[weak]
                            app,
                            #[upgrade_or]
                            glib::ControlFlow::Break,
                            move || {
                                app.quit_safely();
                                glib::ControlFlow::Break
                            }
                        ),
                    );
                })
                .build(),
        ]);
        self.set_accels_for_action("app.new-note", &["<Control>n"]);
        self.set_accels_for_action("app.show-list", &["<Control>l"]);
        self.set_accels_for_action("app.preferences", &["<Control>comma"]);
        self.set_accels_for_action("app.quit", &["<Control>q"]);
        self.set_accels_for_action("window.close", &["<Control>w"]);
        self.set_accels_for_action("win.search", &["<Control>f"]);
    }

    fn new_note(&self) {
        let color = self.settings().string(settings::DEFAULT_COLOR).parse().unwrap_or_default();
        let pinned = self.settings().boolean(settings::PIN_NEW_NOTES);
        match self.library().edit(|store| store.create(color, pinned, Timestamp::now())) {
            Ok(note) => NoteWindow::new(self, self.library(), &note).present(),
            Err(error) => self.report(&gettext("The note could not be created"), &error),
        }
    }

    /// Shows a note, opening its window if needed.
    pub fn open_note(&self, id: NoteId) {
        if self.imp().library.get().is_none() {
            // It explains why there are no notes.
            self.activate();
            return;
        }
        if let Some(window) = self.note_window(id) {
            window.present();
            return;
        }
        let opened = self.library().edit(|store| {
            store.set_open(id, true)?;
            store.get(id)
        });
        match opened {
            Ok(note) => NoteWindow::new(self, self.library(), &note).present(),
            Err(error) => self.report(&gettext("The note could not be opened"), &error),
        }
    }

    /// Moves a note to the trash, and returns whether it worked.
    pub fn trash_note(&self, id: NoteId) -> bool {
        // Text typed a moment ago may still be waiting to be saved.
        if self.note_window(id).is_some_and(|window| !window.flush()) {
            return false;
        }
        match self.library().edit(|store| store.trash(id, Timestamp::now())) {
            Ok(()) => true,
            Err(error) => {
                self.report(&gettext("The note could not be moved to the trash"), &error);
                false
            }
        }
    }

    /// Takes a note out of the trash, and back on screen if it was there.
    pub fn restore_note(&self, id: NoteId) {
        match self.library().edit(|store| store.restore(id)) {
            Ok(note) if note.open => self.open_note(id),
            Ok(_) => {}
            Err(error) => self.report(&gettext("The note could not be restored"), &error),
        }
    }

    fn note_window(&self, id: NoteId) -> Option<NoteWindow> {
        self.note_windows().find(|window| window.note_id() == id)
    }

    fn note_windows(&self) -> impl Iterator<Item = NoteWindow> + use<> {
        self.windows().into_iter().filter_map(|window| window.downcast().ok())
    }

    /// Opens the notes that were on screen last time. Returns whether there were any.
    fn show_open_notes(&self) -> bool {
        let notes = match self.library().store().list() {
            Ok(notes) => notes,
            Err(error) => {
                self.report(&gettext("Puntina cannot read your notes"), &error);
                return false;
            }
        };
        let mut any = false;
        for note in notes.iter().filter(|note| note.open) {
            // A search result may have opened it already.
            if self.note_window(note.id).is_none() {
                NoteWindow::new(self, self.library(), note).present();
            }
            any = true;
        }
        any
    }

    fn show_list(&self) -> ListWindow {
        let window = self.windows().into_iter().find_map(|w| w.downcast::<ListWindow>().ok());
        let window =
            window.unwrap_or_else(|| ListWindow::new(self, self.library(), self.settings()));
        window.present();
        window
    }

    /// Shows the notes that contain some words in the list.
    pub fn show_search(&self, query: &str) {
        if self.imp().library.get().is_some() {
            self.show_list().search(query);
        } else {
            // It explains why there are no notes.
            self.activate();
        }
    }

    /// The notes that contain some words, for searches made outside the application.
    pub fn search(&self, query: &str) -> Vec<Note> {
        let Some(library) = self.imp().library.get() else { return Vec::new() };
        library.store().search(query).unwrap_or_else(|error| {
            log_error("Cannot search the notes", &error);
            Vec::new()
        })
    }

    /// A note that is not in the trash.
    pub fn note(&self, id: NoteId) -> Option<Note> {
        self.imp().library.get()?.store().get(id).ok()
    }

    /// The note shown by the window with the given D-Bus path.
    pub fn note_at(&self, window_path: &str) -> Option<Note> {
        self.note(self.note_window_at(window_path)?.note_id())
    }

    /// Remembers where the user left the window with the given D-Bus path.
    pub fn save_position(&self, window_path: &str, position: &Position) -> Result<(), Error> {
        match self.note_window_at(window_path) {
            // The windows do not show positions, so there is no need to tell them.
            Some(window) => self.library().store().set_position(window.note_id(), position),
            // Closed in the meantime.
            None => Ok(()),
        }
    }

    /// Tells the GNOME Shell extension that a note was pinned or released.
    pub fn placement_changed(&self, window: &NoteWindow) {
        let (Some(connection), Some(path)) = (self.dbus_connection(), self.window_path(window))
        else {
            return;
        };
        if let Err(error) = placement::emit_changed(&connection, &path) {
            glib::g_warning!(config::LOG_DOMAIN, "Cannot reach the extension: {error}");
        }
    }

    fn note_window_at(&self, window_path: &str) -> Option<NoteWindow> {
        self.note_windows().find(|window| self.window_path(window).as_deref() == Some(window_path))
    }

    /// The D-Bus path that GTK gives to a window, and tells GNOME Shell too.
    fn window_path(&self, window: &NoteWindow) -> Option<String> {
        let id = ApplicationWindowExt::id(window);
        self.dbus_object_path().map(|path| format!("{path}/window/{id}"))
    }

    fn show_preferences(&self) {
        // Inside a note there is no room for it: there it gets its own window.
        let list = self.active_window().and_downcast::<ListWindow>();
        PreferencesDialog::new(self.settings()).present(list.as_ref());
    }

    fn show_about(&self) {
        let dialog = adw::AboutDialog::builder()
            .application_name("Puntina")
            .application_icon(config::APP_ID)
            .version(config::VERSION)
            .developer_name("costaindustries-source")
            .website("https://github.com/costaindustries-source/puntina")
            .issue_url("https://github.com/costaindustries-source/puntina/issues")
            .license_type(gtk::License::Gpl30)
            .build();
        dialog.present(self.active_window().as_ref());
    }

    /// Quits leaving the open notes marked as such, so that they come back.
    fn quit_safely(&self) {
        // Not `all`, which would stop at the first failure.
        let saved = self.note_windows().fold(true, |saved, window| window.flush() && saved);
        if saved {
            self.quit();
        }
    }

    fn purge_trash(&self) {
        let days = u64::try_from(self.settings().int(settings::TRASH_DAYS)).unwrap_or(0);
        if days == 0 {
            return;
        }
        let limit = Timestamp::now().minus(Duration::from_secs(days * 24 * 60 * 60));
        // Not worth interrupting the user: it is tried again later.
        if let Err(error) = self.library().edit(|store| store.purge_trashed_before(limit)) {
            log_error("Cannot empty the trash", &error);
        }
    }

    /// Tells the user that something failed, and logs the details.
    fn report(&self, heading: &str, error: &Error) {
        log_error(heading, error);
        let body = match error {
            Error::NewerSchema { .. } => {
                gettext("They were saved by a newer version of Puntina. Update it and try again.")
            }
            _ => describe(error),
        };
        let dialog = adw::AlertDialog::new(Some(heading), Some(&body));
        dialog.add_response("close", &gettext("Close"));
        // Without other windows, only this keeps the program running.
        let hold = RefCell::new(Some(self.hold()));
        dialog.connect_response(None, move |_, _| drop(hold.take()));
        dialog.present(self.active_window().and_downcast::<ListWindow>().as_ref());
    }
}

/// The error with all its causes.
fn describe(error: &Error) -> String {
    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text = format!("{text}: {cause}");
        source = cause.source();
    }
    text
}

pub fn log_error(context: &str, error: &Error) {
    glib::g_warning!(config::LOG_DOMAIN, "{context}: {}", describe(error));
}
