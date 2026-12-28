use gpui_kit::assets::IconName;
use gpui_kit::{
    App, ClickEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};

use super::overlay::BaseTooltip;
use super::theme::{Paint, Paints, hex, icon, live, paint, tokens};
use crate::catalogue::State;
use crate::design::control_height;

pub(crate) type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Variant {
    #[default]
    Default,
    Primary,
    Secondary,
    Quiet,
    Danger,
}

fn paints(variant: Variant, cx: &App) -> Paints {
    let c = tokens(cx).c;
    let clear = hex(c.background).opacity(0.);
    let soft_edge = hex(c.border).opacity(0.45);
    let one = |bg, edge, text| Paint { bg, edge, text };
    let (rest, hover, pressed) = match variant {
        Variant::Primary => {
            let accent = hex(c.accent);
            let toward = hex(c.background);
            let shade = |amount| accent.blend(toward.opacity(amount));
            (
                one(accent, accent, hex(c.on_accent)),
                one(shade(0.14), shade(0.14), hex(c.on_accent)),
                one(shade(0.26), shade(0.26), hex(c.on_accent)),
            )
        }
        Variant::Default => (
            one(hex(c.surface), soft_edge, hex(c.text)),
            one(hex(c.raised), hex(c.border), hex(c.text)),
            one(hex(c.accent_soft), hex(c.border), hex(c.text)),
        ),
        Variant::Secondary => {
            let raised = hex(c.raised);
            (
                one(raised, clear, hex(c.text)),
                one(
                    raised.blend(hex(c.border).opacity(0.3)),
                    hex(c.border),
                    hex(c.text),
                ),
                one(
                    raised.blend(hex(c.border).opacity(0.5)),
                    hex(c.border),
                    hex(c.text),
                ),
            )
        }
        Variant::Quiet => (
            one(clear, clear, hex(c.muted)),
            one(hex(c.raised), clear, hex(c.text)),
            one(hex(c.accent_soft), clear, hex(c.text)),
        ),
        Variant::Danger => {
            let danger = hex(c.danger);
            (
                one(danger.opacity(0.09), danger.opacity(0.3), danger),
                one(danger.opacity(0.16), danger.opacity(0.6), danger),
                one(danger.opacity(0.24), danger, danger),
            )
        }
    };
    Paints {
        rest,
        hover,
        pressed,
        // On the accent itself the ring must be another colour to show.
        ring: hex(if variant == Variant::Primary {
            c.text
        } else {
            c.accent
        }),
    }
}

/// A button with a label.
#[derive(IntoElement)]
pub struct BaseButton {
    id: ElementId,
    label: SharedString,
    variant: Variant,
    icon: Option<IconName>,
    preview: Option<State>,
    disabled: bool,
    wide: bool,
    on_click: Option<Click>,
}

impl BaseButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        BaseButton {
            id: id.into(),
            label: label.into(),
            variant: Variant::Default,
            icon: None,
            preview: None,
            disabled: false,
            wide: false,
            on_click: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.variant = Variant::Primary;
        self
    }

    pub fn secondary(mut self) -> Self {
        self.variant = Variant::Secondary;
        self
    }

    pub fn quiet(mut self) -> Self {
        self.variant = Variant::Quiet;
        self
    }

    pub fn danger(mut self) -> Self {
        self.variant = Variant::Danger;
        self
    }

    pub fn icon(mut self, icon: IconName) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Holds a state still: hover, focus, pressed, disabled or loading.
    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn wide(mut self) -> Self {
        self.wide = true;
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

impl RenderOnce for BaseButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let loading = self.preview == Some(State::Loading);
        let answers = live(self.preview, self.disabled) && !loading;
        let shown_icon = if loading {
            Some(IconName::LoaderCircle)
        } else {
            self.icon
        };
        let element = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.label.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap_2()
            .h(px(control_height(tokens(cx).touch)))
            .px_4()
            .rounded(px(10.))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap();
        let element = if self.wide { element.w_full() } else { element };
        let element = paint(
            element,
            paints(self.variant, cx),
            self.preview,
            self.disabled,
        )
        .children(shown_icon.map(|name| icon(name, 16.)))
        .child(self.label);
        match self.on_click {
            Some(handler) if answers => element.on_click(handler),
            _ => element,
        }
    }
}

/// A button with only an icon: its name is read out and shown when pointed at.
#[derive(IntoElement)]
pub struct BaseIconButton {
    id: ElementId,
    icon: IconName,
    name: SharedString,
    preview: Option<State>,
    on: bool,
    disabled: bool,
    on_click: Option<Click>,
}

impl BaseIconButton {
    pub fn new(id: impl Into<ElementId>, icon: IconName, name: impl Into<SharedString>) -> Self {
        BaseIconButton {
            id: id.into(),
            icon,
            name: name.into(),
            preview: None,
            on: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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

impl RenderOnce for BaseIconButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut shades = paints(Variant::Quiet, cx);
        if self.on {
            // Chosen: tinted and outlined, not told by colour alone.
            let c = tokens(cx).c;
            shades.rest = Paint {
                bg: hex(c.accent_soft),
                edge: hex(c.accent),
                text: hex(c.text),
            };
        }
        let side = px(control_height(tokens(cx).touch));
        let element = div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.name.clone())
            .aria_selected(self.on)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(side)
            .rounded(px(10.));
        let element =
            paint(element, shades, self.preview, self.disabled).child(icon(self.icon, 18.));
        if !live(self.preview, self.disabled) {
            return element;
        }
        let name = self.name;
        let element = element.tooltip(move |_, cx| BaseTooltip::view(name.clone(), cx));
        match self.on_click {
            Some(handler) => element.on_click(handler),
            None => element,
        }
    }
}
