//! Pictures of the gallery, drawn offscreen: `cargo run -p afe-lock-ui --example shots -- <folder>`.

use std::sync::Arc;

use afe_lock_ui::catalogue::Kind;
use afe_lock_ui::design::{Look, Mode};
use gpui_kit::assets::AllAssets;
use gpui_kit::{HeadlessAppContext, px, size};

/// Components per picture and its height, so that nothing is cut.
const PAGES: [(&str, &[Kind], f32); 7] = [
    (
        "1-controls",
        &[
            Kind::Button,
            Kind::IconButton,
            Kind::Switch,
            Kind::Checkbox,
            Kind::Segmented,
        ],
        1500.,
    ),
    (
        "2-fields-and-overlays",
        &[
            Kind::Input,
            Kind::Dropdown,
            Kind::Dialog,
            Kind::Tooltip,
            Kind::Toast,
            Kind::ProgressRing,
        ],
        1700.,
    ),
    (
        "3-navigation-and-layout",
        &[
            Kind::SideBar,
            Kind::BottomBar,
            Kind::PageHeader,
            Kind::Section,
            Kind::Card,
            Kind::Row,
            Kind::Version,
            Kind::SyncBar,
        ],
        2600.,
    ),
    (
        "4-setup",
        &[
            Kind::EmptyState,
            Kind::PaletteSwatch,
            Kind::Steps,
            Kind::ActionBox,
            Kind::AppPicker,
            Kind::IntervalEditor,
        ],
        2800.,
    ),
    (
        "5-unlock-focus-block",
        &[
            Kind::UnlockEditor,
            Kind::FocusTimer,
            Kind::BlockScreen,
            Kind::LockWarning,
        ],
        2900.,
    ),
    ("6-mascot", &[], 1100.),
    (
        "7-cards",
        &[
            Kind::Tile,
            Kind::IconPicker,
            Kind::RunningCard,
            Kind::IdleRow,
            Kind::TimeLine,
            Kind::GroupRow,
            Kind::ProfileRow,
            Kind::RuleRow,
            Kind::FocusCard,
        ],
        3000.,
    ),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "shots".into());
    std::fs::create_dir_all(&out)?;
    for (mode, side) in [(Mode::Dark, "dark"), (Mode::Light, "light")] {
        for (name, kinds, height) in PAGES {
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
            let window = cx.open_window(size(px(1200.), px(height)), |window, cx| {
                afe_lock_ui::gallery::open(look, kinds.to_vec(), window, cx)
            })?;
            // Pictures and icons load in the background.
            cx.allow_parking();
            cx.run_until_parked();
            cx.update_window(window.into(), |_, window, _| window.refresh())?;
            cx.run_until_parked();
            let picture = cx.capture_screenshot(window.into())?;
            picture.save(format!("{out}/{name}.{side}.png"))?;
            println!("{out}/{name}.{side}.png");
        }
    }
    Ok(())
}
