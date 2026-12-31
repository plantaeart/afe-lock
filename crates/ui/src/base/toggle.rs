use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::{
    App, ElementId, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::drawing;
use super::motion::{mix, turning};
use super::theme::{Paint, Paints, greyed, hex, icon, live, paint, tokens};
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
        disabled: Paint {
            text: hex(c.muted),
            ..bare
        },
        ring: hex(c.accent),
        glow: None,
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let on = self.on;
        let turned = window.with_id(self.id.clone(), |window| turning(on, window, cx));
        let tokens = tokens(cx);
        let c = tokens.c;
        let active = live(self.preview, self.disabled);
        let (knob_color, track_color) = if active {
            (
                mix(hex(c.text), hex(c.on_accent), turned),
                mix(hex(c.border), hex(c.accent), turned),
            )
        } else {
            (hex(c.muted), hex(c.raised))
        };
        // 44 wide with 3 on each side: the knob travels 20.
        let knob = div()
            .size(px(18.))
            .ml(px(20. * turned))
            .rounded_full()
            .bg(knob_color);
        let track = div()
            .flex()
            .items_center()
            .w(px(44.))
            .h(px(24.))
            .px(px(3.))
            .rounded_full()
            .bg(track_color);
        let id = self.id.clone();
        let element = div()
            .id(self.id)
            .debug_selector(move || id.to_string())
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
        let active = live(self.preview, self.disabled);
        let fill = if active { c.accent } else { c.muted };
        let edge = match (&self.error, checked) {
            (Some(_), _) => c.danger,
            (None, true) => fill,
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
            mark.bg(hex(fill))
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
    id: SharedString,
    options: Vec<SharedString>,
    chosen: Vec<bool>,
    barred: Vec<bool>,
    preview: Option<State>,
    disabled: bool,
    on_pick: Option<Change<usize>>,
    /// A drawing before the words of an option.
    pictures: Vec<Option<&'static str>>,
}

impl BaseSegmented {
    pub fn new<T: Into<SharedString>>(
        id: impl Into<SharedString>,
        options: impl IntoIterator<Item = T>,
    ) -> Self {
        let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
        BaseSegmented {
            id: id.into(),
            chosen: vec![false; options.len()],
            options,
            barred: Vec::new(),
            preview: None,
            disabled: false,
            on_pick: None,
            pictures: Vec::new(),
        }
    }

    /// An SVG drawing before each option's words, or none.
    pub fn pictures(mut self, pictures: impl IntoIterator<Item = Option<&'static str>>) -> Self {
        self.pictures = pictures.into_iter().collect();
        self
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

    /// Options that cannot be picked now.
    pub fn barred(mut self, barred: impl IntoIterator<Item = bool>) -> Self {
        self.barred = barred.into_iter().collect();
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        // Each segment takes or loses its tint smoothly.
        let turned: Vec<f32> = (0..self.options.len())
            .map(|index| {
                let on = self.chosen.get(index).copied().unwrap_or(false);
                let id = ElementId::NamedInteger(self.id.clone(), index as u64);
                window.with_id(id, |window| turning(on, window, cx))
            })
            .collect();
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
        let barred = self.barred;
        let on_pick = self.on_pick;
        let pictures = self.pictures;
        let segments = self
            .options
            .into_iter()
            .enumerate()
            .map(move |(index, label)| {
                let is_chosen = chosen.get(index).copied().unwrap_or(false);
                let part = turned.get(index).copied().unwrap_or(0.);
                let rest = Paint {
                    bg: mix(plain.bg, picked.bg, part),
                    edge: mix(plain.edge, picked.edge, part),
                    text: plain.text,
                };
                let paints = Paints {
                    rest,
                    hover: if is_chosen {
                        // Still the chosen one under the pointer, a shade stronger.
                        Paint {
                            bg: picked.bg.blend(hex(c.accent).opacity(0.14)),
                            ..picked
                        }
                    } else {
                        Paint {
                            bg: hex(c.raised),
                            edge: hex(c.border),
                            ..rest
                        }
                    },
                    pressed: picked,
                    disabled: if is_chosen {
                        // Grey, and still told apart from the others.
                        Paint {
                            edge: hex(c.muted),
                            ..greyed(c)
                        }
                    } else {
                        Paint {
                            bg: rest.bg,
                            edge: rest.edge,
                            text: hex(c.muted),
                        }
                    },
                    ring: hex(c.accent),
                    glow: None,
                };
                // Only one segment shows the previewed state; disabled greys them all.
                let held = preview.filter(|_| index == 1 || disabled);
                let segment = ElementId::NamedInteger(id.clone(), index as u64);
                let element = div()
                    .id(segment.clone())
                    .debug_selector(move || segment.to_string())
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
                let off = disabled || barred.get(index).copied().unwrap_or(false);
                let picture = pictures.get(index).copied().flatten().map(|svg| {
                    let id = format!("flag-{}-{index}", id);
                    div().debug_selector(move || id).child(drawing(svg, 20.))
                });
                let element = paint(element, paints, held, off)
                    .gap_2()
                    .children(picture)
                    .child(label);
                match &on_pick {
                    Some(pick) if !off => {
                        let pick = pick.clone();
                        element.on_click(move |_, window, cx| pick(&index, window, cx))
                    }
                    _ => element,
                }
            });
        div().flex().flex_wrap().gap_1().children(segments)
    }
}
