//! What is locked now, today's time and a lock in one press (S-UI-003).

use std::collections::BTreeMap;

use afe_lock_core::{Id, Profile, Target, Until};
use gpui_kit::assets::IconName;
use gpui_kit::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, div, px,
};

use super::{Action, Backend, Lock, Question, Screens, Section, Way};
use crate::base::{
    BaseButton, BaseInput, BaseProgressRing, BaseSegmented, BaseTile, hex, icon, note, tokens,
};
use crate::complex::{
    ComplexCard, ComplexEmptyState, ComplexLockHero, ComplexQuickCard, ComplexSection,
    ComplexStatCard,
};
use crate::design::{Hue, glyph};
use crate::face::Face;

const DURATIONS: [(&str, u32); 3] = [("30m", 30), ("1h", 60), ("2h", 120)];
/// One hour, until another is picked.
const USUAL: usize = 1;

/// What is chosen in the "Lock now" cards.
#[derive(Default)]
pub(super) struct LockForm {
    /// Per profile; `DURATIONS.len()` is "other", of which there is one at a time.
    duration: BTreeMap<Id, usize>,
}

fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl<B: Backend> Screens<B> {
    pub(super) fn home(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let mut page = div().flex().flex_col().gap_6();
        let calm = self.model.locks.is_empty() && self.model.running.is_none();
        if calm {
            page = page.child(Self::mascot_header(
                "Home",
                "Nothing is locked.",
                Face::Happy,
            ));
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
                .on_click(cx.listener(|this, _, window, cx| {
                    this.show(Section::Profiles, cx);
                    this.new_profile(window, cx);
                }));
            return page
                .child(
                    ComplexEmptyState::new(
                        "Nothing to lock yet",
                        "A profile says which apps to lock, when, and how to get out.",
                    )
                    .action(start),
                )
                .into_any_element();
        }

        let locks = self.model.locks.clone();
        for (index, lock) in locks.iter().enumerate() {
            let hero = self.hero(index, lock, cx);
            page = page.child(div().id(("lock", index)).child(hero));
        }
        page.children(self.today(cx))
            .child(self.lock_now_cards(cx))
            .into_any_element()
    }

    fn hero(&self, index: usize, lock: &Lock, cx: &mut Context<Self>) -> ComplexLockHero {
        let profile = self.model.profiles.iter().find(|p| p.id == lock.profile);
        let (desktop, phone) = profile.map_or((false, false), |p| self.devices(p.groups.keys()));
        let way = self.way_out(index, Target::Profile(lock.profile.clone()), &lock.way, cx);
        ComplexLockHero::new(
            lock.name.clone(),
            format!("Free at {} · {}", lock.until, lock.left),
        )
        .part(lock.part)
        .devices(desktop, phone)
        .apps(lock.apps.clone())
        .way(way)
    }

    /// Daily times as rings, and the next lock.
    fn today(&self, cx: &mut Context<Self>) -> Option<ComplexSection> {
        let mut cards: Vec<AnyElement> = Vec::new();
        for daily in &self.model.daily {
            let Some(group) = self.model.groups.iter().find(|g| g.id == daily.group) else {
                continue;
            };
            // An app's own time goes by its name and icon.
            let app = daily
                .app
                .as_ref()
                .and_then(|id| self.model.apps.iter().find(|a| &a.id == id));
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
                .into_any_element(),
            );
        }
        let _ = cx;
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
            Way::Ask { wait, emergency } => {
                let unlock = wait.then(|| {
                    let label = match target {
                        Target::Profile(_) => "Unlock...",
                        Target::Session(_) => "Stop...",
                    };
                    BaseButton::new(("unlock", index), label)
                        .icon(IconName::LockOpen)
                        .on_click(self.on(ask(false), cx))
                });
                let urgent = emergency.as_ref().map(|used| {
                    let button = BaseButton::new(("urgent", index), "Emergency")
                        .quiet()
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
                row.children(unlock).children(urgent).into_any_element()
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
            Way::Ready { left, minutes } => {
                let confirm = |until| Action::Confirm {
                    target: target.clone(),
                    until,
                };
                // A session just stops: there is no next lock to wait for.
                if matches!(target, Target::Session(_)) {
                    let stop = BaseButton::new(("some", index), "Stop now")
                        .primary()
                        .on_click(self.on(confirm(Until::NextPeriod), cx));
                    return div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(row.child(stop))
                        .child(note(format!("Confirm within {}", clock(*left)), cx))
                        .into_any_element();
                }
                let next = BaseButton::new(("next", index), "Unlock until the next lock")
                    .secondary()
                    .on_click(self.on(confirm(Until::NextPeriod), cx));
                let some = BaseButton::new(("some", index), format!("Unlock for {minutes} min"))
                    .primary()
                    .on_click(self.on(confirm(Until::Minutes), cx));
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(row.child(some).child(next))
                    .child(note(format!("Confirm within {}", clock(*left)), cx))
                    .into_any_element()
            }
        }
    }

    fn quick_card(
        &self,
        index: usize,
        profile: &Profile,
        cx: &mut Context<Self>,
    ) -> ComplexQuickCard {
        let chosen = self
            .lock
            .duration
            .get(&profile.id)
            .copied()
            .unwrap_or(USUAL);
        let id = profile.id.clone();
        let durations = DURATIONS.iter().map(|d| d.0).chain(["Other"]);
        let durations = BaseSegmented::new(format!("lock-duration-{index}"), durations)
            .chosen(chosen)
            .on_pick(cx.listener(move |this, picked: &usize, _, cx| {
                if *picked == DURATIONS.len() {
                    this.lock.duration.retain(|_, d| *d != DURATIONS.len());
                }
                this.lock.duration.insert(id.clone(), *picked);
                this.error = None;
                cx.notify();
            }));
        let other = (chosen == DURATIONS.len()).then(|| {
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(BaseInput::new(&self.fields.hours, "Hours").narrow())
                .child("hours")
        });
        let id = profile.id.clone();
        let go = BaseButton::new(("lock-now", index), "Lock now")
            .primary()
            .icon(IconName::Lock)
            .wide()
            .on_click(cx.listener(move |this, _, window, cx| this.lock_now(&id, window, cx)));
        let mut card = ComplexQuickCard::new(profile.name.clone(), profile.icon.clone())
            .apps(self.faces(profile.groups.keys()))
            .control(durations);
        if let Some(other) = other {
            card = card.control(other);
        }
        card.control(go)
    }

    fn lock_now_cards(&self, cx: &mut Context<Self>) -> ComplexSection {
        let mut cards: Vec<AnyElement> = self
            .model
            .profiles
            .iter()
            .enumerate()
            .map(|(index, profile)| self.quick_card(index, profile, cx).into_any_element())
            .collect();
        let muted = hex(tokens(cx).c.muted);
        let add = BaseTile::new("home-new-profile", "New profile", false)
            .child(div().text_color(muted).child(icon(IconName::Plus, 26.)))
            .child(div().text_color(muted).child("New profile"))
            .on_click(cx.listener(|this, _, window, cx| {
                this.show(Section::Profiles, cx);
                this.new_profile(window, cx);
            }));
        cards.push(
            div()
                .flex()
                .flex_col()
                .justify_center()
                .items_center()
                .min_h(px(150.))
                .rounded(px(16.))
                .border_1()
                .border_dashed()
                .border_color(hex(tokens(cx).c.border))
                .child(add)
                .into_any_element(),
        );
        let error = self
            .error
            .clone()
            .map(|text| div().text_color(hex(tokens(cx).c.danger)).child(text));
        let mut section = ComplexSection::new("Lock now").child(self.grid("quick", 3, cards));
        if let Some(error) = error {
            section = section.child(error);
        }
        section
    }

    fn lock_now(&mut self, profile: &str, window: &mut gpui_kit::Window, cx: &mut Context<Self>) {
        let picked = self.lock.duration.get(profile).copied().unwrap_or(USUAL);
        let minutes = match DURATIONS.get(picked) {
            Some(&(_, minutes)) => minutes,
            None => {
                let hours: u32 = Self::typed(&self.fields.hours, cx).parse().unwrap_or(0);
                hours.saturating_mul(60)
            }
        };
        if minutes == 0 {
            self.error = Some("Say for how many hours".into());
            cx.notify();
            return;
        }
        self.ask_to_lock(profile.to_owned(), minutes, false, window, cx);
    }

    /// Locks, asking first when it is longer than a day or when `always`.
    pub(super) fn ask_to_lock(
        &mut self,
        profile: Id,
        minutes: u32,
        always: bool,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self
            .model
            .profiles
            .iter()
            .find(|p| p.id == profile)
            .map(|p| p.name.clone())
        else {
            return;
        };
        let action = Action::LockNow { profile, minutes };
        let long = minutes > 24 * 60;
        if !long && !always {
            self.run(action, window, cx);
            return;
        }
        let hours = minutes / 60;
        let many = if hours == 1 { "" } else { "s" };
        self.question = Some(Question {
            title: format!("Lock {name} for {hours} hour{many}?").into(),
            text: if long {
                "Longer than a day. You can only leave by its unlock methods.".into()
            } else {
                "You can only leave by its unlock methods.".into()
            },
            action: "Lock".into(),
            danger: long,
            then: action,
        });
        cx.notify();
    }
}
