//! Which release is offered as an update (S-UI-005).

use afe_lock_core::{RELEASES, newer};

#[test]
fn test_t_unit_115_only_a_newer_release_is_offered() {
    let at = |version: &str| format!("{RELEASES}/tag/v{version}\n");
    // By number, not by letters.
    assert_eq!(newer(&at("0.10.0"), "0.9.9"), Some("0.10.0".into()));
    assert_eq!(newer(&at("1.0.0"), "0.4.0"), Some("1.0.0".into()));
    assert_eq!(newer(&at("0.4.0"), "0.4.0"), None);
    assert_eq!(newer(&at("0.3.9"), "0.4.0"), None);
    // No release yet leads back to the list; anything else is not a version.
    assert_eq!(newer(RELEASES, "0.4.0"), None);
    assert_eq!(newer(&at("9"), "0.4.0"), None);
    assert_eq!(newer(&at("9.0.0; rm"), "0.4.0"), None);
    assert_eq!(newer(&at("9.0.0/../x"), "0.4.0"), None);
}
