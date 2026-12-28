//! The pieces that set up a profile (S-UI-001).

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, ClickEvent, Entity, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled as _, Window, div, px,
};

use crate::base::{
    BaseButton, BaseCheckbox, BaseDropdown, BaseIconButton, BaseInput, BaseProgressRing,
    BaseSegmented, BaseSwitch, BaseTile, TextState, app_icon, heading, hex, icon, note, tokens,
};
use crate::design::Tone;

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Pick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

fn surface(cx: &App) -> gpui_kit::Div {
    let c = tokens(cx).c;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .w(px(420.))
        .rounded(px(16.))
        .border_1()
        .border_color(hex(c.border).opacity(0.45))
        .bg(hex(c.surface))
}

fn problem(tone: Tone, text: SharedString, cx: &App) -> gpui_kit::Div {
    let color = hex(tone.color(tokens(cx).c));
    div()
        .flex()
        .items_center()
        .gap_2()
        .text_sm()
        .text_color(color)
        .child(icon(tone.icon(), 16.))
        .child(text)
}

/// One step at a time, with where one is, then everything on one page.
#[derive(IntoElement)]
pub struct ComplexSetupGuide {
    id: &'static str,
    steps: Vec<&'static str>,
    step: usize,
    last: &'static str,
    children: Vec<AnyElement>,
    error: Option<SharedString>,
    on_cancel: Option<Click>,
    on_back: Option<Click>,
    on_next: Option<Click>,
}

impl ComplexSetupGuide {
    pub fn new(id: &'static str, steps: &[&'static str], step: usize) -> Self {
        ComplexSetupGuide {
            id,
            steps: steps.to_vec(),
            step,
            last: "Create",
            children: Vec::new(),
            error: None,
            on_cancel: None,
            on_back: None,
            on_next: None,
        }
    }

    /// Why the next step cannot be reached yet.
    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// Leaves from the first step, in the place of "Back".
    pub fn on_cancel(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_cancel = Some(Box::new(handler));
        self
    }

    pub fn on_back(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_back = Some(Box::new(handler));
        self
    }

    pub fn on_next(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_next = Some(Box::new(handler));
        self
    }
}

impl ParentElement for ComplexSetupGuide {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ComplexSetupGuide {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let last = self.step + 1 >= self.steps.len();
        let steps = self.steps.iter().enumerate().map(|(i, &name)| {
            let reached = i <= self.step;
            let number = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(22.))
                .rounded_full()
                .text_xs()
                .bg(hex(if reached { c.accent } else { c.raised }))
                .text_color(hex(if reached { c.on_accent } else { c.muted }));
            let number = if i < self.step {
                number.child(icon(IconName::Check, 13.))
            } else {
                number.child((i + 1).to_string())
            };
            div()
                .flex()
                .flex_1()
                .flex_col()
                .gap_2()
                .min_w_0()
                .child(div().h(px(4.)).w_full().rounded_full().bg(hex(if reached {
                    c.accent
                } else {
                    c.raised
                })))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .min_w_0()
                        .child(number)
                        .child(
                            div()
                                .truncate()
                                .text_sm()
                                .text_color(hex(if reached { c.text } else { c.muted }))
                                .child(name),
                        ),
                )
        });
        let first = self.step == 0;
        let (label, handler) = if first && self.on_cancel.is_some() {
            ("Cancel", self.on_cancel)
        } else {
            ("Back", self.on_back)
        };
        let back = BaseButton::new((self.id, 0_usize), label)
            .way_back()
            .disabled(first && label == "Back");
        let back = match handler {
            Some(handler) => back.on_click(handler),
            None => back,
        };
        let next = BaseButton::new((self.id, 1_usize), if last { self.last } else { "Next" })
            .primary()
            // No way on while something stands in it.
            .disabled(self.error.is_some());
        let next = match self.on_next {
            Some(handler) => next.on_click(handler),
            None => next,
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .child(div().flex().gap_2().children(steps))
            .child(
                surface(cx)
                    .w_full()
                    .children(self.children)
                    .children(self.error.map(|text| problem(Tone::Error, text, cx)))
                    .child(div().flex().justify_between().child(back).child(next)),
            )
    }
}

impl ComplexSetupGuide {
    /// The words of the button on the last step.
    pub fn last(mut self, label: &'static str) -> Self {
        self.last = label;
        self
    }
}

/// One app that can be picked.
#[derive(Clone, Debug)]
pub struct PickApp {
    pub name: SharedString,
    pub icon: Option<PathBuf>,
    pub open: bool,
    pub on: bool,
    /// Cannot be changed now.
    pub fixed: bool,
}

/// How the apps are laid out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AppView {
    #[default]
    List,
    Grid,
    Icons,
}

const VIEWS: [(AppView, IconName, &str); 3] = [
    (AppView::List, IconName::List, "List"),
    (AppView::Grid, IconName::LayoutGrid, "Grid"),
    (AppView::Icons, IconName::Grip, "Icons only"),
];

type PickView = Rc<dyn Fn(&AppView, &mut Window, &mut App)>;

/// The apps of this device, to put in a group.
#[derive(IntoElement)]
pub struct ComplexAppPicker {
    bare: bool,
    id: &'static str,
    apps: Vec<PickApp>,
    view: AppView,
    loading: bool,
    count: Option<usize>,
    on_pick: Option<Pick>,
    on_view: Option<PickView>,
}

impl ComplexAppPicker {
    /// Without card or heading: the page around it already has both.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    pub fn new(id: &'static str, apps: impl IntoIterator<Item = PickApp>) -> Self {
        ComplexAppPicker {
            bare: false,
            id,
            apps: apps.into_iter().collect(),
            view: AppView::default(),
            loading: false,
            count: None,
            on_pick: None,
            on_view: None,
        }
    }

    pub fn view(mut self, view: AppView) -> Self {
        self.view = view;
        self
    }

    /// How many are chosen in all, when only some apps are listed.
    pub fn count(mut self, count: usize) -> Self {
        self.count = Some(count);
        self
    }

    pub fn loading(mut self) -> Self {
        self.loading = true;
        self
    }

    pub fn on_pick(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }

    pub fn on_view(mut self, handler: impl Fn(&AppView, &mut Window, &mut App) + 'static) -> Self {
        self.on_view = Some(Rc::new(handler));
        self
    }
}

/// One app in the chosen view.
fn app_tile(
    id: &'static str,
    index: usize,
    app: PickApp,
    view: AppView,
    cx: &App,
) -> (BaseTile, gpui_kit::Div) {
    let c = tokens(cx).c;
    let file = app.icon.as_deref();
    let open = if app.open { "open now" } else { "" };
    let spoken = if app.open {
        SharedString::from(format!("{}, open now", app.name))
    } else {
        app.name.clone()
    };
    let tile = BaseTile::new((id, index), spoken, app.on).disabled(app.fixed);
    match view {
        AppView::List => {
            let mark = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(18.))
                .rounded(px(5.))
                .border_2()
                .border_color(hex(if app.on { c.accent } else { c.muted }));
            let mark = if app.on {
                mark.bg(hex(c.accent))
                    .text_color(hex(c.on_accent))
                    .child(icon(IconName::Check, 12.))
            } else {
                mark
            };
            let tile = tile
                .row()
                .child(mark)
                .child(app_icon(file, 24.))
                .child(div().flex_1().min_w_0().truncate().child(app.name))
                .child(note(open, cx).text_xs());
            (tile, div().w_full())
        }
        AppView::Grid => {
            let name = div().w_full().truncate().text_center().text_xs();
            let tile = tile.child(app_icon(file, 44.)).child(name.child(app.name));
            (tile, div().flex().flex_col().w(px(108.)))
        }
        AppView::Icons => {
            let tile = tile.named_on_hover().child(app_icon(file, 40.));
            (tile, div())
        }
    }
}

impl RenderOnce for ComplexAppPicker {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let listed = self.apps.iter().filter(|a| a.on).count();
        let chosen = self.count.unwrap_or(listed);
        let view = self.view;
        let views = VIEWS.iter().enumerate().map(|(index, &(to, mark, name))| {
            let button = BaseIconButton::new((self.id, 100_000 + index), mark, name).on(view == to);
            match &self.on_view {
                Some(pick) => {
                    let pick = pick.clone();
                    button.on_click(move |_, window, cx| pick(&to, window, cx))
                }
                None => button,
            }
        });
        let head = div()
            .flex()
            .items_center()
            .justify_between()
            .child(note(format!("{chosen} chosen"), cx))
            .child(div().flex().gap_1().children(views));
        let body: AnyElement = if self.loading {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(BaseProgressRing::new("looking", 0., "").waiting())
                .child(note("Looking for your apps...", cx))
                .into_any_element()
        } else if self.apps.is_empty() {
            note("No app found.", cx).into_any_element()
        } else {
            let tiles: Vec<_> = self
                .apps
                .into_iter()
                .enumerate()
                .map(|(index, app)| {
                    let (tile, frame) = app_tile(self.id, index, app, view, cx);
                    let tile = match &self.on_pick {
                        Some(pick) => {
                            let pick = pick.clone();
                            tile.on_click(move |_, window, cx| pick(&index, window, cx))
                        }
                        None => tile,
                    };
                    frame.child(tile)
                })
                .collect();
            let body = div().flex().w_full().gap_1();
            let body = if view == AppView::List {
                body.flex_col()
            } else {
                body.flex_wrap()
            };
            body.children(tiles).into_any_element()
        };
        let card = if self.bare {
            div().flex().flex_col().gap_2().w_full()
        } else {
            surface(cx).child(heading("Apps"))
        };
        card.child(head).child(body)
    }
}

/// Days of the week and a time range.
#[derive(IntoElement)]
pub struct ComplexIntervalEditor {
    bare: bool,
    id: &'static str,
    days: [bool; 7],
    from: SharedString,
    to: SharedString,
    error: Option<SharedString>,
    locked: bool,
    kept: [bool; 7],
    frozen_times: bool,
    fields: Option<(Entity<TextState>, Entity<TextState>)>,
    on_day: Option<Pick>,
}

impl ComplexIntervalEditor {
    /// Without card or heading: the page around it already has both.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    pub fn new(
        id: &'static str,
        days: [bool; 7],
        from: impl Into<SharedString>,
        to: impl Into<SharedString>,
    ) -> Self {
        ComplexIntervalEditor {
            bare: false,
            id,
            days,
            from: from.into(),
            to: to.into(),
            error: None,
            locked: false,
            kept: [false; 7],
            frozen_times: false,
            fields: None,
            on_day: None,
        }
    }

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    /// While the profile is locked nothing can be made looser.
    pub fn locked(mut self) -> Self {
        self.locked = true;
        self
    }

    /// Days that cannot be taken out, while others can still be added.
    pub fn kept(mut self, kept: [bool; 7]) -> Self {
        self.kept = kept;
        self
    }

    /// Times that cannot be retyped: longer hours are added as new ones.
    pub fn frozen_times(mut self, frozen: bool) -> Self {
        self.frozen_times = frozen;
        self
    }

    /// Fields to type the two times in, instead of the buttons.
    pub fn fields(mut self, from: &Entity<TextState>, to: &Entity<TextState>) -> Self {
        self.fields = Some((from.clone(), to.clone()));
        self
    }

    pub fn on_day(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_day = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexIntervalEditor {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let days = BaseSegmented::new(self.id, ["M", "T", "W", "T", "F", "S", "S"])
            .chosen_many(&self.days)
            .barred(self.kept)
            .disabled(self.locked);
        let days = match self.on_day {
            Some(pick) => days.on_pick(move |i, window, cx| pick(i, window, cx)),
            None => days,
        };
        let time = |part: usize, text: SharedString| {
            BaseButton::new((self.id, part + 10), text)
                .icon(IconName::Clock)
                .disabled(self.locked)
        };
        let (from, to) = match &self.fields {
            Some((from, to)) => (
                BaseInput::new(from, "From")
                    .narrow()
                    .disabled(self.frozen_times)
                    .into_any_element(),
                BaseInput::new(to, "To")
                    .narrow()
                    .disabled(self.frozen_times)
                    .into_any_element(),
            ),
            None => (
                time(0, self.from.clone()).into_any_element(),
                time(1, self.to.clone()).into_any_element(),
            ),
        };
        let range = div()
            .flex()
            .items_center()
            .gap_2()
            .child("From")
            .child(from)
            .child("to")
            .child(to);
        let card = if self.bare {
            div().flex().flex_col().gap_3()
        } else {
            surface(cx).child(heading("When"))
        };
        card.child(days)
            .child(range)
            .children(self.error.map(|text| problem(Tone::Error, text, cx)))
            .children(
                self.locked
                    .then(|| problem(Tone::Locked, "Locked: only stricter changes.".into(), cx)),
            )
    }
}

/// How this profile can be opened.
#[derive(IntoElement)]
pub struct ComplexUnlockEditor {
    id: &'static str,
    methods: [bool; 4],
    emergency: bool,
    error: Option<SharedString>,
    locked: bool,
    on_method: Option<Pick>,
    on_emergency: Option<Pick>,
}

impl ComplexUnlockEditor {
    /// `methods`: wait, printed code, barcode, NFC tag.
    pub fn new(id: &'static str, methods: [bool; 4], emergency: bool) -> Self {
        ComplexUnlockEditor {
            id,
            methods,
            emergency,
            error: None,
            locked: false,
            on_method: None,
            on_emergency: None,
        }
    }

    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }

    pub fn locked(mut self) -> Self {
        self.locked = true;
        self
    }

    pub fn on_method(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_method = Some(Rc::new(handler));
        self
    }

    pub fn on_emergency(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_emergency = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexUnlockEditor {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let names = ["Wait, then confirm", "Printed code", "Barcode", "NFC tag"];
        let methods = names.into_iter().enumerate().map(|(index, name)| {
            let tick = BaseCheckbox::new((self.id, index), name, self.methods[index])
                .disabled(self.locked);
            match &self.on_method {
                Some(pick) => {
                    let pick = pick.clone();
                    tick.on_change(move |_, window, cx| pick(&index, window, cx))
                }
                None => tick,
            }
        });
        let emergency = BaseSwitch::new((self.id, 10_usize), "Emergency unlock", self.emergency)
            .disabled(self.locked);
        let emergency = match self.on_emergency {
            Some(pick) => emergency.on_change(move |_, window, cx| pick(&0, window, cx)),
            None => emergency,
        };
        let physical = self.methods[1..].iter().any(|&on| on);
        surface(cx)
            .child(heading("How to unlock"))
            .child(div().flex().flex_col().children(methods))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child("Wait time")
                    .child(
                        BaseDropdown::new("wait-time", "Wait time", ["5 min", "15 min"], Some(0))
                            .disabled(self.locked),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child("Emergency unlock after 1 hour, once a week")
                    .child(emergency),
            )
            .children(physical.then(|| {
                problem(
                    Tone::Warning,
                    "Lose the object and you can only wait.".into(),
                    cx,
                )
            }))
            .children(self.error.map(|text| problem(Tone::Error, text, cx)))
            .children(
                self.locked
                    .then(|| problem(Tone::Locked, "Locked: settings are frozen.".into(), cx)),
            )
    }
}
