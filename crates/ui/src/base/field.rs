use std::rc::Rc;

use afe_lock_core::tr;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input as LibraryInput, InputState};
use gpui_kit::{
    App, AppContext as _, Bounds, ElementId, Entity, EntityInputHandler as _, Global,
    HitboxBehavior, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Pixels,
    RenderOnce, Role, ScrollHandle, ScrollWheelEvent, SharedString, Size,
    StatefulInteractiveElement as _, Styled as _, TouchPhase, Window, anchored, canvas, deferred,
    div, point, px,
};

use super::button::BaseIconButton;
use super::theme::{Paint, Paints, greyed, hex, icon, live, paint, tokens};
use crate::catalogue::State;
use crate::design::control_height;

/// What a text field says happened to it.
pub use gpui_kit::component::input::InputEvent as TextEvent;

/// What a text field holds. Keep it in the view, one per field.
pub type TextState = InputState;

/// Where the page scrolls, so that the field being typed in stays in sight when the window
/// shrinks under a keyboard.
#[derive(Default)]
struct Reveal {
    scroll: ScrollHandle,
    /// What floats over the foot of the page.
    room: Pixels,
    /// The field and window last made room for: scrolling away afterwards is left alone.
    seen: Option<(SharedString, Size<Pixels>)>,
}

impl Global for Reveal {}

/// Tells the fields where the page scrolls, and how much of its foot is covered.
pub fn reveal_in(scroll: &ScrollHandle, room: Pixels, cx: &mut App) {
    let reveal = cx.default_global::<Reveal>();
    (reveal.scroll, reveal.room) = (scroll.clone(), room);
}

fn reveal(name: &SharedString, field: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let now = Some((name.clone(), window.viewport_size()));
    let reveal = cx.default_global::<Reveal>();
    if reveal.seen == now {
        return;
    }
    reveal.seen = now;
    let under = field.bottom() - (reveal.scroll.bounds().bottom() - reveal.room);
    if under > px(0.) {
        let mut at = reveal.scroll.offset();
        at.y -= under;
        reveal.scroll.set_offset(at);
        window.defer(cx, |window, _| window.refresh());
    }
}

/// The finger sliding over a field.
#[derive(Default)]
struct Slide {
    /// Where the finger came down: each later step of the same drag says so again.
    from: gpui_kit::Point<Pixels>,
    /// Where it is along the line.
    x: Pixels,
    /// Whether it goes along the line rather than down the page: known once it moves.
    along: Option<bool>,
    lifted: bool,
}

impl Global for Slide {}

/// On a phone, a finger slid along a focused field takes the cursor with it: the library
/// would only scroll the text.
fn slid(state: &Entity<TextState>) -> impl IntoElement {
    let state = state.clone();
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                if !phase.capture() || !hitbox.should_handle_scroll(window) {
                    return;
                }
                let delta = event.delta.pixel_delta(window.line_height());
                let slide = cx.default_global::<Slide>();
                // A scroll starts where the finger came down, with its first step.
                if event.touch_phase == TouchPhase::Started {
                    *slide = Slide {
                        from: event.position,
                        x: event.position.x,
                        ..Slide::default()
                    };
                }
                // A drag that came down elsewhere: the page scrolled this field under it.
                if event.position != slide.from {
                    return;
                }
                // A fling goes on after the lift: kept from the text, and no more.
                let flung = slide.lifted;
                // The lift brings the last stretch of the finger's way.
                slide.lifted |=
                    matches!(event.touch_phase, TouchPhase::Ended | TouchPhase::Cancelled);
                if delta == point(px(0.), px(0.))
                    || !*slide.along.get_or_insert(delta.x.abs() > delta.y.abs())
                {
                    return;
                }
                if !flung {
                    slide.x += delta.x;
                    let finger = point(slide.x, bounds.center().y);
                    move_cursor(&state, finger, window, cx);
                }
                cx.stop_propagation();
            });
        },
    )
    .absolute()
    .size_full()
}

/// Puts the cursor in a one line field at the letter nearest to a place on it.
fn move_cursor(
    state: &Entity<TextState>,
    at: gpui_kit::Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    state.update(cx, |state, cx| {
        let value = state.value();
        let offset = match state.character_index_for_point(at, window, cx) {
            // The letter under the finger: the cursor goes to its nearer side, as a tap does.
            Some(utf16) => {
                let mut before = 0;
                let start = value
                    .char_indices()
                    .find(|(_, letter)| {
                        let here = before >= utf16;
                        before += letter.len_utf16();
                        here
                    })
                    .map_or(value.len(), |(byte, _)| byte);
                let end = start + value[start..].chars().next().map_or(0, char::len_utf8);
                match state.range_to_bounds(&(start..end)) {
                    Some(letter) if at.x > letter.center().x => end,
                    _ => start,
                }
            }
            // Past either end of the text.
            None => match state.range_to_bounds(&(0..0)) {
                Some(start) if at.x < start.left() => 0,
                _ => value.len(),
            },
        };
        state.set_selected_range(offset..offset, cx);
    });
}

pub fn text_state(
    window: &mut Window,
    cx: &mut App,
    placeholder: &'static str,
    value: &'static str,
) -> Entity<TextState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(placeholder)
            .default_value(value)
    })
}

/// Puts the cursor in a field with all of it selected: typing replaces what is there.
pub fn focus_all(state: &Entity<TextState>, window: &mut Window, cx: &mut App) {
    state.update(cx, |state, cx| {
        state.focus(window, cx);
        state.select_all(window, cx);
    });
}

fn error_line(message: SharedString, cx: &App) -> gpui_kit::Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .text_sm()
        .text_color(hex(tokens(cx).c.danger))
        .child(icon(IconName::CircleAlert, 14.))
        .child(message)
}

/// One line of text.
#[derive(IntoElement)]
pub struct BaseInput {
    state: Entity<TextState>,
    name: SharedString,
    preview: Option<State>,
    disabled: bool,
    narrow: bool,
    error: Option<SharedString>,
    clear: Option<&'static str>,
}

impl BaseInput {
    pub fn new(state: &Entity<TextState>, name: impl Into<SharedString>) -> Self {
        BaseInput {
            state: state.clone(),
            name: name.into(),
            preview: None,
            disabled: false,
            narrow: false,
            error: None,
            clear: None,
        }
    }

    /// While something is typed, a "×" at its end empties it; `id` names that button.
    pub fn clearable(mut self, id: &'static str) -> Self {
        self.clear = Some(id);
        self
    }

    /// For a few characters, such as a time.
    pub fn narrow(mut self) -> Self {
        self.narrow = true;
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

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }
}

impl RenderOnce for BaseInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        use gpui_kit::Focusable as _;
        let tokens = tokens(cx);
        let c = tokens.c;
        let disabled = !live(self.preview, self.disabled);
        let focused = self.preview == Some(State::Focus)
            || self.state.read(cx).focus_handle(cx).is_focused(window);
        let edge = if self.error.is_some() {
            hex(c.danger)
        } else if focused {
            hex(c.accent)
        } else if self.preview == Some(State::Hover) {
            hex(c.border)
        } else {
            hex(c.border).opacity(0.55)
        };
        let selector = self.name.clone();
        let watched = (focused && self.preview.is_none()).then(|| {
            let name = self.name.clone();
            canvas(
                move |bounds, window, cx| reveal(&name, bounds, window, cx),
                |_, (), _, _| {},
            )
            .absolute()
            .size_full()
        });
        let typed = !self.state.read(cx).value().is_empty();
        let clear = self.clear.filter(|_| typed && !disabled).map(|id| {
            let state = self.state.clone();
            BaseIconButton::new(id, IconName::X, tr!("common.clear"))
                .inside()
                .on_click(move |_, window, cx| {
                    state.update(cx, |state, cx| {
                        state.set_value("", window, cx);
                        state.focus(window, cx);
                    });
                })
        });
        let state = self.state.clone();
        let field = div()
            .debug_selector(move || selector.to_string())
            .relative()
            .flex()
            .items_center()
            // A press on its edge or padding is a press on it too. It also asks for the
            // keyboard again: a phone shows it by itself only when a field gets the cursor.
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if !disabled {
                    state.update(cx, |state, cx| state.focus(window, cx));
                    window.request_virtual_keyboard();
                }
            })
            .w(px(if self.narrow { 90. } else { 220. }))
            .h(px(control_height(tokens.touch)))
            .rounded(px(10.))
            .border_2()
            .border_color(edge)
            .bg(hex(if disabled { c.raised } else { c.surface }))
            .hover(move |s| {
                if focused {
                    s
                } else {
                    s.border_color(hex(c.border))
                }
            })
            // Before the text, to be offered a slide first.
            .children(
                (tokens.touch && focused && !disabled && self.preview.is_none())
                    .then(|| slid(&self.state)),
            )
            .child(
                div().flex_1().min_w_0().h_full().child(
                    LibraryInput::new(&self.state)
                        .appearance(false)
                        // The whole box takes a hold or a double tap, not only the line of text.
                        .size_full()
                        .py_0()
                        .line_height(px(if tokens.touch { 28. } else { 20. }))
                        .aria_label(self.name)
                        .disabled(disabled),
                ),
            )
            .children(clear.map(|clear| div().pr(px(1.)).child(clear)))
            .children(watched);
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(field)
            .children(self.error.map(|message| error_line(message, cx)))
    }
}

type Pick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;
type Toggle = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// One choice among several, listed when open.
#[derive(IntoElement)]
pub struct BaseDropdown {
    id: &'static str,
    name: SharedString,
    options: Vec<SharedString>,
    chosen: Option<usize>,
    open: bool,
    preview: Option<State>,
    disabled: bool,
    error: Option<SharedString>,
    on_toggle: Option<Toggle>,
    on_pick: Option<Pick>,
}

impl BaseDropdown {
    pub fn new<T: Into<SharedString>>(
        id: &'static str,
        name: impl Into<SharedString>,
        options: impl IntoIterator<Item = T>,
        chosen: Option<usize>,
    ) -> Self {
        BaseDropdown {
            id,
            name: name.into(),
            options: options.into_iter().map(Into::into).collect(),
            chosen,
            open: false,
            preview: None,
            disabled: false,
            error: None,
            on_toggle: None,
            on_pick: None,
        }
    }

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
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

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    pub fn on_toggle(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    pub fn on_pick(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for BaseDropdown {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = tokens(cx);
        let c = tokens.c;
        let height = px(control_height(tokens.touch));
        let text = self
            .chosen
            .and_then(|i| self.options.get(i).cloned())
            .unwrap_or_else(|| tr!("base.choose").into());
        let open = self.open;
        let edge = match &self.error {
            Some(_) => hex(c.danger),
            None if open => hex(c.accent),
            None => hex(c.border).opacity(0.45),
        };
        let rest = Paint {
            bg: hex(c.surface),
            edge,
            text: hex(if self.chosen.is_some() {
                c.text
            } else {
                c.muted
            }),
        };
        let paints = Paints {
            rest,
            hover: Paint {
                bg: hex(c.raised),
                edge: hex(c.border),
                ..rest
            },
            pressed: Paint {
                bg: hex(c.accent_soft),
                ..rest
            },
            disabled: greyed(c),
            ring: hex(c.accent),
            glow: None,
        };
        let trigger = div()
            .id(self.id)
            .role(Role::ComboBox)
            .aria_label(self.name)
            .aria_expanded(open)
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .w(px(220.))
            .h(height)
            .px_3()
            .rounded(px(10.));
        let trigger = paint(trigger, paints, self.preview, self.disabled)
            .child(text)
            .child(icon(IconName::ChevronDown, 16.));
        let answers = live(self.preview, self.disabled);
        let trigger = match &self.on_toggle {
            Some(toggle) if answers => {
                let toggle = toggle.clone();
                trigger.on_click(move |_, window, cx| toggle(&!open, window, cx))
            }
            _ => trigger,
        };
        let list = open.then(|| {
            let chosen = self.chosen;
            let id = self.id;
            let options = self.options.into_iter().enumerate().map(|(index, label)| {
                let is_chosen = chosen == Some(index);
                let option = div()
                    .id(ElementId::from((id, index)))
                    .role(Role::ListBoxOption)
                    .aria_label(label.clone())
                    .aria_selected(is_chosen)
                    .tab_index(0)
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(height)
                    .px_3()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .border_2()
                    .border_color(hex(c.surface).opacity(0.))
                    .hover(move |s| s.bg(hex(c.raised)))
                    .focus_visible(move |s| s.border_color(hex(c.accent)))
                    .child(label)
                    .children(is_chosen.then(|| icon(IconName::Check, 16.)));
                match (&self.on_pick, &self.on_toggle) {
                    (Some(pick), Some(toggle)) => {
                        let (pick, toggle) = (pick.clone(), toggle.clone());
                        option.on_click(move |_, window, cx| {
                            pick(&index, window, cx);
                            toggle(&false, window, cx);
                        })
                    }
                    _ => option,
                }
            });
            div()
                .w(px(220.))
                .mt_1()
                .p_1()
                .rounded(px(10.))
                .border_1()
                .border_color(hex(c.border))
                .bg(hex(c.surface))
                .text_color(hex(c.text))
                .shadow_lg()
                .children(options)
        });
        // A live list floats over what follows; a previewed one takes its place in the page.
        let list = list.map(|list| {
            if self.preview.is_some() {
                list.into_any_element()
            } else {
                deferred(anchored().child(list.occlude()))
                    .with_priority(1)
                    .into_any_element()
            }
        });
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(trigger)
            .children(list)
            .children(self.error.map(|message| error_line(message, cx)))
    }
}
