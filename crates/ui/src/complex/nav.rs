use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::{
    App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use crate::base::{BaseTooltip, hex, icon, tokens};
use crate::catalogue::State;
use crate::face::{Face, face};

type Pick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

#[derive(Clone, Copy)]
pub struct NavItem {
    pub icon: IconName,
    pub name: &'static str,
}

/// An entry's icon, with a dot when something new waits behind it.
fn mark(name: IconName, current: bool, badge: bool, cx: &App) -> gpui_kit::Div {
    let c = tokens(cx).c;
    let dot = badge.then(|| {
        div()
            .debug_selector(|| "badge".into())
            .absolute()
            .top(px(-3.))
            .right(px(-5.))
            .size(px(10.))
            .rounded_full()
            .bg(hex(c.accent))
    });
    div()
        .relative()
        .text_color(hex(if current { c.accent } else { c.muted }))
        .child(icon(name, 20.))
        .children(dot)
}

/// One entry of a navigation bar. The current one is tinted, heavier and has a coloured icon.
fn entry(
    bar: &'static str,
    index: usize,
    item: NavItem,
    current: bool,
    preview: Option<State>,
    on_pick: Option<&Pick>,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let c = tokens(cx).c;
    // A previewed state is shown on the second entry.
    let held = preview.filter(|_| index == 1);
    let clear = hex(c.surface).opacity(0.);
    let element = div()
        .id((bar, index))
        .debug_selector(move || format!("{bar}-{index}"))
        .role(Role::Tab)
        .aria_label(item.name)
        .aria_selected(current)
        .tab_index(0)
        .flex()
        .items_center()
        .rounded(px(10.))
        .border_2()
        .border_color(if held == Some(State::Focus) {
            hex(c.accent)
        } else {
            clear
        })
        .cursor_pointer()
        .focus_visible(move |s| s.border_color(hex(c.accent)));
    let element = if current {
        element
            .bg(hex(c.accent_soft))
            .font_weight(FontWeight::SEMIBOLD)
    } else if held == Some(State::Hover) {
        element.bg(hex(c.raised))
    } else {
        element.hover(move |s| s.bg(hex(c.raised)))
    };
    match on_pick {
        Some(pick) => {
            let pick = pick.clone();
            element.on_click(move |_, window, cx| pick(&index, window, cx))
        }
        None => element,
    }
}

/// The navigation of a wide window; icons only when it is narrower.
#[derive(IntoElement)]
pub struct ComplexSideBar {
    id: &'static str,
    items: Vec<NavItem>,
    current: usize,
    icons_only: bool,
    badge: Option<usize>,
    preview: Option<State>,
    on_pick: Option<Pick>,
}

impl ComplexSideBar {
    pub fn new(id: &'static str, items: &[NavItem], current: usize) -> Self {
        ComplexSideBar {
            id,
            items: items.to_vec(),
            current,
            icons_only: false,
            badge: None,
            preview: None,
            on_pick: None,
        }
    }

    /// The entry with something new behind it.
    pub fn badge(mut self, badge: Option<usize>) -> Self {
        self.badge = badge;
        self
    }

    pub fn icons_only(mut self, icons_only: bool) -> Self {
        self.icons_only = icons_only;
        self
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn on_pick(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexSideBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let narrow = self.icons_only;
        let brand = div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .pb_3()
            .font_weight(FontWeight::SEMIBOLD)
            .child(face(Face::Roar, 32.));
        let brand = if narrow {
            brand.justify_center()
        } else {
            brand.child("AFE lock")
        };
        let items = self.items.iter().enumerate().map(|(index, &item)| {
            let current = index == self.current;
            let element = entry(
                self.id,
                index,
                item,
                current,
                self.preview,
                self.on_pick.as_ref(),
                cx,
            )
            .h(px(44.))
            .px_3()
            .gap_3()
            .child(mark(item.icon, current, self.badge == Some(index), cx));
            if narrow {
                element
                    .justify_center()
                    .tooltip(move |_, cx| BaseTooltip::view(SharedString::from(item.name), cx))
            } else {
                element.child(item.name)
            }
        });
        div()
            .id(self.id)
            .role(Role::TabList)
            .flex()
            .flex_col()
            .flex_none()
            .gap_1()
            .p_3()
            .w(px(if narrow { 76. } else { 212. }))
            // Against the window's edge on the left: square there.
            .rounded_r(px(16.))
            .bg(hex(c.surface))
            .child(brand)
            .children(items)
    }
}

/// The navigation of a phone.
#[derive(IntoElement)]
pub struct ComplexBottomBar {
    id: &'static str,
    items: Vec<NavItem>,
    current: usize,
    badge: Option<usize>,
    preview: Option<State>,
    on_pick: Option<Pick>,
}

impl ComplexBottomBar {
    pub fn new(id: &'static str, items: &[NavItem], current: usize) -> Self {
        ComplexBottomBar {
            id,
            items: items.to_vec(),
            current,
            badge: None,
            preview: None,
            on_pick: None,
        }
    }

    /// The entry with something new behind it.
    pub fn badge(mut self, badge: Option<usize>) -> Self {
        self.badge = badge;
        self
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn on_pick(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexBottomBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let items = self.items.iter().enumerate().map(|(index, &item)| {
            let current = index == self.current;
            entry(
                self.id,
                index,
                item,
                current,
                self.preview,
                self.on_pick.as_ref(),
                cx,
            )
            .flex_col()
            .justify_center()
            .flex_1()
            .h(px(56.))
            .text_xs()
            .child(mark(item.icon, current, self.badge == Some(index), cx))
            .child(item.name)
        });
        div()
            .id(self.id)
            .role(Role::TabList)
            .flex()
            .gap_1()
            .p_2()
            .w_full()
            .rounded(px(16.))
            .bg(hex(c.surface))
            .children(items)
    }
}
