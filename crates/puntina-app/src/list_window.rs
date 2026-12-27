// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::{OnceCell, RefCell};

use adw::prelude::*;
use adw::subclass::prelude::*;
use gettextrs::{gettext, ngettext};
use gtk::glib::clone;
use gtk::{gio, glib};
use puntina_core::{Note, NoteId};

use crate::application::{Application, log_error};
use crate::config::settings;
use crate::extension;
use crate::library::Library;
use crate::note_row::NoteRow;

mod imp {
    use super::*;

    #[derive(Debug, Default, gtk::CompositeTemplate)]
    #[template(resource = "/io/github/costaindustries_source/Puntina/ui/list-window.ui")]
    pub struct ListWindow {
        #[template_child]
        pub(super) toasts: TemplateChild<adw::ToastOverlay>,
        #[template_child]
        pub(super) extension_banner: TemplateChild<adw::Banner>,
        #[template_child]
        pub(super) search_bar: TemplateChild<gtk::SearchBar>,
        #[template_child]
        pub(super) search_entry: TemplateChild<gtk::SearchEntry>,
        #[template_child]
        pub(super) pages: TemplateChild<gtk::Stack>,
        #[template_child]
        pub(super) notes: TemplateChild<gtk::ListView>,
        #[template_child]
        pub(super) trash_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub(super) trash_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) trash_hint: TemplateChild<gtk::Label>,
        #[template_child]
        pub(super) trash_pages: TemplateChild<gtk::Stack>,
        #[template_child]
        pub(super) trashed: TemplateChild<gtk::ListView>,

        pub(super) library: OnceCell<Library>,
        pub(super) library_handler: RefCell<Option<glib::SignalHandlerId>>,
        pub(super) extension_watch: RefCell<Option<gio::SignalSubscription>>,
        pub(super) notes_model: OnceCell<gio::ListStore>,
        pub(super) trashed_model: OnceCell<gio::ListStore>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for ListWindow {
        const NAME: &'static str = "PuntinaListWindow";
        type Type = super::ListWindow;
        type ParentType = adw::ApplicationWindow;

        fn class_init(class: &mut Self::Class) {
            class.bind_template();
        }

        fn instance_init(object: &glib::subclass::InitializingObject<Self>) {
            object.init_template();
        }
    }

    impl ObjectImpl for ListWindow {
        fn dispose(&self) {
            self.extension_watch.take();
            if let (Some(library), Some(handler)) =
                (self.library.get(), self.library_handler.take())
            {
                library.disconnect(handler);
            }
        }
    }

    impl WidgetImpl for ListWindow {}
    impl WindowImpl for ListWindow {}
    impl ApplicationWindowImpl for ListWindow {}
    impl AdwApplicationWindowImpl for ListWindow {}
}

glib::wrapper! {
    /// Every note, on screen or not, and the trash.
    pub struct ListWindow(ObjectSubclass<imp::ListWindow>)
        @extends adw::ApplicationWindow, gtk::ApplicationWindow, gtk::Window, gtk::Widget,
        @implements gio::ActionGroup, gio::ActionMap, gtk::Accessible, gtk::Buildable,
                    gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
}

impl ListWindow {
    pub fn new(app: &Application, library: &Library, settings: &gio::Settings) -> Self {
        let window: Self = glib::Object::builder().property("application", app).build();
        let imp = window.imp();
        imp.library.set(library.clone()).expect("the library is set only here");
        window.set_up_actions();

        let delete = gettext("Move to Trash");
        let model = set_up_list(&imp.notes, move || {
            NoteRow::new("user-trash-symbolic", &delete, "win.trash-note")
        });
        imp.notes_model.set(model).expect("the model is set only here");
        let restore = gettext("Restore");
        let model = set_up_list(&imp.trashed, move || {
            NoteRow::new("edit-undo-symbolic", &restore, "win.restore-note")
        });
        imp.trashed_model.set(model).expect("the model is set only here");

        imp.notes.connect_activate(clone!(
            #[weak]
            app,
            move |list, position| {
                let item = list.model().and_then(|model| model.item(position));
                if let Some(note) = item.and_downcast::<glib::BoxedAnyObject>() {
                    let id = note.borrow::<Note>().id;
                    app.open_note(id);
                }
            }
        ));
        imp.search_entry.connect_search_changed(clone!(
            #[weak]
            window,
            move |_| window.refresh()
        ));

        settings.connect_changed(
            Some(settings::TRASH_DAYS),
            clone!(
                #[weak]
                window,
                move |settings, _| window.show_trash_hint(settings)
            ),
        );
        window.show_trash_hint(settings);

        let handler = library.connect_changed(clone!(
            #[weak]
            window,
            move || window.refresh()
        ));
        imp.library_handler.replace(Some(handler));
        window.refresh();
        if let Some(connection) = app.dbus_connection() {
            window.watch_extension(&connection);
        }
        window
    }

    /// Shows only the notes that contain some words.
    pub fn search(&self, query: &str) {
        let imp = self.imp();
        imp.search_bar.set_search_mode(true);
        imp.search_entry.set_text(query);
        imp.search_entry.grab_focus();
        // Typing goes on after the words, instead of replacing them.
        imp.search_entry.set_position(-1);
    }

    /// Without the extension the pin does nothing: say so, and offer the remedy.
    fn watch_extension(&self, connection: &gio::DBusConnection) {
        let imp = self.imp();
        let watch = extension::connect_changed(
            connection,
            clone!(
                #[weak(rename_to = window)]
                self,
                #[strong]
                connection,
                move || window.check_extension(&connection)
            ),
        );
        imp.extension_watch.replace(Some(watch));
        imp.extension_banner.connect_button_clicked(clone!(
            #[weak(rename_to = window)]
            self,
            #[strong]
            connection,
            move |_| {
                let connection = connection.clone();
                glib::spawn_future_local(async move {
                    extension::turn_on(&connection).await;
                    window.check_extension(&connection);
                });
            }
        ));
        self.check_extension(connection);
    }

    fn check_extension(&self, connection: &gio::DBusConnection) {
        let connection = connection.clone();
        glib::spawn_future_local(clone!(
            #[weak(rename_to = window)]
            self,
            async move {
                let banner = &window.imp().extension_banner;
                let problem = extension::problem(&connection).await;
                if let Some(problem) = &problem {
                    banner.set_title(&problem.message);
                    banner.set_button_label(problem.remedy.as_deref());
                }
                banner.set_revealed(problem.is_some());
            }
        ));
    }

    fn library(&self) -> &Library {
        self.imp().library.get().expect("the library is set by the constructor")
    }

    fn app(&self) -> Option<Application> {
        self.application().and_downcast()
    }

    fn set_up_actions(&self) {
        let with_id = |name: &str, action: fn(&Self, NoteId)| {
            gio::ActionEntry::builder(name)
                .parameter_type(Some(glib::VariantTy::INT64))
                .activate(move |window: &Self, _, parameter| {
                    if let Some(id) = parameter.and_then(glib::Variant::get::<i64>) {
                        action(window, NoteId::new(id));
                    }
                })
                .build()
        };
        self.add_action_entries([
            with_id("trash-note", Self::trash_note),
            with_id("restore-note", |window, id| {
                if let Some(app) = window.app() {
                    app.restore_note(id);
                }
            }),
            gio::ActionEntry::builder("empty-trash")
                .activate(|window: &Self, _, _| window.confirm_empty_trash())
                .build(),
            gio::ActionEntry::builder("search")
                .activate(|window: &Self, _, _| {
                    window.imp().search_bar.set_search_mode(true);
                    window.imp().search_entry.grab_focus();
                })
                .build(),
        ]);
    }

    /// Reads everything again. Notes are few and small, and the lists create rows
    /// only for what is visible, so this is simpler than tracking each change.
    fn refresh(&self) {
        let imp = self.imp();
        let store = self.library().store();
        let query = imp.search_entry.text();
        let searching = !query.trim().is_empty();

        match if searching { store.search(&query) } else { store.list() } {
            Ok(notes) => {
                imp.pages.set_visible_child_name(match (notes.is_empty(), searching) {
                    (false, _) => "notes",
                    (true, true) => "no-results",
                    (true, false) => "empty",
                });
                fill(imp.notes_model.get(), notes);
            }
            Err(error) => log_error("Cannot read the notes", &error),
        }
        match store.list_trashed() {
            Ok(notes) => {
                imp.trash_button.set_visible(!notes.is_empty());
                imp.trash_label
                    .set_label(&gettext("Trash (%d)").replace("%d", &notes.len().to_string()));
                imp.trash_pages.set_visible_child_name(if notes.is_empty() {
                    "empty"
                } else {
                    "trashed"
                });
                self.set_action_enabled("empty-trash", !notes.is_empty());
                fill(imp.trashed_model.get(), notes);
            }
            Err(error) => log_error("Cannot read the trash", &error),
        }
    }

    fn set_action_enabled(&self, name: &str, enabled: bool) {
        if let Some(action) = self.lookup_action(name).and_downcast::<gio::SimpleAction>() {
            action.set_enabled(enabled);
        }
    }

    fn show_trash_hint(&self, settings: &gio::Settings) {
        let days = settings.int(settings::TRASH_DAYS).unsigned_abs();
        let hint = if days == 0 {
            gettext("Notes stay here until you empty the trash")
        } else {
            ngettext(
                "Notes are deleted forever after %d day",
                "Notes are deleted forever after %d days",
                days,
            )
            .replace("%d", &days.to_string())
        };
        self.imp().trash_hint.set_label(&hint);
    }

    fn trash_note(&self, id: NoteId) {
        let Some(app) = self.app() else { return };
        if !app.trash_note(id) {
            return;
        }
        let toast = adw::Toast::new(&gettext("Note moved to the trash"));
        toast.set_button_label(Some(&gettext("Undo")));
        toast.connect_button_clicked(move |_| app.restore_note(id));
        self.imp().toasts.add_toast(toast);
    }

    fn confirm_empty_trash(&self) {
        let dialog = adw::AlertDialog::new(
            Some(&gettext("Empty the Trash?")),
            Some(&gettext("The notes in the trash will be deleted forever.")),
        );
        dialog.add_responses(&[("cancel", &gettext("Cancel")), ("empty", &gettext("Empty"))]);
        dialog.set_response_appearance("empty", adw::ResponseAppearance::Destructive);
        dialog.set_default_response(Some("cancel"));
        dialog.set_close_response("cancel");
        dialog.connect_response(
            Some("empty"),
            clone!(
                #[weak(rename_to = window)]
                self,
                move |_, _| {
                    if let Err(error) = window.library().edit(|store| store.empty_trash()) {
                        log_error("Cannot empty the trash", &error);
                        let message = gettext("The trash could not be emptied");
                        window.imp().toasts.add_toast(adw::Toast::new(&message));
                    }
                }
            ),
        );
        dialog.present(Some(self));
    }
}

/// Makes a list show notes using the rows created by `new_row`.
fn set_up_list(list: &gtk::ListView, new_row: impl Fn() -> NoteRow + 'static) -> gio::ListStore {
    let factory = gtk::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        if let Some(item) = item.downcast_ref::<gtk::ListItem>() {
            item.set_child(Some(&new_row()));
        }
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk::ListItem>() else { return };
        let row = item.child().and_downcast::<NoteRow>();
        let note = item.item().and_downcast::<glib::BoxedAnyObject>();
        if let (Some(row), Some(note)) = (row, note) {
            let note = note.borrow::<Note>();
            row.show(&note);
            item.set_accessible_label(&note.title().unwrap_or_else(|| gettext("Empty Note")));
        }
    });
    let model = gio::ListStore::new::<glib::BoxedAnyObject>();
    list.set_factory(Some(&factory));
    list.set_model(Some(&gtk::NoSelection::new(Some(model.clone()))));
    model
}

fn fill(model: Option<&gio::ListStore>, notes: Vec<Note>) {
    if let Some(model) = model {
        let items: Vec<_> = notes.into_iter().map(glib::BoxedAnyObject::new).collect();
        model.splice(0, model.n_items(), &items);
    }
}
