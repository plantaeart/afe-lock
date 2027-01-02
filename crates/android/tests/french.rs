//! What the phone says in French (S-UI-006). Apart from the other tests: the language is the
//! whole program's.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;

use afe_lock_android::*;
use afe_lock_core::Tick;
use afe_lock_desktop::{Request, Service, new_id};

#[test]
fn test_t_and_036_the_notification_is_french_once_french_is_chosen() {
    let folder = std::env::temp_dir().join(format!("afe-lock-french-{}", new_id()));
    let tick = Tick {
        utc: 1_800_000_000,
        offset: 0,
        boot: 1,
        mono: 100,
        synced: false,
    };
    let phone = Phone::new(Vec::new(), Default::default());
    let mut service = Service::open(&folder, phone, tick);
    let french = Request::Set {
        name: "language".into(),
        value: "fr".into(),
    };
    service.handle(french).unwrap();
    let locked = notice(&["Jeu".into()], None, "libre à 18:00", None, None);
    assert_eq!(locked["title"], "Bloqué : Jeu");
    assert_eq!(locked["text"], "Libre à 18:00");
    assert_eq!(
        notice(&[], None, "", None, None)["text"],
        "Rien n'est bloqué"
    );
    let _ = fs::remove_dir_all(&folder);
}
