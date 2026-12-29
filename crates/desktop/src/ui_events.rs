//! Event-driven wakeups for background workers (injection, translation,
//! voice, clipboard). A worker calls [`wake`] after it sends on its channel;
//! the closure runs on the GTK main loop and drains the channel there. This
//! replaces the always-on injection and worker pollers; low-frequency UI
//! timers remain.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk4::glib;

use crate::app::KeyboardApp;

thread_local! {
    static APP: RefCell<Weak<RefCell<KeyboardApp>>> = const { RefCell::new(Weak::new()) };
}

/// Remember the running app so main-loop wakeups can reach it without
/// capturing the non-`Send` state in worker threads.
pub(crate) fn register(state: &Rc<RefCell<KeyboardApp>>) {
    APP.with(|slot| *slot.borrow_mut() = Rc::downgrade(state));
}

/// Run `f` with the running app on the main loop thread; does nothing when
/// the window has already been dropped.
pub(crate) fn with_app(f: impl FnOnce(&Rc<RefCell<KeyboardApp>>)) {
    let state = APP.with(|slot| slot.borrow().upgrade());
    if let Some(state) = state {
        f(&state);
    }
}

/// Queue a drain callback on the GTK main loop from any thread. Always
/// deferred through an idle source, never run directly on the calling worker
/// thread (even if the main context has no owner yet), so `with_app` can only
/// read the main thread's registered app.
pub(crate) fn wake(f: impl FnOnce() + Send + 'static) {
    glib::idle_add_once(f);
}
