use afe_lock_core::tr;
use gpui_kit::assets::IconName;
use gpui_kit::{
    Anchor, AnyElement, App, ClickEvent, ElementId, FontWeight, Hsla, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, anchored, deferred, div, point, px,
    relative,
};

use std::rc::Rc;

use super::motion::{BaseLift, counting};
use super::overlay::BaseTooltip;
use super::theme::{Paint, Paints, greyed, hex, icon, live, paint, tokens};
use crate::catalogue::State;
use crate::design::{ButtonKind, Colors, WAY_BACK, control_height};

pub(crate) type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A soft fill of one colour, with words of that colour.
fn tinted(color: Hsla) -> (Paint, Paint, Paint) {
    let one = |bg, edge| Paint {
        bg,
        edge,
        text: color,
    };
    (
        one(color.opacity(0.09), color.opacity(0.3)),
        one(color.opacity(0.18), color),
        one(color.opacity(0.26), color),
    )
}

/// The colours of a button of one kind, in every state.
pub fn button_looks(kind: ButtonKind, c: Colors) -> Paints {
    let clear = hex(c.background).opacity(0.);
    let soft_edge = hex(c.border).opacity(0.45);
    let one = |bg, edge, text| Paint { bg, edge, text };
    let (rest, hover, pressed) = match kind {
        ButtonKind::Primary => {
            let accent = hex(c.accent);
            // Brighter under the pointer: a fainter one would look inactive.
            let bright = accent.blend(gpui_kit::white().opacity(0.14));
            let deep = accent.blend(gpui_kit::black().opacity(0.12));
            (
                one(accent, accent, hex(c.on_accent)),
                one(bright, bright, hex(c.on_accent)),
                one(deep, deep, hex(c.on_accent)),
            )
        }
        ButtonKind::Default => (
            one(hex(c.surface), soft_edge, hex(c.text)),
            one(hex(c.raised), hex(c.accent), hex(c.text)),
            one(hex(c.accent_soft), hex(c.accent), hex(c.text)),
        ),
        ButtonKind::Secondary => {
            let raised = hex(c.raised);
            (
                one(raised, clear, hex(c.text)),
                one(
                    raised.blend(hex(c.border).opacity(0.3)),
                    hex(c.accent),
                    hex(c.text),
                ),
                one(
                    raised.blend(hex(c.border).opacity(0.5)),
                    hex(c.accent),
                    hex(c.text),
                ),
            )
        }
        ButtonKind::Quiet => (
            one(clear, clear, hex(c.muted)),
            one(hex(c.raised), clear, hex(c.text)),
            one(hex(c.accent_soft), clear, hex(c.text)),
        ),
        ButtonKind::Danger => tinted(hex(c.danger)),
        ButtonKind::Edit => tinted(hex(c.info)),
        ButtonKind::Go => tinted(hex(c.success)),
    };
    let quiet = kind == ButtonKind::Quiet;
    Paints {
        rest,
        hover,
        pressed,
        disabled: if quiet {
            one(clear, clear, hex(c.muted).opacity(0.5))
        } else {
            greyed(c)
        },
        // On the accent itself the ring must be another colour to show.
        ring: hex(if kind == ButtonKind::Primary {
            c.text
        } else {
            c.accent
        }),
        glow: (kind == ButtonKind::Primary).then(|| hex(c.accent).opacity(0.55)),
    }
}

fn paints(kind: ButtonKind, cx: &App) -> Paints {
    button_looks(kind, tokens(cx).c)
}

/// A button with a label.
#[derive(IntoElement)]
pub struct BaseButton {
    id: ElementId,
    label: SharedString,
    variant: ButtonKind,
    icon: Option<IconName>,
    preview: Option<State>,
    disabled: bool,
    wide: bool,
    icon_only: bool,
    /// What is left of a wait it shows: a part of it, and that part in seconds.
    countdown: Option<(f32, u64)>,
    small: bool,
    on_click: Option<Click>,
}

impl BaseButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        BaseButton {
            id: id.into(),
            label: label.into(),
            variant: ButtonKind::Default,
            icon: None,
            preview: None,
            disabled: false,
            wide: false,
            icon_only: false,
            countdown: None,
            small: false,
            on_click: None,
        }
    }

    pub fn primary(mut self) -> Self {
        self.variant = ButtonKind::Primary;
        self
    }

    pub fn secondary(mut self) -> Self {
        self.variant = ButtonKind::Secondary;
        self
    }

    pub fn quiet(mut self) -> Self {
        self.variant = ButtonKind::Quiet;
        self
    }

    /// Goes back or cancels.
    pub fn way_back(mut self) -> Self {
        self.variant = WAY_BACK;
        self
    }

    pub fn danger(mut self) -> Self {
        self.variant = ButtonKind::Danger;
        self
    }

    /// Changes an item.
    pub fn edit(mut self) -> Self {
        self.variant = ButtonKind::Edit;
        self
    }

    /// Locks or starts.
    pub fn go(mut self) -> Self {
        self.variant = ButtonKind::Go;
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

    /// Shows that it is at work, and does nothing until then.
    pub fn loading(mut self) -> Self {
        self.preview = Some(State::Loading);
        self
    }

    /// Low enough for a window's header.
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }

    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    /// Shows its icon alone, square; its words are read out and shown on hover.
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    /// Fills up as a wait runs out, and does nothing until then: `part` of the wait, `left`
    /// seconds, is still to come.
    pub fn countdown(mut self, part: f32, left: u64) -> Self {
        self.countdown = Some((part, left));
        self.preview = Some(State::Rest);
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let filled = self.countdown.map(|(part, left)| {
            let id = self.id.clone();
            1. - window.with_id(id, |window| counting(part, left, window, cx))
        });
        let loading = self.preview == Some(State::Loading);
        let answers = live(self.preview, self.disabled) && !loading;
        let shown_icon = if loading {
            Some(IconName::LoaderCircle)
        } else {
            self.icon
        };
        let id = self.id.clone();
        let element = div()
            .id(self.id.clone())
            .debug_selector(move || id.to_string())
            .role(Role::Button)
            .aria_label(self.label.clone())
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap_2()
            .h(px(control_height(tokens(cx).touch)))
            .rounded(px(10.))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap();
        let element = match (self.icon_only, self.wide) {
            (true, _) => element.w(px(control_height(tokens(cx).touch))),
            (false, true) => element.px_4().w_full(),
            (false, false) => element.px_4(),
        };
        let element = if self.small {
            element.h(px(24.)).px_3().text_sm()
        } else {
            element
        };
        let fill = filled.map(|filled| {
            let id = self.id.clone();
            div()
                .debug_selector(move || format!("fill-{id}"))
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(relative(filled))
                .rounded(px(10.))
                .bg(hex(tokens(cx).c.accent).opacity(0.35))
        });
        let element = paint(
            element.relative(),
            paints(self.variant, cx),
            self.preview,
            self.disabled,
        )
        .children(fill)
        .children(shown_icon.map(|name| icon(name, 16.)))
        .children((!self.icon_only).then(|| self.label.clone()));
        let element = if self.icon_only && answers {
            let name = self.label;
            element.tooltip(move |_, cx| BaseTooltip::view(name.clone(), cx))
        } else {
            element
        };
        let handler = self.on_click.filter(|_| answers);
        // A click on a button never reaches the card under it.
        let element = element.on_click(move |event, window, cx| {
            cx.stop_propagation();
            if let Some(handler) = &handler {
                handler(event, window, cx);
            }
        });
        // A previewed button holds still.
        let still = !answers || self.preview.is_some();
        BaseLift::new(self.id, element).radius(10.).still(still)
    }
}

type Toggle = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// "⋮": the actions of a thing that are not worth a button each. A tap anywhere else closes it.
#[derive(IntoElement)]
pub struct BaseMenu {
    id: ElementId,
    open: bool,
    items: Vec<AnyElement>,
    on_toggle: Toggle,
}

impl BaseMenu {
    pub fn new(
        id: impl Into<ElementId>,
        open: bool,
        on_toggle: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        BaseMenu {
            id: id.into(),
            open,
            items: Vec::new(),
            on_toggle: Rc::new(on_toggle),
        }
    }

    pub fn item(mut self, item: impl IntoElement) -> Self {
        self.items.push(item.into_any_element());
        self
    }
}

impl RenderOnce for BaseMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let (open, toggle) = (self.open, self.on_toggle);
        let trigger = toggle.clone();
        let button = BaseIconButton::new(self.id, IconName::Ellipsis, tr!("base.more_actions"))
            .on(open)
            .on_click(move |_, window, cx| trigger(&!open, window, cx));
        // Under the list and over the rest of the window, so that nothing else is touched.
        let away = open.then(|| {
            let size = window.viewport_size();
            let away = div()
                .id("menu-away")
                .w(size.width)
                .h(size.height)
                .occlude()
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    toggle(&false, window, cx);
                });
            deferred(anchored().position(point(px(0.), px(0.))).child(away)).with_priority(1)
        });
        // Hung from the button's lower right corner, so that it covers neither it nor its card.
        let list = open.then(|| {
            let list = div()
                .flex()
                .flex_col()
                .gap_1()
                .mt_1()
                .p_1()
                .rounded(px(10.))
                .border_1()
                .border_color(hex(c.border))
                .bg(hex(c.surface))
                .shadow_lg()
                .occlude()
                .children(self.items);
            div().absolute().top(relative(1.)).right_0().child(
                deferred(
                    anchored()
                        .anchor(Anchor::TopRight)
                        .snap_to_window()
                        .child(list),
                )
                .with_priority(2),
            )
        });
        div()
            .relative()
            .flex()
            .flex_col()
            .children(away)
            .child(button)
            .children(list)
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
    inside: bool,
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
            inside: false,
            on_click: None,
        }
    }

    /// Small enough to sit inside a field or a message, within its edge.
    pub fn inside(mut self) -> Self {
        self.inside = true;
        self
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
        let mut shades = paints(ButtonKind::Quiet, cx);
        if self.on {
            // Chosen: tinted and outlined, not told by colour alone.
            let c = tokens(cx).c;
            shades.rest = Paint {
                bg: hex(c.accent_soft),
                edge: hex(c.accent),
                text: hex(c.text),
            };
        }
        let edge = if self.inside { 6. } else { 0. };
        let side = px(control_height(tokens(cx).touch) - edge);
        let id = self.id.clone();
        let element = div()
            .id(self.id.clone())
            .debug_selector(move || id.to_string())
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
        let still = !live(self.preview, self.disabled) || self.preview.is_some();
        let element = if live(self.preview, self.disabled) {
            let name = self.name;
            let element = element.tooltip(move |_, cx| BaseTooltip::view(name.clone(), cx));
            let handler = self.on_click;
            // A click on a button never reaches the card under it.
            element.on_click(move |event, window, cx| {
                cx.stop_propagation();
                if let Some(handler) = &handler {
                    handler(event, window, cx);
                }
            })
        } else {
            element
        };
        BaseLift::new(self.id, element).radius(10.).still(still)
    }
}
