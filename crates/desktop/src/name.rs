//! The names this program goes by. A try-out copy, which a debug build is, has its own, so
//! it runs beside the app in use and touches nothing of it (S-DESK-004 R10).

use std::sync::atomic::{AtomicBool, Ordering};

use crate::desk::{APP_WINDOW, BLOCK_WINDOW, WARNING_WINDOW};

static TRY_OUT: AtomicBool = AtomicBool::new(false);

/// Makes this program the try-out copy. Called before anything asks for a name.
pub fn try_out() {
    TRY_OUT.store(true, Ordering::Relaxed);
}

pub fn is_try_out() -> bool {
    TRY_OUT.load(Ordering::Relaxed)
}

/// In the names of files, folders and units.
pub fn slug() -> &'static str {
    if is_try_out() {
        "afe-lock-test"
    } else {
        "afe-lock"
    }
}

/// What the user reads.
pub fn title() -> &'static str {
    if is_try_out() {
        "AFE lock TEST"
    } else {
        "AFE lock"
    }
}

/// The class of one of this program's windows, given the one the app in use has.
pub fn class(window: &'static str) -> &'static str {
    if !is_try_out() {
        return window;
    }
    match window {
        APP_WINDOW => "afe-lock-test",
        BLOCK_WINDOW => "afe-lock-test-blocked",
        WARNING_WINDOW => "afe-lock-test-warning",
        other => other,
    }
}
