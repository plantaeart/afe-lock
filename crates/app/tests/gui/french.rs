//! The window in French (S-UI-006). Apart from the other tests: the language is the whole
//! program's.

#![cfg(any(target_os = "linux", windows))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "../common/ui.rs"]
mod ui;

use std::sync::{Mutex, MutexGuard, PoisonError};

use afe_lock_core::words::{self, set_device};
use afe_lock_core::*;
use afe_lock_desktop::Request;
use afe_lock_ui::screens::{Action, Backend as _, Section, hour_words};
use chrono::{NaiveTime, Weekday};
use gpui_kit::{px, size};
use ui::*;

/// One language at a time: these tests share it.
fn alone() -> MutexGuard<'static, ()> {
    static ONE: Mutex<()> = Mutex::new(());
    let one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    // A French Canadian computer, so that "System" says French here.
    set_device("fr-CA".into());
    one
}

fn choose(ui: &mut Ui, language: Language) {
    ui.screens.update_in(&mut ui.cx, |screens, window, cx| {
        screens
            .backend_mut()
            .run(Action::SetLanguage(language))
            .unwrap();
        screens.refresh(window, cx);
    });
    ui.cx.run_until_parked();
}

/// Started again on the same data.
fn again(ui: Ui) -> Ui {
    let folder = Folder(ui.folder.0.clone());
    std::mem::forget(ui.folder);
    Ui::on(folder, &[], true, 4000.)
}

/// English on screen, whatever the device.
fn english(set_up: &[Request]) -> Ui {
    let mut ui = Ui::new(set_up);
    choose(&mut ui, Language::English);
    ui
}

#[test]
fn test_t_gui_137_settings_offers_each_language_with_its_flag() {
    let _one = alone();
    let mut ui = english(&[]);
    ui.go(Section::Settings);
    for id in ["language-0", "language-1", "language-2"] {
        assert!(ui.shows(id), "{id}");
    }
    assert!(!ui.shows("flag-language-0"), "System is no country's");
    assert!(ui.shows("flag-language-1") && ui.shows("flag-language-2"));
    let language = ui.cx.debug_bounds("language-0").unwrap();
    let hours = ui.cx.debug_bounds("hours-0").unwrap();
    assert!(language.bottom() < hours.top());
    ui.click("language-2");
    assert_eq!(ui.model().language, Language::French);
    ui.click("language-0");
    assert_eq!(ui.model().language, Language::System);
}

#[test]
fn test_t_gui_138_system_follows_the_device() {
    let _one = alone();
    for device in ["fr-FR", "fr-CA", "fr_BE.UTF-8", "FR"] {
        assert_eq!(Language::System.code(Some(device)), "fr", "{device}");
    }
    for device in [Some("de-DE"), Some("frr"), Some(""), None] {
        assert_eq!(Language::System.code(device), "en", "{device:?}");
    }
    let _ui = Ui::new(&[]);
    assert_eq!(tr!("common.save"), "Enregistrer");
}

#[test]
fn test_t_gui_139_choosing_french_says_everything_in_it_and_keeps_it() {
    let _one = alone();
    let mut ui = english(&work());
    ui.go(Section::Settings);
    ui.click("language-2");
    assert_eq!(tr!("common.save"), "Enregistrer");
    // A refusal from the service.
    let refusal = ui
        .wire
        .service
        .lock()
        .unwrap()
        .handle(Request::DeleteGroup("games".into()))
        .unwrap_err();
    assert_eq!(refusal, "Utilisé par le profil Work");
    // What the warning and block screens say.
    let free = afe_lock_app::view::free_words(None, false);
    assert_eq!(free, "jusqu'à l'arrêt de la session");

    words::speak(Language::English);
    let mut ui = again(ui);
    assert_eq!(ui.model().language, Language::French);
    assert_eq!(tr!("common.save"), "Enregistrer");
}

#[test]
fn test_t_gui_140_days_counts_and_times_are_french_and_hours_stay() {
    let _one = alone();
    let mut ui = locked(|_| {});
    choose(&mut ui, Language::English);
    assert_eq!(ui.model().locks[0].left, "2 h left");
    choose(&mut ui, Language::French);
    assert_eq!(ui.model().locks[0].left, "2 h restantes");
    assert_eq!(words::day(Weekday::Mon), "lun.");
    assert_eq!(words::day_letters(), ["L", "M", "M", "J", "V", "S", "D"]);
    assert_eq!(words::plural("setup.chosen", 1), "1 choisie");
    assert_eq!(words::plural("setup.chosen", 2), "2 choisies");
    let nine = NaiveTime::from_hms_opt(21, 0, 0).unwrap();
    assert_eq!(hour_words(nine, false), "21:00");
}

#[test]
fn test_t_gui_141_a_name_the_app_gave_is_kept_in_its_language() {
    let _one = alone();
    let mut ui = english(&[]);
    let add = |ui: &mut Ui| {
        ui.go(Section::Groups);
        ui.click("new-group");
        ui.click("next");
        ui.click("group-apps-0");
        ui.click("next");
        ui.click("create");
    };
    choose(&mut ui, Language::French);
    add(&mut ui);
    choose(&mut ui, Language::English);
    add(&mut ui);
    let mut names: Vec<String> = ui.model().groups.iter().map(|g| g.name.clone()).collect();
    names.sort();
    assert_eq!(names, ["Group 1", "Groupe 1"]);
}

#[test]
fn test_t_gui_142_a_text_fields_menu_is_french() {
    let _one = alone();
    // The library's own words, as its menu asks for them.
    let said = |key| gpui_kit::component::_rust_i18n_translate("fr", key).into_owned();
    assert_eq!(
        ["Input.Cut", "Input.Copy", "Input.Paste", "Input.Select All"].map(said),
        ["Couper", "Copier", "Coller", "Tout sélectionner"]
    );
}

#[test]
fn test_t_gui_144_french_fits_a_phone_wide_window() {
    let _one = alone();
    let mut ui = english(&work());
    choose(&mut ui, Language::French);
    ui.cx.simulate_resize(size(px(360.), px(4000.)));
    let fits = |ui: &mut Ui, ids: &[&'static str]| {
        for &id in ids {
            ui.cx.run_until_parked();
            let at = ui.cx.debug_bounds(id).unwrap_or_else(|| panic!("{id}"));
            assert!(at.left() >= px(0.) && at.right() <= px(360.), "{id} {at:?}");
        }
    };
    fits(&mut ui, &["nav-bottom-0", "nav-bottom-4", "lock-now-0"]);
    ui.click("lock-now-0");
    fits(&mut ui, &["lock-for-0", "lock-for-3", "lock-0", "lock-1"]);
    ui.click("lock-0");
    ui.go(Section::Profiles);
    ui.click("new-profile");
    fits(&mut ui, &["cancel", "next"]);
    ui.go(Section::Settings);
    fits(
        &mut ui,
        &["language-2", "hours-1", "export", "import", "mode-2"],
    );
}
