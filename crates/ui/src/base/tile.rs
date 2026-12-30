use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};

use super::button::Click;
use super::motion::{mix, turning};
use super::overlay::BaseTooltip;
use super::theme::{Paint, Paints, greyed, hex, live, paint, tokens};
use crate::catalogue::State;
use crate::design::control_height;

/// Something to pick by clicking it whole: an app, an icon, a group. The chosen one is
/// tinted and outlined.
#[derive(IntoElement)]
pub struct BaseTile {
    id: ElementId,
    name: SharedString,
    chosen: bool,
    row: bool,
    named_on_hover: bool,
    preview: Option<State>,
    disabled: bool,
    children: Vec<AnyElement>,
    on_click: Option<Click>,
    tint: Option<Hsla>,
}

impl BaseTile {
    /// `name` is what is read out.
    pub fn new(id: impl Into<ElementId>, name: impl Into<SharedString>, chosen: bool) -> Self {
        BaseTile {
            id: id.into(),
            name: name.into(),
            chosen,
            row: false,
            named_on_hover: false,
            preview: None,
            disabled: false,
            children: Vec::new(),
            on_click: None,
            tint: None,
        }
    }

    /// Its parts side by side, instead of one above the other.
    pub fn row(mut self) -> Self {
        self.row = true;
        self
    }

    /// For a tile that shows no name: it appears when pointed at.
    pub fn named_on_hover(mut self) -> Self {
        self.named_on_hover = true;
        self
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A colour of its own: an edge in it tells it from its neighbours, and chosen it is
    /// filled with it.
    pub fn tint(mut self, tint: Hsla) -> Self {
        self.tint = Some(tint);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl ParentElement for BaseTile {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for BaseTile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let chosen = self.chosen;
        let turned = window.with_id(self.id.clone(), |window| turning(chosen, window, cx));
        let c = tokens(cx).c;
        let clear = hex(c.surface).opacity(0.);
        let rest = Paint {
            bg: mix(clear, hex(c.accent_soft), turned),
            edge: mix(clear, hex(c.accent), turned),
            text: hex(c.text),
        };
        let paints = Paints {
            rest,
            hover: if self.chosen {
                Paint {
                    bg: rest.bg.blend(hex(c.accent).opacity(0.14)),
                    ..rest
                }
            } else {
                Paint {
                    bg: hex(c.raised),
                    edge: hex(c.border),
                    ..rest
                }
            },
            pressed: Paint {
                bg: hex(c.accent_soft),
                ..rest
            },
            // A chosen one that cannot change still shows that it is chosen.
            disabled: if self.chosen {
                Paint {
                    edge: hex(c.muted),
                    ..greyed(c)
                }
            } else {
                greyed(c)
            },
            ring: hex(c.accent),
            glow: None,
        };
        let paints = match self.tint {
            Some(tint) => {
                let tinted = |paint: Paint| Paint {
                    bg: if chosen { tint.opacity(0.22) } else { paint.bg },
                    edge: tint.opacity(if chosen { 1. } else { 0.45 }),
                    ..paint
                };
                Paints {
                    rest: tinted(paints.rest),
                    hover: tinted(paints.hover),
                    pressed: tinted(paints.pressed),
                    ..paints
                }
            }
            None => paints,
        };
        let id = self.id.clone();
        let element = div()
            .id(self.id)
            .debug_selector(move || id.to_string())
            .role(Role::CheckBox)
            .aria_label(self.name.clone())
            .aria_selected(self.chosen)
            .flex()
            .flex_none()
            .items_center()
            .min_h(px(control_height(tokens(cx).touch)))
            .p_1()
            .rounded(px(12.));
        let element = if self.row {
            element.w_full().gap_3()
        } else {
            element.flex_col().justify_center().gap_1()
        };
        let element = paint(element, paints, self.preview, self.disabled).children(self.children);
        let name = self.name;
        let element = if self.named_on_hover {
            element.tooltip(move |_, cx| BaseTooltip::view(name.clone(), cx))
        } else {
            element
        };
        match self.on_click {
            Some(handler) if live(self.preview, self.disabled) => element.on_click(handler),
            _ => element,
        }
    }
}
