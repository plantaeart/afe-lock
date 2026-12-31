//! The pieces that set up a group, a profile or a Focus (S-UI-001, S-UI-002).

use std::path::PathBuf;
use std::rc::Rc;

use afe_lock_core::tr;
use afe_lock_core::words::{self, plural};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, ClickEvent, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement, RenderOnce, SharedString, Styled as _, Window, div, px,
};

use crate::base::{
    BaseButton, BaseCheckbox, BaseDropdown, BaseIconButton, BaseInput, BaseLazyGrid,
    BaseProgressRing, BaseSegmented, BaseSwitch, BaseTile, Columns, TextState, app_icon, heading,
    hex, hue, icon, note, tokens,
};
use crate::design::{Hue, Tone};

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

/// The steps of an editor, with where one is. A step reached can be picked.
#[derive(IntoElement)]
pub struct ComplexSteps {
    id: &'static str,
    names: &'static [&'static str],
    step: usize,
    reached: usize,
    compact: bool,
    on_pick: Option<Pick>,
}

impl ComplexSteps {
    pub fn new(
        id: &'static str,
        names: &'static [&'static str],
        step: usize,
        reached: usize,
    ) -> Self {
        ComplexSteps {
            id,
            names,
            step,
            reached,
            compact: false,
            on_pick: None,
        }
    }

    /// "Step 3 of 5" and its name over one bar, for a narrow screen.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    pub fn on_pick(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexSteps {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let steps = self.names.iter().enumerate().map(|(index, &name)| {
            let reached = index <= self.reached;
            let current = index == self.step;
            let fill = match (current, reached, self.compact) {
                (true, ..) => hex(c.accent),
                // Finished.
                (_, true, true) => hue(Hue::Green, cx),
                (_, true, false) => hex(c.border),
                _ => hex(c.raised),
            };
            // The compact bar says the current step above it, so no part is tinted.
            let bar = div().h(px(4.)).w_full().rounded_full().bg(fill);
            // A thumb's height around the thin bar of a phone.
            let bar = if self.compact {
                div().flex().items_center().w_full().h(px(48.)).child(bar)
            } else {
                bar
            };
            // A name that is no key comes back as it is.
            let name = words::tr(name);
            let tile = BaseTile::new((self.id, index), name, current && !self.compact)
                .disabled(!reached && !self.compact)
                .child(bar)
                .children((!self.compact).then(|| {
                    div()
                        .w_full()
                        .truncate()
                        .text_center()
                        .text_sm()
                        .child(format!("{} {name}", index + 1))
                }));
            let tile = match &self.on_pick {
                Some(pick) if reached => {
                    let pick = pick.clone();
                    tile.on_click(move |_, window, cx| pick(&index, window, cx))
                }
                _ => tile,
            };
            div().flex().flex_col().flex_1().min_w_0().child(tile)
        });
        let bar = div().flex().gap_1().w_full().children(steps);
        if !self.compact {
            return bar;
        }
        let name = words::tr(self.names.get(self.step).copied().unwrap_or_default());
        let said = div()
            .debug_selector(|| "step-name".into())
            .flex()
            .gap_1()
            .text_color(hex(c.muted))
            .child(tr!(
                "setup.step_of",
                n = self.step + 1,
                total = self.names.len()
            ))
            .child(
                div()
                    .text_color(hex(c.text))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            );
        div().flex().flex_col().w_full().child(said).child(bar)
    }
}

/// The buttons that save, cancel or move between steps, in one box that floats over the page.
#[derive(IntoElement)]
pub struct ComplexActions {
    id: &'static str,
    cancel: Option<Click>,
    back: Option<Click>,
    other: Option<(&'static str, Click)>,
    primary: Option<(&'static str, Click)>,
    error: Option<SharedString>,
    docked: bool,
}

impl ComplexActions {
    pub fn new(id: &'static str) -> Self {
        ComplexActions {
            id,
            cancel: None,
            back: None,
            other: None,
            primary: None,
            error: None,
            docked: false,
        }
    }

    /// A bar under the page, edge to edge, instead of a box over it.
    pub fn docked(mut self, docked: bool) -> Self {
        self.docked = docked;
        self
    }

    pub fn cancel(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.cancel = Some(Box::new(handler));
        self
    }

    pub fn back(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.back = Some(Box::new(handler));
        self
    }

    /// A second thing to do, beside the main one.
    pub fn other(
        mut self,
        label: &'static str,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.other = Some((label, Box::new(handler)));
        self
    }

    pub fn primary(
        mut self,
        label: &'static str,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.primary = Some((label, Box::new(handler)));
        self
    }

    /// Why it cannot be done yet: the actions wait, the ways out stay.
    pub fn error(mut self, message: impl Into<SharedString>) -> Self {
        self.error = Some(message.into());
        self
    }
}

impl RenderOnce for ComplexActions {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let blocked = self.error.is_some();
        // A button is named after its English words, "Start now" is `start-now`, and says
        // them in the language spoken.
        let button = |label: &'static str, handler: Click| {
            let said = match label {
                "Cancel" => tr!("common.cancel"),
                "Back" => tr!("common.back"),
                "Save" => tr!("common.save"),
                "Next" => tr!("common.next"),
                "Create" => tr!("common.create"),
                "Start now" => tr!("setup.start_now"),
                other => other,
            };
            BaseButton::new(
                SharedString::from(label.to_lowercase().replace(' ', "-")),
                said,
            )
            .on_click(handler)
        };
        let frame = div()
            .id(self.id)
            .debug_selector(|| "action-box".into())
            .flex()
            .flex_col()
            .gap_2()
            .p_2()
            .border_color(hex(c.border))
            .bg(hex(c.surface))
            .occlude();
        let frame = if self.docked {
            frame.px_4().w_full().flex_none().border_t_1()
        } else {
            frame
                .items_end()
                .max_w(px(440.))
                .rounded(px(16.))
                .border_1()
                .shadow_lg()
        };
        let main = self
            .primary
            .map(|(label, h)| div().child(button(label, h).primary().disabled(blocked)));
        frame
            .children(self.error.map(|text| problem(Tone::Error, text, cx).px_2()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .children(self.cancel.map(|h| button("Cancel", h).way_back()))
                    // Docked, leaving keeps to the left and going on to the right.
                    .children(self.docked.then(|| div().flex_1()))
                    .children(self.back.map(|h| button("Back", h).way_back()))
                    .children(
                        self.other
                            .map(|(label, h)| button(label, h).secondary().disabled(blocked)),
                    )
                    .children(main),
            )
    }
}

/// One app that can be picked.
#[derive(Clone, Debug)]
pub struct PickApp {
    pub name: SharedString,
    pub icon: Option<PathBuf>,
    /// No device here has it.
    pub away: bool,
    /// Its icon is on its way.
    pub coming: bool,
    pub open: bool,
    pub on: bool,
    /// Cannot be changed now.
    pub fixed: bool,
    /// Says whether it is a phone's or a computer's app, once both are listed.
    pub mark: Option<IconName>,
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
    (AppView::List, IconName::List, "setup.view_list"),
    (AppView::Grid, IconName::LayoutGrid, "setup.view_grid"),
    (AppView::Icons, IconName::Grip, "setup.view_icons"),
];

type PickView = Rc<dyn Fn(&AppView, &mut Window, &mut App)>;

/// The apps of this device, to put in a group.
#[derive(IntoElement)]
pub struct ComplexAppPicker {
    bare: bool,
    phone: bool,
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
            phone: false,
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

    /// Centred grids, three apps to a row.
    pub fn phone(mut self, phone: bool) -> Self {
        self.phone = phone;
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
    let (away, coming) = (app.away, app.coming);
    let open = if app.open { tr!("setup.open_now") } else { "" };
    let spoken = if app.open {
        SharedString::from(tr!("setup.app_open_now", name = app.name))
    } else {
        app.name.clone()
    };
    let tile = BaseTile::new((id, index), spoken, app.on).disabled(app.fixed);
    let muted = hex(c.muted);
    let kind = app.mark.map(|mark| {
        div()
            .debug_selector(move || format!("{id}-mark-{index}"))
            .flex_none()
            .text_color(muted)
            .child(icon(mark, 14.))
    });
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
                .child(app_icon(file, 24.).away(away).coming(coming))
                .child(div().flex_1().min_w_0().truncate().child(app.name))
                .child(note(open, cx).text_xs())
                .children(kind);
            (tile, div().w_full())
        }
        AppView::Grid => {
            let name = div().min_w_0().truncate().text_center().text_xs();
            let name = div()
                .flex()
                .w_full()
                .justify_center()
                .items_center()
                .gap_1()
                .children(kind)
                .child(name.child(app.name));
            let tile = tile
                .child(app_icon(file, 44.).away(away).coming(coming))
                .child(name);
            (tile, div().flex().flex_col().w(px(108.)).max_w_full())
        }
        AppView::Icons => {
            let tile = tile
                .named_on_hover()
                .child(app_icon(file, 40.).away(away).coming(coming))
                .children(kind);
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
            let button = BaseIconButton::new((self.id, 100_000 + index), mark, words::tr(name))
                .on(view == to);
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
            .child(note(plural("setup.chosen", chosen as u64), cx))
            .child(div().flex().gap_1().children(views));
        let body: AnyElement = if self.loading {
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(BaseProgressRing::new("looking", 0., "").waiting())
                .child(note(tr!("setup.looking"), cx))
                .into_any_element()
        } else if self.apps.is_empty() {
            note(tr!("setup.no_app"), cx).into_any_element()
        } else {
            let marked = self.apps.iter().any(|a| a.mark.is_some());
            let (columns, height) = match view {
                AppView::List => (Columns::One, 44.),
                AppView::Grid if self.phone => (Columns::Shared(3), 88.),
                AppView::Grid => (Columns::Fitting(108.), 88.),
                AppView::Icons => {
                    let height = if marked { 72. } else { 52. };
                    let columns = if self.phone {
                        Columns::Shared(5)
                    } else {
                        Columns::Fitting(52.)
                    };
                    (columns, height)
                }
            };
            let (id, apps, on_pick) = (self.id, self.apps, self.on_pick);
            BaseLazyGrid::new(apps.len(), columns, height, 4., move |index, _, cx| {
                let (tile, frame) = app_tile(id, index, apps[index].clone(), view, cx);
                let tile = match &on_pick {
                    Some(pick) => {
                        let pick = pick.clone();
                        tile.on_click(move |_, window, cx| pick(&index, window, cx))
                    }
                    None => tile,
                };
                let frame = frame.child(tile);
                match view {
                    AppView::List => frame.into_any_element(),
                    // In the middle of its share of the width.
                    _ => div()
                        .flex()
                        .justify_center()
                        .w_full()
                        .child(frame)
                        .into_any_element(),
                }
            })
            .into_any_element()
        };
        let card = if self.bare {
            div().flex().flex_col().gap_2().w_full()
        } else {
            surface(cx).child(heading(tr!("setup.apps")))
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
    days_only: bool,
    fields: Option<(Entity<TextState>, Entity<TextState>)>,
    on_day: Option<Pick>,
    /// Told which time was tapped: 0 for the first, 1 for the second.
    on_time: Option<Pick>,
    /// On a 12 hour clock, whether PM is picked for each time.
    halves: Option<[bool; 2]>,
    on_half: Option<PickHalf>,
    /// After the two times.
    after: Option<AnyElement>,
}

type PickHalf = Rc<dyn Fn(&(usize, bool), &mut Window, &mut App)>;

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
            days_only: false,
            fields: None,
            on_day: None,
            on_time: None,
            halves: None,
            on_half: None,
            after: None,
        }
    }

    pub fn after(mut self, element: impl IntoElement) -> Self {
        self.after = Some(element.into_any_element());
        self
    }

    /// Days alone, with no times.
    pub fn days_only(mut self) -> Self {
        self.days_only = true;
        self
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

    /// AM and PM beside each time, `true` being PM.
    pub fn halves(mut self, pm: [bool; 2]) -> Self {
        self.halves = Some(pm);
        self
    }

    /// Told which time's AM or PM was pressed.
    pub fn on_half(
        mut self,
        handler: impl Fn(&(usize, bool), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_half = Some(Rc::new(handler));
        self
    }

    pub fn on_time(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_time = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexIntervalEditor {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let days = BaseSegmented::new(self.id, words::day_letters())
            .chosen_many(&self.days)
            .barred(self.kept)
            .disabled(self.locked);
        let days = match self.on_day {
            Some(pick) => days.on_pick(move |i, window, cx| pick(i, window, cx)),
            None => days,
        };
        let half = |part: usize| {
            let pm = self.halves?[part];
            let picks = BaseSegmented::new(format!("half-{}-{part}", self.id), ["AM", "PM"])
                .chosen(usize::from(pm))
                .disabled(self.locked || self.frozen_times);
            Some(match &self.on_half {
                Some(on) => {
                    let on = on.clone();
                    picks.on_pick(move |&i, window, cx| on(&(part, i == 1), window, cx))
                }
                None => picks,
            })
        };
        let time = |part: usize, text: SharedString| {
            let button = BaseButton::new((self.id, part + 10), text)
                .icon(IconName::Clock)
                .disabled(self.locked || self.frozen_times);
            match &self.on_time {
                Some(pick) => {
                    let pick = pick.clone();
                    button.on_click(move |_, window, cx| pick(&part, window, cx))
                }
                None => button,
            }
        };
        let (from, to) = match &self.fields {
            Some((from, to)) => (
                BaseInput::new(from, tr!("common.from"))
                    .narrow()
                    .disabled(self.frozen_times)
                    .into_any_element(),
                BaseInput::new(to, tr!("setup.to"))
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
            .flex_wrap()
            .items_center()
            .gap_2()
            .child(tr!("common.from"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(from)
                    .children(half(0)),
            )
            .child(tr!("common.to"))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(to)
                    .children(half(1)),
            )
            .children(self.after);
        let card = if self.bare {
            div().flex().flex_col().gap_3()
        } else {
            surface(cx).child(heading(tr!("setup.when")))
        };
        card.child(days)
            .children((!self.days_only).then_some(range))
            .children(self.error.map(|text| problem(Tone::Error, text, cx)))
            .children(
                self.locked
                    .then(|| problem(Tone::Locked, tr!("setup.stricter_only").into(), cx)),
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
        let names = [
            tr!("setup.wait_confirm"),
            tr!("setup.printed_code"),
            tr!("setup.barcode"),
            tr!("setup.nfc_tag"),
        ];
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
        let emergency =
            BaseSwitch::new((self.id, 10_usize), tr!("setup.emergency"), self.emergency)
                .disabled(self.locked);
        let emergency = match self.on_emergency {
            Some(pick) => emergency.on_change(move |_, window, cx| pick(&0, window, cx)),
            None => emergency,
        };
        let physical = self.methods[1..].iter().any(|&on| on);
        surface(cx)
            .child(heading(tr!("setup.how_to_unlock")))
            .child(div().flex().flex_col().children(methods))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(tr!("setup.wait_time"))
                    .child(
                        BaseDropdown::new(
                            "wait-time",
                            tr!("setup.wait_time"),
                            ["5 min", "15 min"],
                            Some(0),
                        )
                        .disabled(self.locked),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(tr!("setup.emergency_hour"))
                    .child(emergency),
            )
            .children(physical.then(|| problem(Tone::Warning, tr!("setup.lose_object").into(), cx)))
            .children(self.error.map(|text| problem(Tone::Error, text, cx)))
            .children(
                self.locked
                    .then(|| problem(Tone::Locked, tr!("setup.frozen").into(), cx)),
            )
    }
}
