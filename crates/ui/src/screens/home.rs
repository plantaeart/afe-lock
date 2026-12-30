//! What is locked now, today's time and a lock in one press (S-UI-003).

use afe_lock_core::{Choice, Id, Method, OPEN_MINUTES, Profile, Target, parse_minutes};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, App, ClickEvent, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Styled as _, Window, div,
};

use super::model::said;
use super::{
    Action, Backend, Lock, Opening, Page, Permission, Question, Screens, Section, Then, Unlocked,
    Way, groups, profiles,
};
use crate::base::{
    BaseButton, BaseDialog, BaseInput, BaseProgressRing, BaseSegmented, focus_all, note,
};
use crate::complex::{
    ComplexCard, ComplexEmptyState, ComplexLockHero, ComplexQuickCard, ComplexRingPanel,
    ComplexSection, ComplexStatCard,
};
use crate::design::{Hue, glyph, time_words};

const DURATIONS: [(&str, u32); 3] = [("30m", 30), ("1h", 60), ("2h", 120)];
/// One hour, until another is picked.
const USUAL: usize = 1;

/// The question of how long to lock a profile for.
pub(super) struct LockAsk {
    profile: Id,
    name: String,
    /// `DURATIONS.len()` is "Other", typed.
    duration: usize,
}

fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl<B: Backend> Screens<B> {
    pub(super) fn home(&mut self, cx: &mut Context<Self>) -> Page {
        let calm = self.model.locks.iter().all(|l| l.paused) && self.model.running.is_none();
        // A phone's Profiles page has the button.
        let new = (!self.model.phone).then(|| {
            BaseButton::new("new-profile", "New profile")
                .primary()
                .icon(IconName::Plus)
                .on_click(cx.listener(|this, _, window, cx| this.new_profile_from_home(window, cx)))
        });
        // A phone's ring of an unlocked profile says it already.
        let header = if calm && !(self.model.phone && !self.model.open.is_empty()) {
            Self::header("Home", "Nothing is locked.")
        } else {
            // A phone's ring says it: the room goes to what follows.
            let about = if self.model.phone {
                ""
            } else {
                "What is locked now."
            };
            Self::header("Home", about)
        };
        let header = match new {
            Some(new) => header.action(new),
            None => header,
        };
        let mut page = div().flex().flex_col().gap_6();

        if self.model.phone && self.model.missing.contains(&Permission::Accessibility) {
            page = page.child(self.blocking_off(cx));
        }

        if let Some(running) = &self.model.running {
            let open = BaseButton::new("to-focus", "Open focus")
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
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(format!("Focus: {}", running.session.name)),
                                )
                                .child(note(format!("{} · {}", running.status, running.time), cx)),
                        )
                        .child(open),
                ),
            );
        }

        if self.model.profiles.is_empty() {
            let start = BaseButton::new("first-profile", "Set up my first profile")
                .primary()
                .on_click(
                    cx.listener(|this, _, window, cx| this.new_profile_from_home(window, cx)),
                );
            let empty = ComplexEmptyState::new(
                "Nothing to lock yet",
                "A profile says which apps to lock, when, and how to get out.",
            )
            .action(start);
            return Page::new(header, page.child(empty));
        }

        let locks = self.model.locks.clone();
        for (index, lock) in locks.iter().filter(|l| !l.paused).enumerate() {
            let panel = if self.model.phone {
                self.ring(index, lock, cx).into_any_element()
            } else {
                self.hero(index, lock, cx).into_any_element()
            };
            page = page.child(div().id(("lock", index)).child(panel));
        }
        for (index, open) in self.model.open.clone().iter().enumerate() {
            page = page.child(self.unlocked(index, open, cx));
        }
        let body = page.children(self.today(cx)).child(self.lock_now_cards(cx));
        Page::new(header, body)
    }

    /// Said first while a phone cannot see which app is open.
    fn blocking_off(&self, cx: &mut Context<Self>) -> ComplexCard {
        let fix = BaseButton::new("fix-blocking", "Turn it on")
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
                    .child("Blocking is off"),
            )
            .child(note("afe-lock cannot see which app is open.", cx))
            .child(div().flex().child(fix));
        ComplexCard::new("blocking").child(said)
    }

    /// An unlocked profile, in the panel a lock has: how it was left, and locking it again.
    fn unlocked(&self, index: usize, open: &Unlocked, cx: &mut Context<Self>) -> AnyElement {
        let (word, about) = match &open.state {
            Opening::Until { hour, .. } => ("open", format!("Open until {hour}")),
            Opening::NextLock => ("open", "Open until the next lock".to_owned()),
            Opening::Off => ("off", "Off until you relock it".to_owned()),
            Opening::Unlockable => ("unlockable", "You choose at the next lock".to_owned()),
        };
        let profile = self.model.profiles.iter().find(|p| p.id == open.profile);
        let apps = profile.map_or_else(Vec::new, |p| self.faces(p.groups.keys()));
        // An emergency unlock leaves no lock to bring back: a new one is asked for.
        let again = if matches!(open.state, Opening::NextLock) {
            let id = open.profile.clone();
            BaseButton::new(("relock", index), "Lock now").on_click(
                cx.listener(move |this, _, window, cx| this.ask_lock(id.clone(), window, cx)),
            )
        } else {
            BaseButton::new(("relock", index), "Relock")
                .on_click(self.on(Action::Relock(open.profile.clone()), cx))
        };
        let again = again.secondary().icon(IconName::Lock);
        let opened = profile.map(|profile| Self::open_profile(profile.clone(), cx));
        if self.model.phone {
            let mut panel = ComplexRingPanel::new(format!("{} is {word}", open.name), about)
                .unlocked()
                .apps(apps)
                .way(again);
            if let Opening::Until { left, part, .. } = open.state {
                panel = panel.left(part, clock(left));
            }
            match opened {
                Some(opened) => panel.on_open(("open", index), opened).into_any_element(),
                None => panel.into_any_element(),
            }
        } else {
            let hero = ComplexLockHero::new(open.name.clone(), about)
                .unlocked()
                .apps(apps)
                .way(again);
            match opened {
                Some(opened) => hero.on_open(("open", index), opened).into_any_element(),
                None => hero.into_any_element(),
            }
        }
    }

    /// A phone's panel of a lock.
    fn ring(&self, index: usize, lock: &Lock, cx: &mut Context<Self>) -> ComplexRingPanel {
        let way = self.way_out(index, Target::Profile(lock.profile.clone()), &lock.way, cx);
        let left = lock.left.strip_suffix(" left").unwrap_or(&lock.left);
        let panel = ComplexRingPanel::new(lock.name.clone(), format!("Free at {}", lock.until))
            .left(lock.part, left.to_owned())
            .apps(lock.apps.clone())
            .way(way);
        match self.model.profiles.iter().find(|p| p.id == lock.profile) {
            Some(profile) => panel.on_open(
                ("open-lock", index),
                Self::open_profile(profile.clone(), cx),
            ),
            None => panel,
        }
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

    fn hero(&self, index: usize, lock: &Lock, cx: &mut Context<Self>) -> ComplexLockHero {
        let profile = self.model.profiles.iter().find(|p| p.id == lock.profile);
        let (desktop, phone) = profile.map_or((false, false), |p| self.devices(p.groups.keys()));
        let way = self.way_out(index, Target::Profile(lock.profile.clone()), &lock.way, cx);
        let hero = ComplexLockHero::new(
            lock.name.clone(),
            format!("Free at {} · {}", lock.until, lock.left),
        )
        .part(lock.part)
        .devices(desktop, phone)
        .apps(lock.apps.clone())
        .way(way);
        match profile {
            Some(profile) => hero.on_open(
                ("open-lock", index),
                Self::open_profile(profile.clone(), cx),
            ),
            None => hero,
        }
    }

    /// Daily times as rings, and the next lock.
    fn today(&self, cx: &mut Context<Self>) -> Option<ComplexSection> {
        let mut cards: Vec<AnyElement> = Vec::new();
        for (index, daily) in self.model.daily.iter().enumerate() {
            let Some(group) = self.model.groups.iter().find(|g| g.id == daily.group) else {
                continue;
            };
            // An app's own time goes by its name and icon.
            let app = daily
                .app
                .as_ref()
                // A time shown here is for an app of this kind of device.
                .and_then(|id| {
                    let here = self.platform();
                    let mut apps = self.model.apps.iter();
                    apps.find(|a| a.platform == here && &a.id == id)
                });
            let name = app.map_or(&group.name, |app| &app.name);
            let card = ComplexStatCard::new(
                name.clone(),
                format!("{} of {} min left", daily.left, daily.limit),
                glyph(&group.icon).1,
                daily.left as f32 / daily.limit.max(1) as f32,
            )
            .label(format!("{}m", daily.left));
            let card = match app {
                Some(app) => card.app(app.icon.clone()),
                None => card.tag(group.icon.clone()),
            };
            let opened = group.clone();
            let card = card.on_open(
                ("open-today", index),
                cx.listener(move |this, _, window, cx| {
                    this.show(Section::Groups, cx);
                    let group = opened.clone();
                    this.edit_group(group, false, false, groups::REVIEW, window, cx);
                }),
            );
            cards.push(card.into_any_element());
        }
        if let Some(next) = self.model.next.first()
            && let Some(profile) = self.model.profiles.iter().find(|p| p.id == next.profile)
        {
            cards.push(
                ComplexStatCard::new(
                    profile.name.clone(),
                    format!("Next lock: {}", next.at),
                    Hue::Green,
                    1.,
                )
                .mark(profile.icon.clone())
                .on_open("open-next", Self::open_profile(profile.clone(), cx))
                .into_any_element(),
            );
        }
        (!cards.is_empty())
            .then(|| ComplexSection::new("Today").child(self.grid("today", 3, cards)))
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
        match way {
            Way::None => row
                .child(note("No way out: it ends by itself.", cx))
                .into_any_element(),
            Way::Free => {
                let Target::Session(id) = target.clone() else {
                    return row.into_any_element();
                };
                row.child(
                    BaseButton::new(("stop", index), "Stop")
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
                let scanned = read(scan, "scan", "Scan the barcode", Method::Barcode);
                let tapped = read(tap, "tap", "Tap the NFC tag", Method::Nfc);
                let unlock = wait.then(|| {
                    let label = match target {
                        Target::Profile(_) => "Unlock...",
                        Target::Session(_) => "Stop...",
                    };
                    BaseButton::new(("unlock", index), label)
                        .edit()
                        .icon(IconName::LockOpen)
                        .on_click(self.on(ask(false), cx))
                });
                let urgent = emergency.as_ref().map(|used| {
                    let button = BaseButton::new(("urgent", index), "Emergency")
                        .danger()
                        .disabled(used.is_some());
                    let button = button.on_click(self.on(ask(true), cx));
                    let when = used
                        .as_ref()
                        .map(|when| note(format!("Used: back on {when}"), cx));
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
                let about = if *emergency {
                    "Emergency unlock: confirm when the hour is over."
                } else {
                    "Then confirm to unlock."
                };
                row.gap_4()
                    .child(
                        BaseProgressRing::new(("waiting", index), *part, clock(*left))
                            .running(true),
                    )
                    .child(note(about, cx))
                    .into_any_element()
            }
            Way::Ready { left } => {
                let within = left.map_or_else(
                    || "Confirm before the lock ends".to_owned(),
                    |left| format!("Confirm within {}", clock(left)),
                );
                // A session just stops.
                let label = match target {
                    Target::Profile(_) => "Confirm",
                    Target::Session(_) => "Stop now",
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
                    .child(row.child(confirm))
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
                let off = open("open-off", "Unlock for good".to_owned(), Choice::Off);
                let relock = BaseButton::new(("relock-lock", index), "Relock")
                    .quiet()
                    .icon(IconName::Lock)
                    .on_click(self.on(Action::Relock(profile.clone()), cx));
                let about = "Unlockable: still locked. Pick how long to open it.";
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

    fn quick_card(
        &self,
        index: usize,
        profile: &Profile,
        cx: &mut Context<Self>,
    ) -> ComplexQuickCard {
        let id = profile.id.clone();
        let go = BaseButton::new(("lock-now", index), "Lock")
            .go()
            .icon(IconName::Lock)
            .wide()
            .on_click(cx.listener(move |this, _, window, cx| {
                this.ask_lock(id.clone(), window, cx);
            }));
        ComplexQuickCard::new(profile.name.clone(), profile.icon.clone())
            .apps(self.faces(profile.groups.keys()))
            .control(go)
            .on_open(
                ("open-quick", index),
                Self::open_profile(profile.clone(), cx),
            )
    }

    fn lock_now_cards(&self, cx: &mut Context<Self>) -> ComplexSection {
        let cards: Vec<_> = self
            .model
            .profiles
            .iter()
            .enumerate()
            .map(|(index, profile)| self.quick_card(index, profile, cx))
            .collect();
        let section = ComplexSection::new("Lock now").child(self.grid("quick", 3, cards));
        match self.error_line(cx) {
            Some(error) if self.lock.is_none() => section.child(error),
            _ => section,
        }
    }

    /// Asks how long to lock this profile for.
    pub(super) fn ask_lock(&mut self, profile: Id, window: &mut Window, cx: &mut Context<Self>) {
        let Some(found) = self.model.profiles.iter().find(|p| p.id == profile) else {
            return;
        };
        self.lock = Some(LockAsk {
            name: found.name.clone(),
            profile,
            duration: USUAL,
        });
        Self::set(&self.fields.time, "", window, cx);
        self.error = None;
        cx.notify();
    }

    pub(super) fn lock_dialog(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let ask = self.lock.as_ref()?;
        let labels = DURATIONS.iter().map(|d| d.0).chain(["Other"]);
        let durations = BaseSegmented::new("lock-for", labels)
            .chosen(ask.duration)
            .on_pick(cx.listener(|this, picked: &usize, window, cx| {
                if let Some(ask) = &mut this.lock {
                    ask.duration = *picked;
                }
                if *picked == DURATIONS.len() {
                    focus_all(&this.fields.time, window, cx);
                }
                this.error = None;
                cx.notify();
            }));
        let typed = (ask.duration == DURATIONS.len())
            .then(|| BaseInput::new(&self.fields.time, "Time to lock for"));
        let mut dialog = BaseDialog::new(
            "lock",
            format!("Lock {}?", ask.name),
            "You can only leave by its unlock methods.",
            "Lock",
        )
        .on_cancel(cx.listener(|this, _, _, cx| {
            this.lock = None;
            this.error = None;
            cx.notify();
        }))
        .on_confirm(cx.listener(|this, _, window, cx| this.lock_now(window, cx)));
        dialog.extend([durations.into_any_element()]);
        dialog.extend(typed.map(IntoElement::into_any_element));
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
            Some(&(_, minutes)) => Ok(minutes),
            None => parse_minutes(&Self::typed(&self.fields.time, cx)),
        };
        let minutes = match minutes {
            Ok(minutes) => minutes,
            Err(refusal) => {
                self.error = Some(said(refusal).into());
                cx.notify();
                return;
            }
        };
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
            title: format!("Lock {} for {}?", ask.name, time_words(minutes)).into(),
            text: "Longer than a day. You can only leave by its unlock methods.".into(),
            action: "Lock".into(),
            danger: true,
            then: Then::Run(Box::new(action)),
        });
        self.lock = None;
        cx.notify();
    }
}
