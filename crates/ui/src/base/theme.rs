//! The chosen colours, where every component reads them, and the shared look of controls.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
    App, Div, FontWeight, Global, Hsla, InteractiveElement as _, ParentElement as _, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, div, px, rgb,
};

use crate::catalogue::State;
use crate::design::{Colors, Look, colors, is_dark};

/// What a component needs to draw itself.
#[derive(Clone, Copy)]
pub struct Tokens {
    pub c: Colors,
    pub touch: bool,
}

impl Global for Tokens {}

pub fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

pub fn tokens(cx: &App) -> Tokens {
    *cx.global::<Tokens>()
}

/// Shows a look now, in every window.
pub fn apply(look: Look, touch: bool, system_dark: bool, cx: &mut App) {
    let c = colors(look, system_dark);
    cx.set_global(Tokens { c, touch });
    let mode = if is_dark(look.mode, system_dark) {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);
    // The library only draws text fields here; the rest reads the tokens.
    Theme::update(cx, |theme| {
        theme.radius = px(10.);
        theme.font_size = px(15.);
        theme.shadow = false;
        theme.background = hex(c.surface);
        theme.foreground = hex(c.text);
        theme.muted_foreground = hex(c.muted);
        theme.border = hex(c.border);
        theme.input = hex(c.border);
        theme.ring = hex(c.accent);
        theme.caret = hex(c.accent);
        theme.selection = hex(c.accent).opacity(0.3);
        // The window header and its buttons.
        theme.title_bar = hex(c.background);
        theme.title_bar_border = hex(c.border).opacity(0.45);
        theme.secondary_hover = hex(c.raised);
        theme.secondary_active = hex(c.accent_soft);
        theme.danger = hex(c.danger);
        theme.danger_hover = hex(c.danger);
        theme.danger_active = hex(c.danger).opacity(0.8);
        theme.danger_foreground = hex(c.background);
    });
    cx.refresh_windows();
}

/// Larger as well as heavier: some system fonts have only one weight.
pub fn heading(text: impl Into<SharedString>) -> Div {
    div()
        .text_lg()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// Secondary text.
pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_sm()
        .text_color(hex(tokens(cx).c.muted))
        .child(text.into())
}

/// An icon in the text colour around it.
pub fn icon(name: IconName, size: f32) -> Div {
    div().flex_none().text_size(px(size)).child(name)
}

#[derive(Clone, Copy)]
pub(crate) struct Paint {
    pub bg: Hsla,
    pub edge: Hsla,
    pub text: Hsla,
}

#[derive(Clone, Copy)]
pub(crate) struct Paints {
    pub rest: Paint,
    pub hover: Paint,
    pub pressed: Paint,
    /// The edge of a focused control.
    pub ring: Hsla,
}

/// Whether a control in this preview answers to the user.
pub(crate) fn live(preview: Option<State>, disabled: bool) -> bool {
    !disabled && preview != Some(State::Disabled)
}

/// Gives a control its colours in every state. A preview holds one state still for the gallery.
pub(crate) fn paint(
    element: Stateful<Div>,
    paints: Paints,
    preview: Option<State>,
    disabled: bool,
) -> Stateful<Div> {
    let set =
        |element: Stateful<Div>, p: Paint| element.bg(p.bg).border_color(p.edge).text_color(p.text);
    let element = element.border_2();
    if !live(preview, disabled) {
        return set(element, paints.rest).opacity(0.45);
    }
    match preview {
        Some(State::Hover) => set(element, paints.hover),
        Some(State::Pressed) => set(element, paints.pressed),
        Some(State::Focus) => set(element, paints.rest).border_color(paints.ring),
        _ => {
            let Paints {
                rest,
                hover,
                pressed,
                ring,
            } = paints;
            set(element, rest)
                .tab_index(0)
                .cursor_pointer()
                .hover(move |s| {
                    s.bg(hover.bg)
                        .border_color(hover.edge)
                        .text_color(hover.text)
                })
                .active(move |s| s.bg(pressed.bg).border_color(pressed.edge))
                .focus_visible(move |s| s.border_color(ring))
        }
    }
}
