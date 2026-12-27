// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gtk::glib;

/// A one-shot timer. Starting it again replaces the previous countdown.
#[derive(Debug, Default)]
pub struct Timer(Rc<RefCell<Option<glib::SourceId>>>);

impl Timer {
    pub fn start(&self, delay: Duration, action: impl FnOnce() + 'static) {
        self.cancel();
        let slot = Rc::clone(&self.0);
        let source = glib::timeout_add_local_once(delay, move || {
            slot.take();
            action();
        });
        self.0.replace(Some(source));
    }

    /// Stops the countdown, and returns whether there was one.
    pub fn cancel(&self) -> bool {
        self.0.take().map(glib::SourceId::remove).is_some()
    }
}
