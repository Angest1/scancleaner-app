//! Process-wide request to stop cleaning. Checked only BETWEEN items, so the current one always
//! finishes. Set once, when the app is leaving; it is never cleared.

use std::sync::atomic::{AtomicBool, Ordering};

static STOP: AtomicBool = AtomicBool::new(false);

pub const STOPPED_DETAIL: &str = "[[errors.stoppedOnExit]]";

pub fn request() {
    STOP.store(true, Ordering::SeqCst);
}

pub fn requested() -> bool {
    STOP.load(Ordering::SeqCst)
}
