//! What the phone's screens ask for at first use (S-AND-003).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use afe_lock_ui::base;
use afe_lock_ui::design::Look;
use afe_lock_ui::screens::fake::{Fake, Scenario};
use afe_lock_ui::screens::{Backend as _, Permission, Screens, Section};
use gpui_kit::{AppContext as _, Modifiers, TestAppContext, VisualTestContext, px, size};

#[test]
fn t_and_012_permissions_are_asked_one_at_a_time_and_again_from_settings() {
    let mut cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        base::apply(Look::default(), false, false, cx);
        cx.set_reduce_motion(true);
    });
    let mut screens = None;
    let window = cx.add_window(|window, cx| {
        let backend = Fake::new(Scenario::Free, Look::default())
            .phone(&[Permission::Accessibility, Permission::Battery]);
        let view = cx.new(|cx| Screens::new(backend, window, cx));
        screens = Some(view.clone());
        gpui_kit::base::Root::new(view, window, cx)
    });
    let screens = screens.unwrap();
    let mut cx = VisualTestContext::from_window(window.into(), &cx);
    // As wide as a phone, and tall enough for a whole page.
    cx.simulate_resize(size(px(400.), px(2000.)));
    let click = |cx: &mut VisualTestContext, id: &'static str| {
        cx.run_until_parked();
        let at = cx.debug_bounds(id).unwrap_or_else(|| panic!("no {id}"));
        cx.simulate_click(at.center(), Modifiers::none());
        cx.run_until_parked();
    };
    let missing = |cx: &mut VisualTestContext| {
        screens.update(cx, |screens, _| screens.backend_mut().model().missing)
    };

    // The first is asked, and granted: the next one is.
    click(&mut cx, "allow");
    assert_eq!(missing(&mut cx), [Permission::Battery]);
    // Put off: the sections open.
    click(&mut cx, "later");
    assert!(cx.debug_bounds("allow").is_none());
    screens.update(&mut cx, |screens, cx| screens.go(Section::Settings, cx));
    click(&mut cx, "allow-permission-0");
    assert_eq!(missing(&mut cx), []);
}
