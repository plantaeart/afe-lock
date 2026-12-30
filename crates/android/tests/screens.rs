//! What the phone needs and how its screens say it (S-AND-005, S-AND-003).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use afe_lock_ui::base;
use afe_lock_ui::design::Look;
use afe_lock_ui::screens::fake::{Fake, Scenario};
use afe_lock_ui::screens::{Backend as _, Brand, Model, Permission, Screens, Section, steps};
use gpui_kit::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

/// The screens with made-up data on a phone.
struct Ui {
    screens: Entity<Screens<Fake>>,
    cx: VisualTestContext,
}

impl Ui {
    fn new(backend: Fake) -> Ui {
        let mut cx = TestAppContext::single();
        cx.update(|cx| {
            gpui_kit::init(cx);
            base::apply(Look::default(), false, false, cx);
            cx.set_reduce_motion(true);
        });
        let mut screens = None;
        let window = cx.add_window(|window, cx| {
            let view = cx.new(|cx| Screens::new(backend, window, cx));
            screens = Some(view.clone());
            gpui_kit::base::Root::new(view, window, cx)
        });
        let cx = VisualTestContext::from_window(window.into(), &cx);
        // As wide as a phone, and tall enough for a whole page.
        cx.simulate_resize(size(px(400.), px(4000.)));
        Ui {
            screens: screens.unwrap(),
            cx,
        }
    }

    /// A phone of this brand, with these off and these that cannot be read.
    fn with(brand: Brand, off: &[Permission], unsure: &[Permission]) -> Ui {
        let fake = Fake::new(Scenario::Free, Look::default())
            .phone(off)
            .brand(brand, unsure);
        Ui::new(fake)
    }

    fn go(&mut self, section: Section) {
        self.screens
            .update(&mut self.cx, |screens, cx| screens.go(section, cx));
        self.cx.run_until_parked();
    }

    fn shows(&mut self, id: &'static str) -> bool {
        self.cx.run_until_parked();
        self.cx.debug_bounds(id).is_some()
    }

    fn click(&mut self, id: &'static str) {
        self.cx.run_until_parked();
        let at = self
            .cx
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("no {id}"));
        self.cx.simulate_click(at.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn model(&mut self) -> Model {
        self.screens
            .update(&mut self.cx, |screens, _| screens.backend_mut().model())
    }
}

#[test]
fn t_and_012_the_list_is_shown_at_first_use_and_again_from_settings() {
    let mut ui = Ui::with(Brand::Other, &[Permission::Battery], &[]);
    assert!(ui.shows("need-0"), "at first use");
    ui.click("later");
    assert!(!ui.shows("need-0"));
    ui.go(Section::Settings);
    ui.click("what-is-needed");
    assert!(ui.shows("need-1-off"));
}

#[test]
fn t_and_018_a_first_start_lists_every_need_with_its_state() {
    let both = [Permission::Accessibility, Permission::Battery];
    let mut ui = Ui::with(Brand::OnePlus, &both, &[Permission::Startup]);
    for need in ["need-0-off", "need-1-off", "need-2-check"] {
        assert!(ui.shows(need), "{need}");
    }
}

#[test]
fn t_and_019_what_was_turned_on_shows_as_on() {
    let both = [Permission::Accessibility, Permission::Battery];
    let mut ui = Ui::with(Brand::Other, &both, &[]);
    // The first is open; its button leads to the setting, which the fake turns on.
    ui.click("open-settings");
    assert_eq!(ui.model().missing, [Permission::Battery]);
    assert!(ui.shows("need-0-on"));
    assert!(ui.shows("need-1-off"));
}

#[test]
fn t_and_020_each_brand_gets_its_steps_and_others_are_told_they_are_general() {
    for brand in [Brand::OnePlus, Brand::Samsung, Brand::Other] {
        let mut ui = Ui::with(brand, &[Permission::Battery], &[]);
        ui.click("need-1");
        assert!(ui.shows("steps"), "{brand:?}");
        assert_eq!(
            ui.shows("general-steps"),
            brand == Brand::Other,
            "{brand:?}"
        );
    }
    let battery = |brand| steps(brand, Permission::Battery, 34).0;
    assert_ne!(battery(Brand::OnePlus), battery(Brand::Samsung));
    assert_ne!(battery(Brand::Samsung), battery(Brand::Other));
}

#[test]
fn t_and_021_home_says_blocking_is_off_and_leads_to_the_list() {
    let mut ui = Ui::with(Brand::Other, &[Permission::Accessibility], &[]);
    ui.click("later");
    assert!(ui.shows("blocking-off"));
    ui.click("fix-blocking");
    assert!(ui.shows("need-0-off"));
}

#[test]
fn t_and_025_what_cannot_be_read_is_judged_by_the_last_restart() {
    let mut ui = Ui::with(Brand::Samsung, &[], &[Permission::Startup]);
    ui.go(Section::Settings);
    ui.click("what-is-needed");
    assert!(ui.shows("need-2-check"));
    assert!(ui.shows("restart-to-check"));
    assert!(!ui.shows("i-did-it"), "only the phone says it");

    let mut ui = Ui::with(Brand::Samsung, &[Permission::Startup], &[]);
    assert!(ui.shows("need-2-off"));
    assert!(ui.shows("restarted-without"));
}

#[test]
fn t_and_028_an_item_only_to_check_does_not_open_the_list_by_itself() {
    let mut ui = Ui::with(Brand::OnePlus, &[], &[Permission::Startup]);
    assert!(!ui.shows("need-0"));
    ui.go(Section::Settings);
    ui.click("what-is-needed");
    assert!(ui.shows("need-2-check"));
}

#[test]
fn t_and_026_without_a_barcode_or_a_tag_neither_camera_nor_nfc_is_listed() {
    let both = [Permission::Accessibility, Permission::Battery];
    let mut ui = Ui::with(Brand::OnePlus, &both, &[Permission::Startup]);
    assert!(ui.model().keys.is_empty());
    assert!(ui.shows("need-2"));
    assert!(!ui.shows("need-3"), "only what the phone needs");
}

#[test]
fn t_and_014_a_profile_offers_an_object_only_once_registered() {
    let mut ui = Ui::new(Fake::new(Scenario::Free, Look::default()).phone(&[]));
    ui.go(Section::Settings);
    ui.click("register-barcode");
    ui.go(Section::Profiles);
    ui.click("open-profile-0");
    ui.click("edit-profile-0");
    ui.click("step-4");
    assert!(ui.shows("unlock-barcode"));
    assert!(ui.shows("register-nfc-first"), "the tag is not registered");
    assert!(!ui.shows("register-barcode-first"));
}
