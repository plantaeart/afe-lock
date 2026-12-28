//! What clicking through the screens saves (S-UI-004).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use afe_lock_ui::base;
use afe_lock_ui::design::Look;
use afe_lock_ui::screens::fake::{Fake, Scenario};
use afe_lock_ui::screens::{Backend as _, Screens, Section};
use gpui_kit::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, px, size};

/// The screens in a window tall enough to show a whole page.
fn open(cx: &mut TestAppContext) -> (Entity<Screens<Fake>>, VisualTestContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        base::apply(Look::default(), false, false, cx);
    });
    let mut screens = None;
    let window = cx.add_window(|window, cx| {
        let backend = Fake::new(Scenario::Free, Look::default());
        let view = cx.new(|cx| Screens::new(backend, window, cx));
        screens = Some(view.clone());
        gpui_kit::base::Root::new(view, window, cx)
    });
    let visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(1200.), px(4000.)));
    (screens.unwrap(), visual)
}

fn click(cx: &mut VisualTestContext, id: &'static str) {
    cx.run_until_parked();
    let bounds = cx
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is not on the screen"));
    cx.simulate_click(bounds.center(), Modifiers::none());
    cx.run_until_parked();
}

#[test]
fn test_t_gui_038_advanced_gives_one_app_its_own_time() {
    let mut cx = TestAppContext::single();
    let (screens, mut cx) = open(&mut cx);
    screens.update(&mut cx, |screens, cx| screens.show(Section::Profiles, cx));
    let sleep = |screens: &Entity<Screens<Fake>>, cx: &mut VisualTestContext| {
        let model = screens.update(cx, |screens, _| screens.backend_mut().model());
        let sleep = model
            .profiles
            .into_iter()
            .find(|p| p.id == "sleep")
            .unwrap();
        sleep.groups["games"].clone()
    };
    assert!(sleep(&screens, &mut cx).app_minutes.is_empty());

    click(&mut cx, "edit-profile-1");
    click(&mut cx, "advanced-0");
    // The third choice of the first app: 30 minutes.
    click(&mut cx, "app-time-0-0-2");
    click(&mut cx, "save-profile");
    let rule = sleep(&screens, &mut cx);
    assert_eq!(rule.app_minutes.values().collect::<Vec<_>>(), [&30]);
    assert_eq!(rule.daily_minutes, None);

    // A time of one's own, typed.
    click(&mut cx, "edit-profile-1");
    click(&mut cx, "app-time-0-0-5");
    cx.simulate_input("2h45");
    click(&mut cx, "save-profile");
    let rule = sleep(&screens, &mut cx);
    assert_eq!(rule.app_minutes.values().collect::<Vec<_>>(), [&165]);
}
