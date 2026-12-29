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
    /// The phone cannot tell: the user says.
    ToCheck,
    On,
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
            NeedState::ToCheck => Some("Check by hand"),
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
