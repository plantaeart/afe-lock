//! What a running lock or focus session looks like.

use gpui_kit::{
    App, ClickEvent, FontWeight, IntoElement, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, px,
};

use crate::base::{BaseButton, BaseProgressRing, BaseSegmented, hex, icon, note, tokens};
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
            on_toggle: None,
        }
    }

    pub fn running(mut self, running: bool) -> Self {
        self.running = running;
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
        let button = BaseButton::new(self.id, if self.running { "Stop" } else { "Start focus" });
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
        let status = if self.stopping {
            "Stops in 4:12"
        } else if self.running {
            "Focusing"
        } else {
            "Ready"
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .p_4()
            .w(px(380.))
            .rounded(px(16.))
            .border_1()
            .border_color(hex(c.border).opacity(0.45))
            .bg(hex(c.surface))
            .child(
                BaseSegmented::new(self.id, ["Timer", "Pomodoro", "Stopwatch"])
                    .chosen(self.mode)
                    .disabled(self.running),
            )
            .child(
                BaseProgressRing::new(self.part, self.time)
                    .running(self.running)
                    .large(),
            )
            .child(note(status, cx))
            .child(button)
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
                .child(BaseProgressRing::new(0.4, left).running(true))
                .child(note("Then confirm to unlock.", cx))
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
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .p_5()
            .w(px(300.))
            .rounded(px(28.))
            .border_1()
            .border_color(hex(c.border))
            .bg(hex(c.background))
            .text_center()
            .child(face(Face::Roar, 120.))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{} is locked", self.app)),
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
            .child(
                BaseButton::new((self.id, 0_usize), "Back to work")
                    .primary()
                    .wide(),
            )
            .child(
                BaseButton::new((self.id, 1_usize), "Unlock...")
                    .quiet()
                    .wide(),
            )
    }
}
