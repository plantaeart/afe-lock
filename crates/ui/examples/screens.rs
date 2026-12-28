//! Pictures of every screen on made-up data: `cargo run -p afe-lock-ui --example screens -- <folder>`.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use afe_lock_ui::base;
use afe_lock_ui::design::{Look, Mode};
use afe_lock_ui::screens::Screens;
use afe_lock_ui::screens::fake::{Fake, PAGES};
use gpui_kit::assets::AllAssets;
use gpui_kit::{AppContext as _, HeadlessAppContext, px, size};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "screens".into());
    std::fs::create_dir_all(&out)?;
    // The narrowest window: nothing may spill out of its card.
    let narrow = [
        ("21-home-narrow", PAGES[0].1, 1300.),
        ("06-group-name-narrow", PAGES[5].1, 900.),
        ("08-group-grid-narrow", PAGES[7].1, 900.),
        ("18-profile-edit-narrow", PAGES[17].1, 2200.),
    ];
    for (mode, side) in [(Mode::Dark, "dark"), (Mode::Light, "light")] {
        for (name, scenario, height) in PAGES.into_iter().chain(narrow) {
            let text = gpui_platform::current_platform(true).text_system();
            let mut cx = HeadlessAppContext::with_platform(text, Arc::new(AllAssets), || {
                gpui_platform::current_headless_renderer()
            });
            cx.update(gpui_kit::init);
            // A picture is of the page at rest.
            cx.update(|cx| cx.set_reduce_motion(true));
            let look = Look {
                mode,
                ..Look::default()
            };
            let width = if name.ends_with("narrow") {
                480.
            } else {
                1080.
            };
            let kept = Rc::new(RefCell::new(None));
            let keep = kept.clone();
            let window = cx.open_window(size(px(width), px(height)), |window, cx| {
                // Made-up apps: these pictures can be shared.
                let screens = cx.new(|cx| Screens::new(Fake::new(scenario, look), window, cx));
                *keep.borrow_mut() = Some(screens.clone());
                base::root(screens, window, cx)
            })?;
            let page = match name.strip_suffix("-narrow") {
                Some("21-home") => PAGES[0].0,
                Some(page) => page,
                None => name,
            };
            if let Some(screens) = kept.borrow().clone() {
                cx.update_window(window.into(), |_, window, cx| {
                    screens.update(cx, |screens, cx| screens.picture(page, window, cx));
                })?;
            }
            // Pictures and icons load in the background.
            cx.allow_parking();
            cx.run_until_parked();
            cx.update_window(window.into(), |_, window, _| window.refresh())?;
            cx.run_until_parked();
            let picture = cx.capture_screenshot(window.into())?;
            picture.save(format!("{out}/{name}.{side}.png"))?;
        }
    }
    println!("pictures in {out}");
    Ok(())
}
