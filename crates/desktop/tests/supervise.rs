//! The service is started again when it ends (S-DESK-005).

use std::time::Duration;

use afe_lock_desktop::{ALREADY_RUNNING, keep_running};

#[test]
fn test_t_desk_037_a_service_that_ends_is_started_again_unless_one_runs() {
    let ended = [Some(1), None, Some(0), Some(i32::from(ALREADY_RUNNING))];
    let mut starts = 0;
    keep_running(
        || {
            starts += 1;
            ended[starts - 1]
        },
        Duration::ZERO,
    );
    assert_eq!(starts, ended.len());
}
