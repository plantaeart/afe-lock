use std::f32::consts::{FRAC_PI_2, TAU};

use gpui_kit::{
    App, IntoElement, ParentElement as _, PathBuilder, Pixels, RenderOnce, SharedString,
    Styled as _, Window, canvas, div, point, px,
};

use super::theme::{hex, tokens};

/// How much of something has passed, as a ring with its words inside.
#[derive(IntoElement)]
pub struct BaseProgressRing {
    /// 0 to 1.
    part: f32,
    label: SharedString,
    running: bool,
    waiting: bool,
    size: Pixels,
}

impl BaseProgressRing {
    pub fn new(part: f32, label: impl Into<SharedString>) -> Self {
        BaseProgressRing {
            part,
            label: label.into(),
            running: false,
            waiting: false,
            size: px(96.),
        }
    }

    /// Drawn in the accent while it counts.
    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// An unknown length: a short arc.
    pub fn waiting(mut self) -> Self {
        self.waiting = true;
        self
    }

    pub fn large(mut self) -> Self {
        self.size = px(160.);
        self
    }
}

impl RenderOnce for BaseProgressRing {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let track = hex(c.raised);
        let color = hex(if self.running || self.waiting {
            c.accent
        } else {
            c.muted
        });
        let part = if self.waiting {
            0.2
        } else {
            self.part.clamp(0., 1.)
        };
        let ring = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                let center = bounds.center();
                let radius = bounds.size.width / 2. - px(5.);
                for (sweep, color) in [(1.0_f32, track), (part, color)] {
                    if sweep <= 0. {
                        continue;
                    }
                    let mut path = PathBuilder::stroke(px(7.));
                    for step in 0..=64_u8 {
                        let angle = -FRAC_PI_2 + TAU * sweep * f32::from(step) / 64.;
                        let at = point(
                            center.x + radius * angle.cos(),
                            center.y + radius * angle.sin(),
                        );
                        if step == 0 {
                            path.move_to(at);
                        } else {
                            path.line_to(at);
                        }
                    }
                    if let Ok(path) = path.build() {
                        window.paint_path(path, color);
                    }
                }
            },
        )
        .absolute()
        .size_full();
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(self.size)
            .child(ring)
            .child(self.label)
    }
}
