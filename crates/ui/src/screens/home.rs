//! What is locked now, today's time and a lock in one press (S-UI-003).

use afe_lock_core::{Choice, Id, Method, OPEN_MINUTES, Profile, Target, tr};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, ElementId, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
};

use super::folding::{Item, Shown};
use super::{
    Action, Backend, Daily, Lock, Opening, Page, Permission, Question, Screens, Section, Then,
    Unlocked, Way, groups, profiles,
};
use crate::base::{BaseButton, BaseDialog, BaseDuration, BaseFold, BaseSegmented, note};
use crate::complex::{
    AppFace, ComplexCard, ComplexEmptyState, ComplexIdleRow, ComplexRingPanel, ComplexRunningCard,
    ComplexSection, ComplexTimeLine,
};
use crate::design::{Motion, time_words};
use crate::face::{Face, face};

const DURATIONS: [(&str, u32); 3] = [("30m", 30), ("1h", 60), ("2h", 120)];
/// One hour, until another is picked.
const USUAL: usize = 1;

/// The question of how long to lock a profile for.
pub(super) struct LockAsk {
    profile: Id,
    name: String,
    /// `DURATIONS.len()` is "Other", set on the wheels.
    duration: usize,
    other: BaseDuration,
    folded: bool,
}

fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Where the actions of a running profile point.
#[derive(Clone, Copy)]
enum Running {
    /// Among the locks that hold.
    Lock(usize),
    /// Among the profiles that were opened.
    Open(usize),
}

/// How a lock stands, in a word.
pub(super) fn lock_word(lock: &Lock) -> &'static str {
    match lock.way {
        Way::Waiting { .. } => tr!("home.waiting"),
        Way::Ready { .. } => tr!("home.confirm_now"),
        Way::Unlockable => tr!("home.unlockable"),
        _ if lock.used_up => tr!("home.used_up"),
        _ => tr!("home.locked"),
    }
}

/// Those that need an answer first, then the locked, then the open.
fn rank(way: &Way) -> u8 {
    match way {
        Way::Ready { .. } => 0,
        Way::Waiting { .. } => 1,
        Way::Unlockable => 2,
        _ => 3,
    }
}

impl<B: Backend> Screens<B> {
    pub(super) fn home(&mut self, cx: &mut Context<Self>) -> Page {
        // A phone's Profiles page has the button.
        let new = (!self.model.phone).then(|| {
            BaseButton::new("new-profile", tr!("home.new_profile"))
                .primary()
                .icon(IconName::Plus)
                .on_click(cx.listener(|this, _, window, cx| this.new_profile_from_home(window, cx)))
        });
        // On a phone the room goes to what is running.
        let about = if self.model.phone {
            ""
        } else {
            tr!("home.about")
        };
        let header = Self::header(tr!("common.home"), about);
        let header = match new {
            Some(new) => header.action(new),
            None => header,
        };
        let mut page = div().flex().flex_col().gap_6();

        if self.model.phone && self.model.missing.contains(&Permission::Accessibility) {
            page = page.child(self.blocking_off(cx));
        }

        if let Some(running) = &self.model.running {
            let open = BaseButton::new("to-focus", tr!("home.open_focus"))
                .secondary()
                .on_click(cx.listener(|this, _, _, cx| this.show(Section::Focus, cx)));
            page = page.child(
                ComplexCard::new("home-focus").child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div().font_weight(FontWeight::SEMIBOLD).child(tr!(
                                        "home.focus_named",
                                        name = running.session.name
                                    )),
                                )
                                .child(note(format!("{} · {}", running.status, running.time), cx)),
                        )
                        .child(open),
                ),
            );
        }

        if self.model.profiles.is_empty() {
            let start = BaseButton::new("first-profile", tr!("home.first_profile"))
                .primary()
                .on_click(
                    cx.listener(|this, _, window, cx| this.new_profile_from_home(window, cx)),
                );
            let empty = ComplexEmptyState::new(tr!("home.empty_title"), tr!("home.empty_text"))
                .action(start);
            return Page::new(header, page.child(empty));
        }

        let running = self.running_section(cx);
        let today = self.today(cx);
        let idle = self.idle_section(cx);
        let rest = div()
            .flex()
            .flex_col()
            .gap_6()
            .children(today)
            .children(idle)
            .children(
                self.error_line(cx)
                    .filter(|_| self.lock.is_none())
                    .map(IntoElement::into_any_element),
            );
        // Side by side where there is room: what runs, then everything else.
        let body = if self.columns > 1 {
            page.child(
                div()
                    .grid()
                    .grid_cols(2)
                    .gap_6()
                    .items_start()
                    .child(running)
                    .child(rest),
            )
        } else {
            page.child(running).child(rest)
        };
        Page::new(header, body)
    }

    /// Said first while a phone cannot see which app is open.
    fn blocking_off(&self, cx: &mut Context<Self>) -> ComplexCard {
        let fix = BaseButton::new("fix-blocking", tr!("home.turn_on"))
            .primary()
            .on_click(cx.listener(|this, _, _, cx| {
                this.checklist = true;
                cx.notify();
            }));
        let said = div()
            .debug_selector(|| "blocking-off".into())
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr!("home.blocking_off")),
            )
            .child(note(tr!("home.blocking_off_about"), cx))
            .child(div().flex().child(fix));
        ComplexCard::new("blocking").child(said)
    }

    /// What is locked or open for now: one as a ring, several as equal cards.
    fn running_section(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let locks: Vec<Lock> = self
            .model
            .locks
            .iter()
            .filter(|l| !l.paused)
            .cloned()
            .collect();
        let open = self.model.open.clone();
        let mut running: Vec<(u8, Running, Shown)> = locks
            .iter()
            .enumerate()
            .map(|(index, lock)| (rank(&lock.way), Running::Lock(index), self.shown_lock(lock)))
            .collect();
        let opened = open.iter().enumerate();
        let opened = opened.filter(|(_, open)| matches!(open.state, Opening::Until { .. }));
        running
            .extend(opened.map(|(index, open)| (4, Running::Open(index), self.shown_open(open))));
        running.sort_by_key(|r| r.0);
        let count = running.len();
        let ring = count == 1;
        let actions: Vec<(Id, Running)> = running
            .iter()
            .map(|(_, at, shown)| (shown.profile.clone(), *at))
            .collect();
        let mut listed: Vec<(String, Shown)> = running
            .into_iter()
            .map(|(_, _, mut shown)| {
                shown.ring = ring;
                let form = if ring { "ring" } else { "card" };
                (format!("{form}-{}", shown.profile), shown)
            })
            .collect();
        if listed.is_empty() {
            listed.push(("nothing".to_owned(), Shown::default()));
        }
        let keep = Motion::Page.time(cx.reduce_motion());
        let cards: Vec<_> = self
            .running_folds
            .merge(listed, keep)
            .into_iter()
            .map(|item| {
                let shown = &item.shown;
                let body = if item.key == "nothing" {
                    Self::nothing(cx)
                } else {
                    let at = actions
                        .iter()
                        .find(|(id, _)| *id == shown.profile && !item.leaving)
                        .map(|(_, at)| *at);
                    let way = at.map(|at| match at {
                        Running::Lock(index) => {
                            let target = Target::Profile(shown.profile.clone());
                            self.way_out(index, target, &locks[index].way, cx)
                        }
                        Running::Open(index) => {
                            BaseButton::new(("relock", index), tr!("common.relock"))
                                .secondary()
                                .icon(IconName::Lock)
                                .on_click(self.on(Action::Relock(shown.profile.clone()), cx))
                                .into_any_element()
                        }
                    });
                    self.running_card(shown, at, way, cx)
                };
                Self::fold(item, body)
            })
            .collect();
        let section = div().flex().flex_col().gap_1();
        let section = section.children((count > 0).then(|| {
            div()
                .pb_2()
                .child(ComplexSection::new(tr!("home.running", n = count)).live())
        }));
        section.children(cards).into_any_element()
    }

    /// A card or row that opens as it comes and closes as it leaves.
    fn fold(item: Item, body: AnyElement) -> BaseFold {
        let key = item.key;
        let marked = item.leaving.then(|| key.clone());
        let body = div().pb_2().child(body);
        let body = match marked {
            Some(key) => body.debug_selector(move || format!("leaving-{key}")),
            None => body,
        };
        BaseFold::new(ElementId::Name(key.into()), body)
            .coming(item.coming)
            .leaving(item.leaving)
    }

    fn nothing(cx: &App) -> AnyElement {
        ComplexCard::new("nothing-locked")
            .child(
                div()
                    .debug_selector(|| "nothing-locked".into())
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(face(Face::Happy, 56.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr!("home.nothing_locked")),
                            )
                            .child(note(tr!("home.apps_free"), cx)),
                    ),
            )
            .into_any_element()
    }

    fn shown(&self, profile: &str, name: &str) -> Shown {
        let found = self.model.profiles.iter().find(|p| p.id == profile);
        Shown {
            profile: profile.to_owned(),
            name: name.to_owned().into(),
            icon: found.map(|p| p.icon.clone()).unwrap_or_default().into(),
            apps: found.map_or_else(Vec::new, |p| self.faces(p.groups.keys())),
            ..Shown::default()
        }
    }

    fn shown_lock(&self, lock: &Lock) -> Shown {
        let left = lock
            .left
            .strip_suffix(tr!("view.left", time = "").as_str())
            .unwrap_or(&lock.left);
        Shown {
            about: tr!("home.free_at", time = lock.until).into(),
            state: Some((lock_word(lock), false)),
            left: Some((left.to_owned().into(), lock.part)),
            // The locked ones only: a used-up time does not hold all of the profile's.
            apps: lock.apps.clone(),
            ..self.shown(&lock.profile, &lock.name)
        }
    }

    fn shown_open(&self, open: &Unlocked) -> Shown {
        let Opening::Until { hour, left, part } = &open.state else {
            return self.shown(&open.profile, &open.name);
        };
        Shown {
            about: tr!("home.open_until", time = hour).into(),
            state: Some((tr!("home.open"), true)),
            left: Some((clock(*left).into(), *part)),
            ..self.shown(&open.profile, &open.name)
        }
    }

    /// The ring of the one running profile, or its card among several.
    fn running_card(
        &self,
        shown: &Shown,
        at: Option<Running>,
        way: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let profile = self.model.profiles.iter().find(|p| p.id == shown.profile);
        let opened = at
            .zip(profile)
            .map(|(at, profile)| (at, Self::open_profile(profile.clone(), cx)));
        let (word, unlocked) = shown.state.unwrap_or((tr!("home.locked"), false));
        let id = |at| match at {
            Running::Lock(index) => ("open-lock", index),
            Running::Open(index) => ("open", index),
        };
        if shown.ring {
            let mut panel = ComplexRingPanel::new(shown.name.clone(), shown.about.clone())
                .state(word)
                .apps(shown.apps.clone());
            if unlocked {
                panel = panel.unlocked();
            }
            if let Some((time, part)) = &shown.left {
                panel = panel.left(*part, time.clone());
            }
            if let Some(way) = way {
                panel = panel.way(way);
            }
            return match opened {
                Some((at, opened)) => panel.on_open(id(at), opened).into_any_element(),
                None => panel.into_any_element(),
            };
        }
        let mut card = ComplexRunningCard::new(
            shown.name.clone(),
            shown.icon.clone(),
            shown.about.clone(),
            word,
        )
        .apps(shown.apps.clone());
        if unlocked {
            card = card.unlocked();
        }
        if let Some((time, part)) = &shown.left {
            let label: SharedString = if unlocked {
                tr!("home.open_for").into()
            } else {
                tr!("home.lock_ends_in").into()
            };
            card = card.left(label, time.clone(), *part);
        }
        if let Some(way) = way {
            card = card.way(way);
        }
        match opened {
            Some((at, opened)) => card.on_open(id(at), opened).into_any_element(),
            None => card.into_any_element(),
        }
    }

    /// Every profile that is not running, with what comes next and a way to lock it.
    fn idle_section(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let rows: Vec<(String, Shown)> = self
            .model
            .profiles
            .iter()
            .filter(|p| !self.runs(&p.id))
            .map(|profile| {
                let about = match self.opened_as(&profile.id) {
                    Some((_, Opening::Off)) => tr!("home.off_until_relock").to_owned(),
                    Some((_, Opening::Unlockable)) => tr!("home.choose_next_lock").to_owned(),
                    _ => match self.model.next.iter().find(|n| n.profile == profile.id) {
                        Some(next) => tr!("home.next", at = next.at),
                        None if profile.is_daily() => tr!("home.counting").to_owned(),
                        None => tr!("home.starts_on_lock").to_owned(),
                    },
                };
                let shown = Shown {
                    profile: profile.id.clone(),
                    name: profile.name.clone().into(),
                    icon: profile.icon.clone().into(),
                    about: about.into(),
                    ..Shown::default()
                };
                (format!("row-{}", profile.id), shown)
            })
            .collect();
        let count = rows.len();
        let keep = Motion::Page.time(cx.reduce_motion());
        let rows: Vec<_> = self
            .idle_folds
            .merge(rows, keep)
            .into_iter()
            .map(|item| {
                let shown = &item.shown;
                let mut row = ComplexIdleRow::new(
                    shown.name.clone(),
                    shown.icon.clone(),
                    shown.about.clone(),
                );
                let found = self
                    .model
                    .profiles
                    .iter()
                    .enumerate()
                    .find(|(_, p)| p.id == shown.profile)
                    .filter(|_| !item.leaving)
                    .map(|(index, p)| (index, p.clone()));
                if let Some((index, profile)) = found {
                    row = row
                        .control(self.idle_button(index, &profile.id, cx))
                        .on_open(("open-quick", index), Self::open_profile(profile, cx));
                }
                Self::fold(item, row.into_any_element())
            })
            .collect();
        (!rows.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .children((count > 0).then(|| {
                    ComplexSection::new(tr!("home.not_running", n = count)).into_any_element()
                }))
                .children(rows)
                .into_any_element()
        })
    }

    /// Lock, or what undoes the way it was left open.
    fn idle_button(&self, index: usize, profile: &str, cx: &mut Context<Self>) -> BaseButton {
        let id = profile.to_owned();
        let ask = cx.listener(move |this: &mut Self, _: &ClickEvent, _, cx| {
            this.ask_lock(id.clone(), cx);
        });
        match self.opened_as(profile) {
            Some((open, Opening::Off | Opening::Unlockable)) => {
                BaseButton::new(("relock", open), tr!("common.relock"))
                    .secondary()
                    .icon(IconName::Lock)
                    .on_click(self.on(Action::Relock(profile.to_owned()), cx))
            }
            _ => BaseButton::new(("lock-now", index), tr!("common.lock"))
                .go()
                .icon(IconName::Lock)
                .on_click(ask),
        }
    }

    /// How a profile was left open, and its place among those.
    fn opened_as(&self, profile: &str) -> Option<(usize, &Opening)> {
        self.model
            .open
            .iter()
            .enumerate()
            .find(|(_, o)| o.profile == profile)
            .map(|(index, o)| (index, &o.state))
    }

    /// Locked, or open for some minutes.
    pub(super) fn runs(&self, profile: &str) -> bool {
        self.model
            .locks
            .iter()
            .any(|l| l.profile == profile && !l.paused)
            || matches!(self.opened_as(profile), Some((_, Opening::Until { .. })))
    }

    fn new_profile_from_home(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show(Section::Profiles, cx);
        self.new_profile(window, cx);
    }

    /// From a card of Home to the profile it is about.
    fn open_profile(
        profile: Profile,
        cx: &mut Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static + use<B> {
        let view = cx.weak_entity();
        move |_, window, cx| {
            view.update(cx, |this, cx| {
                this.show(Section::Profiles, cx);
                this.edit_profile(profile.clone(), false, profiles::REVIEW, window, cx);
            })
            .ok();
        }
    }

    /// Daily times, each with the apps it is for.
    fn today(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let lines: Vec<AnyElement> = self
            .model
            .daily
            .iter()
            .enumerate()
            .filter_map(|(index, daily)| {
                let (line, group) = self.time_line(daily)?;
                let line = line.on_open(
                    ("open-today", index),
                    cx.listener(move |this, _, window, cx| {
                        this.show(Section::Groups, cx);
                        let group = group.clone();
                        this.edit_group(group, false, false, groups::REVIEW, window, cx);
                    }),
                );
                Some(line.into_any_element())
            })
            .collect();
        (!lines.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(ComplexSection::new(tr!("home.todays_time")))
                .children(lines)
                .into_any_element()
        })
    }

    /// A daily time as a line, and the group it is of.
    pub(super) fn time_line(
        &self,
        daily: &Daily,
    ) -> Option<(ComplexTimeLine, afe_lock_core::Group)> {
        let group = self.model.groups.iter().find(|g| g.id == daily.group)?;
        let here = self.platform();
        // An app's own time goes by its name and icon.
        let app = daily.app.as_ref().and_then(|id| {
            let mut apps = self.model.apps.iter();
            apps.find(|a| a.platform == here && &a.id == id)
        });
        let (name, apps): (SharedString, Vec<AppFace>) = match app {
            Some(app) => (
                app.name.clone().into(),
                vec![AppFace {
                    name: app.label().into(),
                    icon: app.icon.clone(),
                    away: app.away,
                    coming: app.coming,
                }],
            ),
            None => (group.name.clone().into(), self.faces([&group.id])),
        };
        let holds = |p: &&Profile| p.is_daily() && p.groups.contains_key(&group.id);
        let about = match self.model.profiles.iter().find(holds) {
            Some(profile) => tr!("home.of_today_in", n = daily.limit, name = profile.name),
            None => tr!("home.of_today", n = daily.limit),
        };
        let line = ComplexTimeLine::new(name, daily.left, daily.limit, about).apps(apps);
        Some((line, group.clone()))
    }

    /// The buttons or the wait of one lock.
    pub(super) fn way_out(
        &self,
        index: usize,
        target: Target,
        way: &Way,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let row = div().flex().flex_wrap().items_center().gap_2();
        // Under a phone's ring, in the middle like it.
        let row = if self.model.phone {
            row.justify_center()
        } else {
            row
        };
        let ask = |emergency| Action::Ask {
            target: target.clone(),
            emergency,
        };
        // Beside a wait: stepping back keeps the lock.
        let stay = |cx: &mut Context<Self>| {
            let target = target.clone();
            BaseButton::new(("stay", index), tr!("home.stay_locked"))
                .quiet()
                .icon(IconName::Lock)
                .on_click(self.on(Action::Withdraw { target }, cx))
        };
        match way {
            Way::None => row
                .child(note(tr!("home.no_way_out"), cx))
                .into_any_element(),
            Way::Free => {
                let Target::Session(id) = target.clone() else {
                    return row.into_any_element();
                };
                row.child(
                    BaseButton::new(("stop", index), tr!("home.stop"))
                        .secondary()
                        .on_click(self.on(Action::Stop(id), cx)),
                )
                .into_any_element()
            }
            Way::Ask {
                wait,
                scan,
                tap,
                emergency,
            } => {
                let mut read = |shown: &bool, id: &'static str, label: &'static str, method| {
                    let target = Some(target.clone());
                    shown.then(|| {
                        BaseButton::new((id, index), label)
                            .edit()
                            .icon(IconName::LockOpen)
                            .on_click(self.on(Action::ReadKey { method, target }, cx))
                    })
                };
                let scanned = read(scan, "scan", tr!("home.scan_barcode"), Method::Barcode);
                let tapped = read(tap, "tap", tr!("home.tap_tag"), Method::Nfc);
                let unlock = wait.then(|| {
                    let label = match target {
                        Target::Profile(_) => tr!("home.unlock_ask"),
                        Target::Session(_) => tr!("home.stop_ask"),
                    };
                    BaseButton::new(("unlock", index), label)
                        .edit()
                        .icon(IconName::LockOpen)
                        .on_click(self.on(ask(false), cx))
                });
                let urgent = emergency.as_ref().map(|used| {
                    let button = BaseButton::new(("urgent", index), tr!("home.emergency"))
                        .danger()
                        .disabled(used.is_some());
                    let button = button.on_click(self.on(ask(true), cx));
                    let when = used
                        .as_ref()
                        .map(|when| note(tr!("home.used_back_on", when = when), cx));
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(button)
                        .children(when)
                });
                row.flex_wrap()
                    .children(unlock)
                    .children(scanned)
                    .children(tapped)
                    .children(urgent)
                    .into_any_element()
            }
            Way::Waiting {
                left,
                part,
                emergency,
            } => {
                // The wait fills the button it will become: no second ring.
                let wait = BaseButton::new(
                    ("waiting", index),
                    tr!("home.confirm_in", time = clock(*left)),
                )
                .secondary()
                .countdown(*part, *left);
                let about = emergency.then(|| note(tr!("home.emergency_wait"), cx));
                self.centred_column()
                    .child(row.child(wait).child(stay(cx)))
                    .children(about)
                    .into_any_element()
            }
            Way::Ready { left } => {
                let within = left.map_or_else(
                    || tr!("home.confirm_before_end").to_owned(),
                    |left| tr!("home.confirm_within", time = clock(left)),
                );
                // A session just stops.
                let label = match target {
                    Target::Profile(_) => tr!("home.confirm"),
                    Target::Session(_) => tr!("home.stop_now"),
                };
                let confirm = BaseButton::new(("confirm", index), label)
                    .primary()
                    .on_click(self.on(
                        Action::Confirm {
                            target: target.clone(),
                        },
                        cx,
                    ));
                self.centred_column()
                    .child(row.child(confirm).child(stay(cx)))
                    .child(note(within, cx))
                    .into_any_element()
            }
            Way::Unlockable => {
                let Target::Profile(profile) = target.clone() else {
                    return row.into_any_element();
                };
                let mut open = |id: &'static str, label: String, choice: Choice| {
                    let button = BaseButton::new((id, index), label);
                    let button = match choice {
                        Choice::Minutes(15) => button.primary(),
                        _ => button.secondary(),
                    };
                    let profile = profile.clone();
                    button.on_click(self.on(Action::Open { profile, choice }, cx))
                };
                let choices: Vec<_> = ["open-5", "open-15", "open-30"]
                    .into_iter()
                    .zip(OPEN_MINUTES)
                    .map(|(id, m)| open(id, format!("{m} min"), Choice::Minutes(m)))
                    .collect();
                let off = open(
                    "open-off",
                    tr!("home.unlock_for_good").to_owned(),
                    Choice::Off,
                );
                let relock = BaseButton::new(("relock-lock", index), tr!("common.relock"))
                    .quiet()
                    .icon(IconName::Lock)
                    .on_click(self.on(Action::Relock(profile.clone()), cx));
                let about = tr!("home.unlockable_about");
                let about = div()
                    .debug_selector(|| "unlockable-note".into())
                    .child(note(about, cx));
                self.centred_column()
                    .child(row.children(choices))
                    .child(self.centred_row().child(off).child(relock))
                    .child(about)
                    .into_any_element()
            }
        }
    }

    fn centred_row(&self) -> gpui_kit::Div {
        let row = div().flex().flex_wrap().items_center().gap_2();
        if self.model.phone {
            row.justify_center()
        } else {
            row
        }
    }

    /// Buttons over their note, in the middle under a phone's ring.
    fn centred_column(&self) -> gpui_kit::Div {
        let column = div().flex().flex_col().gap_2();
        if self.model.phone {
            column.items_center()
        } else {
            column
        }
    }

    /// Asks how long to lock this profile for.
    pub(super) fn ask_lock(&mut self, profile: Id, cx: &mut Context<Self>) {
        let Some(found) = self.model.profiles.iter().find(|p| p.id == profile) else {
            return;
        };
        let name = found.name.clone();
        // A week at most.
        let other = Self::duration("lock", 7 * 24, DURATIONS[USUAL].1, cx);
        self.lock = Some(LockAsk {
            name,
            profile,
            duration: USUAL,
            other,
            folded: false,
        });
        self.error = None;
        cx.notify();
    }

    pub(super) fn lock_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ask = self.lock.as_ref()?;
        let own = ask.duration == DURATIONS.len();
        let last = if own {
            tr!("home.other_time", time = time_words(ask.other.minutes(cx)))
        } else {
            tr!("common.other").to_owned()
        };
        let labels = DURATIONS
            .iter()
            .map(|d| SharedString::from(d.0))
            .chain([last.into()]);
        let durations = BaseSegmented::new("lock-for", labels)
            .chosen(ask.duration)
            .on_pick(cx.listener(|this, picked: &usize, _, cx| {
                if let Some(ask) = &mut this.lock {
                    // "Other" pressed again folds its wheels away, or unfolds them.
                    let again = *picked == ask.duration && *picked == DURATIONS.len();
                    ask.folded = again && !ask.folded;
                    ask.duration = *picked;
                }
                this.error = None;
                cx.notify();
            }));
        let other = (own && !ask.folded).then(|| ask.other.element());
        let mut dialog = BaseDialog::new(
            "lock",
            tr!("home.lock_ask", name = ask.name),
            tr!("home.lock_text"),
            tr!("common.lock"),
        )
        .on_cancel(cx.listener(|this, _, _, cx| {
            this.lock = None;
            this.error = None;
            cx.notify();
        }))
        .on_confirm(cx.listener(|this, _, window, cx| this.lock_now(window, cx)));
        dialog.extend([durations.into_any_element()]);
        dialog.extend(other.map(IntoElement::into_any_element));
        if let Some(error) = &self.error {
            dialog = dialog.error(error.clone());
        }
        Some(Self::overlay("lock-ask", dialog, cx))
    }

    /// Locks for the chosen time, asking once more when it is longer than a day.
    fn lock_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = &self.lock else {
            return;
        };
        let minutes = match DURATIONS.get(ask.duration) {
            Some(&(_, minutes)) => minutes,
            None => ask.other.minutes(cx),
        };
        if minutes == 0 {
            self.error = Some(tr!("home.choose_how_long").into());
            cx.notify();
            return;
        }
        let action = Action::LockNow {
            profile: ask.profile.clone(),
            minutes,
        };
        if minutes <= 24 * 60 {
            if self.run(action, window, cx) {
                self.lock = None;
            }
            return;
        }
        self.question = Some(Question {
            title: tr!(
                "home.lock_for_ask",
                name = ask.name,
                time = time_words(minutes)
            )
            .into(),
            text: tr!("home.lock_long_text").into(),
            action: tr!("common.lock").into(),
            danger: true,
            then: Then::Run(Box::new(action)),
        });
        self.lock = None;
        cx.notify();
    }
}
