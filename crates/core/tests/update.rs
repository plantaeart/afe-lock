//! Which release is offered as an update (S-UI-005).

use afe_lock_core::{RELEASES, Update, newer};

#[test]
fn test_t_unit_116_what_shows_follows_each_check_and_keeps_what_was_found() {
    let out = || Some(Update::Out("9.0.0".into()));
    assert_eq!(Update::checking(None), Some(Update::Checking));
    assert_eq!(
        Update::checking(Some(Update::Latest)),
        Some(Update::Checking)
    );
    // A release already found stays offered while it is asked again.
    assert_eq!(Update::checking(out()), out());

    let found = || Ok(Some("9.0.0".to_owned()));
    let checking = || Some(Update::Checking);
    assert_eq!(Update::checked(checking(), found()), out().unwrap());
    assert_eq!(Update::checked(checking(), Ok(None)), Update::Latest);
    let failed = Update::checked(checking(), Err("no network".into()));
    assert_eq!(failed, Update::Failed("Could not check: no network".into()));
    assert_eq!(
        Update::checked(out(), Err("no network".into())),
        out().unwrap()
    );
    assert_eq!(Update::checked(out(), Ok(None)), out().unwrap());
    let done = Update::Done("9.0.0".into());
    assert_eq!(Update::checked(Some(done.clone()), found()), done);
}

#[test]
fn test_t_unit_117_the_header_offers_a_release_saying_what_it_would_do() {
    let offered = |update: Update| (update.version().map(str::to_owned), update.action());
    let version = || Some("9.0.0".to_owned());
    assert_eq!(
        offered(Update::Out("9.0.0".into())),
        (version(), Some("Update"))
    );
    assert_eq!(
        offered(Update::Busy("9.0.0".into())),
        (version(), Some("Updating..."))
    );
    assert_eq!(
        offered(Update::Done("9.0.0".into())),
        (version(), Some("Restart"))
    );
    for quiet in [
        Update::Checking,
        Update::Latest,
        Update::Failed("no".into()),
    ] {
        assert_eq!(offered(quiet), (None, None));
    }
}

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
