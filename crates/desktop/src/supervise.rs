//! Starting the service again where the system does not (S-DESK-005 R5).

use std::thread;
use std::time::Duration;

/// How a service ends when another one already runs.
pub const ALREADY_RUNNING: u8 = 3;

/// Starts the service again whenever it ends, until one says another is running. `start`
/// runs it once and gives the code it ended with.
pub fn keep_running(mut start: impl FnMut() -> Option<i32>, pause: Duration) {
    while start() != Some(i32::from(ALREADY_RUNNING)) {
        thread::sleep(pause);
    }
}
