use std::f32::consts::{FRAC_PI_2, TAU};

use std::time::Duration;

use gpui_kit::{
    AnyElement, App, ElementId, Hsla, IntoElement, ParentElement as _, PathBuilder, Pixels,
    RenderOnce, SharedString, Styled as _, Window, canvas, div, point, px,
};

use super::motion::{linear, moving};
use super::theme::{hex, tokens};

/// How often the values of a running ring change.
const EVERY: Duration = Duration::from_secs(1);

/// How much of something has passed, as a ring with its words inside.
#[derive(IntoElement)]
pub struct BaseProgressRing {
    /// Names it among its neighbours, to move from where it was.
    id: ElementId,
    /// 0 to 1.
    part: f32,
    label: SharedString,
    running: bool,
    waiting: bool,
    size: Pixels,
    color: Option<Hsla>,
    inside: Option<AnyElement>,
}

impl BaseProgressRing {
    pub fn new(id: impl Into<ElementId>, part: f32, label: impl Into<SharedString>) -> Self {
        BaseProgressRing {
            id: id.into(),
            part,
            label: label.into(),
            running: false,
            waiting: false,
            size: px(96.),
            color: None,
            inside: None,
        }
    }

    /// Draws this inside the ring, in place of its words.
    pub fn around(mut self, inside: impl IntoElement) -> Self {
        self.inside = Some(inside.into_any_element());
        self
    }

    pub fn sized(mut self, size: f32) -> Self {
        self.size = px(size);
        self
    }

    /// Drawn in its own colour, such as a group's.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn small(mut self) -> Self {
        self.size = px(62.);
        self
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // It glides from one second to the next; a step under a pixel is not seen.
        let pixel = 1. / (std::f32::consts::TAU * f32::from(self.size / 2. - px(5.)));
        let time = if cx.reduce_motion() {
            Duration::ZERO
        } else {
            EVERY
        };
        let target = self.part.clamp(0., 1.);
        let shown = window.with_id(self.id, |window| {
            moving("part", target, time, linear, pixel, window, cx)
        });
        let c = tokens(cx).c;
        let track = hex(c.raised);
        let color = self.color.unwrap_or_else(|| {
            hex(if self.running || self.waiting {
                c.accent
            } else {
                c.muted
            })
        });
        let part = if self.waiting { 0.2 } else { shown };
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
            .child(self.inside.unwrap_or_else(|| self.label.into_any_element()))
    }
}
