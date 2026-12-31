//! The cards of the screens: what is locked, today's time, groups, profiles and focus sessions.

use std::path::PathBuf;
use std::rc::Rc;

use afe_lock_core::tr;
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, Background, ClickEvent, Div, ElementId, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, linear_color_stop, linear_gradient,
    px,
};

use crate::base::{
    BaseProgressBar, BaseProgressRing, BaseTile, BaseTooltip, app_icon, drawing, hex, hue, icon,
    icon_tile, note, subheading, tokens,
};
use crate::design::{Hue, Tier, glyph, tier};
use crate::face::{Face, face};

const SIREN: &str = include_str!("../../../../assets/icons/siren.svg");

/// An app as a card shows it: its own icon, its name when pointed at.
#[derive(Clone, Debug)]
pub struct AppFace {
    pub name: SharedString,
    pub icon: Option<PathBuf>,
    /// No device here has it.
    pub away: bool,
    /// Its icon is on its way.
    pub coming: bool,
}

/// A group as a chip shows it.
#[derive(Clone, Debug)]
pub struct GroupChip {
    pub name: SharedString,
    pub icon: SharedString,
}

/// The first three apps of a group, and how many more it has, under its name.
pub fn app_stack(id: &'static str, apps: Vec<AppFace>, cx: &App) -> Div {
    stack(id, apps, 16., 3, false, cx).justify_center()
}

/// Apps as their icons; beyond `max` they are only counted.
fn stack(
    id: &'static str,
    apps: Vec<AppFace>,
    size: f32,
    max: usize,
    locked: bool,
    cx: &App,
) -> Div {
    let c = tokens(cx).c;
    let more = apps.len().saturating_sub(max);
    let icons = apps.into_iter().take(max).enumerate().map(|(index, app)| {
        let badge = locked.then(|| {
            div()
                .absolute()
                .right(px(-3.))
                .bottom(px(-3.))
                .flex()
                .items_center()
                .justify_center()
                .size(px(15.))
                .rounded_full()
                .bg(hex(c.accent))
                .text_color(hex(c.on_accent))
                .child(icon(IconName::Lock, 9.))
        });
        let name = app.name;
        let selector = format!("{id}-{name}");
        div()
            .id((id, index))
            .debug_selector(move || selector)
            .relative()
            .flex_none()
            .child(
                app_icon(app.icon.as_deref(), size)
                    .away(app.away)
                    .coming(app.coming),
            )
            .children(badge)
            .tooltip(move |_, cx| BaseTooltip::view(name.clone(), cx))
    });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .min_h(px(size))
        .children(icons)
        .children((more > 0).then(|| {
            div()
                .debug_selector(move || format!("{id}-more"))
                .child(note(format!("+{more}"), cx).text_xs())
        }))
}

fn devices(desktop: bool, phone: bool, of: &SharedString, cx: &App) -> Div {
    let mark = |kind: &'static str, name| {
        let selector = format!("{kind}-{of}");
        icon(name, 15.).debug_selector(move || selector)
    };
    div()
        .flex()
        .gap_1()
        .text_color(hex(tokens(cx).c.muted))
        .children(desktop.then(|| mark("computer", IconName::Monitor)))
        .children(phone.then(|| mark("phone", IconName::Smartphone)))
}

pub(super) fn pill(text: SharedString, color: Hsla, mark: Option<IconName>) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_1()
        .px_2()
        .py_1()
        .rounded_full()
        .bg(color.opacity(0.16))
        .text_color(color)
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .children(mark.map(|name| icon(name, 12.)))
        .child(text)
}

fn chips(groups: Vec<GroupChip>, cx: &App) -> Div {
    let c = tokens(cx).c;
    let chips = groups.into_iter().map(|group| {
        div()
            .flex()
            .items_center()
            .gap_2()
            .pl_1()
            .pr_2()
            .py_1()
            .rounded_full()
            .bg(hex(c.raised))
            .text_xs()
            .child(icon_tile(&group.icon, 18., cx))
            .child(group.name)
    });
    div().flex().flex_wrap().gap_1().children(chips)
}

/// A surface lit softly in one colour from its top corner.
fn glow(color: Hsla, cx: &App) -> Background {
    let surface = hex(tokens(cx).c.surface);
    linear_gradient(
        145.,
        linear_color_stop(surface.blend(color.opacity(0.22)), 0.),
        linear_color_stop(surface, 0.6),
    )
}

fn card(cx: &App) -> Div {
    let c = tokens(cx).c;
    div()
        .flex()
        .flex_col()
        .gap_3()
        .p_4()
        .w_full()
        .min_w_0()
        .rounded(px(16.))
        .border_1()
        .border_color(hex(c.border).opacity(0.4))
        .bg(hex(c.surface))
}

type Open = Option<(ElementId, Click)>;

/// A card that opens what it shows when clicked anywhere but on one of its buttons.
fn openable(card: Div, open: Open, cx: &App) -> AnyElement {
    let Some((id, handler)) = open else {
        return card.into_any_element();
    };
    let c = tokens(cx).c;
    let name = id.clone();
    card.id(id)
        .debug_selector(move || name.to_string())
        .role(Role::Button)
        .tab_index(0)
        .cursor_pointer()
        .hover(move |s| s.border_color(hex(c.border)))
        .focus_visible(move |s| s.border_color(hex(c.accent)))
        .on_click(handler)
        .into_any_element()
}

/// Gives a card its `on_open`.
macro_rules! opens {
    ($card:ty) => {
        impl $card {
            pub fn on_open(
                mut self,
                id: impl Into<ElementId>,
                handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
            ) -> Self {
                self.open = Some((id.into(), Box::new(handler)));
                self
            }
        }
    };
}

opens!(ComplexRingPanel);
opens!(ComplexRunningCard);
opens!(ComplexIdleRow);
opens!(ComplexTimeLine);
opens!(ComplexProfileRow);
opens!(ComplexGroupRow);
opens!(ComplexFocusCard);

fn title(text: SharedString) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text)
}

/// A phone's panel of a locked or unlocked profile: the time left as a ring around the guard,
/// then the name, the apps and the way out.
#[derive(IntoElement)]
pub struct ComplexRingPanel {
    name: SharedString,
    about: SharedString,
    unlocked: bool,
    state: Option<SharedString>,
    /// What is left, from 1 down to 0, and in words.
    part: f32,
    time: Option<SharedString>,
    apps: Vec<AppFace>,
    way: Option<AnyElement>,
    open: Open,
}

impl ComplexRingPanel {
    pub fn new(name: impl Into<SharedString>, about: impl Into<SharedString>) -> Self {
        ComplexRingPanel {
            name: name.into(),
            about: about.into(),
            unlocked: false,
            state: None,
            part: 1.,
            time: None,
            apps: Vec::new(),
            way: None,
            open: None,
        }
    }

    pub fn state(mut self, word: impl Into<SharedString>) -> Self {
        self.state = Some(word.into());
        self
    }

    /// Green, with the padlock open.
    pub fn unlocked(mut self) -> Self {
        self.unlocked = true;
        self
    }

    pub fn left(mut self, part: f32, time: impl Into<SharedString>) -> Self {
        (self.part, self.time) = (part, Some(time.into()));
        self
    }

    pub fn apps(mut self, apps: Vec<AppFace>) -> Self {
        self.apps = apps;
        self
    }

    pub fn way(mut self, way: impl IntoElement) -> Self {
        self.way = Some(way.into_any_element());
        self
    }
}

impl RenderOnce for ComplexRingPanel {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (guard, colour) = if self.unlocked {
            (Face::Open, hue(Hue::Green, cx))
        } else {
            (Face::Red, hex(tokens(cx).c.accent))
        };
        let inside = div()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .child(face(guard, 96.))
            .children(
                self.time
                    .clone()
                    .map(|time| div().font_weight(FontWeight::BOLD).child(time)),
            );
        let said = self.time.unwrap_or_else(|| self.about.clone());
        let ring = BaseProgressRing::new("home-time", self.part, said)
            .color(colour)
            .sized(196.)
            .around(inside);
        let panel = div()
            .flex()
            .flex_col()
            .items_center()
            .w_full()
            .gap_2()
            .text_center()
            .child(div().debug_selector(|| "home-ring".into()).child(ring))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.name),
                    )
                    .children(self.state.map(|word| pill(word, colour, None))),
            )
            .child(note(self.about, cx))
            .child(stack("panel-app", self.apps, 28., 8, !self.unlocked, cx))
            .children(
                self.way
                    .map(|way| div().flex().justify_center().w_full().child(way)),
            );
        openable(panel, self.open, cx)
    }
}

/// A running profile among several: its state, a bar that empties, its apps and the way out.
#[derive(IntoElement)]
pub struct ComplexRunningCard {
    name: SharedString,
    icon: SharedString,
    about: SharedString,
    state: SharedString,
    unlocked: bool,
    /// What the bar says, the time left in words, and from 1 down to 0.
    line: Option<(SharedString, SharedString, f32)>,
    apps: Vec<AppFace>,
    way: Option<AnyElement>,
    open: Open,
}

impl ComplexRunningCard {
    pub fn new(
        name: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        about: impl Into<SharedString>,
        state: impl Into<SharedString>,
    ) -> Self {
        ComplexRunningCard {
            open: None,
            name: name.into(),
            icon: icon.into(),
            about: about.into(),
            state: state.into(),
            unlocked: false,
            line: None,
            apps: Vec::new(),
            way: None,
        }
    }

    /// Green: open for now.
    pub fn unlocked(mut self) -> Self {
        self.unlocked = true;
        self
    }

    pub fn left(
        mut self,
        label: impl Into<SharedString>,
        time: impl Into<SharedString>,
        part: f32,
    ) -> Self {
        self.line = Some((label.into(), time.into(), part));
        self
    }

    pub fn apps(mut self, apps: Vec<AppFace>) -> Self {
        self.apps = apps;
        self
    }

    pub fn way(mut self, way: impl IntoElement) -> Self {
        self.way = Some(way.into_any_element());
        self
    }
}

impl RenderOnce for ComplexRunningCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let tone = if self.unlocked {
            hue(Hue::Green, cx)
        } else {
            hex(c.accent)
        };
        let bar = hue(glyph(&self.icon).1, cx);
        let named = self.name.clone();
        let head = div()
            .debug_selector(move || format!("card-{named}"))
            .flex()
            .items_center()
            .gap_3()
            .child(icon_tile(&self.icon, 40., cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(title(self.name.clone()).truncate())
                    .child(note(self.about, cx).text_xs()),
            )
            .child(pill(self.state, tone, None));
        let line = self.line.map(|(label, time, part)| {
            let id = ElementId::Name(format!("bar-{}", self.name).into());
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .gap_2()
                        .child(note(label, cx).text_xs())
                        .child(div().text_sm().font_weight(FontWeight::BOLD).child(time)),
                )
                .child(BaseProgressBar::new(id, part, bar).head())
        });
        let card = card(cx)
            .border_color(tone.opacity(0.35))
            .bg(hex(c.surface).blend(tone.opacity(0.08)))
            .child(head)
            .children(line)
            .child(stack("card-app", self.apps, 28., 8, !self.unlocked, cx))
            .children(self.way);
        openable(card, self.open, cx)
    }
}

/// A profile that is not running: quiet, with what comes next and one button.
#[derive(IntoElement)]
pub struct ComplexIdleRow {
    name: SharedString,
    icon: SharedString,
    about: SharedString,
    control: Option<AnyElement>,
    open: Open,
}

impl ComplexIdleRow {
    pub fn new(
        name: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        about: impl Into<SharedString>,
    ) -> Self {
        ComplexIdleRow {
            open: None,
            name: name.into(),
            icon: icon.into(),
            about: about.into(),
            control: None,
        }
    }

    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }
}

impl RenderOnce for ComplexIdleRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let row = quiet()
            .child(div().opacity(0.6).child(icon_tile(&self.icon, 40., cx)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(self.name))
                    .child(note(self.about, cx).text_xs()),
            )
            .children(self.control);
        openable(row, self.open, cx)
    }
}

/// What is left today of a daily time: the apps it is for, and a thin bar.
#[derive(IntoElement)]
pub struct ComplexTimeLine {
    name: SharedString,
    apps: Vec<AppFace>,
    /// Minutes left, of this many.
    left: u32,
    limit: u32,
    about: SharedString,
    open: Open,
}

impl ComplexTimeLine {
    pub fn new(
        name: impl Into<SharedString>,
        left: u32,
        limit: u32,
        about: impl Into<SharedString>,
    ) -> Self {
        ComplexTimeLine {
            open: None,
            name: name.into(),
            apps: Vec::new(),
            left,
            limit,
            about: about.into(),
        }
    }

    pub fn apps(mut self, apps: Vec<AppFace>) -> Self {
        self.apps = apps;
        self
    }
}

/// Minutes left of a daily time that call for attention.
const NEARLY: u32 = 5;

impl RenderOnce for ComplexTimeLine {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let nearly = self.left <= NEARLY;
        let color = if nearly {
            hex(c.accent)
        } else {
            hue(Hue::Green, cx)
        };
        let part = self.left as f32 / self.limit.max(1) as f32;
        let left = div()
            .flex_none()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .child(tr!("cards.min_left", n = self.left));
        let left = if nearly { left.text_color(color) } else { left };
        let id = ElementId::Name(format!("time-{}", self.name).into());
        let row = quiet()
            .child(div().flex_none().w(px(76.)).child(stack(
                "today-app",
                self.apps,
                24.,
                2,
                false,
                cx,
            )))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .gap_2()
                            .child(div().min_w_0().truncate().child(self.name))
                            .child(left),
                    )
                    .child(BaseProgressBar::new(id, part, color))
                    .child(note(self.about, cx).text_xs()),
            );
        openable(row, self.open, cx)
    }
}

/// A line that is a card only under the pointer.
fn quiet() -> Div {
    div()
        .flex()
        .items_center()
        .gap_3()
        .px_2()
        .py_1()
        .w_full()
        .rounded(px(16.))
        .border_1()
        .border_color(gpui_kit::transparent_black())
}

/// A profile on one line; opened, its groups, apps, daily times and what can be done with it.
#[derive(IntoElement)]
pub struct ComplexProfileRow {
    name: SharedString,
    icon: SharedString,
    about: SharedString,
    desktop: bool,
    phone: bool,
    /// Its state while it runs, and whether it is open.
    state: Option<(SharedString, bool)>,
    opened: bool,
    /// Its emergency unlock's wait and open time, in minutes.
    emergency: Option<(u32, u32)>,
    groups: Vec<GroupChip>,
    apps: Vec<AppFace>,
    times: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    open: Open,
}

impl ComplexProfileRow {
    /// `about` says when it locks.
    pub fn new(
        name: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        about: impl Into<SharedString>,
    ) -> Self {
        ComplexProfileRow {
            open: None,
            name: name.into(),
            icon: icon.into(),
            about: about.into(),
            desktop: false,
            phone: false,
            state: None,
            opened: false,
            emergency: None,
            groups: Vec::new(),
            apps: Vec::new(),
            times: Vec::new(),
            actions: Vec::new(),
        }
    }

    pub fn state(mut self, word: impl Into<SharedString>, unlocked: bool) -> Self {
        self.state = Some((word.into(), unlocked));
        self
    }

    pub fn devices(mut self, desktop: bool, phone: bool) -> Self {
        (self.desktop, self.phone) = (desktop, phone);
        self
    }

    /// Shows what is under the line.
    pub fn opened(mut self, opened: bool) -> Self {
        self.opened = opened;
        self
    }

    pub fn groups(mut self, groups: Vec<GroupChip>) -> Self {
        self.groups = groups;
        self
    }

    pub fn apps(mut self, apps: Vec<AppFace>) -> Self {
        self.apps = apps;
        self
    }

    pub fn emergency(mut self, wait: u32, open: u32) -> Self {
        self.emergency = Some((wait, open));
        self
    }

    pub fn time(mut self, time: impl IntoElement) -> Self {
        self.times.push(time.into_any_element());
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for ComplexProfileRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let tone = self.state.as_ref().map(|(_, unlocked)| {
            if *unlocked {
                hue(Hue::Green, cx)
            } else {
                hex(c.accent)
            }
        });
        let chevron = if self.opened {
            IconName::ChevronUp
        } else {
            IconName::ChevronDown
        };
        let head = div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon_tile(&self.icon, 40., cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(title(self.name.clone()).min_w_0().truncate())
                            .child(devices(self.desktop, self.phone, &self.name, cx)),
                    )
                    .child(note(self.about, cx).text_xs())
                    .children(self.emergency.map(|(wait, open)| {
                        let said = tr!("cards.emergency", wait = wait, open = open);
                        div()
                            .debug_selector(move || format!("emergency-{wait}-{open}"))
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(drawing(SIREN, 14.))
                            .child(note(said, cx).text_xs())
                    })),
            )
            .children(
                self.state
                    .zip(tone)
                    .map(|((word, _), tone)| pill(word, tone, None)),
            )
            .child(div().text_color(hex(c.muted)).child(icon(chevron, 16.)));
        let mut card = card(cx).child(head);
        if let Some(tone) = tone {
            card = card
                .border_color(tone.opacity(0.35))
                .bg(hex(c.surface).blend(tone.opacity(0.08)));
        }
        if self.opened {
            card = card
                .child(chips(self.groups, cx))
                .child(stack("profile-app", self.apps, 24., 8, false, cx))
                .children(self.times)
                .child(div().flex().flex_wrap().gap_2().children(self.actions));
        }
        openable(card, self.open, cx)
    }
}

/// A group on one line: its icon and colour, the profiles that use it, its apps.
#[derive(IntoElement)]
pub struct ComplexGroupRow {
    name: SharedString,
    icon: SharedString,
    apps: Vec<AppFace>,
    about: SharedString,
    actions: Vec<AnyElement>,
    menu: Option<AnyElement>,
    open: Open,
    desktop: bool,
    phone: bool,
}

impl ComplexGroupRow {
    pub fn new(
        name: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        about: impl Into<SharedString>,
    ) -> Self {
        ComplexGroupRow {
            open: None,
            name: name.into(),
            icon: icon.into(),
            apps: Vec::new(),
            about: about.into(),
            actions: Vec::new(),
            menu: None,
            desktop: false,
            phone: false,
        }
    }

    pub fn apps(mut self, apps: Vec<AppFace>) -> Self {
        self.apps = apps;
        self
    }

    /// Whether it holds computer apps, and phone apps.
    pub fn devices(mut self, desktop: bool, phone: bool) -> Self {
        self.desktop = desktop;
        self.phone = phone;
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }

    /// A "⋮" at the end of the name's line, for a narrow screen; the apps go under it.
    pub fn menu(mut self, menu: impl IntoElement) -> Self {
        self.menu = Some(menu.into_any_element());
        self
    }
}

impl RenderOnce for ComplexGroupRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let named = div()
            .flex()
            .flex_1()
            .flex_col()
            .min_w(px(120.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(title(self.name.clone()))
                    .child(devices(self.desktop, self.phone, &self.name, cx)),
            )
            .child(note(self.about, cx).text_xs());
        // On a narrow window the apps and buttons go to a second line.
        let card = card(cx)
            .flex_row()
            .flex_wrap()
            .items_center()
            .child(icon_tile(&self.icon, 44., cx))
            .child(named);
        let apps = stack("group-app", self.apps, 28., 8, false, cx);
        let card = match self.menu {
            Some(menu) => card.child(menu).child(div().w_full().child(apps)),
            None => card.child(apps),
        };
        let card = card.child(div().flex().gap_2().children(self.actions));
        openable(card, self.open, cx)
    }
}

/// How a profile locks one group: a labelled control for each choice.
#[derive(IntoElement)]
pub struct ComplexRuleRow {
    name: SharedString,
    icon: SharedString,
    apps: Vec<AppFace>,
    controls: Vec<(SharedString, AnyElement)>,
    switch: Option<(SharedString, AnyElement)>,
    /// Across the whole card, under the choices.
    panel: Option<AnyElement>,
    more: Option<AnyElement>,
}

impl ComplexRuleRow {
    pub fn new(name: impl Into<SharedString>, icon: impl Into<SharedString>) -> Self {
        ComplexRuleRow {
            name: name.into(),
            icon: icon.into(),
            apps: Vec::new(),
            controls: Vec::new(),
            switch: None,
            panel: None,
            more: None,
        }
    }

    pub fn panel(mut self, panel: Option<AnyElement>) -> Self {
        self.panel = panel;
        self
    }

    /// A labelled switch in the head, such as "Advanced".
    pub fn switch(mut self, label: impl Into<SharedString>, switch: impl IntoElement) -> Self {
        self.switch = Some((label.into(), switch.into_any_element()));
        self
    }

    /// What the switch shows, under the choices.
    pub fn more(mut self, more: impl IntoElement) -> Self {
        self.more = Some(more.into_any_element());
        self
    }

    pub fn apps(mut self, apps: Vec<AppFace>) -> Self {
        self.apps = apps;
        self
    }

    pub fn control(mut self, label: impl Into<SharedString>, control: impl IntoElement) -> Self {
        self.controls
            .push((label.into(), control.into_any_element()));
        self
    }
}

impl RenderOnce for ComplexRuleRow {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let head = div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon_tile(&self.icon, 38., cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap_1()
                    .min_w_0()
                    .child(title(self.name))
                    .child(stack("rule-app", self.apps, 20., 6, false, cx)),
            )
            .children(self.switch.map(|(label, switch)| {
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(note(label, cx))
                    .child(switch)
            }));
        let controls = self.controls.into_iter().map(|(label, control)| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(subheading(label))
                .child(control)
        });
        card(cx)
            .child(head)
            .child(div().flex().flex_wrap().gap_4().children(controls))
            .children(self.panel)
            .children(self.more)
    }
}

/// A saved Focus: its icon and name, how long, what it locks and what can be done with it.
#[derive(IntoElement)]
pub struct ComplexFocusCard {
    name: SharedString,
    icon: SharedString,
    length: SharedString,
    unit: SharedString,
    apps: Vec<AppFace>,
    actions: Vec<AnyElement>,
    open: Open,
}

impl ComplexFocusCard {
    pub fn new(
        name: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        length: impl Into<SharedString>,
        unit: impl Into<SharedString>,
    ) -> Self {
        ComplexFocusCard {
            name: name.into(),
            icon: icon.into(),
            length: length.into(),
            unit: unit.into(),
            apps: Vec::new(),
            actions: Vec::new(),
            open: None,
        }
    }

    pub fn apps(mut self, apps: Vec<AppFace>) -> Self {
        self.apps = apps;
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for ComplexFocusCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = hue(glyph(&self.icon).1, cx);
        let head = div()
            .flex()
            .items_center()
            .gap_3()
            .child(icon_tile(&self.icon, 38., cx))
            .child(title(self.name).min_w_0().truncate());
        let card = card(cx)
            .gap_2()
            .bg(glow(color, cx))
            .child(head)
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(34.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(color)
                            .child(self.length),
                    )
                    .child(div().pb_2().child(note(self.unit, cx))),
            )
            .child(stack("focus-app", self.apps, 24., 5, false, cx))
            .child(div().flex().flex_wrap().gap_2().children(self.actions));
        openable(card, self.open, cx)
    }
}

type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Pick = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// The picked icon's preview, beside its name: bigger on a computer, over the left column.
pub fn picked_icon(name: &str, phone: bool, cx: &App) -> impl IntoElement {
    if phone {
        return div().child(icon_tile(name, 56., cx));
    }
    // A tile's edge and padding lie around its square: the preview starts where those do.
    div()
        .flex_none()
        .ml(px(TILE_EDGE))
        .debug_selector(|| "picked-icon".into())
        .child(icon_tile(name, 80., cx))
}

/// A computer's icon to pick: its square, and the edge and padding around it.
const SQUARE: f32 = 56.;
const TILE_EDGE: f32 = 6.;
const TILE: f32 = SQUARE + 2. * TILE_EDGE;

/// How many tiles a computer's line holds, in a window this wide: ten, fewer when narrow.
fn per_line(window: &Window) -> usize {
    let width = f32::from(window.viewport_size().width);
    let side = match tier(width) {
        Tier::Desktop => 212.,
        Tier::Tablet => 76.,
        Tier::Mobile => 0.,
    };
    // The page: at most 880, less its margins.
    let line = (width - side).min(880.) - f32::from(window.rem_size()) * 3.;
    (((line + 4.) / (TILE + 4.)) as usize).clamp(1, 10)
}

/// The icons a group or a profile can have, ten to a line, fewer when narrow.
#[derive(IntoElement)]
pub struct ComplexIconPicker {
    phone: bool,
    id: &'static str,
    icons: &'static [&'static str],
    chosen: SharedString,
    on_pick: Option<Pick>,
}

impl ComplexIconPicker {
    pub fn new(
        id: &'static str,
        icons: &'static [&'static str],
        chosen: impl Into<SharedString>,
    ) -> Self {
        ComplexIconPicker {
            phone: false,
            id,
            icons,
            chosen: chosen.into(),
            on_pick: None,
        }
    }

    /// The position of the picked icon among those given.
    pub fn on_pick(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(handler));
        self
    }

    /// A centred grid, six to a row.
    pub fn phone(mut self, phone: bool) -> Self {
        self.phone = phone;
        self
    }
}

impl RenderOnce for ComplexIconPicker {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let square = if self.phone { 34. } else { SQUARE };
        let tiles = self.icons.iter().enumerate().map(|(index, &name)| {
            let tile = BaseTile::new((self.id, index), name, self.chosen.as_ref() == name)
                .child(icon_tile(name, square, cx));
            match &self.on_pick {
                Some(pick) => {
                    let pick = pick.clone();
                    tile.on_click(move |_: &ClickEvent, window, cx| pick(&index, window, cx))
                }
                None => tile,
            }
        });
        if self.phone {
            return super::centred_grid(6, tiles);
        }
        // Full lines, from one edge of the page to the other.
        let per = per_line(window);
        let mut tiles: Vec<AnyElement> = tiles.map(IntoElement::into_any_element).collect();
        // The last line keeps the columns of the others.
        tiles.resize_with(tiles.len().next_multiple_of(per), || {
            div().w(px(TILE)).into_any_element()
        });
        let mut tiles = tiles.into_iter();
        let lines = std::iter::from_fn(move || {
            let line: Vec<_> = tiles.by_ref().take(per).collect();
            (!line.is_empty()).then(|| div().flex().justify_between().children(line))
        });
        div().flex().flex_col().gap_1().w_full().children(lines)
    }
}
