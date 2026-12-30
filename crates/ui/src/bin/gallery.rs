//! `just gallery`: every component in every state, in a window.

use afe_lock_ui::base::BaseTitleBar;
use afe_lock_ui::catalogue::Kind;
use afe_lock_ui::design::Look;
use gpui_kit::assets::AllAssets;
use gpui_kit::{Bounds, WindowBounds, WindowOptions, px, size};

fn main() {
    gpui_platform::application()
        .with_assets(AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1200.), px(900.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                app_id: Some("afe-lock-gallery".into()),
                ..BaseTitleBar::window_options("AFE lock gallery")
            };
            let opened = cx.open_window(options, |window, cx| {
                afe_lock_ui::gallery::open(Look::default(), Kind::ALL.to_vec(), window, cx)
            });
            if let Err(error) = opened {
                eprintln!("the window could not be opened: {error}");
                cx.quit();
            }
            cx.activate(true);
        });
}
