//! The chosen colours, where every component reads them, and the shared look of controls.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{
    App, BoxShadow, Div, FontWeight, Global, Hsla, InteractiveElement as _, ParentElement as _,
    SharedString, Stateful, StatefulInteractiveElement as _, Styled as _, div, point, px, rgb,
};

use super::icon::drawing;
use crate::catalogue::State;
use crate::design::{Colors, Hue, Look, colors, glyph, is_dark};

/// What a component needs to draw itself.
#[derive(Clone, Copy)]
pub struct Tokens {
    pub c: Colors,
    pub touch: bool,
    pub dark: bool,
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
    let dark = is_dark(look.mode, system_dark);
    cx.set_global(Tokens { c, touch, dark });
    let mode = if dark {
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
    named("title", text.into()).text_xl()
}

/// The name of a part inside a section.
pub fn subheading(text: impl Into<SharedString>) -> Div {
    named("part", text.into()).text_base()
}

/// Bold, and found by tests as `kind:text`.
fn named(kind: &'static str, text: SharedString) -> Div {
    let id = text.clone();
    div()
        .debug_selector(move || format!("{kind}:{id}"))
        .font_weight(FontWeight::BOLD)
        .child(text)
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

/// The colour of an icon of AFE's extra ones, in the current mode.
pub fn hue(hue: Hue, cx: &App) -> Hsla {
    hex(hue.color(tokens(cx).dark))
}

/// A group's or profile's icon: its glyph on a soft square of its colour.
pub fn icon_tile(name: &str, size: f32, cx: &App) -> Div {
    let (glyph, shade) = glyph(name);
    let color = hue(shade, cx);
    let tile = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(size * 0.28))
        .bg(color.opacity(0.18))
        .text_color(color);
    match art(name) {
        Some(art) => tile.child(drawing(art, size * 0.82)),
        None => tile.child(icon(glyph, size * 0.55)),
    }
}

macro_rules! drawings {
    ($name:ident: $($icon:literal)*) => {
        match $name {
            $($icon => Some(include_str!(concat!("../../../../assets/icons/", $icon, ".svg"))),)*
            _ => None,
        }
    };
}

/// The drawing of an icon one picks, or of a ready-made Focus.
pub fn art(name: &str) -> Option<&'static str> {
    drawings!(name: "gamepad-2" "message-circle" "play" "music" "users" "shopping-bag" "newspaper" "mail" "tv" "camera" "globe" "book-open" "briefcase" "code" "dumbbell" "moon" "heart" "dices" "wallet" "headphones" "smartphone" "film" "trophy" "football" "rocket" "brain" "coffee" "pizza" "plane" "car" "bed" "sun" "leaf" "flame" "palette" "graduation-cap" "chart" "bell" "paw" "star" "pomodoro-work" "pomodoro-study" "wind-down")
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Paint {
    pub bg: Hsla,
    pub edge: Hsla,
    pub text: Hsla,
}

#[derive(Clone, Copy)]
pub struct Paints {
    pub rest: Paint,
    pub hover: Paint,
    pub pressed: Paint,
    pub disabled: Paint,
    /// The edge of a focused control.
    pub ring: Hsla,
    /// The light under a hovered control that should stand out most.
    pub glow: Option<Hsla>,
}

/// An inactive control: grey, whatever it was.
pub(crate) fn greyed(c: Colors) -> Paint {
    Paint {
        bg: hex(c.raised),
        edge: hex(c.raised),
        text: hex(c.muted),
    }
}

fn lift(glow: Hsla) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: glow,
        offset: point(px(0.), px(3.)),
        blur_radius: px(14.),
        spread_radius: px(0.),
        inset: false,
    }]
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
        return set(element, paints.disabled);
    }
    match preview {
        Some(State::Hover) => {
            let held = set(element, paints.hover);
            match paints.glow {
                Some(glow) => held.shadow(lift(glow)),
                None => held,
            }
        }
        Some(State::Pressed) => set(element, paints.pressed),
        Some(State::Focus) => set(element, paints.rest).border_color(paints.ring),
        _ => {
            let Paints {
                rest,
                hover,
                pressed,
                ring,
                glow,
                ..
            } = paints;
            set(element, rest)
                .tab_index(0)
                .cursor_pointer()
                .hover(move |s| {
                    let s = s
                        .bg(hover.bg)
                        .border_color(hover.edge)
                        .text_color(hover.text);
                    match glow {
                        Some(glow) => s.shadow(lift(glow)),
                        None => s,
                    }
                })
                .active(move |s| s.bg(pressed.bg).border_color(pressed.edge))
                .focus_visible(move |s| s.border_color(ring))
        }
    }
}
