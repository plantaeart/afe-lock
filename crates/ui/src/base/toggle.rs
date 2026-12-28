use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::{
    App, ElementId, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::theme::{Paint, Paints, hex, icon, live, paint, tokens};
use crate::catalogue::State;
use crate::design::control_height;

type Change<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;

/// Colours of a toggle's frame: bare at rest, tinted when pointed at.
fn frame(cx: &App) -> Paints {
    let c = tokens(cx).c;
    let clear = hex(c.background).opacity(0.);
    let bare = Paint {
        bg: clear,
        edge: clear,
        text: hex(c.text),
    };
    Paints {
        rest: bare,
        hover: Paint {
            bg: hex(c.raised),
            ..bare
        },
        pressed: Paint {
            bg: hex(c.accent_soft),
            ..bare
        },
        ring: hex(c.accent),
    }
}

/// On or off, applied at once. The knob's side tells it as well as the colour.
#[derive(IntoElement)]
pub struct BaseSwitch {
    id: ElementId,
    name: SharedString,
    on: bool,
    preview: Option<State>,
    disabled: bool,
    on_change: Option<Change<bool>>,
}

impl BaseSwitch {
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, on: bool) -> Self {
        BaseSwitch {
            id: id.into(),
            name: name.into(),
            on,
            preview: None,
            disabled: false,
            on_change: None,
        }
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for BaseSwitch {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = tokens(cx);
        let c = tokens.c;
        let on = self.on;
        let knob =
            div()
                .size(px(18.))
                .rounded_full()
                .bg(hex(if on { c.on_accent } else { c.text }));
        let track = div()
            .flex()
            .items_center()
            .w(px(44.))
            .h(px(24.))
            .px(px(3.))
            .rounded_full()
            .bg(hex(if on { c.accent } else { c.border }));
        let track = if on { track.justify_end() } else { track };
        let element = div()
            .id(self.id)
            .role(Role::Switch)
            .aria_label(self.name)
            .aria_selected(on)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .h(px(control_height(tokens.touch)))
            .px_1()
            .rounded(px(10.));
        let element =
            paint(element, frame(cx), self.preview, self.disabled).child(track.child(knob));
        match self.on_change {
            Some(change) if live(self.preview, self.disabled) => {
                element.on_click(move |_, window, cx| change(&!on, window, cx))
            }
            _ => element,
        }
    }
}

/// One choice that can be ticked, with its label.
#[derive(IntoElement)]
pub struct BaseCheckbox {
    id: ElementId,
    label: SharedString,
    checked: bool,
    preview: Option<State>,
    disabled: bool,
    error: Option<SharedString>,
    on_change: Option<Change<bool>>,
}

impl BaseCheckbox {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, checked: bool) -> Self {
        BaseCheckbox {
            id: id.into(),
            label: label.into(),
            checked,
            preview: None,
            disabled: false,
            error: None,
            on_change: None,
        }
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for BaseCheckbox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = tokens(cx);
        let c = tokens.c;
        let checked = self.checked;
        let edge = match (&self.error, checked) {
            (Some(_), _) => c.danger,
            (None, true) => c.accent,
            (None, false) => c.muted,
        };
        let mark = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(20.))
            .rounded(px(6.))
            .border_2()
            .border_color(hex(edge));
        let mark = if checked {
            mark.bg(hex(c.accent))
                .text_color(hex(c.on_accent))
                .child(icon(IconName::Check, 14.))
        } else {
            mark
        };
        let element = div()
            .id(self.id)
            .role(Role::CheckBox)
            .aria_label(self.label.clone())
            .aria_selected(checked)
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .h(px(control_height(tokens.touch)))
            .px_1()
            .rounded(px(10.));
        let element = paint(element, frame(cx), self.preview, self.disabled)
            .child(mark)
            .child(self.label);
        let element = match self.on_change {
            Some(change) if live(self.preview, self.disabled) => {
                element.on_click(move |_, window, cx| change(&!checked, window, cx))
            }
            _ => element,
        };
        let error = self.error.map(|message| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_sm()
                .text_color(hex(c.danger))
                .child(icon(IconName::CircleAlert, 14.))
                .child(message)
        });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(element)
            .children(error)
    }
}

/// A row of which the chosen ones are tinted, outlined and heavier.
#[derive(IntoElement)]
pub struct BaseSegmented {
    id: &'static str,
    options: Vec<SharedString>,
    chosen: Vec<bool>,
    preview: Option<State>,
    disabled: bool,
    on_pick: Option<Change<usize>>,
}

impl BaseSegmented {
    pub fn new<T: Into<SharedString>>(
        id: &'static str,
        options: impl IntoIterator<Item = T>,
    ) -> Self {
        let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
        BaseSegmented {
            id,
            chosen: vec![false; options.len()],
            options,
            preview: None,
            disabled: false,
            on_pick: None,
        }
    }

    pub fn chosen(mut self, index: usize) -> Self {
        if let Some(chosen) = self.chosen.get_mut(index) {
            *chosen = true;
        }
        self
    }

    /// Several at once, as days of a week.
    pub fn chosen_many(mut self, chosen: &[bool]) -> Self {
        self.chosen = chosen.to_vec();
        self
    }

    /// Holds a state still on the second option.
    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_pick(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for BaseSegmented {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = tokens(cx);
        let c = tokens.c;
        let plain = Paint {
            bg: hex(c.surface),
            edge: hex(c.border).opacity(0.45),
            text: hex(c.text),
        };
        let picked = Paint {
            bg: hex(c.accent_soft),
            edge: hex(c.accent),
            text: hex(c.text),
        };
        let height = px(control_height(tokens.touch));
        let disabled = self.disabled || self.preview == Some(State::Disabled);
        let preview = self.preview;
        let id = self.id;
        let chosen = self.chosen;
        let on_pick = self.on_pick;
        let segments = self
            .options
            .into_iter()
            .enumerate()
            .map(move |(index, label)| {
                let is_chosen = chosen.get(index).copied().unwrap_or(false);
                let rest = if is_chosen { picked } else { plain };
                let paints = Paints {
                    rest,
                    hover: Paint {
                        bg: hex(c.raised),
                        edge: hex(c.border),
                        ..rest
                    },
                    pressed: picked,
                    ring: hex(c.accent),
                };
                // Only one segment shows the previewed state; disabled greys them all.
                let held = preview.filter(|_| index == 1 || disabled);
                let element = div()
                    .id((id, index))
                    .role(Role::RadioButton)
                    .aria_label(label.clone())
                    .aria_selected(is_chosen)
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(height)
                    .px_3()
                    .rounded(px(10.));
                let element = if is_chosen {
                    element.font_weight(FontWeight::SEMIBOLD)
                } else {
                    element
                };
                let element = paint(element, paints, held, disabled).child(label);
                match &on_pick {
                    Some(pick) if !disabled => {
                        let pick = pick.clone();
                        element.on_click(move |_, window, cx| pick(&index, window, cx))
                    }
                    _ => element,
                }
            });
        div().flex().flex_wrap().gap_1().children(segments)
    }
}
