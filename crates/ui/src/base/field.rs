use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input as LibraryInput, InputState};
use gpui_kit::{
    App, AppContext as _, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, anchored, deferred, div, px,
};

use super::theme::{Paint, Paints, greyed, hex, icon, live, paint, tokens};
use crate::catalogue::State;
use crate::design::control_height;

/// What a text field holds. Keep it in the view, one per field.
pub type TextState = InputState;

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
        }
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
        let field = div()
            .debug_selector(move || selector.to_string())
            .flex()
            .items_center()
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
            .child(
                LibraryInput::new(&self.state)
                    .appearance(false)
                    .aria_label(self.name)
                    .disabled(disabled),
            );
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
            .unwrap_or_else(|| "Choose...".into());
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
