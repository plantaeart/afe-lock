//! The ready-made Focus and the kinds of apps (S-UI-005).

use std::collections::BTreeSet;

use afe_lock_core::*;

fn app(id: &str) -> App {
    App {
        platform: Platform::Phone,
        id: id.into(),
    }
}

#[test]
fn test_t_unit_114_ready_made_focus_group_the_well_known_apps() {
    let kinds = [
        ("com.instagram.android", "Instagram", Some(AppKind::Social)),
        ("com.facebook.orca", "Messenger", Some(AppKind::Messaging)),
        ("com.whatsapp", "WhatsApp", Some(AppKind::Messaging)),
        (
            "com.google.android.youtube",
            "YouTube",
            Some(AppKind::Video),
        ),
        ("com.valvesoftware.Steam", "Steam", Some(AppKind::Games)),
        (
            "com.amazon.mShop.android.shopping",
            "Amazon",
            Some(AppKind::Shopping),
        ),
        (
            "com.google.android.apps.magazines",
            "Google News",
            Some(AppKind::News),
        ),
        (
            "com.google.android.apps.youtube.music",
            "YouTube Music",
            None,
        ),
        ("com.google.android.dialer", "Phone", None),
        ("org.gnome.Calculator", "Calculator", None),
    ];
    for (id, name, kind) in kinds {
        assert_eq!(kind_of(id, name), kind, "{id}");
    }

    let apps = [
        (app("insta"), AppKind::Social),
        (app("tok"), AppKind::Social),
        (app("chat"), AppKind::Messaging),
    ];
    let [work, study, wind] = &READY;
    let names = |groups: Vec<Group>| groups.into_iter().map(|g| (g.id, g.apps.len()));
    assert!(names(work.groups(&apps)).eq([("ready-social".to_owned(), 2)]));
    assert!(names(study.groups(&apps)).eq([
        ("ready-social".to_owned(), 2),
        ("ready-messaging".to_owned(), 1)
    ]));

    let session = work.session(BTreeSet::from(["ready-social".into()]), Devices::This);
    assert_eq!(
        (session.name.as_str(), session.stop),
        ("Pomodoro Work", None)
    );
    let times = |mode| match mode {
        Mode::Pomodoro {
            work, short_break, ..
        } => Some((work, short_break)),
        _ => None,
    };
    assert_eq!(
        [times(work.mode), times(study.mode)],
        [Some((25, 5)), Some((50, 10))]
    );
    assert_eq!(wind.mode, Mode::Stopwatch);
}
