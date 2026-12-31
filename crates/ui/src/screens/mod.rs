//! The window's screens (S-UI-003 to S-UI-005). They draw a [`Model`] and ask a [`Backend`]
//! to act; they hold no rule of their own.

mod checklist;
mod editor;
pub mod fake;
mod focus;
mod folding;
mod groups;
mod home;
mod model;
mod profiles;
mod settings;

use std::time::{Duration, Instant};

use afe_lock_core::{Id, Platform, tr, words};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Task, Window, WindowAppearance, div, px,
};

use crate::base::{
    self, BaseButton, BaseDialog, BaseDuration, BaseFold, BaseLift, BaseMenu, BaseSegmented,
    BaseTile, BaseToast, TextEvent, TextState, app_icon, appear, hex, icon_tile, tokens,
};
use crate::complex::{
    AppFace, ComplexActions, ComplexBottomBar, ComplexCard, ComplexEmptyState, ComplexPageHeader,
    ComplexPhoneBlock, ComplexSideBar, ComplexSteps, ComplexSyncBar, GroupChip, NavItem, app_stack,
    centred_grid,
};
use crate::design::{Motion, Tier, Tone, glyph, tier};
use crate::face::{Face, face};
pub use checklist::{network_steps, steps};
use folding::Folding;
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

fn nav() -> [NavItem; 5] {
    [
        NavItem {
            icon: IconName::House,
            name: tr!("common.home"),
        },
        NavItem {
            icon: IconName::Folder,
            name: tr!("common.groups"),
        },
        NavItem {
            icon: IconName::CalendarClock,
            name: tr!("common.profiles"),
        },
        NavItem {
            icon: IconName::Clock,
            name: tr!("common.focus"),
        },
        NavItem {
            icon: IconName::Settings,
            name: tr!("common.settings"),
        },
    ]
}

/// The small mark that says whose app it is.
fn kind_mark(platform: Platform) -> IconName {
    match platform {
        Platform::Phone => IconName::Smartphone,
        Platform::Desktop => IconName::Monitor,
    }
}

/// A question to confirm before acting.
struct Question {
    title: SharedString,
    text: SharedString,
    action: SharedString,
    danger: bool,
    then: Then,
}

/// What a confirmed question does.
enum Then {
    Run(Box<Action>),
    /// Drops what is edited and shows the section.
    Go(Section),
    /// Drops the group edited, back to where it was opened from.
    LeaveGroup,
}

/// A message on screen, and when it goes.
struct Said {
    id: u64,
    tone: Tone,
    text: SharedString,
    since: Instant,
    life: Duration,
}

/// One page: what stays at the top, what scrolls and what floats over it.
struct Page {
    header: ComplexPageHeader,
    steps: Option<ComplexSteps>,
    body: AnyElement,
    actions: Option<ComplexActions>,
}

impl Page {
    fn new(header: ComplexPageHeader, body: impl IntoElement) -> Page {
        Page {
            header,
            steps: None,
            body: body.into_any_element(),
            actions: None,
        }
    }
}

struct Fields {
    name: Entity<TextState>,
    search: Entity<TextState>,
    message: Entity<TextState>,
    /// A time to lock for.
    times: [(Entity<TextState>, Entity<TextState>); INTERVALS],
    /// The new name of a paired device.
    rename: Entity<TextState>,
}

pub struct Screens<B: Backend> {
    backend: B,
    model: Model,
    section: Section,
    fields: Fields,
    /// PM or not, for each hour field on a 12 hour clock.
    pm: [[bool; 2]; INTERVALS],
    lock: Option<home::LockAsk>,
    group: Option<groups::GroupForm>,
    profile: Option<profiles::ProfileForm>,
    focus: Option<focus::FocusForm>,
    question: Option<Question>,
    /// On a phone, the card whose "⋮" menu is open.
    menu: Option<(&'static str, usize)>,
    error: Option<SharedString>,
    toasts: Vec<Said>,
    /// How many messages there have been: each has a number of its own.
    said: u64,
    /// Whether the bar of a finished download is leaving, and the wait before it does.
    synced: Option<(bool, Task<()>)>,
    /// How many cards fit side by side.
    columns: u16,
    /// The scrolling of the page shown, and its number.
    scroll: (u64, ScrollHandle),
    /// Permissions put off until the next start, or until asked for in Settings.
    later: bool,
    /// The list of what the phone needs was asked for.
    checklist: bool,
    /// The need tapped in that list, and whether its steps are shown.
    need: Option<(Permission, bool)>,
    /// The second by second asking; none while a phone's screens are out of sight.
    ticking: Option<Task<()>>,
    /// The asking for a newer release, held while the screens are.
    #[allow(dead_code)]
    checking: Task<()>,
    /// Settings is to open at its end, where the version card is.
    to_end: bool,
    /// The kind of device whose apps and items are shown; all when none.
    kind: Option<Platform>,
    /// The paired device being renamed.
    renaming: Option<String>,
    /// The name of a device just paired, to say so.
    paired: Option<String>,
    /// The hour being picked on a phone.
    wheel: Option<profiles::HourPick>,
    unfolded: Option<profiles::Unfolded>,
    /// The page it was unfolded on: another one starts with nothing unfolded.
    unfolded_on: u64,
    /// Escape and Enter fold it, wherever the focus is; held while the screens are.
    #[allow(dead_code)]
    keys: Subscription,
    /// Home's two lists as last drawn, to fold what leaves them.
    running_folds: Folding,
    idle_folds: Folding,
    /// The running and the other rows of Profiles.
    profile_folds: (Folding, Folding),
    /// The profile whose row is open.
    expanded: Option<Id>,
}

impl<B: Backend> Screens<B> {
    pub fn new(backend: B, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut field = |placeholder: &'static str| base::text_state(window, cx, placeholder, "");
        let fields = Fields {
            name: field(""),
            search: field(""),
            message: field(""),
            times: std::array::from_fn(|_| (field("09:00"), field("17:00"))),
            rename: field(""),
        };
        // What is typed filters and checks: redraw with it.
        cx.observe(&fields.search, |_, _, cx| cx.notify()).detach();
        // Typing something else answers whatever was wrong with what was there.
        let checked = [&fields.name]
            .into_iter()
            .chain(fields.times.iter().flat_map(|(from, to)| [from, to]));
        for field in checked {
            Self::watch(field, cx);
        }
        let model = backend.model();
        // A finger needs more room than a pointer.
        base::apply(model.look, model.phone, dark_window(window), cx);
        cx.observe_window_appearance(window, |this: &mut Self, window, cx| {
            base::apply(this.model.look, this.model.phone, dark_window(window), cx);
        })
        .detach();
        // A phone's screens out of sight are not redrawn, which would cost battery; back in
        // front, they are brought up to date at once.
        cx.observe_window_activation(window, |this: &mut Self, window, cx| {
            if this.model.phone {
                this.ticking = window.is_window_active().then(|| {
                    this.tick(window, cx);
                    Self::every_second(window, cx)
                });
            }
        })
        .detach();
        for (interval, (from, to)) in fields.times.iter().enumerate() {
            for (part, field) in [from, to].into_iter().enumerate() {
                Self::hour_rules(field, interval, part, window, cx);
            }
        }
        let view = cx.weak_entity();
        let keys = cx.intercept_keystrokes(move |event, _, cx| {
            let key = &event.keystroke;
            if matches!(key.key.as_str(), "escape" | "enter") && !key.modifiers.modified() {
                // A window that is closing has nothing to fold.
                view.update(cx, |this: &mut Self, cx| {
                    if this.question.is_none() && this.unfolded.take().is_some() {
                        cx.stop_propagation();
                        cx.notify();
                    }
                })
                .ok();
            }
        });
        let ticking = Some(Self::every_second(window, cx));
        let checking = Self::every_6_hours(cx);
        let mut screens = Screens {
            backend,
            model,
            section: Section::default(),
            fields,
            pm: Default::default(),
            lock: None,
            group: None,
            profile: None,
            focus: None,
            question: None,
            menu: None,
            error: None,
            toasts: Vec::new(),
            said: 0,
            columns: 3,
            scroll: (0, ScrollHandle::new()),
            later: false,
            checklist: false,
            need: None,
            ticking,
            kind: None,
            renaming: None,
            paired: None,
            wheel: None,
            unfolded: None,
            unfolded_on: 0,
            keys,
            running_folds: Folding::default(),
            idle_folds: Folding::default(),
            profile_folds: (Folding::default(), Folding::default()),
            expanded: None,
            synced: None,
            checking,
            to_end: false,
        };
        screens.watch_synced(cx);
        screens.check_update();
        screens.refuse_impossible_hours(cx);
        screens.speak(window, cx);
        screens
    }

    /// Says everything in the chosen language, the words held by the fields too.
    fn speak(&self, window: &mut Window, cx: &mut Context<Self>) {
        words::speak(self.model.language);
        for (field, placeholder) in [
            (&self.fields.name, tr!("field.name")),
            (&self.fields.search, tr!("field.search_apps")),
            (&self.fields.message, tr!("field.block_message")),
            (&self.fields.rename, tr!("field.device_name")),
        ] {
            field.update(cx, |field, cx| {
                field.set_placeholder(placeholder, window, cx)
            });
        }
    }

    /// The hour fields take only what an hour of the chosen clock can come from.
    fn refuse_impossible_hours(&self, cx: &mut Context<Self>) {
        let twelve = self.model.twelve;
        for field in self.fields.times.iter().flat_map(|(from, to)| [from, to]) {
            field.update(cx, |field, cx| {
                field.set_validator(move |text, _| hour_possible(text, twelve), cx);
            });
        }
    }

    /// An hour typed at the end of its field takes its colon, and turns its unfolded wheels.
    fn hour_rules(
        field: &Entity<TextState>,
        interval: usize,
        part: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut last = String::new();
        cx.subscribe_in(field, window, move |this, field, event, window, cx| {
            if !matches!(event, TextEvent::Change) {
                return;
            }
            let mut typed = field.read(cx).value().to_string();
            let at_end = field.read(cx).cursor() == typed.len();
            let deleted = last.len() == typed.len() + 1 && last.starts_with(&typed);
            if at_end && !deleted {
                let (masked, pm) = mask_hour(&typed, this.model.twelve);
                if let Some(pm) = pm
                    && let Some(kept) = this.pm.get_mut(interval).and_then(|i| i.get_mut(part))
                {
                    *kept = pm;
                    cx.notify();
                }
                if masked != typed {
                    typed = masked;
                    Self::set(field, &typed, window, cx);
                }
            }
            if let Some(profiles::Unfolded::Hours {
                interval: open,
                ends,
            }) = &this.unfolded
                && *open == interval
                && let Some(at) = this.hour_of(&typed, interval, part)
            {
                ends[part].set(at, cx);
            }
            last = typed;
        })
        .detach();
    }

    /// Asks whether a newer release is out (S-UI-005 R14).
    fn check_update(&mut self) {
        // Why it could not be asked shows on the version card.
        let _ = self.backend.run(Action::CheckUpdate);
        self.model.update = self.backend.model().update;
    }

    /// Asks again while the app stays open.
    fn every_6_hours(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                let pause = Duration::from_secs(6 * 3600);
                cx.background_executor().timer(pause).await;
                let asked = this.update(cx, |this, cx| {
                    this.check_update();
                    cx.notify();
                });
                if asked.is_err() {
                    break;
                }
            }
        })
    }

    /// To Settings, at the version card: what a header offers about a newer release.
    pub fn show_update(&mut self, cx: &mut Context<Self>) {
        self.go(Section::Settings, cx);
    }

    /// The bar that says every icon arrived stays a moment, then leaves.
    fn watch_synced(&mut self, cx: &mut Context<Self>) {
        let sync = self.model.sync.as_ref();
        if !sync.is_some_and(|s| !s.waiting && s.got >= s.total) {
            self.synced = None;
        } else if self.synced.is_none() {
            let held = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                // A window that is gone has no bar to hide.
                this.update(cx, |this, cx| {
                    if let Some((leaving, _)) = &mut this.synced {
                        *leaving = true;
                        cx.notify();
                    }
                })
                .ok();
            });
            self.synced = Some((false, held));
        }
    }

    /// Asks and redraws once a second, until dropped.
    fn every_second(window: &mut Window, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let ticked = this.update_in(cx, |this, window, cx| this.tick(window, cx));
                if ticked.is_err() {
                    break;
                }
            }
        })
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

    /// Wheels to choose a length of time on; turning them redraws the screens.
    fn duration(id: &str, most_hours: u32, minutes: u32, cx: &mut Context<Self>) -> BaseDuration {
        let duration = BaseDuration::new(id, most_hours, minutes, cx);
        for wheel in duration.wheels() {
            cx.observe(wheel, |this: &mut Self, _, cx| {
                this.error = None;
                cx.notify();
            })
            .detach();
        }
        duration
    }

    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// What is shown.
    pub fn model(&self) -> &Model {
        &self.model
    }

    /// What the question on screen says would happen.
    pub fn asked(&self) -> Option<&str> {
        self.question.as_ref().map(|q| q.text.as_ref())
    }

    /// Why the last thing asked was refused.
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// Reads the data again, for instance after it was changed from outside.
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let look = self.model.look;
        let before = std::mem::replace(&mut self.model, self.backend.model());
        // A device that was not there a moment ago has just been paired.
        let new = self
            .model
            .devices
            .iter()
            .find(|d| before.devices.iter().all(|b| b.id != d.id));
        if let Some(device) = new.filter(|_| !before.offline) {
            self.paired = Some(device.name.clone());
        }
        if look != self.model.look {
            base::apply(self.model.look, self.model.phone, dark_window(window), cx);
        }
        if before.twelve != self.model.twelve {
            self.refuse_impossible_hours(cx);
        }
        if before.language != self.model.language {
            self.speak(window, cx);
            // Every window of this program, not this view alone.
            cx.refresh_windows();
        }
        self.watch_synced(cx);
        cx.notify();
    }

    fn tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.backend.tick();
        self.refresh(window, cx);
    }

    /// A number for the page or step shown.
    fn page_number(&self) -> u64 {
        let section = Section::ALL.iter().position(|&s| s == self.section);
        let step = self.stepper().map_or(0, |at| at.step + 1);
        (section.unwrap_or(0) * 10 + step) as u64
    }

    /// The section, and the step of what is being edited.
    pub fn at(&self) -> (Section, Option<usize>) {
        (self.section, self.stepper().map(|at| at.step))
    }

    /// The section as it is at rest, without asking.
    fn show(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        self.group = None;
        self.profile = None;
        self.focus = None;
        self.lock = None;
        self.question = None;
        self.menu = None;
        self.error = None;
        self.renaming = None;
        self.wheel = None;
        self.unfolded = None;
        // A newer release is what Settings was opened for, or at least news there.
        let update = self.model.update.as_ref();
        self.to_end = section == Section::Settings && update.and_then(Update::version).is_some();
        cx.notify();
    }

    /// The "⋮" of a phone's card, holding what is not worth a button.
    fn more(
        &self,
        kind: &'static str,
        index: usize,
        action: BaseButton,
        cx: &mut Context<Self>,
    ) -> BaseMenu {
        let open = self.menu == Some((kind, index));
        let toggle = cx.listener(move |this, open: &bool, _, cx| {
            this.menu = open.then_some((kind, index));
            cx.notify();
        });
        BaseMenu::new((kind, index), open, toggle).item(action)
    }

    /// Asks the backend and says how it went; a refusal also stays on screen next to what
    /// was asked.
    fn run(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.ask_backend(action, true, window, cx)
    }

    /// One step of several: only its refusal is said, the last step says how all went.
    fn run_step(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.ask_backend(action, false, window, cx)
    }

    fn ask_backend(
        &mut self,
        action: Action,
        aloud: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let restarts = matches!(action, Action::Restart);
        let done = self.backend.run(action);
        if restarts && done.is_ok() {
            // The new one has been started: this one makes way.
            cx.quit();
        }
        // Read again first: what it says is in the language it may just have chosen.
        self.refresh(window, cx);
        match &done {
            Ok(said) => {
                self.error = None;
                if let Some(said) = said.as_ref().filter(|_| aloud) {
                    let tone = if said == tr!("service.not_saved_yet") {
                        Tone::Warning
                    } else {
                        Tone::Open
                    };
                    self.say(tone, said.clone().into(), cx);
                }
            }
            Err(refusal) => self.refuse(refusal.clone().into(), cx),
        }
        done.is_ok()
    }

    /// Says why something was refused, where it was asked and in a message.
    fn refuse(&mut self, why: SharedString, cx: &mut Context<Self>) {
        self.error = Some(why.clone());
        self.say(Tone::Error, why, cx);
    }

    /// Puts a message up, the three newest staying, and takes it away when its time is up.
    fn say(&mut self, tone: Tone, text: SharedString, cx: &mut Context<Self>) {
        let life = Duration::from_secs(if tone == Tone::Error { 6 } else { 3 });
        self.said += 1;
        let id = self.said;
        if self.toasts.len() == 3 {
            self.toasts.remove(0);
        }
        self.toasts.push(Said {
            id,
            tone,
            text,
            since: cx.background_executor().now(),
            life,
        });
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(life).await;
            // A window that is gone has no message left to take away.
            this.update(cx, |this, cx| this.unsay(id, cx)).ok();
        })
        .detach();
        cx.notify();
    }

    fn unsay(&mut self, id: u64, cx: &mut Context<Self>) {
        self.toasts.retain(|said| said.id != id);
        cx.notify();
    }

    /// The messages on screen, the newest last.
    pub fn toasts(&self) -> impl Iterator<Item = (Tone, &str)> {
        self.toasts
            .iter()
            .map(|said| (said.tone, said.text.as_ref()))
    }

    /// The messages, the newest at the bottom, each with the time it has left.
    fn toast_stack(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = cx.background_executor().now();
        let still = cx.reduce_motion();
        if !still {
            // The lines move between the seconds.
            window.request_animation_frame();
        }
        let messages = self.toasts.iter().enumerate().map(|(place, said)| {
            let mut left = said
                .life
                .saturating_sub(now.saturating_duration_since(said.since))
                .as_secs_f32();
            if still {
                left = left.ceil();
            }
            let id = said.id;
            let toast = BaseToast::new(said.tone, said.text.clone())
                .place(place)
                .left(left / said.life.as_secs_f32());
            let toast = if said.tone == Tone::Error {
                toast.on_close(cx.listener(move |this, _, _, cx| this.unsay(id, cx)))
            } else {
                toast
            };
            appear(
                ElementId::NamedInteger("said".into(), id),
                Motion::Popup,
                toast,
                cx,
            )
        });
        div()
            .debug_selector(|| "toast".into())
            .flex()
            .flex_col()
            .items_end()
            .gap_2()
            .max_w_full()
            .children(messages)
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
            .filter(|a| held.iter().any(|g| g.apps.iter().any(|x| a.is(x))))
            .map(|a| AppFace {
                name: a.label().into(),
                icon: a.icon.clone(),
                away: a.away,
                coming: a.coming,
            })
            .collect()
    }

    /// The kind of device whose apps are picked here.
    fn platform(&self) -> Platform {
        if self.model.phone {
            Platform::Phone
        } else {
            Platform::Desktop
        }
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
                .child(
                    app_icon(app.icon.as_deref(), 20.)
                        .away(app.away)
                        .coming(app.coming),
                )
                .child(app.name)
        });
        div().flex().flex_wrap().gap_2().children(names)
    }

    /// Whether something with apps of these kinds is shown by the filter.
    fn filtered(&self, mut platforms: impl Iterator<Item = Platform>) -> bool {
        // With nothing paired there is nothing to filter, and no way to say so.
        match self.kind.filter(|_| !self.model.devices.is_empty()) {
            Some(kind) => platforms.any(|p| p == kind),
            None => true,
        }
    }

    /// All, the phone's or the computer's: shown once a device is paired.
    fn filter_bar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        const KINDS: [Option<Platform>; 3] = [None, Some(Platform::Phone), Some(Platform::Desktop)];
        (!self.model.devices.is_empty()).then(|| {
            let chosen = KINDS.iter().position(|&k| k == self.kind).unwrap_or(0);
            let bar = BaseSegmented::new(
                "kind-filter",
                [tr!("shell.all"), tr!("shell.phone"), tr!("shell.computer")],
            )
            .chosen(chosen)
            .on_pick(cx.listener(|this, index: &usize, _, cx| {
                this.kind = KINDS.get(*index).copied().flatten();
                cx.notify();
            }));
            div().flex().child(bar).into_any_element()
        })
    }

    /// Every group as a tile that is picked or not.
    fn group_tiles(
        &self,
        id: &'static str,
        chosen: impl Fn(&str) -> bool,
        held: impl Fn(&str) -> bool,
        toggle: fn(&mut Self, Id),
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let paired = !self.model.devices.is_empty();
        let tiles: Vec<_> = self
            .model
            .groups
            .iter()
            .enumerate()
            .map(|(index, group)| {
                let picked = group.id.clone();
                let apps = app_stack("tile-app", self.faces([&group.id]), cx);
                let on = chosen(&group.id);
                let tint = base::hue(glyph(&group.icon).1, cx);
                let (desktop, phone) = self.devices([&group.id]);
                // Ticked as well as filled: chosen is not said by colour alone.
                let tick = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_1()
                    .h(px(16.))
                    .text_color(hex(tokens(cx).c.muted))
                    .children(on.then(|| {
                        div()
                            .debug_selector(move || format!("{id}-{index}-tick"))
                            .text_color(tint)
                            .child(base::icon(IconName::Check, 14.))
                    }))
                    .children((paired && desktop).then(|| base::icon(IconName::Monitor, 14.)))
                    .children((paired && phone).then(|| base::icon(IconName::Smartphone, 14.)));
                div().flex().flex_col().w(px(108.)).max_w_full().child(
                    BaseTile::new((id, index), group.name.clone(), on)
                        .tint(tint)
                        .disabled(held(&group.id))
                        .child(icon_tile(&group.icon, 44., cx))
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .text_center()
                                .text_sm()
                                .child(group.name.clone()),
                        )
                        .child(apps)
                        .child(tick)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            toggle(this, picked.clone());
                            cx.notify();
                        })),
                )
            })
            .collect();
        if self.model.phone {
            return centred_grid(3, tiles);
        }
        div().flex().flex_wrap().gap_2().children(tiles)
    }

    fn header(title: &'static str, about: &'static str) -> ComplexPageHeader {
        ComplexPageHeader::new(title, about)
    }

    fn error_line(&self, cx: &App) -> Option<gpui_kit::Div> {
        self.error
            .clone()
            .map(|text| div().text_color(hex(tokens(cx).c.danger)).child(text))
    }

    /// Over everything else, which it dims.
    fn overlay(id: &'static str, dialog: BaseDialog, cx: &App) -> AnyElement {
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            // A margin is kept on a narrow phone.
            .p_4()
            .occlude()
            .bg(gpui_kit::black().opacity(0.45))
            .child(appear(id, Motion::Popup, dialog, cx))
            .into_any_element()
    }

    /// Says that pairing went well.
    fn paired_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let name = self.paired.clone()?;
        let done = cx.listener(|this, _: &ClickEvent, _, cx| {
            this.paired = None;
            cx.notify();
        });
        let dialog = BaseDialog::new(
            "paired",
            tr!("shell.paired_with", name = name),
            tr!("shell.paired_text"),
            tr!("shell.done"),
        )
        .alone()
        .child(div().flex().justify_center().child(face(Face::Happy, 96.)))
        .on_confirm(done);
        Some(Self::overlay("paired-dialog", dialog, cx))
    }

    /// The locked app a phone has just left.
    fn block_screen(&self, notice: &Notice, cx: &mut Context<Self>) -> gpui_kit::Div {
        // The lock that holds it, for how much of it is left.
        let lock = self
            .model
            .locks
            .iter()
            .find(|lock| lock.apps.iter().any(|app| *app.name == *notice.name));
        let screen = ComplexPhoneBlock::new(
            notice.name.clone(),
            notice.free.clone(),
            lock.map_or(1., |lock| lock.part),
            self.on(Action::CloseBlock { leave: true }, cx),
        );
        let screen = if notice.unlockable {
            // The locks that can be left are on Home.
            screen.on_unlock(cx.listener(|this, _, window, cx| {
                this.run(Action::CloseBlock { leave: false }, window, cx);
                this.show(Section::Home, cx);
            }))
        } else {
            screen
        };
        let screen = match &notice.message {
            Some(message) => screen.message(message.clone()),
            None => screen,
        };
        div().size_full().child(screen)
    }

    /// All there is to show while no service answers.
    fn offline(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let start = BaseButton::new("start-service", tr!("shell.start_it"))
            .primary()
            .on_click(self.on(Action::StartService, cx));
        let c = tokens(cx).c;
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(hex(c.background))
            .text_color(hex(c.text))
            .text_size(px(15.))
            .child(
                ComplexEmptyState::new(tr!("shell.not_running"), tr!("shell.not_running_text"))
                    .action(start),
            )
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
            match this.question.take().map(|q| q.then) {
                Some(Then::Run(action)) => {
                    this.run(*action, window, cx);
                }
                Some(Then::Go(section)) => this.show(section, cx),
                Some(Then::LeaveGroup) => this.leave_group(None, window, cx),
                None => {}
            }
        }));
        let dialog = if question.danger {
            dialog.danger()
        } else {
            dialog
        };
        Some(Self::overlay("dialog", dialog, cx))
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
        if self.model.offline {
            return self.offline(cx);
        }
        if let Some(notice) = self.model.blocked.clone() {
            return self.block_screen(&notice, cx);
        }
        if self.checklist_shown() {
            // It stays until left, so that the last item is seen turning green.
            self.checklist = true;
            return self.checklist(cx);
        }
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
        // A number for what is shown: another page or step moves in, scrolled to its top,
        // with nothing unfolded.
        let shown = self.page_number();
        if self.unfolded_on != shown {
            self.unfolded = None;
        }
        // Settings is marked while a newer release is not in use.
        let newer = self.model.update.as_ref().and_then(Update::version);
        let marked = newer.and_then(|_| Section::ALL.iter().position(|&s| s == Section::Settings));
        let pick = cx.listener(|this, index: &usize, _, cx| {
            if let Some(&section) = Section::ALL.get(*index) {
                this.go(section, cx);
            }
        });
        let (side, bottom) = if layout == Tier::Mobile {
            // A phone's editor has the whole height: it is left by its own buttons.
            let editing = self.model.phone && self.editor().is_some();
            let bar = (!editing).then(|| {
                ComplexBottomBar::new("nav-bottom", &nav(), current)
                    .badge(marked)
                    .on_pick(pick)
            });
            (None, bar)
        } else {
            let bar = ComplexSideBar::new("nav-side", &nav(), current)
                .icons_only(layout == Tier::Tablet)
                .badge(marked)
                .on_pick(pick);
            (Some(bar), None)
        };
        let Page {
            header,
            steps,
            body,
            actions,
        } = match self.section {
            Section::Home => self.home(cx),
            Section::Groups => self.groups(cx),
            Section::Profiles => self.profiles(cx),
            Section::Focus => self.focus_page(cx),
            Section::Settings => self.settings(window, cx),
        };
        let header = header.guard(self.model.phone);
        // A phone with the permission off says it on Home, with the way to turn it on.
        let off = self.model.phone && self.model.missing.contains(&Permission::Accessibility);
        // Without its first letter: the service may have capitalised it.
        let phone_off = tr!("error.phone_off");
        let phone_off = phone_off
            .char_indices()
            .nth(1)
            .map_or(phone_off, |(at, _)| &phone_off[at..]);
        let notices: Vec<_> = self
            .model
            .notices
            .iter()
            .filter(|text| !(off && text.contains(phone_off)))
            .enumerate()
            .map(|(index, text)| {
                ComplexCard::new(("notice", index))
                    .child(div().text_color(hex(c.danger)).child(text.clone()))
            })
            .collect();
        let body = appear(
            ElementId::NamedInteger("page".into(), shown),
            Motion::Page,
            body,
            cx,
        );
        let barred = bottom.is_some();
        let leaving = self.synced.as_ref().is_some_and(|(leaving, _)| *leaving);
        let syncing = self.model.sync.is_some() && !leaving;
        let toasts = (!self.toasts.is_empty()).then(|| {
            // Above the buttons of an editor, or a phone's section bar.
            let above = if actions.is_some() {
                100.
            } else if barred {
                88.
            } else {
                16.
            };
            // Both sides set: a narrow phone narrows the messages.
            div()
                .absolute()
                .bottom(px(above + if syncing { 64. } else { 0. }))
                .left(px(16.))
                .right(px(16.))
                .flex()
                .justify_end()
                .child(self.toast_stack(window, cx))
        });
        let dialog = self
            .dialog(cx)
            .or_else(|| self.paired_dialog(cx))
            .or_else(|| self.wheel_dialog(cx))
            .or_else(|| self.lock_dialog(cx));
        let column = || {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .px_6()
                .w_full()
                .max_w(px(880.))
                .mx_auto()
        };
        // Room under the page, so that the box never hides its last line. A phone's buttons
        // are a bar under the page, which hides nothing.
        let floating = actions.is_some() && !self.model.phone;
        let sync = self
            .model
            .sync
            .as_ref()
            .map(|s| ComplexSyncBar::new(s.device.clone(), s.got, s.total).waiting(s.waiting));
        // The bar of icons on their way takes its own room.
        let synced = if syncing { 64. } else { 0. };
        let room = if floating { 150. } else { 24. } + synced;
        if self.scroll.0 != shown {
            self.scroll = (shown, ScrollHandle::new());
        }
        if std::mem::take(&mut self.to_end) {
            self.scroll.1.scroll_to_bottom();
        }
        // The box of buttons, its margin and a little air.
        let covered = if floating { 85. } else { 8. };
        let (docked, actions) = if floating {
            (None, actions)
        } else {
            (actions, None)
        };
        base::reveal_in(&self.scroll.1, px(covered), cx);
        let scrolled = column()
            .pt_2()
            .pb(px(room))
            .children(notices)
            .child(body)
            .child(div().debug_selector(|| "page-end".into()).h(px(1.)));
        let main = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(
                column()
                    .flex_none()
                    .pt_6()
                    .pb_3()
                    .child(header)
                    .children(steps),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id(ElementId::NamedInteger("screen".into(), shown))
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll.1)
                            .child(scrolled),
                    )
                    .children(sync.map(|bar| {
                        // Above a computer's box of buttons.
                        let above = if floating { 85. } else { 8. };
                        let centred = div().flex().justify_center().child(bar);
                        div()
                            .absolute()
                            .left(px(16.))
                            .right(px(16.))
                            .bottom(px(above))
                            .child(BaseFold::new("sync-fold", centred).leaving(leaving))
                    })),
            )
            .children(docked)
            .children(actions.map(|actions| {
                div()
                    .absolute()
                    .left(px(16.))
                    .right(px(16.))
                    .bottom(px(16.))
                    .flex()
                    .justify_end()
                    .child(actions)
            }));
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(hex(c.background))
            .text_color(hex(c.text))
            .text_size(px(15.))
            .child(div().flex().flex_1().min_h_0().children(side).child(main))
            .children(bottom)
            .children(toasts)
            .children(dialog)
    }
}
