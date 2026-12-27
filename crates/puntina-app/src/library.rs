// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::OnceCell;
use std::sync::LazyLock;

use gtk::glib;
use gtk::glib::subclass::Signal;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use puntina_store::{Error, Store};

mod imp {
    use super::*;

    #[derive(Debug, Default)]
    pub struct Library {
        pub(super) store: OnceCell<Store>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Library {
        const NAME: &'static str = "PuntinaLibrary";
        type Type = super::Library;
    }

    impl ObjectImpl for Library {
        fn signals() -> &'static [Signal] {
            static SIGNALS: LazyLock<Vec<Signal>> =
                LazyLock::new(|| vec![Signal::builder("changed").build()]);
            &SIGNALS
        }
    }
}

glib::wrapper! {
    /// The notes of the user, shared by every window.
    ///
    /// It emits `changed` after each edit, so that windows can show the new state.
    pub struct Library(ObjectSubclass<imp::Library>);
}

impl Library {
    pub fn new(store: Store) -> Self {
        let library: Self = glib::Object::new();
        library.imp().store.set(store).expect("the store is set only here");
        library
    }

    /// Access without telling the other windows: to read, or for changes that
    /// they do not show.
    pub fn store(&self) -> &Store {
        self.imp().store.get().expect("the store is set by the constructor")
    }

    /// Changes something and, if it worked, tells every window.
    pub fn edit<T>(&self, change: impl FnOnce(&Store) -> Result<T, Error>) -> Result<T, Error> {
        let result = change(self.store())?;
        self.emit_by_name::<()>("changed", &[]);
        Ok(result)
    }

    pub fn connect_changed(&self, callback: impl Fn() + 'static) -> glib::SignalHandlerId {
        self.connect_local("changed", false, move |_| {
            callback();
            None
        })
    }
}
