use afe_lock_core::tr;
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, AnyView, App, AppContext as _, ClickEvent, Context, ElementId,
    InteractiveElement as _, IntoElement, ParentElement, Render, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, relative,
};

use super::button::{BaseButton, BaseIconButton, Click};
use super::theme::{heading, hex, icon, note, tokens};
use crate::catalogue::State;
use crate::design::Tone;

/// A short name shown over what is pointed at.
pub struct BaseTooltip {
    text: SharedString,
}

impl BaseTooltip {
    pub fn view(text: SharedString, cx: &mut App) -> AnyView {
        cx.new(|_| BaseTooltip { text }).into()
    }

    /// The bubble itself.
    pub fn bubble(text: impl Into<SharedString>, cx: &App) -> gpui_kit::Div {
        let c = tokens(cx).c;
        div()
            .px_2()
            .py_1()
            .rounded(px(8.))
            .text_sm()
            .bg(hex(c.text))
            .text_color(hex(c.background))
            .child(text.into())
    }
}

impl Render for BaseTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        BaseTooltip::bubble(self.text.clone(), cx)
    }
}

/// A question to answer before something happens.
#[derive(IntoElement)]
pub struct BaseDialog {
    id: &'static str,
    title: SharedString,
    text: SharedString,
    action: SharedString,
    danger: bool,
    alone: bool,
    preview: Option<State>,
    body: Vec<AnyElement>,
    error: Option<SharedString>,
    on_cancel: Option<Click>,
    on_confirm: Option<Click>,
}

impl BaseDialog {
    pub fn new(
        id: &'static str,
        title: impl Into<SharedString>,
        text: impl Into<SharedString>,
        action: impl Into<SharedString>,
    ) -> Self {
        BaseDialog {
            id,
            title: title.into(),
            text: text.into(),
            action: action.into(),
            danger: false,
            alone: false,
            preview: None,
            body: Vec::new(),
            error: None,
            on_cancel: None,
            on_confirm: None,
        }
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// With its one button: there is nothing to say no to.
    pub fn alone(mut self) -> Self {
        self.alone = true;
        self
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    pub fn on_cancel(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cancel = Some(Box::new(handler));
        self
    }

    pub fn on_confirm(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_confirm = Some(Box::new(handler));
        self
    }
}

impl ParentElement for BaseDialog {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

impl RenderOnce for BaseDialog {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let cancel =
            BaseButton::new(ElementId::from((self.id, 0_usize)), tr!("common.cancel")).way_back();
        let cancel = match self.on_cancel {
            Some(handler) => cancel.on_click(handler),
            None => cancel,
        };
        let confirm = BaseButton::new(ElementId::from((self.id, 1_usize)), self.action);
        let confirm = if self.danger {
            confirm.danger()
        } else {
            confirm.primary()
        };
        let confirm = match self.preview {
            Some(State::Loading) => confirm.preview(State::Loading),
            _ => confirm,
        };
        let confirm = match self.on_confirm {
            Some(handler) => confirm.on_click(handler),
            None => confirm,
        };
        let confirm = confirm.disabled(self.error.is_some());
        let error = self.error.map(|message| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .text_color(hex(c.danger))
                .child(icon(Tone::Error.icon(), 16.))
                .child(message)
        });
        div()
            .id(self.id)
            .debug_selector(|| "dialog".into())
            .role(Role::Dialog)
            .aria_label(self.title.clone())
            .flex()
            .flex_col()
            .gap_3()
            .w(px(340.))
            .max_w_full()
            .p_5()
            .rounded(px(16.))
            .border_1()
            .border_color(hex(c.border))
            .bg(hex(c.surface))
            .text_color(hex(c.text))
            .shadow_lg()
            .child(heading(self.title))
            .child(note(self.text, cx))
            .children(self.body)
            .children(error)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .children((!self.alone).then_some(cancel))
                    .child(confirm),
            )
    }
}

/// A short report that goes away by itself.
#[derive(IntoElement)]
pub struct BaseToast {
    tone: Tone,
    text: SharedString,
    /// Its place among the messages shown, the oldest first.
    place: usize,
    /// What is left of its time, from 1 to 0.
    left: f32,
    on_close: Option<Click>,
}

impl BaseToast {
    pub fn new(tone: Tone, text: impl Into<SharedString>) -> Self {
        BaseToast {
            tone,
            text: text.into(),
            place: 0,
            left: 1.,
            on_close: None,
        }
    }

    pub fn place(mut self, place: usize) -> Self {
        self.place = place;
        self
    }

    /// The part of its time left, drawn as a line at its bottom.
    pub fn left(mut self, left: f32) -> Self {
        self.left = left.clamp(0., 1.);
        self
    }

    /// Gives it a "×" that takes it away.
    pub fn on_close(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_close = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for BaseToast {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let color = hex(self.tone.color(c));
        let place = self.place;
        let close = self.on_close.map(|close| {
            BaseIconButton::new(("toast-close", place), IconName::X, tr!("common.dismiss"))
                .inside()
                .on_click(close)
        });
        let line = div()
            .debug_selector(move || format!("toast-line-{place}"))
            .absolute()
            .left_0()
            .bottom_0()
            .h(px(3.))
            .w(relative(self.left))
            .bg(color);
        div()
            .debug_selector(move || format!("toast-{place}"))
            .relative()
            .overflow_hidden()
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .py_3()
            .w(px(340.))
            .max_w_full()
            .rounded(px(10.))
            .border_1()
            .border_color(color.opacity(0.3))
            .bg(hex(c.surface))
            .text_color(hex(c.text))
            .shadow_lg()
            .child(div().text_color(color).child(icon(self.tone.sign(), 18.)))
            // A long message goes on a second line.
            .child(div().flex_1().min_w_0().child(self.text))
            .children(close)
            .child(line)
    }
}
