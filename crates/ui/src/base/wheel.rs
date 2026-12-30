//! A wheel of words to roll with a finger or the arrow keys, which comes to rest on one of
//! them; two of them make a time to choose.

use std::time::Duration;

use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, FontWeight, InteractiveElement as _,
    IntoElement, KeyDownEvent, ParentElement as _, Render, Role, ScrollDelta, ScrollWheelEvent,
    SharedString, StatefulInteractiveElement as _, Styled as _, Task, Window, div, px,
};

use super::{hex, tokens};

const ROW: f32 = 40.;
/// Rows shown above and below the chosen one.
const AROUND: i32 = 2;
/// Without a move for this long, the wheel settles.
const RESTING: Duration = Duration::from_millis(100);
const FRAME: Duration = Duration::from_millis(16);

pub struct BaseWheel {
    id: SharedString,
    words: Vec<SharedString>,
    /// Which word is in the middle, with what part of the way to the next; it goes round.
    at: f32,
    settling: Option<Task<()>>,
    /// Made when first drawn.
    focus: Option<FocusHandle>,
}

impl BaseWheel {
    pub fn new(id: impl Into<SharedString>, words: Vec<SharedString>, chosen: usize) -> BaseWheel {
        BaseWheel {
            id: id.into(),
            words,
            at: chosen as f32,
            settling: None,
            focus: None,
        }
    }

    /// The index of the word it is on.
    pub fn chosen(&self) -> usize {
        self.word(self.at.round() as i32)
    }

    fn word(&self, turn: i32) -> usize {
        let count = self.words.len().max(1) as i32;
        turn.rem_euclid(count) as usize
    }

    fn roll(&mut self, rows: f32, cx: &mut Context<Self>) {
        self.at += rows;
        self.settle(None, cx);
        cx.notify();
    }

    /// Once still, glides onto `to`, or onto the nearest word.
    fn settle(&mut self, to: Option<f32>, cx: &mut Context<Self>) {
        let still = cx.reduce_motion();
        self.settling = Some(cx.spawn(async move |this, cx| {
            if to.is_none() {
                cx.background_executor().timer(RESTING).await;
            }
            loop {
                let done = this.update(cx, |this, cx| {
                    let goal = to.unwrap_or_else(|| this.at.round());
                    let left = goal - this.at;
                    let done = still || left.abs() < 0.02;
                    this.at = if done { goal } else { this.at + left * 0.3 };
                    cx.notify();
                    done
                });
                if done.unwrap_or(true) {
                    break;
                }
                cx.background_executor().timer(FRAME).await;
            }
        }));
    }
}

impl Render for BaseWheel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = tokens(cx).c;
        let middle = self.at.round() as i32;
        let shift = (middle as f32 - self.at) * ROW;
        // Read before the rows, which borrow the words until drawn.
        let said = self
            .words
            .get(self.word(middle))
            .cloned()
            .unwrap_or_default();
        let focus = self
            .focus
            .get_or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone();
        let rows = (-AROUND - 1..=AROUND + 1).map(|offset| {
            let turn = middle + offset;
            let word = self.words.get(self.word(turn)).cloned().unwrap_or_default();
            let chosen = offset == 0;
            let fade = 1. - (offset.abs() as f32 / (AROUND + 1) as f32) * 0.7;
            let row = div()
                .id(("word", self.word(turn)))
                .absolute()
                .left_0()
                .right_0()
                .top(px((offset + AROUND) as f32 * ROW + shift))
                .h(px(ROW))
                .flex()
                .items_center()
                .justify_center()
                .opacity(fade.max(0.))
                .child(word)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.settle(Some(turn as f32), cx);
                }));
            if chosen {
                row.text_xl().font_weight(FontWeight::SEMIBOLD)
            } else {
                row.text_color(hex(c.muted))
            }
        });
        let id = self.id.clone();
        div()
            .id(self.id.clone())
            .debug_selector(move || id.to_string())
            .role(Role::SpinButton)
            .aria_label(said)
            .track_focus(&focus)
            .border_1()
            .border_color(hex(c.accent).opacity(0.))
            .focus_visible(|s| s.border_color(hex(c.accent)))
            .rounded(px(10.))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                let rows = match event.keystroke.key.as_str() {
                    "up" => -1.,
                    "down" => 1.,
                    _ => return,
                };
                // Whole words: a key press never stops between two.
                this.at = this.at.round() + rows;
                this.settling = None;
                cx.stop_propagation();
                cx.notify();
            }))
            .relative()
            .overflow_hidden()
            .w(px(64.))
            .h(px(ROW * (AROUND * 2 + 1) as f32))
            // The chosen word stands on a band.
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .top(px(ROW * AROUND as f32))
                    .h(px(ROW))
                    .rounded(px(10.))
                    .bg(hex(c.accent_soft)),
            )
            .children(rows)
            .on_scroll_wheel(cx.listener(|this, event: &ScrollWheelEvent, _, cx| {
                let rows = match event.delta {
                    ScrollDelta::Pixels(delta) => -f32::from(delta.y) / ROW,
                    ScrollDelta::Lines(delta) => -delta.y,
                };
                this.roll(rows, cx);
                cx.stop_propagation();
            }))
    }
}

/// A length of time to choose: a wheel of hours and one of minutes.
#[derive(Clone)]
pub struct BaseDuration {
    hours: Entity<BaseWheel>,
    minutes: Entity<BaseWheel>,
}

impl BaseDuration {
    /// Up to `most` hours, on `minutes` at first. Its wheels are `<id>-hours` and
    /// `<id>-minutes`.
    pub fn new(id: &str, most: u32, minutes: u32, cx: &mut App) -> BaseDuration {
        let words = |count: u32| (0..count).map(|n| format!("{n:02}").into()).collect();
        let at = minutes.min(most * 60 + 59);
        let mut wheel = |part: &str, count, chosen| {
            let id = format!("{id}-{part}");
            cx.new(|_| BaseWheel::new(id, words(count), chosen as usize))
        };
        BaseDuration {
            hours: wheel("hours", most + 1, at / 60),
            minutes: wheel("minutes", 60, at % 60),
        }
    }

    /// The time the wheels are on.
    pub fn minutes(&self, cx: &App) -> u32 {
        let on = |wheel: &Entity<BaseWheel>| wheel.read(cx).chosen() as u32;
        on(&self.hours) * 60 + on(&self.minutes)
    }

    /// The wheels, to draw again when they turn.
    pub fn wheels(&self) -> [&Entity<BaseWheel>; 2] {
        [&self.hours, &self.minutes]
    }

    pub fn element(&self) -> gpui_kit::Div {
        div()
            .flex()
            .justify_center()
            .items_center()
            .gap_2()
            .child(self.hours.clone())
            .child("h")
            .child(self.minutes.clone())
            .child("min")
    }
}
