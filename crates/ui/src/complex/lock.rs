//! What a running lock or focus session looks like.

use std::sync::Arc;

use afe_lock_core::tr;
use gpui_kit::assets::IconName;
use gpui_kit::{
    App, ClickEvent, FontFeatures, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, SharedString, Styled as _, Window, div, px, relative,
};

use crate::base::{
    BaseButton, BaseIconButton, BaseProgressRing, BaseSegmented, hex, icon, note, tokens,
};
use crate::design::Tone;
use crate::face::{Face, face};

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A focus session: its mode, the time and one button.
#[derive(IntoElement)]
pub struct ComplexFocusTimer {
    id: &'static str,
    mode: usize,
    part: f32,
    time: SharedString,
    running: bool,
    stopping: bool,
    status: Option<SharedString>,
    button: bool,
    on_toggle: Option<Click>,
}

impl ComplexFocusTimer {
    pub fn new(id: &'static str, mode: usize, part: f32, time: impl Into<SharedString>) -> Self {
        ComplexFocusTimer {
            id,
            mode,
            part,
            time: time.into(),
            running: false,
            stopping: false,
            status: None,
            button: true,
            on_toggle: None,
        }
    }

    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
        self
    }

    /// What the session is doing, in place of the usual words.
    pub fn status(mut self, status: impl Into<SharedString>) -> Self {
        self.status = Some(status.into());
        self
    }

    /// For a screen that draws the ways out itself.
    pub fn without_button(mut self) -> Self {
        self.button = false;
        self
    }

    /// Waiting out the stop method.
    pub fn stopping(mut self) -> Self {
        self.running = true;
        self.stopping = true;
        self
    }

    pub fn on_toggle(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for ComplexFocusTimer {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let button = BaseButton::new(
            self.id,
            if self.running {
                tr!("lock.stop")
            } else {
                tr!("lock.start_focus")
            },
        );
        let button = if self.running {
            button.secondary()
        } else {
            button.primary()
        };
        let button = if self.stopping {
            button.preview(crate::catalogue::State::Loading)
        } else {
            button
        };
        let button = match self.on_toggle {
            Some(handler) => button.on_click(handler),
            None => button,
        };
        let status = self.status.unwrap_or_else(|| {
            SharedString::from(if self.stopping {
                tr!("lock.stops_in")
            } else if self.running {
                tr!("lock.focusing")
            } else {
                tr!("lock.ready")
            })
        });
        let id = self.id;
        div()
            .debug_selector(move || format!("{id}-clock"))
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .p_4()
            .w_full()
            .max_w(px(380.))
            .rounded(px(16.))
            .border_1()
            .border_color(hex(c.border).opacity(0.45))
            .bg(hex(c.surface))
            .child(
                BaseSegmented::new(
                    self.id,
                    [
                        tr!("lock.timer"),
                        tr!("lock.pomodoro"),
                        tr!("lock.stopwatch"),
                    ],
                )
                .chosen(self.mode)
                .disabled(self.running),
            )
            .child(
                BaseProgressRing::new("timer", self.part, self.time)
                    .running(self.running)
                    .large(),
            )
            .child(note(status, cx))
            .children(self.button.then_some(button))
    }
}

/// What a phone shows in place of a blocked app: the message first, then when it is free, and
/// the way back under the thumb.
#[derive(IntoElement)]
pub struct ComplexPhoneBlock {
    app: SharedString,
    /// In words, "free at 17:00" or how it ends.
    free: SharedString,
    /// What is left of the lock, from 1 down to 0.
    part: f32,
    message: Option<SharedString>,
    on_back: Click,
    on_unlock: Option<Click>,
}

impl ComplexPhoneBlock {
    pub fn new(
        app: impl Into<SharedString>,
        free: impl Into<SharedString>,
        part: f32,
        on_back: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        ComplexPhoneBlock {
            app: app.into(),
            free: free.into(),
            part,
            message: None,
            on_back: Box::new(on_back),
            on_unlock: None,
        }
    }

    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// The lock has a way out.
    pub fn on_unlock(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_unlock = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for ComplexPhoneBlock {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        // The words around the hour in "free at 17:00".
        let (before, after) = tr!("lock.free_at")
            .split_once("%{time}")
            .unwrap_or_default();
        let hour = self
            .free
            .strip_prefix(before)
            .and_then(|rest| rest.strip_suffix(after))
            .filter(|_| !before.is_empty());
        let free = match hour {
            Some(time) => {
                let inside = div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(time.to_owned())),
                    )
                    .child(note(tr!("lock.free"), cx));
                let ring = BaseProgressRing::new("block-free", self.part, self.free.clone())
                    .running(true)
                    .sized(128.)
                    .around(inside);
                div()
                    .debug_selector(|| "block-ring".into())
                    .child(ring)
                    .into_any_element()
            }
            None => note(self.free, cx).into_any_element(),
        };
        let said = div()
            .flex()
            .flex_col()
            .flex_1()
            .items_center()
            .justify_center()
            .gap_3()
            .px_6()
            .text_center()
            .bg(hex(c.accent).opacity(0.14))
            .child(face(Face::Red, 120.))
            .child(
                div()
                    .text_2xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("lock.not_now")),
            )
            .child(note(tr!("lock.is_locked", app = self.app), cx))
            .children(self.message.map(|message| {
                // The phone's font has no italics: the marks say it is a quote.
                div()
                    .text_lg()
                    .text_color(hex(c.muted))
                    .child(format!("“{message}”"))
            }))
            .child(free);
        let unlock = self.on_unlock.map(|handler| {
            BaseButton::new(("blocked", 1_usize), tr!("lock.unlock_app", app = self.app))
                .quiet()
                .wide()
                .icon(IconName::LockOpen)
                .on_click(handler)
        });
        let ways = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .child(
                BaseButton::new(("blocked", 0_usize), tr!("lock.back_to_work"))
                    .primary()
                    .wide()
                    .on_click(self.on_back),
            )
            .children(unlock);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(hex(c.background))
            .text_color(hex(c.text))
            .text_size(px(15.))
            .child(said)
            .child(ways)
    }
}

/// What the user sees instead of a blocked app.
#[derive(IntoElement)]
pub struct ComplexBlockScreen {
    id: &'static str,
    app: SharedString,
    until: SharedString,
    message: Option<SharedString>,
    waiting: Option<SharedString>,
    error: Option<SharedString>,
    unlockable: bool,
    framed: bool,
    on_back: Option<Click>,
    on_unlock: Option<Click>,
}

impl ComplexBlockScreen {
    pub fn new(
        id: &'static str,
        app: impl Into<SharedString>,
        until: impl Into<SharedString>,
    ) -> Self {
        ComplexBlockScreen {
            id,
            app: app.into(),
            until: until.into(),
            message: None,
            waiting: None,
            error: None,
            unlockable: true,
            framed: true,
            on_back: None,
            on_unlock: None,
        }
    }

    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// An unlock wait is running.
    pub fn waiting(mut self, left: impl Into<SharedString>) -> Self {
        self.waiting = Some(left.into());
        self
    }

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// Leaves out the way to unlock, where there is none.
    pub fn without_unlock(mut self) -> Self {
        self.unlockable = false;
        self
    }

    /// For a window of its own, which is already a frame.
    pub fn frameless(mut self) -> Self {
        self.framed = false;
        self
    }

    pub fn on_back(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_back = Some(Box::new(handler));
        self
    }

    pub fn on_unlock(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_unlock = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for ComplexBlockScreen {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let message = self.message.map(|text| {
            div()
                .px_4()
                .py_3()
                .rounded(px(10.))
                .bg(hex(c.surface))
                .child(text)
        });
        let waiting = self.waiting.map(|left| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_2()
                .child(BaseProgressRing::new("waiting", 0.4, left).running(true))
                .child(note(tr!("lock.then_confirm"), cx))
        });
        let error = self.error.map(|text| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .text_color(hex(c.danger))
                .child(icon(Tone::Error.icon(), 16.))
                .child(text)
        });
        let mut card = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .p_5()
            .w(px(300.))
            .bg(hex(c.background));
        if self.framed {
            card = card.rounded(px(28.)).border_1().border_color(hex(c.border));
        }
        card.text_center()
            .child(face(Face::Roar, 120.))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("lock.is_locked", app = self.app)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(icon(Tone::Locked.icon(), 14.))
                    .child(note(self.until, cx)),
            )
            .children(message)
            .children(waiting)
            .children(error)
            .child({
                let back = BaseButton::new((self.id, 0_usize), tr!("lock.back_to_work"))
                    .primary()
                    .wide();
                match self.on_back {
                    Some(handler) => back.on_click(handler),
                    None => back,
                }
            })
            .children(self.unlockable.then(|| {
                let unlock = BaseButton::new((self.id, 1_usize), tr!("lock.unlock"))
                    .quiet()
                    .wide();
                match self.on_unlock {
                    Some(handler) => unlock.on_click(handler),
                    None => unlock,
                }
            }))
    }
}

/// The apps about to be closed or folded, each with the time left.
#[derive(IntoElement)]
pub struct ComplexLockWarning {
    rows: Vec<(SharedString, u64)>,
    part: f32,
    on_close: Option<Click>,
}

impl ComplexLockWarning {
    pub const WIDTH: f32 = 320.;
    const ROW: f32 = 22.;

    /// The height the card takes with `rows` profiles.
    pub fn height(rows: usize) -> f32 {
        88. + Self::ROW * rows as f32
    }

    /// `rows` are profile names and seconds left.
    pub fn new(rows: impl IntoIterator<Item = (SharedString, u64)>) -> Self {
        ComplexLockWarning {
            rows: rows.into_iter().collect(),
            part: 1.,
            on_close: None,
        }
    }

    /// What is left of the warning, from 1 down to 0.
    pub fn part(mut self, part: f32) -> Self {
        self.part = part;
        self
    }

    pub fn on_close(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for ComplexLockWarning {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let height = Self::height(self.rows.len());
        // Digits of one width in a chip of one width: nothing moves as the time runs down.
        let digits = FontFeatures(Arc::new(vec![("tnum".into(), 1)]));
        let rows = self.rows.into_iter().map(|(name, seconds)| {
            let chip = div()
                .flex()
                .flex_none()
                .justify_center()
                .w(px(52.))
                .rounded_full()
                .bg(hex(c.accent_soft))
                .text_color(hex(c.accent))
                .font_weight(FontWeight::BOLD)
                .font_features(digits.clone())
                .child(format!("{}:{:02}", seconds / 60, seconds % 60));
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap_3()
                .h(px(Self::ROW))
                .child(div().min_w_0().truncate().child(name))
                .child(chip)
        });
        let close =
            BaseIconButton::new("warning-close", IconName::Close, tr!("lock.close_warning"));
        let close = match self.on_close {
            Some(handler) => close.on_click(handler),
            None => close,
        };
        let bar = div().h(px(4.)).rounded_full().bg(hex(c.raised)).child(
            div()
                .h_full()
                .rounded_full()
                .bg(hex(c.accent))
                .w(relative(self.part)),
        );
        div()
            .relative()
            .flex()
            .flex_col()
            .justify_between()
            .w(px(Self::WIDTH))
            .h(px(height))
            .p(px(14.))
            .rounded(px(16.))
            .border_1()
            .border_color(hex(c.accent).opacity(0.35))
            .bg(hex(c.background))
            .text_color(hex(c.text))
            .text_size(px(13.))
            .line_height(px(20.))
            .child(
                div().flex().gap_3().child(face(Face::Glare, 64.)).child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::BOLD)
                                .child(tr!("lock.soon")),
                        )
                        .child(div().text_color(hex(c.muted)).child(tr!("lock.save_work")))
                        .children(rows),
                ),
            )
            .child(bar)
            .child(div().absolute().top(px(8.)).right(px(8.)).child(close))
    }
}
