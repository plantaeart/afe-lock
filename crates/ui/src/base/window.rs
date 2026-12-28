use gpui_kit::component::TitleBar;
use gpui_kit::{
    App, IntoElement, ParentElement as _, RenderOnce, SharedString, Styled as _, TitlebarOptions,
    Window, WindowDecorations, WindowOptions, div, px, size,
};

use crate::face::{Face, face};

/// The header of a desktop window: the mark, the name, and buttons to minimise, maximise and
/// close. Dragging it moves the window; a double click maximises it.
#[derive(IntoElement)]
pub struct BaseTitleBar {
    title: SharedString,
}

impl BaseTitleBar {
    pub fn new(title: impl Into<SharedString>) -> Self {
        BaseTitleBar {
            title: title.into(),
        }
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
        TitleBar::new().child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .child(face(Face::Roar, 20.))
                .child(self.title),
        )
    }
}
