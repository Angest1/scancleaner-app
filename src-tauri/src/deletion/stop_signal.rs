//! Process-wide request to stop cleaning. Checked only BETWEEN items, so the current one always
//! finishes. Set once, when the app is leaving; it is never cleared.

use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);

pub const STOPPED_DETAIL: &str = "Detenido antes de este elemento al salir de la app.";

pub fn request() {
    STOP.store(true, Ordering::SeqCst);
}

pub fn requested() -> bool {
    STOP.load(Ordering::SeqCst)
}
