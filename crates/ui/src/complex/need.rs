//! One thing a phone must allow before afe-lock works on it.

use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};

use crate::base::{hex, icon, note, tokens};

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NeedState {
    Off,
    /// The phone cannot tell yet.
    ToCheck,
    On,
}

/// The states of all a phone needs, at a glance: each has a shape of its own, not only a
/// colour.
#[derive(IntoElement)]
pub struct ComplexNeedMarks(pub Vec<NeedState>);

impl RenderOnce for ComplexNeedMarks {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let marks = self.0.iter().enumerate().map(|(index, state)| {
            let (colour, mark, said) = match state {
                NeedState::Off => (c.danger, IconName::Close, "off"),
                NeedState::ToCheck => (c.warning, IconName::RotateCw, "check"),
                NeedState::On => (c.success, IconName::Check, "on"),
            };
            div()
                .debug_selector(move || format!("mark-{index}-{said}"))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(24.))
                .rounded_full()
                .bg(hex(colour))
                .text_color(hex(c.background))
                .child(icon(mark, 14.))
        });
        let said = self.0.iter().enumerate().map(|(index, state)| {
            let state = match state {
                NeedState::Off => "off",
                NeedState::ToCheck => "not checked yet",
                NeedState::On => "on",
            };
            format!("{} {state}", index + 1)
        });
        div()
            .id("need-marks")
            .role(Role::Group)
            .aria_label(said.collect::<Vec<_>>().join(", "))
            .flex()
            .gap_2()
            .children(marks)
    }
}

/// Something the phone may or may not do, said in words beside its mark.
#[derive(IntoElement)]
pub struct ComplexStatus {
    on: bool,
    said: SharedString,
}

impl ComplexStatus {
    pub fn new(on: bool, said: impl Into<SharedString>) -> Self {
        ComplexStatus {
            on,
            said: said.into(),
        }
    }
}

impl RenderOnce for ComplexStatus {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let (colour, mark) = if self.on {
            (c.success, IconName::Check)
        } else {
            (c.danger, IconName::Close)
        };
        let dot = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(24.))
            .rounded_full()
            .bg(hex(colour))
            .text_color(hex(c.background))
            .child(icon(mark, 14.));
        div()
            .flex()
            .gap_3()
            .child(dot)
            .child(div().flex_1().min_w_0().child(note(self.said, cx)))
    }
}

/// Its state as a mark and a colour, its name, and, when open, what to do about it.
#[derive(IntoElement)]
pub struct ComplexNeed {
    id: usize,
    name: SharedString,
    state: NeedState,
    body: Vec<AnyElement>,
    on_open: Click,
}

impl ComplexNeed {
    pub fn new(
        id: usize,
        name: impl Into<SharedString>,
        state: NeedState,
        on_open: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        ComplexNeed {
            id,
            name: name.into(),
            state,
            body: Vec::new(),
            on_open: Box::new(on_open),
        }
    }

    /// Shown under its name, which opens the row into a card.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.body.push(child.into_any_element());
        self
    }
}

impl RenderOnce for ComplexNeed {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let (colour, mark, said) = match self.state {
            NeedState::Off => (c.danger, None, "off"),
            NeedState::ToCheck => (c.warning, None, "check"),
            NeedState::On => (c.success, Some(IconName::Check), "on"),
        };
        let index = self.id;
        let dot = div()
            .debug_selector(move || format!("need-{index}-{said}"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(24.))
            .rounded_full()
            .bg(hex(colour))
            .text_color(hex(c.background))
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .child(match mark {
                Some(mark) => icon(mark, 14.).into_any_element(),
                None => (index + 1).to_string().into_any_element(),
            });
        // Not told by colour alone: the words say it too.
        let about = match self.state {
            NeedState::Off => Some("Off"),
            NeedState::ToCheck => Some("Not checked yet"),
            NeedState::On => None,
        };
        let id = ElementId::from(("need", index));
        let name = self.name;
        let head = div()
            .id(id.clone())
            .debug_selector(move || id.to_string())
            .role(Role::Button)
            .aria_label(format!("{name}, {said}"))
            .tab_index(0)
            .cursor_pointer()
            .flex()
            .items_center()
            .gap_3()
            .min_h(px(56.))
            .rounded(px(10.))
            .border_2()
            .border_color(hex(c.surface).opacity(0.))
            .focus_visible(move |s| s.border_color(hex(c.accent)))
            .on_click(self.on_open)
            .child(dot)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                    .children(about.map(|about| note(about, cx).text_sm())),
            );
        if self.body.is_empty() {
            return div()
                .w_full()
                .border_b_1()
                .border_color(hex(c.border).opacity(0.45))
                .child(head);
        }
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap_3()
            .p_4()
            .rounded(px(16.))
            .border_1()
            .border_color(hex(c.border).opacity(0.45))
            .bg(hex(c.surface))
            .child(head)
            .children(self.body)
    }
}
