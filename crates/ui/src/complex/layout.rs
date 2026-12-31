use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, div, px,
};

use crate::base::{
    BaseBusyBar, BaseButton, BaseProgressBar, heading, hex, icon, note, spinner, tokens,
};
use crate::catalogue::State;
use crate::design::{Palette, Tone};
use crate::face::{Face, face};
use afe_lock_core::{Update, tr};

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Page title with a line that says what the page is for, after the way back; its action
/// and then the guard go to the right.
#[derive(IntoElement)]
pub struct ComplexPageHeader {
    title: SharedString,
    about: SharedString,
    back: Option<(SharedString, Click)>,
    action: Option<AnyElement>,
    guard: bool,
}

impl ComplexPageHeader {
    pub fn new(title: impl Into<SharedString>, about: impl Into<SharedString>) -> Self {
        ComplexPageHeader {
            title: title.into(),
            about: about.into(),
            back: None,
            action: None,
            guard: false,
        }
    }

    /// The guard at the end: for a phone, which has no side bar or window header to carry it.
    pub fn guard(mut self, guard: bool) -> Self {
        self.guard = guard;
        self
    }

    pub fn back(
        mut self,
        label: impl Into<SharedString>,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.back = Some((label.into(), Box::new(handler)));
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }
}

impl RenderOnce for ComplexPageHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .items_start()
            .gap_4()
            .w_full()
            .child(
                // Takes what the button and the guard leave.
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .flex_1()
                    .min_w(px(200.))
                    .children(self.back.map(|(label, handler)| {
                        BaseButton::new("way-back", label)
                            .way_back()
                            .icon(IconName::ArrowLeft)
                            .on_click(handler)
                    }))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .min_w_0()
                            .child(
                                div()
                                    .debug_selector(|| "page-title".into())
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(self.title),
                            )
                            .children((!self.about.is_empty()).then(|| note(self.about, cx))),
                    ),
            )
            // The page's button, then the guard where shown: the two wrap together and keep
            // to the right.
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .ml_auto()
                    .children(self.action)
                    .children(self.guard.then(|| {
                        div()
                            .debug_selector(|| "header-guard".into())
                            .child(face(Face::Happy, 44.))
                    })),
            )
    }
}

/// How many icons of a paired device have arrived, that they all have, or that it is
/// waited for.
#[derive(IntoElement)]
pub struct ComplexSyncBar {
    device: SharedString,
    got: usize,
    total: usize,
    waiting: bool,
}

impl ComplexSyncBar {
    pub fn new(device: impl Into<SharedString>, got: usize, total: usize) -> Self {
        ComplexSyncBar {
            device: device.into(),
            got,
            total,
            waiting: false,
        }
    }

    /// Nothing is arriving: the device has gone quiet.
    pub fn waiting(mut self, waiting: bool) -> Self {
        self.waiting = waiting;
        self
    }
}

impl RenderOnce for ComplexSyncBar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let done = !self.waiting && self.got >= self.total;
        let (selector, said) = if self.waiting {
            ("waiting", tr!("layout.waiting_for", device = self.device))
        } else if done {
            ("synced", tr!("layout.all_icons", device = self.device))
        } else {
            ("syncing", tr!("layout.getting_icons", device = self.device))
        };
        let count = format!("{}/{}", self.got, self.total);
        let part = self.got as f32 / self.total.max(1) as f32;
        let (edge, fill) = if done {
            (c.success, c.success)
        } else {
            (c.border, c.accent)
        };
        let mark = if done {
            let tick = div().flex_none().text_color(hex(c.success));
            Some(tick.child(icon(IconName::Check, 14.)).into_any_element())
        } else {
            (!self.waiting).then(|| spinner(14., cx).into_any_element())
        };
        div()
            .debug_selector(move || selector.into())
            .flex()
            .flex_col()
            .gap_1()
            .w(px(340.))
            .max_w_full()
            .px_4()
            .py_2()
            .rounded(px(16.))
            .border_1()
            .border_color(hex(edge))
            .bg(hex(c.surface))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .children(mark)
                    .child(div().flex_1().min_w_0().truncate().child(said))
                    // The name is what gets cut, never the count.
                    .child(
                        div()
                            .debug_selector(|| "sync-count".into())
                            .flex_none()
                            .child(count),
                    ),
            )
            // A bar of its own once done: it is full at once, not still on its way there.
            .child(BaseProgressBar::new(
                if done { "sync-done" } else { "sync-part" },
                part,
                hex(fill),
            ))
    }
}

/// The guard, the app's name and version, what is known about a newer one, and the one
/// thing to do about it.
#[derive(IntoElement)]
pub struct ComplexVersion {
    number: SharedString,
    update: Option<Update>,
    action: Option<BaseButton>,
}

impl ComplexVersion {
    pub fn new(number: impl Into<SharedString>) -> Self {
        ComplexVersion {
            number: number.into(),
            update: None,
            action: None,
        }
    }

    pub fn update(mut self, update: Option<Update>) -> Self {
        self.update = update;
        self
    }

    pub fn action(mut self, action: BaseButton) -> Self {
        self.action = Some(action);
        self
    }
}

impl RenderOnce for ComplexVersion {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        // The guard's face says it too, from across the room.
        let (guard, said) = match &self.update {
            None => (Face::Happy, None),
            Some(Update::Checking) => (
                Face::Thinking,
                Some((tr!("layout.checking").into(), c.muted)),
            ),
            Some(Update::Latest) => {
                let said = tr!("layout.newest").into();
                (Face::Happy, Some((said, c.success)))
            }
            Some(Update::Out(version)) => {
                let said = tr!("layout.version_out", version = version);
                (Face::Surprised, Some((said, c.accent)))
            }
            Some(Update::Busy(version)) => {
                let said = tr!("layout.installing", version = version);
                (Face::Focused, Some((said, c.muted)))
            }
            Some(Update::Done(version)) => {
                let said = tr!("layout.installed", version = version);
                (Face::Party, Some((said, c.success)))
            }
            Some(Update::Failed(why)) => (Face::Frown, Some((why.clone(), c.danger))),
        };
        let busy = matches!(self.update, Some(Update::Busy(_))).then(|| {
            div()
                .debug_selector(|| "update-busy".into())
                .w(px(220.))
                .max_w_full()
                .child(BaseBusyBar::new("update-bar"))
        });
        let chip = div()
            .px_2()
            .rounded_full()
            .bg(hex(c.accent_soft))
            .text_sm()
            .text_color(hex(c.text))
            .child(format!("v{}", self.number));
        div()
            .debug_selector(|| "version".into())
            .flex()
            .flex_col()
            .items_center()
            .gap_2()
            .p_5()
            .rounded(px(16.))
            .bg(hex(c.surface))
            .child(face(guard, 84.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::BOLD)
                            .child("AFE lock"),
                    )
                    .child(chip),
            )
            .children(said.map(|(said, color)| {
                div()
                    .max_w_full()
                    .text_center()
                    .text_color(hex(color))
                    .child(said)
            }))
            .children(busy)
            .children(self.action.map(|action| div().pt_1().child(action)))
    }
}

/// A titled part of a page. Space separates sections, not lines.
#[derive(IntoElement)]
pub struct ComplexSection {
    title: SharedString,
    children: Vec<AnyElement>,
    empty: Option<SharedString>,
    changed: Option<&'static str>,
    action: Option<AnyElement>,
    live: bool,
}

impl ComplexSection {
    pub fn new(title: impl Into<SharedString>) -> Self {
        ComplexSection {
            title: title.into(),
            children: Vec::new(),
            empty: None,
            changed: None,
            action: None,
            live: false,
        }
    }

    /// A "Changed" tag beside the title; `id` names it for tests.
    pub fn changed(mut self, id: &'static str) -> Self {
        self.changed = Some(id);
        self
    }

    /// A dot before the title: what is under it is running now.
    pub fn live(mut self) -> Self {
        self.live = true;
        self
    }

    /// A button at the end of the title's line.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.action = Some(action.into_any_element());
        self
    }

    /// What to say when there is nothing in it.
    pub fn empty(mut self, text: impl Into<SharedString>) -> Self {
        self.empty = Some(text.into());
        self
    }
}

impl ParentElement for ComplexSection {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ComplexSection {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let empty = self
            .children
            .is_empty()
            .then_some(self.empty)
            .flatten()
            .map(|text| note(text, cx));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .w_full()
            .child({
                let c = tokens(cx).c;
                let tag = self.changed.map(|id| {
                    div()
                        .debug_selector(move || id.into())
                        .px_2()
                        .rounded_full()
                        .border_1()
                        .border_color(hex(c.accent))
                        .text_color(hex(c.accent))
                        .text_xs()
                        .child(tr!("layout.changed"))
                });
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .children(
                        self.live
                            .then(|| div().size(px(8.)).rounded_full().bg(hex(c.accent))),
                    )
                    .child(heading(self.title))
                    .children(tag)
                    .child(div().flex_1())
                    .children(self.action)
            })
            .children(empty)
            .children(self.children)
    }
}

/// The one surface content sits on. Never put one inside another.
#[derive(IntoElement)]
pub struct ComplexCard {
    id: ElementId,
    children: Vec<AnyElement>,
    preview: Option<State>,
    chosen: bool,
    error: Option<SharedString>,
    on_click: Option<Click>,
}

impl ComplexCard {
    pub fn new(id: impl Into<ElementId>) -> Self {
        ComplexCard {
            id: id.into(),
            children: Vec::new(),
            preview: None,
            chosen: false,
            error: None,
            on_click: None,
        }
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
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

impl ParentElement for ComplexCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ComplexCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        // At rest a quiet edge; the full edge only when pointed at, focused, chosen or wrong.
        let edge = match (&self.error, self.chosen, self.preview) {
            (Some(_), _, _) => hex(c.danger),
            (None, true, _) | (None, false, Some(State::Focus)) => hex(c.accent),
            (None, false, Some(State::Hover)) => hex(c.border),
            _ => hex(c.border).opacity(0.45),
        };
        let error = self.error.map(|message| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .text_color(hex(c.danger))
                .child(icon(Tone::Error.icon(), 16.))
                .child(message)
        });
        let name = self.id.clone();
        let card = div()
            .id(self.id)
            .debug_selector(move || name.to_string())
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .w_full()
            .rounded(px(16.))
            .border_2()
            .border_color(edge)
            .bg(hex(c.surface))
            .children(self.children)
            .children(error);
        match self.on_click {
            Some(handler) => card
                .role(Role::Button)
                .tab_index(0)
                .cursor_pointer()
                .hover(move |s| s.border_color(hex(c.border)))
                .focus_visible(move |s| s.border_color(hex(c.accent)))
                .on_click(handler),
            None => card,
        }
    }
}

/// One item of a list: a picture, a name, a line about it and its actions.
#[derive(IntoElement)]
pub struct ComplexRow {
    id: ElementId,
    name: SharedString,
    about: SharedString,
    leading: Option<AnyElement>,
    actions: Vec<AnyElement>,
    preview: Option<State>,
    chosen: bool,
    disabled: bool,
}

impl ComplexRow {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        about: impl Into<SharedString>,
    ) -> Self {
        ComplexRow {
            id: id.into(),
            name: name.into(),
            about: about.into(),
            leading: None,
            actions: Vec::new(),
            preview: None,
            chosen: false,
            disabled: false,
        }
    }

    pub fn leading(mut self, element: impl IntoElement) -> Self {
        self.leading = Some(element.into_any_element());
        self
    }

    pub fn action(mut self, element: impl IntoElement) -> Self {
        self.actions.push(element.into_any_element());
        self
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
        self
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for ComplexRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let clear = hex(c.surface).opacity(0.);
        let edge = if self.chosen || self.preview == Some(State::Focus) {
            hex(c.accent)
        } else {
            clear
        };
        let bg = if self.chosen {
            hex(c.accent_soft)
        } else if self.preview == Some(State::Hover) {
            hex(c.raised)
        } else {
            clear
        };
        let name = div().child(self.name);
        let name = if self.chosen {
            name.font_weight(FontWeight::SEMIBOLD)
        } else {
            name.font_weight(FontWeight::MEDIUM)
        };
        let chosen = self.chosen;
        let row = div()
            .id(self.id)
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .p_3()
            .w_full()
            .rounded(px(10.))
            .border_2()
            .border_color(edge)
            .bg(bg)
            .children(self.leading)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(140.))
                    .child(name)
                    .child(note(self.about, cx)),
            )
            .child(div().flex().flex_none().gap_1().children(self.actions));
        if self.disabled {
            row.opacity(0.45)
        } else if self.preview.is_none() && !chosen {
            row.hover(move |s| s.bg(hex(c.raised)))
        } else {
            row
        }
    }
}

/// Shown instead of an empty list: what is missing and what to do next.
#[derive(IntoElement)]
pub struct ComplexEmptyState {
    title: SharedString,
    text: SharedString,
    face: Face,
    action: Option<BaseButton>,
    error: bool,
}

impl ComplexEmptyState {
    pub fn new(title: impl Into<SharedString>, text: impl Into<SharedString>) -> Self {
        ComplexEmptyState {
            title: title.into(),
            text: text.into(),
            face: Face::Sleeping,
            action: None,
            error: false,
        }
    }

    pub fn action(mut self, action: BaseButton) -> Self {
        self.action = Some(action);
        self
    }

    /// Something could not be read.
    pub fn error(mut self) -> Self {
        self.error = true;
        self.face = Face::Roar;
        self
    }
}

impl RenderOnce for ComplexEmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let title = div().flex().items_center().gap_2();
        let title = if self.error {
            title
                .text_color(hex(c.danger))
                .child(icon(Tone::Error.icon(), 18.))
        } else {
            title
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .p_6()
            .w_full()
            .text_center()
            .child(face(self.face, 72.))
            .child(title.child(heading(self.title)))
            .child(note(self.text, cx))
            .children(self.action)
    }
}

/// A palette in its own colours, to choose from.
#[derive(IntoElement)]
pub struct ComplexPaletteSwatch {
    id: ElementId,
    palette: &'static Palette,
    dark: bool,
    chosen: bool,
    compact: bool,
    preview: Option<State>,
    on_click: Option<Click>,
}

impl ComplexPaletteSwatch {
    pub fn new(id: impl Into<ElementId>, palette: &'static Palette, dark: bool) -> Self {
        ComplexPaletteSwatch {
            id: id.into(),
            palette,
            dark,
            chosen: false,
            compact: false,
            preview: None,
            on_click: None,
        }
    }

    pub fn chosen(mut self, chosen: bool) -> Self {
        self.chosen = chosen;
        self
    }

    /// Its colours only, for a narrow screen: the name is still read aloud.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn preview(mut self, state: State) -> Self {
        self.preview = Some(state);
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

impl RenderOnce for ComplexPaletteSwatch {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let shown = if self.dark {
            self.palette.dark
        } else {
            self.palette.light
        };
        let c = tokens(cx).c;
        // The preview has its own edge; a second one shows only when it means something.
        let edge = match self.preview {
            _ if self.chosen => hex(c.accent),
            Some(State::Focus) => hex(c.accent),
            Some(State::Hover) => hex(c.border),
            _ => hex(c.border).opacity(0.),
        };
        let bar =
            |width: f32, color: u32| div().h(px(6.)).w(px(width)).rounded_full().bg(hex(color));
        let selector = self.id.clone();
        let swatch = div()
            .id(self.id)
            .debug_selector(move || selector.to_string())
            .role(Role::RadioButton)
            .aria_label(self.palette.name)
            .aria_selected(self.chosen)
            .flex()
            .flex_col()
            .gap_2()
            .rounded(px(10.))
            .border_2()
            .border_color(edge);
        let check = || {
            self.chosen
                .then(|| icon(gpui_kit::assets::IconName::Check, 14.))
        };
        let colours = div()
            .flex()
            .items_center()
            .h(px(44.))
            .rounded(px(10.))
            .border_1()
            .border_color(hex(shown.border))
            .bg(hex(shown.background))
            .child(div().size(px(16.)).rounded_full().bg(hex(shown.accent)));
        let swatch = if self.compact {
            let colours = colours
                .justify_center()
                .gap_1()
                .text_color(hex(shown.text))
                .children(check());
            swatch.p(px(2.)).w(px(56.)).child(colours)
        } else {
            let colours = colours
                .gap_2()
                .px_2()
                .child(bar(46., shown.text))
                .child(bar(18., shown.muted));
            let name = div()
                .flex()
                .justify_between()
                .text_sm()
                .child(self.palette.name)
                .children(check());
            swatch.p_2().w(px(132.)).child(colours).child(name)
        };
        match self.on_click {
            Some(handler) => swatch
                .tab_index(0)
                .cursor_pointer()
                .hover(move |s| s.border_color(hex(c.border)))
                .focus_visible(move |s| s.border_color(hex(c.accent)))
                .on_click(handler),
            None => swatch,
        }
    }
}
