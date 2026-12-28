//! How things move (S-UI-002): values that glide, content that appears and cards that rise.
//! Nothing moves when the system asks for reduced motion.

use std::time::{Duration, Instant};

use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, ElementId, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce, Rgba,
    StatefulInteractiveElement as _, Styled as _, Window, div, point, px,
};

use crate::design::{Motion, glide};

/// Fast at first, then settling.
fn ease(t: f32) -> f32 {
    1. - (1. - t).powi(3)
}

pub(crate) fn linear(t: f32) -> f32 {
    t
}

#[derive(Clone, Copy)]
struct Move {
    from: f32,
    to: f32,
    since: Instant,
}

/// Where a value going to `target` is now: it travels there over `time` instead of jumping,
/// except by less than `least`, which nobody would see. It starts at its first target.
/// `key` names it among the states of the surrounding element.
pub(crate) fn moving(
    key: &'static str,
    target: f32,
    time: Duration,
    easing: fn(f32) -> f32,
    least: f32,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let now = Instant::now();
    let state = window.use_keyed_state(key, cx, |_, _| Move {
        from: target,
        to: target,
        since: now,
    });
    let at = |m: Move| {
        let passed = now.duration_since(m.since);
        if passed >= time {
            return m.to;
        }
        let part = passed.as_secs_f32() / time.as_secs_f32();
        glide(m.from, m.to, time.mul_f32(easing(part)), time)
    };
    let mut current = *state.read(cx);
    if current.to != target {
        let here = at(current);
        let jumps = time.is_zero() || (target - here).abs() < least;
        current = Move {
            from: if jumps { target } else { here },
            to: target,
            since: now,
        };
        // No notice: this frame already draws it.
        state.update(cx, |state, _| *state = current);
    }
    if current.from != current.to && now.duration_since(current.since) < time {
        window.request_animation_frame();
    }
    at(current)
}

/// A switch or a choice on its way between off (0) and on (1).
pub(crate) fn turning(on: bool, window: &mut Window, cx: &mut App) -> f32 {
    let time = Motion::Control.time(cx.reduce_motion());
    let target = f32::from(u8::from(on));
    moving("turn", target, time, ease, 0., window, cx)
}

/// The colour `part` of the way from `from` to `to`, transparency included.
pub(crate) fn mix(from: Hsla, to: Hsla, part: f32) -> Hsla {
    if part <= 0. {
        return from;
    }
    if part >= 1. {
        return to;
    }
    let (a, b) = (Rgba::from(from), Rgba::from(to));
    let between = |a: f32, b: f32| a + (b - a) * part;
    Rgba {
        r: between(a.r, b.r),
        g: between(a.g, b.g),
        b: between(a.b, b.b),
        a: between(a.a, b.a),
    }
    .into()
}

/// Fades in and settles into place when first shown, and again whenever `id` changes.
pub fn appear(
    id: impl Into<ElementId>,
    motion: Motion,
    element: impl IntoElement,
    cx: &App,
) -> AnyElement {
    let time = motion.time(cx.reduce_motion());
    if time.is_zero() {
        return element.into_any_element();
    }
    div()
        .child(element)
        .with_animation(id, Animation::new(time).with_easing(ease), |shown, part| {
            shown.opacity(part).relative().top(px(8. * (1. - part)))
        })
        .into_any_element()
}

/// Raises what it holds a little, with a shadow, while the pointer is over it.
#[derive(IntoElement)]
pub struct BaseLift {
    id: ElementId,
    child: AnyElement,
    radius: Pixels,
    still: bool,
}

impl BaseLift {
    pub fn new(id: impl Into<ElementId>, child: impl IntoElement) -> Self {
        BaseLift {
            id: id.into(),
            child: child.into_any_element(),
            radius: px(16.),
            still: false,
        }
    }

    /// The corners of what it holds, for its shadow.
    pub fn radius(mut self, radius: f32) -> Self {
        self.radius = px(radius);
        self
    }

    /// What does not answer does not rise.
    pub fn still(mut self, still: bool) -> Self {
        self.still = still;
        self
    }
}

impl RenderOnce for BaseLift {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (over, raised) = window.with_id(self.id.clone(), |window| {
            let over = window.use_keyed_state("over", cx, |_, _| false);
            let target = f32::from(u8::from(*over.read(cx) && !self.still));
            let time = Motion::Lift.time(cx.reduce_motion());
            let raised = moving("lift", target, time, ease, 0., window, cx);
            (over, raised)
        });
        let held = div()
            .relative()
            .flex()
            .flex_col()
            .rounded(self.radius)
            .top(px(-2. * raised))
            .child(self.child);
        let held = if raised > 0. {
            held.shadow(vec![BoxShadow {
                color: gpui_kit::black().opacity(0.18 * raised),
                offset: point(px(0.), px(6. * raised)),
                blur_radius: px(16.),
                spread_radius: px(0.),
                inset: false,
            }])
        } else {
            held
        };
        // The pointer is watched on a frame that stays put: a moving one would flicker.
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .on_hover(move |is, _, cx| {
                over.update(cx, |over, cx| {
                    *over = *is;
                    cx.notify();
                });
            })
            .child(held)
    }
}
