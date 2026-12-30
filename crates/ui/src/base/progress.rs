use std::f32::consts::{FRAC_PI_2, TAU};

use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, ElementId, Hsla, IntoElement,
    ParentElement as _, PathBuilder, Pixels, RenderOnce, SharedString, Styled as _, Window, canvas,
    div, point, px, relative,
};

use super::motion::{linear, moving};
use super::theme::{hex, tokens};

/// The share of a busy bar that moves along it.
const BUSY_PART: f32 = 0.4;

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
        // It glides from one second to the next; a step under a quarter pixel is not seen,
        // and a long lock then draws once a second instead of every frame.
        let least = 0.25 / (TAU * f32::from(self.size / 2. - px(5.)));
        let time = if cx.reduce_motion() {
            Duration::ZERO
        } else {
            EVERY
        };
        let target = self.part.clamp(0., 1.);
        let shown = window.with_id(self.id, |window| {
            moving("part", target, time, linear, least, window, cx)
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
                    let at = |turn: f32| {
                        let angle = -FRAC_PI_2 + TAU * turn;
                        point(
                            center.x + radius * angle.cos(),
                            center.y + radius * angle.sin(),
                        )
                    };
                    path.move_to(at(0.));
                    // The corners stay where they are: only the end moves, without a shimmer.
                    let whole = (1..=128_u8).map(|step| f32::from(step) / 128.);
                    for turn in whole.take_while(|&turn| turn < sweep) {
                        path.line_to(at(turn));
                    }
                    path.line_to(at(sweep));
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

/// How much is left, as a bar that empties; a bright head marks the end of a running lock.
#[derive(IntoElement)]
pub struct BaseProgressBar {
    id: ElementId,
    /// 0 to 1.
    part: f32,
    color: Hsla,
    head: bool,
}

impl BaseProgressBar {
    pub fn new(id: impl Into<ElementId>, part: f32, color: Hsla) -> Self {
        BaseProgressBar {
            id: id.into(),
            part,
            color,
            head: false,
        }
    }

    pub fn head(mut self) -> Self {
        self.head = true;
        self
    }
}

/// Something under way whose length is not known: a part of the bar going to and fro.
#[derive(IntoElement)]
pub struct BaseBusyBar {
    id: ElementId,
}

impl BaseBusyBar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        BaseBusyBar { id: id.into() }
    }
}

impl RenderOnce for BaseBusyBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let part = div()
            .relative()
            .h_full()
            .w(relative(BUSY_PART))
            .rounded_full()
            .bg(hex(c.accent));
        let part = if cx.reduce_motion() {
            part.left(relative((1. - BUSY_PART) / 2.))
                .into_any_element()
        } else {
            let there_and_back = Animation::new(Duration::from_millis(2200)).repeat();
            part.with_animation(self.id, there_and_back, |part, t| {
                let along = 1. - (2. * t - 1.).abs();
                part.left(relative(along * (1. - BUSY_PART)))
            })
            .into_any_element()
        };
        div()
            .w_full()
            .h(px(5.))
            .rounded_full()
            .overflow_hidden()
            .bg(hex(c.raised))
            .child(part)
    }
}

impl RenderOnce for BaseProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let time = if cx.reduce_motion() {
            Duration::ZERO
        } else {
            EVERY
        };
        let target = self.part.clamp(0., 1.);
        // A bar is a few hundred pixels long at most.
        let shown = window.with_id(self.id, |window| {
            moving("part", target, time, linear, 0.001, window, cx)
        });
        let c = tokens(cx).c;
        let (thick, text, color) = (if self.head { 6. } else { 4. }, hex(c.text), self.color);
        let head = self.head.then(|| {
            div()
                .absolute()
                .right(px(-6.))
                .top(px(-3.))
                .size(px(12.))
                .rounded_full()
                .bg(text)
                .shadow(vec![BoxShadow {
                    color: color.opacity(0.9),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(8.),
                    spread_radius: px(1.),
                    inset: false,
                }])
        });
        // Room for the head past either end.
        div().w_full().px(px(6.)).py(px(3.)).child(
            div()
                .relative()
                .w_full()
                .h(px(thick))
                .rounded_full()
                .bg(hex(c.raised))
                .child(
                    div()
                        .relative()
                        .h_full()
                        .w(relative(shown))
                        .rounded_full()
                        .bg(color)
                        .children(head),
                ),
        )
    }
}
