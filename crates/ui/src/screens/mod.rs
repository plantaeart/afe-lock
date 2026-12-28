//! The window's screens (S-UI-003 to S-UI-005). They draw a [`Model`] and ask a [`Backend`]
//! to act; they hold no rule of their own.

pub mod fake;
mod focus;
mod groups;
mod home;
mod model;
mod profiles;
mod settings;

use std::time::Duration;

use afe_lock_core::{Id, Platform};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    WindowAppearance, div, px,
};

use crate::base::{
    self, BaseDialog, BaseLift, BaseTile, BaseToast, TextState, app_icon, appear, hex, icon_tile,
    tokens,
};
use crate::complex::{
    AppFace, ComplexBottomBar, ComplexPageHeader, ComplexSideBar, GroupChip, NavItem,
};
use crate::design::{Motion, Tier, Tone, tier};
use crate::face::{Face, face};
pub use model::*;

/// Intervals a profile can be given in the window.
const INTERVALS: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Home,
    Groups,
    Profiles,
    Focus,
    Settings,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Section::Home,
        Section::Groups,
        Section::Profiles,
        Section::Focus,
        Section::Settings,
    ];
}

const NAV: [NavItem; 5] = [
    NavItem {
        icon: IconName::House,
        name: "Home",
    },
    NavItem {
        icon: IconName::Folder,
        name: "Groups",
    },
    NavItem {
        icon: IconName::CalendarClock,
        name: "Profiles",
    },
    NavItem {
        icon: IconName::Clock,
        name: "Focus",
    },
    NavItem {
        icon: IconName::Settings,
        name: "Settings",
    },
];

/// A question to confirm before acting.
struct Question {
    title: SharedString,
    text: SharedString,
    action: SharedString,
    danger: bool,
    then: Action,
}

struct Fields {
    name: Entity<TextState>,
    search: Entity<TextState>,
    message: Entity<TextState>,
    hours: Entity<TextState>,
    times: [(Entity<TextState>, Entity<TextState>); INTERVALS],
}

pub struct Screens<B: Backend> {
    backend: B,
    model: Model,
    section: Section,
    fields: Fields,
    lock: home::LockForm,
    group: Option<groups::GroupForm>,
    profile: Option<profiles::ProfileForm>,
    focus: focus::FocusForm,
    question: Option<Question>,
    error: Option<SharedString>,
    toast: Option<SharedString>,
    toast_turns: u8,
    /// Makes ids for new items; the real window will ask the service.
    made: u32,
    /// How many cards fit side by side.
    columns: u16,
}

impl<B: Backend> Screens<B> {
    pub fn new(backend: B, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut field = |placeholder: &'static str| base::text_state(window, cx, placeholder, "");
        let fields = Fields {
            name: field("Name"),
            search: field("Search apps"),
            message: field("Shown on the block screen"),
            hours: field("Hours"),
            times: std::array::from_fn(|_| (field("09:00"), field("17:00"))),
        };
        // What is typed filters and checks: redraw with it.
        cx.observe(&fields.search, |_, _, cx| cx.notify()).detach();
        // Typing something else answers whatever was wrong with what was there.
        let checked = [&fields.name, &fields.hours]
            .into_iter()
            .chain(fields.times.iter().flat_map(|(from, to)| [from, to]));
        for field in checked {
            Self::watch(field, cx);
        }
        let model = backend.model();
        base::apply(model.look, false, dark_window(window), cx);
        cx.observe_window_appearance(window, |this: &mut Self, window, cx| {
            base::apply(this.model.look, false, dark_window(window), cx);
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let ticked = this.update_in(cx, |this, window, cx| this.tick(window, cx));
                if ticked.is_err() {
                    break;
                }
            }
        })
        .detach();
        Screens {
            backend,
            model,
            section: Section::default(),
            fields,
            lock: home::LockForm::default(),
            group: None,
            profile: None,
            focus: focus::FocusForm::default(),
            question: None,
            error: None,
            toast: None,
            toast_turns: 0,
            made: 0,
            columns: 3,
        }
    }

    /// Typing something else in `field` takes the error away.
    fn watch(field: &Entity<TextState>, cx: &mut Context<Self>) {
        let mut last = Self::typed(field, cx);
        cx.observe(field, move |this: &mut Self, field, cx| {
            let typed = Self::typed(&field, cx);
            if typed != last {
                last = typed;
                this.error = None;
                cx.notify();
            }
        })
        .detach();
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// Reads the data again, for instance after it was changed from outside.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let look = self.model.look;
        self.model = self.backend.model();
        if look != self.model.look {
            base::apply(self.model.look, false, dark_window(window), cx);
        }
        cx.notify();
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.backend.tick();
        self.toast_turns = self.toast_turns.saturating_sub(1);
        if self.toast_turns == 0 {
            self.toast = None;
        }
        self.refresh(window, cx);
    }

    pub fn show(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        self.group = None;
        self.profile = None;
        self.error = None;
        cx.notify();
    }

    fn new_id(&mut self, kind: &str) -> String {
        self.made += 1;
        format!("new-{kind}-{}", self.made)
    }

    /// Asks the backend; a refusal stays on screen next to what was asked.
    fn run(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let done = self.backend.run(action);
        match &done {
            Ok(said) => {
                self.error = None;
                if let Some(said) = said {
                    self.toast = Some(said.clone().into());
                    self.toast_turns = 3;
                }
            }
            Err(refusal) => self.error = Some(refusal.clone().into()),
        }
        self.refresh(window, cx);
        done.is_ok()
    }

    /// A click that asks the backend for `action`.
    fn on(
        &self,
        action: Action,
        cx: &mut Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static + use<B> {
        let view = cx.weak_entity();
        move |_, window, cx| {
            // A window that is closing has nothing left to tell.
            view.update(cx, |this, cx| this.run(action.clone(), window, cx))
                .ok();
        }
    }

    fn set(state: &Entity<TextState>, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let value = value.to_owned();
        state.update(cx, |state, cx| state.set_value(value, window, cx));
    }

    fn typed(state: &Entity<TextState>, cx: &App) -> String {
        state.read(cx).value().trim().to_owned()
    }

    /// Cards side by side, at most `most`. Each cell has its own id, or the tooltips of
    /// one card would answer for another.
    fn grid<E: IntoElement>(
        &self,
        id: &'static str,
        most: u16,
        cards: impl IntoIterator<Item = E>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let cells = cards
            .into_iter()
            .enumerate()
            .map(|(index, card)| BaseLift::new((id, index), card));
        div()
            .id(id)
            .grid()
            .grid_cols(self.columns.min(most))
            .gap_3()
            .w_full()
            .children(cells)
    }

    /// The apps of these groups, once each, as cards show them.
    fn faces<'a>(&self, groups: impl IntoIterator<Item = &'a Id>) -> Vec<AppFace> {
        let held: Vec<_> = groups
            .into_iter()
            .filter_map(|id| self.model.groups.iter().find(|g| &g.id == id))
            .collect();
        self.model
            .apps
            .iter()
            .filter(|a| held.iter().any(|g| g.apps.iter().any(|x| x.id == a.id)))
            .map(|a| AppFace {
                name: a.name.clone().into(),
                icon: a.icon.clone(),
            })
            .collect()
    }

    /// Whether these groups hold computer apps, and phone apps.
    fn devices<'a>(&self, groups: impl IntoIterator<Item = &'a Id>) -> (bool, bool) {
        groups
            .into_iter()
            .filter_map(|id| self.model.groups.iter().find(|g| &g.id == id))
            .flat_map(|g| &g.apps)
            .fold((false, false), |(desktop, phone), app| {
                (
                    desktop || app.platform == Platform::Desktop,
                    phone || app.platform == Platform::Phone,
                )
            })
    }

    fn chips<'a>(&self, groups: impl IntoIterator<Item = &'a Id>) -> Vec<GroupChip> {
        groups
            .into_iter()
            .filter_map(|id| self.model.groups.iter().find(|g| &g.id == id))
            .map(|g| GroupChip {
                name: g.name.clone().into(),
                icon: g.icon.clone().into(),
            })
            .collect()
    }

    /// Apps by name, each with its icon.
    fn app_names(apps: Vec<AppFace>, cx: &App) -> gpui_kit::Div {
        let raised = hex(tokens(cx).c.raised);
        let names = apps.into_iter().map(|app| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .pl_1()
                .pr_3()
                .py_1()
                .rounded_full()
                .bg(raised)
                .text_sm()
                .child(app_icon(app.icon.as_deref(), 20.))
                .child(app.name)
        });
        div().flex().flex_wrap().gap_2().children(names)
    }

    /// Every group as a tile that is picked or not.
    fn group_tiles(
        &self,
        id: &'static str,
        chosen: impl Fn(&str) -> bool,
        toggle: fn(&mut Self, Id),
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let tiles: Vec<_> = self
            .model
            .groups
            .iter()
            .enumerate()
            .map(|(index, group)| {
                let picked = group.id.clone();
                div().flex().flex_col().w(px(108.)).child(
                    BaseTile::new((id, index), group.name.clone(), chosen(&group.id))
                        .child(icon_tile(&group.icon, 44., cx))
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_center()
                                .text_sm()
                                .child(group.name.clone()),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            toggle(this, picked.clone());
                            cx.notify();
                        })),
                )
            })
            .collect();
        div().flex().flex_wrap().gap_2().children(tiles)
    }

    fn header(title: &'static str, about: &'static str) -> ComplexPageHeader {
        ComplexPageHeader::new(title, about)
    }

    fn mascot_header(title: &'static str, about: &'static str, shown: Face) -> ComplexPageHeader {
        ComplexPageHeader::new(title, about).action(face(shown, 64.))
    }

    fn dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let question = self.question.as_ref()?;
        let dialog = BaseDialog::new(
            "question",
            question.title.clone(),
            question.text.clone(),
            question.action.clone(),
        )
        .on_cancel(cx.listener(|this, _, _, cx| {
            this.question = None;
            cx.notify();
        }))
        .on_confirm(cx.listener(|this, _, window, cx| {
            if let Some(question) = this.question.take() {
                this.run(question.then, window, cx);
            }
        }));
        let dialog = if question.danger {
            dialog.danger()
        } else {
            dialog
        };
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .bg(gpui_kit::black().opacity(0.45))
                .child(appear("dialog", Motion::Popup, dialog, cx))
                .into_any_element(),
        )
    }
}

pub(crate) fn dark_window(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

impl<B: Backend> Render for Screens<B> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = tokens(cx).c;
        let layout = tier(window.viewport_size().width.into());
        self.columns = match layout {
            Tier::Desktop => 3,
            Tier::Tablet => 2,
            Tier::Mobile => 1,
        };
        let current = Section::ALL
            .iter()
            .position(|&s| s == self.section)
            .unwrap_or(0);
        let pick = cx.listener(|this, index: &usize, _, cx| {
            if let Some(&section) = Section::ALL.get(*index) {
                this.show(section, cx);
            }
        });
        let (side, bottom) = if layout == Tier::Mobile {
            let bar = ComplexBottomBar::new("nav-bottom", &NAV, current).on_pick(pick);
            (None, Some(bar))
        } else {
            let bar = ComplexSideBar::new("nav-side", &NAV, current)
                .icons_only(layout == Tier::Tablet)
                .on_pick(pick);
            (Some(bar), None)
        };
        let page = match self.section {
            Section::Home => self.home(cx),
            Section::Groups => self.groups(cx),
            Section::Profiles => self.profiles(cx),
            Section::Focus => self.focus_page(cx),
            Section::Settings => self.settings(window, cx),
        };
        // A number for what is shown, so that another page or setup step moves in.
        let step = |step: Option<Option<usize>>| step.map_or(0, |s| s.map_or(1, |s| s + 2));
        let shown = current * 100
            + 10 * step(self.group.as_ref().map(|g| g.step))
            + step(self.profile.as_ref().map(|p| p.step));
        let page = appear(
            ElementId::NamedInteger("page".into(), shown as u64),
            Motion::Page,
            page,
            cx,
        );
        let toast = self.toast.clone().map(|text| {
            let id = ElementId::Name(text.clone());
            let toast = appear(id, Motion::Popup, BaseToast::new(Tone::Open, text), cx);
            div().absolute().bottom(px(16.)).right(px(16.)).child(toast)
        });
        let dialog = self.dialog(cx);
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(hex(c.background))
            .text_color(hex(c.text))
            .text_size(px(15.))
            .child(
                div().flex().flex_1().min_h_0().children(side).child(
                    div()
                        .id(("screen", current))
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_y_scroll()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_6()
                                .p_6()
                                .w_full()
                                .max_w(px(880.))
                                .mx_auto()
                                .child(page),
                        ),
                ),
            )
            .children(bottom)
            .children(toast)
            .children(dialog)
    }
}
