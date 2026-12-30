use gpui_kit::component::TitleBar;
use gpui_kit::{
    AnyElement, App, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    RenderOnce, Styled as _, TitlebarOptions, Window, WindowDecorations, WindowOptions, div, px,
    size,
};

use crate::face::{Face, face};

/// The header of a desktop window: the logo in the middle, and buttons to minimise, maximise
/// and close. Dragging it moves the window; a double click maximises it.
#[derive(IntoElement, Default)]
pub struct BaseTitleBar {
    action: Option<AnyElement>,
}

impl BaseTitleBar {
    pub fn new() -> Self {
        BaseTitleBar::default()
    }

    /// Something to press, left of the window's buttons.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
    /// What a window needs so that this header is the only one.
    pub fn window_options(title: &'static str) -> WindowOptions {
        WindowOptions {
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                ..TitleBar::title_bar_options()
            }),
            // GNOME draws none itself; this also gives the window edges to resize it by.
            window_decorations: Some(WindowDecorations::Client),
            window_min_size: Some(size(px(480.), px(420.))),
            ..TitleBar::window_options()
        }
    }
}

impl RenderOnce for BaseTitleBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        // Over the whole bar: inside it, the window buttons would push the logo off centre.
        // It takes no clicks, so the bar below still drags the window.
        let logo = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .justify_center()
            .items_center()
            .child(
                div()
                    .debug_selector(|| "title-logo".into())
                    .child(face(Face::Roar, 24.)),
            );
        // A press on it is not the start of a drag of the window.
        let action = self.action.map(|action| {
            div()
                .flex()
                .items_center()
                .h_full()
                .pr_2()
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                })
                .child(action)
        });
        let bar = TitleBar::new().child(div().flex_1()).children(action);
        div().relative().flex_shrink_0().child(bar).child(logo)
    }
}
