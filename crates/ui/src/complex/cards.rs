//! The cards of the screens: what is locked, today's time, groups, profiles and focus sessions.

use std::path::PathBuf;
use std::rc::Rc;

use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, Background, ClickEvent, Div, ElementId, FontWeight, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, linear_color_stop, linear_gradient,
    px, relative,
};

use crate::base::{
    BaseProgressRing, BaseTile, BaseTooltip, app_icon, hex, hue, icon, icon_tile, note, subheading,
    tokens,
};
use crate::design::{Hue, glyph};
use crate::face::{Face, face};

/// An app as a card shows it: its own icon, its name when pointed at.
#[derive(Clone, Debug)]
pub struct AppFace {
    pub name: SharedString,
    pub icon: Option<PathBuf>,
}

/// A group as a chip shows it.
#[derive(Clone, Debug)]
pub struct GroupChip {
    pub name: SharedString,
    pub icon: SharedString,
}

const DAY: f32 = 24. * 60.;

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
            .child(app_icon(app.icon.as_deref(), size))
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

fn pill(text: SharedString, color: Hsla, mark: Option<IconName>) -> Div {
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

opens!(ComplexLockHero);
opens!(ComplexRingPanel);
opens!(ComplexStatCard);
opens!(ComplexQuickCard);
opens!(ComplexGroupRow);
opens!(ComplexProfileCard);
opens!(ComplexFocusCard);

fn title(text: SharedString) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text)
}

/// The days a profile locks on and its hours, on a line of a day.
#[derive(IntoElement)]
pub struct ComplexWeek {
    days: [bool; 7],
    /// Minutes from midnight; an end before the start runs into the next day.
    hours: Vec<(u16, u16)>,
    color: Hue,
    about: SharedString,
}

impl ComplexWeek {
    pub fn new(
        days: [bool; 7],
        hours: Vec<(u16, u16)>,
        color: Hue,
        about: impl Into<SharedString>,
    ) -> Self {
        ComplexWeek {
            days,
            hours,
            color,
            about: about.into(),
        }
    }
}

impl RenderOnce for ComplexWeek {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let color = hue(self.color, cx);
        let days = ["M", "T", "W", "T", "F", "S", "S"]
            .into_iter()
            .zip(self.days)
            .map(|(letter, on)| {
                let dot = div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(24.))
                    .rounded_full()
                    .text_xs()
                    .child(letter);
                if on {
                    dot.bg(color.opacity(0.22))
                        .text_color(color)
                        .font_weight(FontWeight::BOLD)
                } else {
                    dot.bg(hex(c.raised)).text_color(hex(c.muted))
                }
            });
        let parts = self.hours.into_iter().flat_map(|(from, to)| {
            if to < from {
                [Some((from, 1440)), Some((0, to))]
            } else {
                [Some((from, to)), None]
            }
        });
        let parts = parts.flatten().map(|(from, to)| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(f32::from(from) / DAY))
                .w(relative(f32::from(to - from) / DAY))
                .rounded_full()
                .bg(color)
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .child(div().flex().flex_wrap().gap_1().children(days))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(6.))
                    .rounded_full()
                    .bg(hex(c.raised))
                    .children(parts),
            )
            .child(note(self.about, cx).text_xs())
    }
}

/// A running lock, first on Home: the guard, until when, the apps and the way out.
#[derive(IntoElement)]
pub struct ComplexLockHero {
    name: SharedString,
    about: SharedString,
    part: f32,
    apps: Vec<AppFace>,
    desktop: bool,
    phone: bool,
    way: Option<AnyElement>,
    unlocked: bool,
    open: Open,
}

impl ComplexLockHero {
    pub fn new(name: impl Into<SharedString>, about: impl Into<SharedString>) -> Self {
        ComplexLockHero {
            open: None,
            unlocked: false,
            name: name.into(),
            about: about.into(),
            part: 1.,
            apps: Vec::new(),
            desktop: false,
            phone: false,
            way: None,
        }
    }

    /// How much of the lock is still to come, from 1 down to 0.
    pub fn part(mut self, part: f32) -> Self {
        self.part = part;
        self
    }

    pub fn apps(mut self, apps: Vec<AppFace>) -> Self {
        self.apps = apps;
        self
    }

    pub fn devices(mut self, desktop: bool, phone: bool) -> Self {
        (self.desktop, self.phone) = (desktop, phone);
        self
    }

    pub fn way(mut self, way: impl IntoElement) -> Self {
        self.way = Some(way.into_any_element());
        self
    }

    /// Unlocked for now: green, with the padlock open and nothing running out.
    pub fn unlocked(mut self) -> Self {
        self.unlocked = true;
        self
    }
}

impl RenderOnce for ComplexLockHero {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let surface = hex(c.surface);
        let (accent, tint, word, mark, guard) = if self.unlocked {
            let green = hue(Hue::Green, cx);
            let tint = green.opacity(0.14);
            (green, tint, "Unlocked", IconName::LockOpen, Face::Open)
        } else {
            let tint = hex(c.accent_soft);
            (hex(c.accent), tint, "Locked", IconName::Lock, Face::Roar)
        };
        let text = div()
            .flex()
            .flex_col()
            .flex_1()
            .gap_2()
            .min_w(px(260.))
            .child(div().flex().child(pill(word.into(), accent, Some(mark))))
            .child(
                div()
                    .text_size(px(30.))
                    .font_weight(FontWeight::BOLD)
                    .child(self.name.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(note(self.about, cx))
                    .child(devices(self.desktop, self.phone, &self.name, cx)),
            )
            .children((!self.unlocked).then(|| {
                div()
                    .w_full()
                    .h(px(8.))
                    .rounded_full()
                    .bg(hex(c.raised))
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .bg(accent)
                            .w(relative(self.part.clamp(0., 1.))),
                    )
            }))
            .child(stack("hero-app", self.apps, 34., 8, !self.unlocked, cx))
            .children(self.way);
        let card = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap_5()
            .p_5()
            .w_full()
            .rounded(px(20.))
            .border_1()
            .border_color(accent.opacity(0.35))
            .bg(linear_gradient(
                120.,
                linear_color_stop(tint, 0.),
                linear_color_stop(surface, 0.7),
            ))
            .child(face(guard, 116.))
            .child(text);
        openable(card, self.open, cx)
    }
}

/// A phone's panel of a locked or unlocked profile: the time left as a ring around the guard,
/// then the name, the apps and the way out.
#[derive(IntoElement)]
pub struct ComplexRingPanel {
    name: SharedString,
    about: SharedString,
    unlocked: bool,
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
            part: 1.,
            time: None,
            apps: Vec::new(),
            way: None,
            open: None,
        }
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
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.name),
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

/// A ring with what it measures beside it: a daily time, or the next lock.
#[derive(IntoElement)]
pub struct ComplexStatCard {
    title: SharedString,
    about: SharedString,
    color: Hue,
    part: f32,
    label: SharedString,
    mark: Option<SharedString>,
    tag: Option<SharedString>,
    app: Option<PathBuf>,
    open: Open,
}

impl ComplexStatCard {
    pub fn new(
        title: impl Into<SharedString>,
        about: impl Into<SharedString>,
        color: Hue,
        part: f32,
    ) -> Self {
        ComplexStatCard {
            open: None,
            title: title.into(),
            about: about.into(),
            color,
            part,
            label: SharedString::default(),
            mark: None,
            tag: None,
            app: None,
        }
    }

    /// An app's icon before the title.
    pub fn app(mut self, icon: Option<PathBuf>) -> Self {
        self.app = icon;
        self
    }

    /// Words inside the ring.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = label.into();
        self
    }

    /// A group's icon before the title.
    pub fn tag(mut self, icon: impl Into<SharedString>) -> Self {
        self.tag = Some(icon.into());
        self
    }

    /// A group or profile icon inside the ring.
    pub fn mark(mut self, icon: impl Into<SharedString>) -> Self {
        self.mark = Some(icon.into());
        self
    }
}

impl RenderOnce for ComplexStatCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = hue(self.color, cx);
        let mark = self.mark.map(|name| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_color(color)
                .child(icon(glyph(&name).0, 20.))
        });
        let ring = div()
            .relative()
            .flex_none()
            .font_weight(FontWeight::BOLD)
            .child(
                BaseProgressRing::new("ring", self.part, self.label)
                    .color(color)
                    .small(),
            )
            .children(mark);
        let card = card(cx).flex_row().items_center().child(ring).child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .children(self.tag.map(|icon| icon_tile(&icon, 18., cx)))
                        .children(self.app.map(|file| app_icon(Some(&file), 18.)))
                        // A long app name is cut, never past its card.
                        .child(title(self.title).min_w_0().truncate()),
                )
                .child(note(self.about, cx).text_xs()),
        );
        openable(card, self.open, cx)
    }
}

/// A profile to lock in one press.
#[derive(IntoElement)]
pub struct ComplexQuickCard {
    name: SharedString,
    icon: SharedString,
    apps: Vec<AppFace>,
    controls: Vec<AnyElement>,
    open: Open,
}

impl ComplexQuickCard {
    pub fn new(name: impl Into<SharedString>, icon: impl Into<SharedString>) -> Self {
        ComplexQuickCard {
            open: None,
            name: name.into(),
            icon: icon.into(),
            apps: Vec::new(),
            controls: Vec::new(),
        }
    }

    pub fn apps(mut self, apps: Vec<AppFace>) -> Self {
        self.apps = apps;
        self
    }

    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.controls.push(control.into_any_element());
        self
    }
}

impl RenderOnce for ComplexQuickCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let card = card(cx)
            .child(icon_tile(&self.icon, 40., cx))
            .child(title(self.name))
            .child(stack("quick-app", self.apps, 22., 5, false, cx))
            .children(self.controls);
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

/// A profile: when it locks, on which devices and what.
#[derive(IntoElement)]
pub struct ComplexProfileCard {
    name: SharedString,
    icon: SharedString,
    desktop: bool,
    phone: bool,
    status: SharedString,
    locked: bool,
    week: Option<ComplexWeek>,
    groups: Vec<GroupChip>,
    apps: Vec<AppFace>,
    actions: Vec<AnyElement>,
    open: Open,
}

impl ComplexProfileCard {
    /// `status` says until when it is locked, or when it locks next.
    pub fn new(
        name: impl Into<SharedString>,
        icon: impl Into<SharedString>,
        status: impl Into<SharedString>,
        locked: bool,
    ) -> Self {
        ComplexProfileCard {
            open: None,
            name: name.into(),
            icon: icon.into(),
            desktop: false,
            phone: false,
            status: status.into(),
            locked,
            week: None,
            groups: Vec::new(),
            apps: Vec::new(),
            actions: Vec::new(),
        }
    }

    pub fn devices(mut self, desktop: bool, phone: bool) -> Self {
        (self.desktop, self.phone) = (desktop, phone);
        self
    }

    pub fn week(mut self, week: ComplexWeek) -> Self {
        self.week = Some(week);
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

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for ComplexProfileCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let c = tokens(cx).c;
        let status = if self.locked {
            pill(self.status, hex(c.accent), Some(IconName::Lock))
        } else {
            pill(self.status, hue(Hue::Blue, cx), None)
        };
        let head = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(icon_tile(&self.icon, 44., cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(title(self.name.clone()))
                            .child(devices(self.desktop, self.phone, &self.name, cx)),
                    ),
            )
            .child(status);
        let card = card(cx)
            .child(head)
            .children(self.week)
            .child(chips(self.groups, cx))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(stack("profile-app", self.apps, 24., 5, false, cx))
                    .child(div().flex().flex_wrap().gap_2().children(self.actions)),
            );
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
            more: None,
        }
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

/// The 20 icons a group or a profile can have, ten to a line, fewer when narrow.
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let tiles = self.icons.iter().enumerate().map(|(index, &name)| {
            let tile = BaseTile::new((self.id, index), name, self.chosen.as_ref() == name)
                .child(icon_tile(name, 34., cx));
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
        // Each tile is 34 plus its edge and padding: ten of them and the gaps between.
        div()
            .flex()
            .flex_wrap()
            .gap_1()
            .w_full()
            .max_w(px(10. * 46. + 9. * 4.))
            .children(tiles)
    }
}
