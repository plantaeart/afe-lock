//! `just preview`: every screen with made-up data and this computer's apps, to click through
//! before it is connected. Nothing is locked.

mod common;

use afe_lock_ui::base::{self, BaseSegmented, BaseTitleBar, hex, tokens};
use afe_lock_ui::design::Look;
use afe_lock_ui::screens::fake::{Fake, Scenario};
use afe_lock_ui::screens::{Backend as _, Screens};
use gpui_kit::assets::AllAssets;
use gpui_kit::{
    AppContext as _, Bounds, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    Window, WindowBounds, div, px, size,
};

const SCENARIOS: [Scenario; 3] = [Scenario::FirstRun, Scenario::Free, Scenario::Locked];

struct Preview {
    screens: Entity<Screens<Fake>>,
    scenario: usize,
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = tokens(cx).c;
        let pick = BaseSegmented::new("scenario", ["First run", "Nothing locked", "Locked"])
            .chosen(self.scenario)
            .on_pick(cx.listener(|this, index: &usize, window, cx| {
                this.scenario = *index;
                this.screens.update(cx, |screens, cx| {
                    let look = screens.backend_mut().model().look;
                    *screens.backend_mut() =
                        Fake::with_apps(SCENARIOS[*index], look, common::installed());
                    screens.refresh(window, cx);
                });
                cx.notify();
            }));
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(hex(c.background))
            .text_color(hex(c.text))
            .child(BaseTitleBar::new("AFE lock"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_3()
                    .py_1()
                    .bg(hex(c.raised))
                    .text_size(px(13.))
                    .child("Preview, made-up data:")
                    .child(pick),
            )
            .child(div().flex_1().min_h_0().child(self.screens.clone()))
    }
}

fn main() {
    gpui_platform::application()
        .with_assets(AllAssets)
        .run(|cx| {
            gpui_kit::init(cx);
            cx.set_reduce_motion(afe_lock_desktop::reduced_motion());
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let mut options = BaseTitleBar::window_options("AFE lock");
            options.app_id = Some("afe-lock-preview".into());
            options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(1080.), px(760.)),
                cx,
            )));
            let opened = cx.open_window(options, |window, cx| {
                let backend =
                    Fake::with_apps(Scenario::Locked, Look::default(), common::installed());
                let screens = cx.new(|cx| Screens::new(backend, window, cx));
                let view = cx.new(|_| Preview {
                    screens,
                    scenario: 2,
                });
                base::root(view, window, cx)
            });
            if let Err(error) = opened {
                eprintln!("the window could not be opened: {error}");
                cx.quit();
            }
            cx.activate(true);
        });
}
