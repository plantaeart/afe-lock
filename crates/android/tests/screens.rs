//! What the phone's screens ask for at first use (S-AND-003).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use afe_lock_ui::base;
use afe_lock_ui::design::Look;
use afe_lock_ui::screens::fake::{Fake, Scenario};
use afe_lock_ui::screens::{Backend as _, Permission, Screens, Section};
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

    fn missing(&mut self) -> Vec<Permission> {
        self.screens.update(&mut self.cx, |screens, _| {
            screens.backend_mut().model().missing
        })
    }
}

#[test]
fn t_and_012_permissions_are_asked_one_at_a_time_and_again_from_settings() {
    let mut ui = Ui::new(
        Fake::new(Scenario::Free, Look::default())
            .phone(&[Permission::Accessibility, Permission::Battery]),
    );
    // The first is asked, and granted: the next one is.
    ui.click("allow");
    assert_eq!(ui.missing(), [Permission::Battery]);
    // Put off: the sections open.
    ui.click("later");
    assert!(!ui.shows("allow"));
    ui.go(Section::Settings);
    ui.click("allow-permission-0");
    assert_eq!(ui.missing(), []);
}

#[test]
fn t_and_014_a_profile_offers_an_object_only_once_registered() {
    let mut ui = Ui::new(Fake::new(Scenario::Free, Look::default()).phone(&[]));
    ui.go(Section::Settings);
    ui.click("register-barcode");
    ui.go(Section::Profiles);
    ui.click("edit-profile-0");
    ui.click("step-3");
    assert!(ui.shows("unlock-barcode"));
    assert!(ui.shows("register-nfc-first"), "the tag is not registered");
    assert!(!ui.shows("register-barcode-first"));
}
